//! Tabs and the table list, without any drawing.

use cloud_core::settings::SavedQuery;
use cloud_core::spanner::filter::Filter;
use cloud_core::spanner::page::Sort;
use cloud_core::spanner::request::Param;
use cloud_core::spanner::schema::{Schema, TableKind};
use gpui_kit::assets::IconName;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// What a tab shows. A query owns its database, so a tab can never run somewhere else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Doc {
    Table { database: String, table: String },
    Query { database: String, sql: String },
    Database { database: String },
    Instance { instance: String },
}

impl Doc {
    pub fn database(&self) -> Option<&str> {
        match self {
            Doc::Table { database, .. } | Doc::Query { database, .. } | Doc::Database { database } => Some(database),
            Doc::Instance { .. } => None,
        }
    }

    pub fn icon(&self) -> IconName {
        match self {
            Doc::Table { .. } => IconName::Table2,
            Doc::Query { .. } => IconName::SquareTerminal,
            Doc::Database { .. } => IconName::Database,
            Doc::Instance { .. } => IconName::Server,
        }
    }
}

/// What a table tab shows of its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Look {
    #[default]
    Data,
    Schema,
    Ddl,
}

/// What the page of a database or an instance shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Part {
    /// The first one there is.
    #[default]
    Main,
    Databases,
    Ddl,
    Picture,
    Types,
    Backups,
    Operations,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub id: u64,
    pub doc: Doc,
    pub name: String,
    /// A tab that is not kept is replaced by the next table that is looked at.
    pub keep: bool,
    /// How a table is looked at.
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub sort: Option<Sort>,
    #[serde(default)]
    pub look: Look,
    #[serde(default)]
    pub part: Part,
    /// The saved query it came from.
    #[serde(default)]
    pub saved_as: Option<String>,
    /// What was filled in for the `@names` of a query.
    #[serde(default)]
    pub params: Vec<Param>,
}

/// The open tabs, in order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
    next: u64,
    queries: u64,
    /// Closed ones with their place, newest last.
    #[serde(skip)]
    closed: Vec<(usize, Tab)>,
}

const REOPEN: usize = 20;

impl Tabs {
    pub fn list(&self) -> &[Tab] {
        &self.list
    }

    pub fn active(&self) -> Option<&Tab> {
        self.list.get(self.active)
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn get(&self, id: u64) -> Option<&Tab> {
        self.list.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.list.iter_mut().find(|t| t.id == id)
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|t| t.id == id)
    }

    pub fn activate(&mut self, index: usize) {
        self.active = index.min(self.list.len().saturating_sub(1));
    }

    pub fn step(&mut self, by: isize) {
        let n = self.list.len() as isize;
        if n > 0 {
            self.active = (self.active as isize + by).rem_euclid(n) as usize;
        }
    }

    fn insert(&mut self, at: usize, doc: Doc, name: String, keep: bool) -> u64 {
        self.next += 1;
        let id = self.next;
        let tab = Tab {
            id,
            doc,
            name,
            keep,
            filters: vec![],
            sort: None,
            look: Look::Data,
            part: Part::Main,
            saved_as: None,
            params: vec![],
        };
        let at = at.min(self.list.len());
        self.list.insert(at, tab);
        self.active = at;
        id
    }

    /// Goes to the tab of this document, or opens one. Looking at a table takes the place of the
    /// table that was only looked at before.
    pub fn open(&mut self, doc: Doc, name: String, keep: bool) -> u64 {
        if let Some(i) = self.list.iter().position(|t| t.doc == doc) {
            self.active = i;
            self.list[i].keep |= keep;
            return self.list[i].id;
        }
        let at = match self.list.iter().position(|t| !t.keep) {
            Some(i) if !keep => {
                self.list.remove(i);
                i
            }
            _ if self.list.is_empty() => 0,
            _ => self.active + 1,
        };
        self.insert(at, doc, name, keep)
    }

