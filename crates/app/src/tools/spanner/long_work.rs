//! Lines for backups and for long work on the server, and the questions around them.

use crate::ui::listing::{Act, Item, Row, Tone};
use cloud_core::format::{ago, bytes, date_time, duration_ms, parse_time, short_name};
use cloud_gcp::spanner::{Backup, Database, Operation, OperationKind};
use gpui_kit::assets::IconName;
use time::{Duration, OffsetDateTime, UtcOffset};

pub const BACKUP: [&str; 6] = ["Backup", "State", "Size", "Made", "Expires", "Database"];
pub const OPERATION: [&str; 6] = ["What", "Of", "State", "Started", "Took", "Details"];
pub const DATABASE: [&str; 6] = ["Database", "Language", "State", "Old versions", "Made", "Dropping"];

/// `3 hours ago`, with the exact time behind it, sorted by time.
fn moment(at: &str, now: OffsetDateTime, zone: UtcOffset) -> Item {
    match parse_time(at) {
        Some(t) => Item::number(t.unix_timestamp() as f64, ago(t, now)).exact(date_time(at, zone)),
        None => Item::text(""),
    }
}

/// Backups that others were copied from, or that a new database still reads, can't be deleted yet.
pub fn in_use(b: &Backup) -> Option<String> {
    let names: Vec<&str> = b.referencing_databases.iter().map(|d| short_name(d)).collect();
    (!names.is_empty()).then(|| format!("{} is still being restored from it", names.join(", ")))
}

pub fn is_making(b: &Backup) -> bool {
    b.state == "CREATING"
}

pub fn backup_row(b: &Backup, now: OffsetDateTime, zone: UtcOffset) -> Row {
    let soon = parse_time(&b.expire_time).is_some_and(|t| t - now < Duration::days(2));
    let expires = moment(&b.expire_time, now, zone);
    let act = |id, label, icon| Act { id, label, icon };
    let mut acts = vec![];
    if !is_making(b) {
        acts.push(act("restore", "Restore…", IconName::ArchiveRestore));
        acts.push(act("delete", "Delete…", IconName::Trash));
    }
    Row {
        id: b.name.clone(),
        items: vec![
            Item::text(short_name(&b.name).to_string()),
            match is_making(b) {
                true => Item::text("Being made").icon(IconName::Hourglass).tone(Tone::Busy),
                false => Item::text("Ready").icon(IconName::CircleCheck).tone(Tone::Good),
            },
            match b.size_bytes.parse::<u64>() {
                Ok(n) if n > 0 => Item::number(n as f64, bytes(n)),
                _ => Item::text(""),
            },
            moment(&b.create_time, now, zone),
            if soon {
                expires.icon(IconName::TriangleAlert)
            } else {
                expires
            },
            Item::text(short_name(&b.database).to_string()),
        ],
        acts,
    }
}

pub fn what(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Schema => "Schema change",
        OperationKind::Backup => "Backup",
        OperationKind::CopyBackup => "Copy of a backup",
        OperationKind::Restore => "Restore",
        OperationKind::Optimize => "Tidying after a restore",
        OperationKind::Other => "Other work",
    }
}

pub fn operation_row(o: &Operation, now: OffsetDateTime, zone: UtcOffset) -> Row {
    let start = o.started.as_deref().and_then(parse_time);
    let end = o.ended.as_deref().and_then(parse_time).or((!o.done).then_some(now));
    let took = start.zip(end).map(|(a, b)| (b - a).whole_milliseconds().max(0) as u64);
    let details = match &o.error {
        Some(e) if !o.cancelled => Item::text(e.clone()).tone(Tone::Bad),
        _ => Item::code(
            o.statements
                .iter()
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("; "),
        ),
    };
    Row {
        id: o.name.clone(),
        items: vec![
            Item::text(what(o.kind)),
            Item::text(short_name(&o.target).to_string()),
            match (o.done, o.cancelled, &o.error, o.progress) {
                (true, true, ..) => Item::text("Cancelled").icon(IconName::CircleSlash).tone(Tone::Muted),
                (true, _, Some(_), _) => Item::text("Failed").icon(IconName::CircleX).tone(Tone::Bad),
                (true, ..) => Item::text("Done").icon(IconName::CircleCheck).tone(Tone::Good),
                (_, _, _, Some(p)) => Item::text(format!("Running, {p}%"))
                    .icon(IconName::Hourglass)
                    .tone(Tone::Busy),
                _ => Item::text("Running").icon(IconName::Hourglass).tone(Tone::Busy),
            },
            o.started.as_deref().map_or(Item::text(""), |t| moment(t, now, zone)),
            took.map_or(Item::text(""), |ms| {
                let text = match (o.done, ms) {
                    (true, _) => duration_ms(ms),
                    (false, _) => format!("{} so far", duration_ms(ms / 1000 * 1000)),
                };
                Item::number(ms as f64, text)
            }),
            details,
        ],
        acts: match o.can_cancel() {
            true => vec![Act {
                id: "cancel",
                label: "Cancel…",
                icon: IconName::CircleX,
            }],
            false => vec![],
        },
    }
}

pub fn database_row(d: &Database, now: OffsetDateTime, zone: UtcOffset) -> Row {
    let state = match d.state.as_str() {
        "CREATING" => Item::text("Being made").icon(IconName::Hourglass).tone(Tone::Busy),
        "READY_OPTIMIZING" => Item::text("Ready, optimizing after a restore")
            .icon(IconName::Hourglass)
            .tone(Tone::Busy),
        _ => Item::text("Ready").icon(IconName::CircleCheck).tone(Tone::Good),
    };
    Row {
        id: d.name.clone(),
        items: vec![
            // One that speaks PostgreSQL opens in the browser.
            match d.is_postgres() {
                true => Item::text(short_name(&d.name).to_string()).icon(IconName::ExternalLink),
                false => Item::text(short_name(&d.name).to_string()),
            }
            .opens(),
            Item::text(if d.is_postgres() { "PostgreSQL" } else { "GoogleSQL" }),
            state,
            Item::text(match d.version_retention_period.as_str() {
                "" => String::new(),
                kept => format!("Kept for {}", retention(kept)),
            }),
            moment(&d.create_time, now, zone),
            Item::text(if d.enable_drop_protection { "Protected" } else { "" }),
        ],
        acts: vec![Act {
            id: "back-up",
            label: "Back up…",
            icon: IconName::Archive,
        }],
    }
}

/// `3d` and `1h` in words.
pub fn retention(text: &str) -> String {
    let (number, unit) = text.split_at(text.len().saturating_sub(1));
    let word = match unit {
        "d" => "day",
        "h" => "hour",
        "m" => "minute",
        "s" => "second",
        _ => return text.to_string(),
    };
    match number.parse::<i64>() {
        Ok(n) => cloud_core::format::plural(n, word, &format!("{word}s")),
        Err(_) => text.to_string(),
    }
}

/// What cancelling leaves behind.
pub fn after_cancel(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Schema => "Statements that are already done stay. The one that runs is stopped and undone.",
        OperationKind::Backup | OperationKind::CopyBackup => "The unfinished backup is removed.",
        OperationKind::Restore => "The unfinished database is removed. The backup stays.",
        _ => "What is already done stays.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_the_server_writes_short_are_words() {
        assert_eq!(retention("3d"), "3 days");
        assert_eq!(retention("1h"), "1 hour");
        assert_eq!(retention("86400s"), "86,400 seconds");
        assert_eq!(retention(""), "");
    }
}
