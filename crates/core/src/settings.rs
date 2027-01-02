//! What the app remembers between runs. Never tokens, query results or secret values.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_RECENTS: usize = 8;
const MAX_HISTORY: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

/// The colour of links, marks and the main button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    #[default]
    Green,
    Blue,
    Violet,
    Grey,
}

/// How much room rows and fields take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    #[default]
    Standard,
    Comfortable,
    Spacious,
}

impl Density {
    /// The pixels that a row or a field is higher than the standard one, at the normal size.
    pub fn extra(self) -> u8 {
        match self {
            Density::Standard => 0,
            Density::Comfortable => 4,
            Density::Spacious => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ProjectSettings {
    pub production: bool,
    /// The last known name, for when the project list is slow or missing.
    pub name: Option<String>,
    /// Opaque state that a tool keeps for this project, by tool id.
    pub tools: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub sql: String,
    pub database: String,
    pub at: String,
    pub elapsed_ms: u64,
    pub outcome: String,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedQuery {
    pub name: String,
    pub sql: String,
    pub database: String,
}

/// The tool whose history and saved queries have fields of their own, from before there were others.
const FIRST_TOOL: &str = "spanner";

/// The queries that one tool keeps, by project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Queries {
    pub history: BTreeMap<String, Vec<HistoryEntry>>,
    pub saved: BTreeMap<String, Vec<SavedQuery>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub accent: Accent,
    pub density: Density,
    pub font_size: f32,
    pub favourites: Vec<String>,
    pub recents: Vec<String>,
    pub projects: BTreeMap<String, ProjectSettings>,
    pub last_project: Option<String>,
    pub last_tool: Option<String>,
    pub window: Option<WindowPlace>,
    pub keep_history: bool,
    pub history: BTreeMap<String, Vec<HistoryEntry>>,
    pub saved_queries: BTreeMap<String, Vec<SavedQuery>>,
    /// The same two for the other tools, by tool id. Read them with `history` and `saved`.
    pub queries: BTreeMap<String, Queries>,
    pub download_folder: Option<String>,
    /// The most bytes one BigQuery query may be billed for. `None` is the usual limit.
    pub bigquery_limit: Option<u64>,
    /// The domains of the own people. `None` is the one of whoever is signed in.
    pub domains: Option<Vec<String>>,
    /// The time of day with am and pm. Copies and exports are not touched by it.
    pub twelve_hours: bool,
    /// The first-visit explanations that have been read and put away, by the key of their card.
    pub read_cards: BTreeSet<String>,
    /// Look for and fetch new versions only when asked. Automatic is the way at the start.
    pub manual_updates: bool,
    /// The welcome has been seen.
    pub onboarded: bool,
    /// How many parts of each lesson of Learn are behind somebody, by the lesson.
    pub learn_read: BTreeMap<String, usize>,
    /// The version that ran last, to say what is new after an update.
    pub last_version: String,
    /// When a new version was last looked for, in seconds since 1970.
    pub last_update_check: Option<i64>,
}

/// Anybody can have an address there, so it says nothing about who somebody works for.
const OPEN_TO_ALL: [&str; 36] = [
    "126.com",
    "163.com",
    "aol.com",
    "bluewin.ch",
    "fastmail.com",
    "free.fr",
    "gmail.com",
    "googlemail.com",
    "hey.com",
    "icloud.com",
    "laposte.net",
    "libero.it",
    "live.be",
    "live.ca",
    "live.co.uk",
    "live.co.za",
    "live.com",
    "live.com.au",
    "live.de",
    "live.fr",
    "live.it",
    "live.nl",
    "mac.com",
    "mail.com",
    "mail.ru",
    "me.com",
    "msn.com",
    "orange.fr",
    "pm.me",
    "proton.me",
    "protonmail.com",
    "qq.com",
    "t-online.de",
    "web.de",
    "yandex.ru",
    "zoho.com",
];

/// The same, under the ending of every country.
const OPEN_EVERYWHERE: [&str; 5] = ["gmx", "hotmail", "outlook", "yahoo", "yandex"];

fn open_to_all(domain: &str) -> bool {
    let first = domain.split('.').next().unwrap_or_default();
    OPEN_TO_ALL.contains(&domain) || OPEN_EVERYWHERE.contains(&first)
}

/// A domain as somebody writes it, also with an "@" or a whole address before it. Otherwise what is
/// wrong with it.
pub fn domain(text: &str) -> Result<String, String> {
    let name = text.trim().rsplit('@').next().unwrap_or_default().to_lowercase();
    let part = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-');
    if !name.contains('.') || !name.split('.').all(part) {
        return Err("Write a domain such as example.com.".into());
    }
    if open_to_all(&name) {
        return Err(format!(
            "Anybody can have an address at {name}, so it can't tell who is yours."
        ));
    }
    Ok(name)
}

pub const DEFAULT_FONT_SIZE: f32 = 16.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            twelve_hours: false,
            read_cards: BTreeSet::new(),
            manual_updates: false,
            onboarded: false,
            learn_read: BTreeMap::new(),
            last_version: String::new(),
            last_update_check: None,
            accent: Accent::default(),
            density: Density::default(),
            font_size: DEFAULT_FONT_SIZE,
            favourites: vec![],
            recents: vec![],
            projects: BTreeMap::new(),
            last_project: None,
            last_tool: None,
            window: None,
            keep_history: true,
            history: BTreeMap::new(),
            saved_queries: BTreeMap::new(),
            queries: BTreeMap::new(),
            download_folder: None,
            bigquery_limit: None,
            domains: None,
        }
    }
}