    /// Always a new tab: a query never takes the place of another.
    pub fn open_query(&mut self, database: String, sql: String, name: Option<String>) -> u64 {
        let name = name.unwrap_or_else(|| {
            self.queries += 1;
            format!("Query {}", self.queries)
        });
        let at = if self.list.is_empty() { 0 } else { self.active + 1 };
        self.insert(at, Doc::Query { database, sql }, name, true)
    }

    /// Another tab for the same table, for a different look at it.
    pub fn open_beside(&mut self, doc: Doc, name: String, filters: Vec<Filter>) -> u64 {
        let at = if self.list.is_empty() { 0 } else { self.active + 1 };
        let id = self.insert(at, doc, name, true);
        self.list[at].filters = filters;
        id
    }

    pub fn close(&mut self, id: u64) {
        let Some(at) = self.index(id) else { return };
        let tab = self.list.remove(at);
        self.closed.push((at, tab));
        if self.closed.len() > REOPEN {
            self.closed.remove(0);
        }
        if at < self.active || self.active >= self.list.len() {
            self.active = self.active.saturating_sub(1);
        }
    }

    pub fn others(&self, id: u64) -> Vec<u64> {
        self.list.iter().map(|t| t.id).filter(|t| *t != id).collect()
    }

    pub fn right_of(&self, id: u64) -> Vec<u64> {
        self.index(id)
            .map_or(vec![], |i| self.list[i + 1..].iter().map(|t| t.id).collect())
    }

    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    pub fn reopen(&mut self) -> Option<u64> {
        let (at, mut tab) = self.closed.pop()?;
        self.next += 1;
        tab.id = self.next;
        tab.keep = true;
        let (at, id) = (at.min(self.list.len()), tab.id);
        self.list.insert(at, tab);
        self.active = at;
        Some(id)
    }

    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from < self.list.len() && to < self.list.len() {
            let current = self.active().map(|t| t.id);
            let tab = self.list.remove(from);
            self.list.insert(to, tab);
            self.active = current.and_then(|id| self.index(id)).unwrap_or(0);
        }
    }

    pub fn rename(&mut self, id: u64, name: &str) {
        if let (Some(t), false) = (self.get_mut(id), name.trim().is_empty()) {
            t.name = name.trim().to_string();
        }
    }
}

/// How the columns of one table are shown.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Columns {
    /// In the order shown. Empty means as in the table.
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub widths: BTreeMap<String, f32>,
    /// Bytes columns that are read as a protobuf type.
    pub read_as: BTreeMap<String, String>,
}

impl Columns {
    /// The names to show. A column that was added since then comes last, and is shown.
    pub fn shown(&self, all: &[String]) -> Vec<String> {
        let known = self.order.iter().filter(|c| all.contains(c));
        let new = all.iter().filter(|c| !self.order.contains(c));
        known.chain(new).filter(|c| !self.hidden.contains(c)).cloned().collect()
    }

    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// What every tab of a project shares: how tables and times are shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// By database and table.
    pub columns: BTreeMap<String, Columns>,
    pub page_size: usize,
    pub utc: bool,
    /// A descriptor file the user picked, by database.
    pub descriptors: BTreeMap<String, String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            columns: BTreeMap::new(),
            page_size: 100,
            utc: false,
            descriptors: BTreeMap::new(),
        }
    }
}

/// What the tool remembers for a project. Never rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub database: Option<String>,
    pub tabs: Tabs,
    pub prefs: Prefs,
    pub explorer: bool,
    /// In rems.
    pub explorer_width: f32,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            database: None,
            tabs: Tabs::default(),
            prefs: Prefs::default(),
            explorer: true,
            explorer_width: 17.,
        }
    }
}

/// What the side column is divided into. The last one always stays in sight, below the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Kind(TableKind),
    Queries,
    Manage,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Kind(kind) => kind.label(),
            Group::Queries => "Queries",
            Group::Manage => "Manage",
        }
    }
}

