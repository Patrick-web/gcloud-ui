//! The open transaction of a query tab: what it changed, how long it is open, and how it ended. Draws nothing.

use super::session::Job;
use cloud_core::format::plural;
use cloud_core::spanner::sql::{Kind, Reach, TokenKind, Verb, tokens};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::spanner::Transaction;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Google ends a transaction that did nothing for ten seconds.
pub const STAY_ALIVE: Duration = Duration::from_secs(5);
/// From here it says that others may be waiting.
pub const TOO_LONG: Duration = Duration::from_secs(60);
/// From here it is rolled back.
pub const FORGOTTEN: Duration = Duration::from_secs(300);

/// What one statement changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub what: Option<(Verb, String)>,
    pub rows: i64,
    /// Nothing limits which rows it reaches.
    pub everything: bool,
}

impl Change {
    pub fn new(kind: &Kind, rows: i64) -> Self {
        match kind {
            Kind::Dml { verb, table, reach, .. } => Self {
                what: Some((*verb, table.clone())),
                rows,
                everything: *reach == Reach::Everything,
            },
            _ => Self {
                what: None,
                rows,
                everything: false,
            },
        }
    }
}

#[derive(Debug)]
pub struct Open {
    pub handle: Transaction,
    pub database: String,
    since: Instant,
    used: Instant,
    number: u64,
    pub changes: Vec<Change>,
    /// Everything that ran in it, to run it again.
    pub jobs: Vec<Job>,
    /// The changes that worked, as they were written.
    pub kept: Vec<Job>,
    pub committing: bool,
}

/// What an open transaction needs now.
#[derive(Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    /// A sign of life.
    Ping,
    /// It was open for too long.
    End,
}

impl Open {
    pub fn new(handle: Transaction, database: String, now: Instant) -> Self {
        Self {
            handle,
            database,
            since: now,
            used: now,
            number: 0,
            changes: vec![],
            jobs: vec![],
            kept: vec![],
            committing: false,
        }
    }

    /// These statements without the changes that are in it already.
    pub fn not_yet(&self, jobs: &[Job]) -> Vec<Job> {
        let mut kept: Vec<&Job> = self.kept.iter().collect();
        let mut rest = jobs.to_vec();
        rest.retain(|j| {
            let same = kept
                .iter()
                .position(|k| words(&k.sql) == words(&j.sql) && k.params == j.params);
            same.map(|i| kept.remove(i)).is_none()
        });
        rest
    }

    /// The number of the next statement. Spanner wants it to grow.
    pub fn next(&mut self, now: Instant) -> u64 {
        self.used = now;
        self.number += 1;
        self.number
    }

    pub fn age(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.since)
    }

    pub fn need(&self, now: Instant, busy: bool) -> Need {
        if busy || self.committing {
            Need::Nothing
        } else if self.age(now) >= FORGOTTEN {
            Need::End
        } else if now.saturating_duration_since(self.used) >= STAY_ALIVE {
            Need::Ping
        } else {
            Need::Nothing
        }
    }

    /// "3 rows in Orders, 1 row in Payments", with one entry for each table.
    pub fn summary(&self) -> String {
        summary(&self.changes)
    }

    /// Whether a table was changed by more than one statement. Spanner counts for each statement, so
    /// a row that two of them change is counted twice.
    pub fn may_count_twice(&self) -> bool {
        let mut tables = HashSet::new();
        let changed = self
            .changes
            .iter()
            .filter(|c| c.rows > 0)
            .filter_map(|c| c.what.as_ref());
        changed.map(|(_, table)| table).any(|table| !tables.insert(table))
    }

    /// Tables that lose rows. In production their names are typed.
    pub fn deletes_from(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for c in &self.changes {
            if let Some((Verb::Delete, table)) = &c.what
                && !out.contains(table)
            {
                out.push(table.clone());
            }
        }
        out
    }

    /// Statements without a condition that means something.
    pub fn reaches_everything(&self) -> Vec<String> {
        // The same statement twice says it once.
        let mut all: Vec<&(Verb, String)> = vec![];
        for what in self
            .changes
            .iter()
            .filter(|c| c.everything)
            .filter_map(|c| c.what.as_ref())
        {
            if !all.contains(&what) {
                all.push(what);
            }
        }
        match &all[..] {
            [] => vec![],
            [(verb, table)] => vec![reaches_all(*verb, table)],
            many => {
                let mut tables: Vec<&str> = many.iter().map(|w| w.1.as_str()).collect();
                tables.dedup();
                vec![format!("These changes reach every row of {}", tables.join(", "))]
            }
        }
    }
}

/// A statement without its spacing and comments, with keywords in one case, to compare it.
fn words(sql: &str) -> Vec<String> {
    let all = tokens(sql).into_iter().filter(|t| t.kind != TokenKind::Comment);
    all.map(|t| match t.kind {
        TokenKind::Word => t.text(sql).to_uppercase(),
        _ => t.text(sql).to_string(),
    })
    .collect()
}