impl Settings {
    /// The domains that count as the own ones. `None` while nobody is known to be signed in.
    pub fn own_domains(&self, account: Option<&str>) -> Option<Vec<String>> {
        match &self.domains {
            Some(all) => Some(all.clone()),
            None => Some(domain(account?).ok().into_iter().collect()),
        }
    }

    pub fn visit(&mut self, project: &str) {
        self.recents.retain(|p| p != project);
        self.recents.insert(0, project.to_string());
        self.recents.truncate(MAX_RECENTS);
        self.last_project = Some(project.to_string());
    }

    pub fn toggle_favourite(&mut self, project: &str) -> bool {
        if self.favourites.iter().any(|p| p == project) {
            self.favourites.retain(|p| p != project);
            false
        } else {
            self.favourites.push(project.to_string());
            true
        }
    }

    /// Keeps the names of the projects that the switcher shows first. Says whether anything changed.
    pub fn remember_names(&mut self, all: &[crate::projects::Project]) -> bool {
        let mut changed = false;
        for id in self.recents.iter().chain(&self.favourites) {
            if let Some(p) = all.iter().find(|p| &p.id == id) {
                let known = &mut self.projects.entry(id.clone()).or_default().name;
                if known.as_ref() != Some(&p.name) {
                    *known = Some(p.name.clone());
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn name_of(&self, project: &str) -> Option<&str> {
        self.projects.get(project)?.name.as_deref()
    }

    pub fn is_production(&self, project: &str) -> bool {
        self.projects.get(project).is_some_and(|p| p.production)
    }

    pub fn set_production(&mut self, project: &str, production: bool) {
        self.projects.entry(project.to_string()).or_default().production = production;
    }

    pub fn tool_state(&self, project: &str, tool: &str) -> Option<&serde_json::Value> {
        self.projects.get(project)?.tools.get(tool)
    }

    pub fn set_tool_state(&mut self, project: &str, tool: &str, state: serde_json::Value) {
        self.projects
            .entry(project.to_string())
            .or_default()
            .tools
            .insert(tool.to_string(), state);
    }

    /// Changes the size of the interface by one step, within readable limits.
    pub fn zoom(&mut self, steps: i32) {
        self.font_size = (self.font_size + steps as f32).clamp(12.0, 24.0);
    }

    /// The queries of a tool that ran in a project, newest first.
    pub fn history(&self, tool: &str, project: &str) -> &[HistoryEntry] {
        let all = match tool {
            FIRST_TOOL => Some(&self.history),
            _ => self.queries.get(tool).map(|q| &q.history),
        };
        all.and_then(|h| h.get(project)).map_or(&[], Vec::as_slice)
    }

    pub fn saved(&self, tool: &str, project: &str) -> &[SavedQuery] {
        let all = match tool {
            FIRST_TOOL => Some(&self.saved_queries),
            _ => self.queries.get(tool).map(|q| &q.saved),
        };
        all.and_then(|s| s.get(project)).map_or(&[], Vec::as_slice)
    }

    pub fn saved_mut(&mut self, tool: &str, project: &str) -> &mut Vec<SavedQuery> {
        let all = match tool {
            FIRST_TOOL => &mut self.saved_queries,
            _ => &mut self.queries.entry(tool.to_string()).or_default().saved,
        };
        all.entry(project.to_string()).or_default()
    }

    fn history_of(&mut self, tool: &str) -> &mut BTreeMap<String, Vec<HistoryEntry>> {
        match tool {
            FIRST_TOOL => &mut self.history,
            _ => &mut self.queries.entry(tool.to_string()).or_default().history,
        }
    }

    /// Newest first. Running the same statement again moves it to the top.
    pub fn remember_query(&mut self, tool: &str, project: &str, entry: HistoryEntry) {
        if !self.keep_history {
            return;
        }
        let list = self.history_of(tool).entry(project.to_string()).or_default();
        list.retain(|e| !(e.sql == entry.sql && e.database == entry.database));
        list.insert(0, entry);
        list.truncate(MAX_HISTORY);
    }

    pub fn forget_query(&mut self, tool: &str, project: &str, entry: &HistoryEntry) {
        if let Some(list) = self.history_of(tool).get_mut(project) {
            list.retain(|e| e != entry);
        }
    }

    pub fn forget_history(&mut self, tool: &str, project: &str) {
        self.history_of(tool).remove(project);
    }

    /// Of every tool and project.
    pub fn forget_all_history(&mut self) {
        self.history.clear();
        self.queries.values_mut().for_each(|q| q.history.clear());
    }

    pub fn history_len(&self) -> usize {
        let others = self.queries.values().flat_map(|q| q.history.values());
        self.history.values().chain(others).map(Vec::len).sum()
    }

    /// Reads settings; `None` means the text is damaged.
    pub fn parse(text: &str) -> Option<Settings> {
        let mut s: Settings = serde_json::from_str(text).ok()?;
        if !s.font_size.is_finite() {
            s.font_size = DEFAULT_FONT_SIZE;
        }
        s.zoom(0);
        Some(s)
    }
}

/// Keeps a remembered window reachable: at least its title bar must be on one of the displays.
pub fn fit_window(place: WindowPlace, displays: &[WindowPlace], minimum: (f32, f32)) -> WindowPlace {
    let width = place.width.max(minimum.0);
    let height = place.height.max(minimum.1);
    let visible = displays.iter().any(|d| {
        let across = (place.x + width).min(d.x + d.width) - place.x.max(d.x);
        across >= 120.0 && place.y >= d.y && place.y <= d.y + d.height - 60.0
    });
    let home = displays.first().copied().unwrap_or(place);
    if visible {
        WindowPlace { width, height, ..place }
    } else {
        let (width, height) = (width.min(home.width), height.min(home.height));
        WindowPlace {
            x: home.x + (home.width - width) / 2.0,
            y: home.y + (home.height - height) / 2.0,
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recents_are_newest_first_without_repeats() {
        let mut s = Settings::default();
        for p in ["a", "b", "a", "c"] {
            s.visit(p);
        }
        assert_eq!(s.recents, ["c", "a", "b"]);
        assert_eq!(s.last_project.as_deref(), Some("c"));
        for i in 0..20 {
            s.visit(&format!("p{i}"));
        }
        assert_eq!(s.recents.len(), MAX_RECENTS);
    }

    #[test]
    fn settings_survive_a_round_trip_and_unknown_fields() {
        let mut s = Settings::default();
        s.toggle_favourite("fav");
        s.set_production("prod", true);
        s.set_tool_state("prod", "spanner", serde_json::json!({"tabs": 3}));
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(Settings::parse(&text).unwrap(), s);
        assert!(s.is_production("prod"));
        assert!(!s.is_production("other"));
        assert!(Settings::parse(r#"{"favourites":["x"],"from_the_future":1}"#).is_some());
        assert!(Settings::parse("{half a fi").is_none());
    }

    #[test]
    fn the_own_domain_is_the_one_of_the_login_until_others_are_set() {
        let mut s = Settings::default();
        let own = |s: &Settings, account| s.own_domains(account);
        assert_eq!(own(&s, None), None);
        assert_eq!(own(&s, Some("ada@Example.com")), Some(vec!["example.com".into()]));
        // Otherwise every stranger with such an address would be one of us.
        assert_eq!(own(&s, Some("ada@gmail.com")), Some(vec![]));
        assert_eq!(own(&s, Some("ada@outlook.com")), Some(vec![]));
        s.domains = Some(vec!["northwind.example".into()]);
        assert_eq!(own(&s, Some("ada@example.com")), Some(vec!["northwind.example".into()]));
        assert_eq!(own(&s, None), Some(vec!["northwind.example".into()]));
        s.domains = Some(vec![]);
        assert_eq!(own(&s, Some("ada@example.com")), Some(vec![]));
    }

    #[test]
    fn a_domain_is_read_as_somebody_writes_it() {
        for text in ["example.com", " Example.COM ", "@example.com", "ada@example.com"] {
            assert_eq!(domain(text), Ok("example.com".into()), "{text}");
        }
        for text in [
            "",
            "example",
            "example.",
            ".com",
            "exa mple.com",
            "https://example.com",
            "ada@",
        ] {
            assert!(domain(text).unwrap_err().starts_with("Write a domain"), "{text}");
        }
        for text in [
            "gmail.com",
            "Googlemail.com",
            "ada@gmail.com",
            "ada@outlook.com",
            "hotmail.co.uk",
            "yahoo.fr",
            "icloud.com",
            "proton.me",
        ] {
            assert!(domain(text).unwrap_err().starts_with("Anybody can"), "{text}");
        }
    }

    #[test]
    fn zoom_stays_readable() {
        let mut s = Settings::default();
        s.zoom(100);
        assert_eq!(s.font_size, 24.0);
        s.zoom(-100);
        assert_eq!(s.font_size, 12.0);
    }

    #[test]
    fn a_window_on_a_missing_display_comes_back() {
        let screen = WindowPlace {
            x: 0.0,
            y: 0.0,
            width: 1512.0,
            height: 982.0,
        };
        let on = WindowPlace {
            x: 100.0,
            y: 50.0,
            width: 1200.0,
            height: 800.0,
        };
        assert_eq!(fit_window(on, &[screen], (900.0, 600.0)), on);
        let gone = WindowPlace { x: 4000.0, ..on };
        let back = fit_window(gone, &[screen], (900.0, 600.0));
        assert_eq!((back.x, back.y), (156.0, 91.0));
        let tiny = WindowPlace {
            width: 10.0,
            height: 10.0,
            ..on
        };
        assert_eq!(fit_window(tiny, &[screen], (900.0, 600.0)).width, 900.0);
    }

    #[test]
    fn queries_of_old_settings_stay_and_those_of_other_tools_stand_apart() {
        let old = r#"{
            "history": {"p": [{"sql": "select 1", "database": "d", "at": "", "elapsed_ms": 3, "outcome": "1 row", "ok": true}]},
            "saved_queries": {"p": [{"name": "One", "sql": "select 2", "database": "d"}]}
        }"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.history("spanner", "p")[0].sql, "select 1");
        assert_eq!(s.saved("spanner", "p")[0].name, "One");
        assert!(s.history("other", "p").is_empty() && s.saved("other", "p").is_empty());

        let mut entry = s.history["p"][0].clone();
        entry.sql = "select 3".into();
        s.remember_query("other", "p", entry.clone());
        let one = s.saved_queries["p"][0].clone();
        s.saved_mut("other", "p").push(one);
        assert_eq!((s.history["p"].len(), s.history_len()), (1, 2));
        let again: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(again.history("other", "p"), [entry.clone()]);

        s.forget_query("other", "p", &entry);
        assert!(s.history("other", "p").is_empty());
        s.remember_query("other", "p", entry);
        s.forget_all_history();
        assert_eq!(s.history_len(), 0);
        assert_eq!((s.saved("spanner", "p").len(), s.saved("other", "p").len()), (1, 1));
    }

    #[test]
    fn history_moves_repeats_to_the_top_and_can_be_off() {
        let e = |sql: &str| HistoryEntry {
            sql: sql.into(),
            database: "d".into(),
            at: String::new(),
            elapsed_ms: 1,
            outcome: "1 row".into(),
            ok: true,
        };
        let mut s = Settings::default();
        for q in ["one", "two", "one"] {
            s.remember_query("spanner", "p", e(q));
        }
        let list: Vec<_> = s.history["p"].iter().map(|h| h.sql.as_str()).collect();
        assert_eq!(list, ["one", "two"]);
        s.keep_history = false;
        s.remember_query("spanner", "p", e("three"));
        assert_eq!(s.history["p"].len(), 2);
    }
}