/// The pages of a database, by the name they have in the side column.
pub const MANAGE: [(Part, &str); 4] = [
    (Part::Ddl, "DDL"),
    (Part::Picture, "Schema"),
    (Part::Backups, "Backups"),
    (Part::Operations, "Operations"),
];

/// A line of the side column.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Group {
        group: Group,
        count: Option<usize>,
        open: bool,
    },
    Table {
        name: String,
        kind: TableKind,
        depth: usize,
    },
    Saved(SavedQuery),
    /// Stands where the saved queries would be.
    NoneSaved,
    /// The way to the queries that ran, and how many there are.
    History(usize),
    Page(Part, &'static str),
}

impl Row {
    /// The same thing, also when a count changed.
    pub fn is(&self, other: &Row) -> bool {
        match (self, other) {
            (Row::Group { group: a, .. }, Row::Group { group: b, .. }) => a == b,
            (Row::Table { name: a, .. }, Row::Table { name: b, .. }) => a == b,
            (Row::Saved(a), Row::Saved(b)) => a.name == b.name,
            (Row::History(_), Row::History(_)) => true,
            (a, b) => a == b,
        }
    }

    pub fn group(&self) -> Group {
        match self {
            Row::Group { group, .. } => *group,
            Row::Table { kind, .. } => Group::Kind(*kind),
            Row::Saved(_) | Row::NoneSaved | Row::History(_) => Group::Queries,
            Row::Page(..) => Group::Manage,
        }
    }
}

/// What the side column lists. The tables are missing while they are not known.
pub struct Listed<'a> {
    pub schema: Option<&'a Schema>,
    pub saved: &'a [SavedQuery],
    pub ran: usize,
}