pub fn reaches_all(verb: Verb, table: &str) -> String {
    format!("The {} reaches every row of {table}", verb.word())
}

pub fn summary(changes: &[Change]) -> String {
    let mut tables: Vec<(Option<&str>, i64)> = vec![];
    for c in changes {
        let table = c.what.as_ref().map(|(_, t)| t.as_str());
        match tables.iter_mut().find(|(t, _)| *t == table) {
            Some((_, n)) => *n += c.rows,
            None => tables.push((table, c.rows)),
        }
    }
    let parts = tables.iter().map(|(table, n)| {
        let rows = plural(*n as i128, "row", "rows");
        table.map_or(rows.clone(), |t| format!("{rows} in {t}"))
    });
    parts.collect::<Vec<_>>().join(", ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Asked,
    TooLong,
    /// A change was stopped half way.
    Stopped,
}

/// How the last one ended.
#[derive(Debug)]
pub enum Ended {
    Saved {
        at: String,
        summary: String,
    },
    RolledBack(Why),
    /// Nothing of it was saved.
    Lost {
        error: CloudError,
        jobs: Vec<Job>,
    },
    /// The answer to the commit never came.
    Unknown {
        error: CloudError,
        database: String,
        /// Reads the changed rows again.
        check: String,
    },
}

/// Whether a commit that failed like this may have been saved all the same.
pub fn is_unclear(e: &CloudError) -> bool {
    matches!(
        e.kind,
        ErrorKind::Offline | ErrorKind::Timeout | ErrorKind::Server { .. } | ErrorKind::Unexpected
    )
}

/// Whether a transaction goes on after a statement in it failed like this.
pub fn survives(e: &CloudError, was_change: bool) -> bool {
    match e.kind {
        ErrorKind::Aborted => false,
        ErrorKind::Invalid | ErrorKind::Exists | ErrorKind::NotFound | ErrorKind::PermissionDenied { .. } => true,
        // It is not known whether the change is part of the transaction now.
        _ => !was_change,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_core::spanner::sql::classify;

    fn open(now: Instant) -> Open {
        Open::new(Transaction::default(), "d".into(), now)
    }

    #[test]
    fn it_is_kept_alive_and_ended_when_forgotten() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut t = open(start);
        assert_eq!(t.need(at(4), false), Need::Nothing);
        assert_eq!(t.need(at(5), false), Need::Ping);
        assert_eq!(t.need(at(5), true), Need::Nothing, "a statement keeps it alive");
        t.next(at(5));
        assert_eq!(t.need(at(9), false), Need::Nothing);
        assert_eq!(t.need(at(300), false), Need::End);
        assert_eq!(t.need(at(400), true), Need::Nothing, "not in the middle of a statement");
        t.committing = true;
        assert_eq!(t.need(at(400), false), Need::Nothing, "never while it is being saved");
    }

    #[test]
    fn statements_are_numbered_upwards() {
        let mut t = open(Instant::now());
        let now = Instant::now();
        assert_eq!([t.next(now), t.next(now), t.next(now)], [1, 2, 3]);
    }

    #[test]
    fn changes_are_summed_for_each_table() {
        let mut t = open(Instant::now());
        for (sql, n) in [
            ("UPDATE Orders SET Note = 'x' WHERE OrderId = '1'", 1),
            ("DELETE FROM Payments WHERE true", 1200),
            ("UPDATE Orders SET Note = 'y' WHERE OrderId = '2'", 2),
        ] {
            t.changes.push(Change::new(&classify(sql), n));
        }
        assert_eq!(t.summary(), "3 rows in Orders, 1,200 rows in Payments");
        assert!(t.may_count_twice(), "Orders was changed twice");
        t.changes.pop();
        assert!(!t.may_count_twice());
        assert_eq!(t.deletes_from(), ["Payments"]);
        assert_eq!(t.reaches_everything(), ["The DELETE reaches every row of Payments"]);
    }

    #[test]
    fn only_a_clear_refusal_means_that_nothing_was_saved() {
        for kind in [
            ErrorKind::Offline,
            ErrorKind::Timeout,
            ErrorKind::Server { status: 503 },
        ] {
            assert!(is_unclear(&CloudError::new(kind, "")));
        }
        for kind in [ErrorKind::Aborted, ErrorKind::Invalid, ErrorKind::Exists] {
            assert!(!is_unclear(&CloudError::new(kind, "")));
        }
    }

    #[test]
    fn a_mistake_leaves_it_open_and_a_doubt_does_not() {
        assert!(survives(&CloudError::new(ErrorKind::Invalid, ""), true));
        assert!(!survives(&CloudError::new(ErrorKind::Aborted, ""), false));
        assert!(!survives(&CloudError::new(ErrorKind::Offline, ""), true));
        assert!(survives(&CloudError::new(ErrorKind::Offline, ""), false));
    }
}