/// The lines to show. A search looks into folded groups too, and leaves out what it finds nothing in.
pub fn rows(all: Listed, search: &str, folded: &HashSet<Group>) -> Vec<Row> {
    let words: Vec<String> = search.to_lowercase().split_whitespace().map(str::to_string).collect();
    let searching = !words.is_empty();
    let fits = |text: &str| {
        let text = text.to_lowercase();
        words.iter().all(|w| text.contains(w))
    };
    let tables = all.schema.map(|s| (s, s.search(search)));
    let of_kind = |kind: TableKind| {
        let found = tables.iter().flat_map(|(s, found)| found.iter().map(move |t| (s, t)));
        let lines = found.filter(|(_, t)| t.kind == kind).map(|(s, t)| Row::Table {
            name: t.name.clone(),
            kind,
            depth: s.depth(t),
        });
        lines.collect::<Vec<_>>()
    };
    let saved = all.saved.iter().filter(|q| fits(&format!("{} {}", q.name, q.sql)));
    let mut queries: Vec<Row> = saved.cloned().map(Row::Saved).collect();
    let kept = queries.len();
    if all.saved.is_empty() && !searching {
        queries.push(Row::NoneSaved);
    }
    if fits("History") {
        queries.push(Row::History(all.ran));
    }
    let pages = MANAGE.iter().filter(|(_, name)| fits(name));
    let pages: Vec<Row> = pages.map(|(part, name)| Row::Page(*part, name)).collect();
    let kinds = |kind| {
        let lines = of_kind(kind);
        (Group::Kind(kind), Some(lines.len()), lines)
    };
    let groups = [
        kinds(TableKind::Table),
        kinds(TableKind::View),
        (Group::Queries, Some(kept), queries),
        kinds(TableKind::System),
        (Group::Manage, None, pages),
    ];
    let mut out = vec![];
    for (group, count, lines) in groups {
        if lines.is_empty() {
            continue;
        }
        let open = searching || !folded.contains(&group);
        out.push(Row::Group { group, count, open });
        if open {
            out.extend(lines);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(name: &str) -> Doc {
        Doc::Table {
            database: "db".into(),
            table: name.into(),
        }
    }

    fn names(t: &Tabs) -> Vec<&str> {
        t.list().iter().map(|t| t.name.as_str()).collect()
    }

    fn look(t: &mut Tabs, name: &str) -> u64 {
        t.open(table(name), name.into(), false)
    }

    #[test]
    fn looking_at_tables_uses_one_tab_until_one_is_kept() {
        let mut t = Tabs::default();
        look(&mut t, "A");
        look(&mut t, "B");
        assert_eq!(names(&t), ["B"]);
        t.open(table("B"), "B".into(), true);
        look(&mut t, "C");
        assert_eq!(names(&t), ["B", "C"]);
        look(&mut t, "B");
        assert_eq!(
            (names(&t), t.active_index()),
            (vec!["B", "C"], 0),
            "an open table is found again"
        );
    }

    #[test]
    fn a_query_never_replaces_a_tab() {
        let mut t = Tabs::default();
        look(&mut t, "A");
        t.open_query("db".into(), "SELECT 1".into(), None);
        t.open_query("db".into(), "SELECT 1".into(), None);
        assert_eq!(names(&t), ["A", "Query 1", "Query 2"]);
        assert_eq!(t.active().unwrap().name, "Query 2");
    }

    #[test]
    fn closing_keeps_the_neighbour_and_can_be_undone() {
        let mut t = Tabs::default();
        let ids: Vec<u64> = ["1", "2", "3", "4"]
            .map(|s| t.open_query("db".into(), s.into(), None))
            .into();
        t.activate(1);
        t.close(ids[1]);
        assert_eq!(
            (names(&t), t.active_index()),
            (vec!["Query 1", "Query 3", "Query 4"], 1)
        );
        assert_eq!(t.others(ids[2]), [ids[0], ids[3]]);
        assert_eq!(t.right_of(ids[2]), [ids[3]]);
        t.reopen();
        assert_eq!(
            (names(&t), t.active_index()),
            (vec!["Query 1", "Query 2", "Query 3", "Query 4"], 1)
        );
        assert_eq!(
            t.active().unwrap().doc,
            Doc::Query {
                database: "db".into(),
                sql: "2".into()
            }
        );
        assert!(!t.can_reopen());
        for id in t.others(0) {
            t.close(id);
        }
        assert!(t.active().is_none());
    }

    #[test]
    fn moving_keeps_the_same_tab_active() {
        let mut t = Tabs::default();
        for s in ["1", "2", "3"] {
            t.open_query("db".into(), s.into(), None);
        }
        t.move_tab(2, 0);
        assert_eq!(
            (names(&t), t.active_index()),
            (vec!["Query 3", "Query 1", "Query 2"], 0)
        );
        t.step(-1);
        assert_eq!(t.active_index(), 2);
        t.rename(t.active().unwrap().id, "  late refunds ");
        assert_eq!(names(&t)[2], "late refunds");
        t.rename(t.active().unwrap().id, " ");
        assert_eq!(names(&t)[2], "late refunds", "a name is never empty");
    }

    #[test]
    fn memory_survives_a_round_trip_and_an_older_version() {
        let mut m = Memory::default();
        m.tabs.open_query("db".into(), "SELECT 1".into(), None);
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Memory>(&text).unwrap(), m);
        let old: Memory = serde_json::from_str(r#"{"database":"db"}"#).unwrap();
        assert_eq!(old.prefs.page_size, 100);
    }

    #[test]
    fn hidden_and_new_columns() {
        let all: Vec<String> = ["A", "B", "C", "New"].map(String::from).into();
        let c = Columns {
            order: vec!["C".into(), "Gone".into(), "A".into(), "B".into()],
            hidden: vec!["B".into()],
            ..Default::default()
        };
        assert_eq!(c.shown(&all), ["C", "A", "New"]);
        assert_eq!(Columns::default().shown(&all), all);
    }
}
