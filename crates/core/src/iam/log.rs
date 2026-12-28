//! The log of changes: what to ask Google for, and what an entry says.

use super::{Condition, Level};
use crate::format::{parse_time, short_name};
use serde_json::Value;
use std::net::IpAddr;
use time::{Duration, OffsetDateTime};

/// Google keeps this log so long, whatever the project has set.
pub const KEPT_DAYS: i64 = 400;

/// How far back somebody wants to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Back {
    Day,
    #[default]
    Week,
    Month,
    All,
}

impl Back {
    pub const ALL: [Self; 4] = [Self::Day, Self::Week, Self::Month, Self::All];

    pub fn days(self) -> i64 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
            Self::All => KEPT_DAYS,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Day => "back-day",
            Self::Week => "back-week",
            Self::Month => "back-month",
            Self::All => "back-all",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "24 hours",
            Self::Week => "7 days",
            Self::Month => "30 days",
            Self::All => "400 days",
        }
    }

    pub fn longer(self) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.days() > self.days())
    }

    /// The time is searched in pieces, the newest first. Google does not say how far an unfinished
    /// search has come, but a finished piece does.
    fn pieces(self) -> &'static [i64] {
        match self {
            Self::Day => &[1],
            Self::Week => &[7],
            Self::Month => &[7, 30],
            Self::All => &[7, 30, 100, 200, 300, KEPT_DAYS],
        }
    }
}

/// One kind of change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum About {
    Access,
    Accounts,
    Keys,
    Roles,
}

impl About {
    pub const ALL: [Self; 4] = [Self::Access, Self::Accounts, Self::Keys, Self::Roles];

    pub fn id(self) -> &'static str {
        match self {
            Self::Access => "about-access",
            Self::Accounts => "about-accounts",
            Self::Keys => "about-keys",
            Self::Roles => "about-roles",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Access => "Access",
            Self::Accounts => "Service accounts",
            Self::Keys => "Keys",
            Self::Roles => "Roles",
        }
    }

    fn filter(self) -> &'static str {
        match self {
            Self::Access => ACCESS,
            // The word is also in the names of what is done to a key.
            Self::Accounts => {
                r#"protoPayload.serviceName="iam.googleapis.com" AND protoPayload.methodName:"ServiceAccount" AND NOT protoPayload.methodName:"ServiceAccountKey""#
            }
            Self::Keys => r#"protoPayload.methodName:"ServiceAccountKey""#,
            Self::Roles => r#"protoPayload.serviceName="iam.googleapis.com" AND protoPayload.methodName:"Role""#,
        }
    }
}

impl About {
    /// The same question as the filter, asked of a change that is here.
    fn finds(self, change: &Change) -> bool {
        let method = change.method.to_lowercase();
        let own = change.service.eq_ignore_ascii_case("iam.googleapis.com");
        let key = method.contains("serviceaccountkey");
        match self {
            Self::Access => method.contains("setiampolicy") || method.contains("setiampermissions"),
            Self::Accounts => own && method.contains("serviceaccount") && !key,
            Self::Keys => key,
            Self::Roles => own && method.contains("role"),
        }
    }
}

/// This text, in small letters, stands somewhere in the entry.
fn has(value: &Value, text: &str) -> bool {
    match value {
        Value::String(s) => s.to_lowercase().contains(text),
        Value::Array(all) => all.iter().any(|v| has(v, text)),
        Value::Object(all) => all.values().any(|v| has(v, text)),
        Value::Number(n) => n.to_string().contains(text),
        _ => false,
    }
}

/// Any case and anywhere in the name: each service writes it in its own way.
const ACCESS: &str = r#"(protoPayload.methodName:"SetIamPolicy" OR protoPayload.methodName:"setIamPermissions")"#;
const EVERY: &str = r#"(protoPayload.serviceName="iam.googleapis.com" OR protoPayload.methodName:"SetIamPolicy" OR protoPayload.methodName:"setIamPermissions")"#;

/// What to look for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ask {
    pub back: Back,
    pub about: Option<About>,
    /// An address on the internet, or any text of an entry, such as an account.
    pub text: String,
    /// The exact names of the roles whose titles hold every word of the text. A log knows a role
    /// only by this name, and people read its title.
    pub roles: Vec<String>,
    /// Only entries that name this account, on its own page. The search looks among them.
    pub of: Option<String>,
}

impl Ask {
    /// The filter for one piece of the time.
    pub fn filter(&self, from: OffsetDateTime, until: Option<OffsetDateTime>) -> String {
        let mut lines = vec![r#"logName:"cloudaudit.googleapis.com%2Factivity""#.to_string()];
        lines.push(self.about.map_or(EVERY, About::filter).into());
        lines.push(format!("timestamp>=\"{}\"", stamp(from)));
        lines.extend(until.map(|t| format!("timestamp<\"{}\"", stamp(t))));
        let quoted = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
        lines.extend(self.of.iter().map(|of| format!("\"{}\"", quoted(of))));
        let words: Vec<String> = self.words().map(|w| format!("\"{}\"", quoted(w))).collect();
        if self.address().is_some() {
            let safe = quoted(self.text.trim());
            lines.push(format!("protoPayload.requestMetadata.callerIp=\"{safe}\""));
        } else if self.roles.is_empty() {
            // Every word has to be there, anywhere in the entry.
            lines.extend(words);
        } else if !words.is_empty() {
            let roles = self.roles.iter().map(|r| format!(" OR \"{}\"", quoted(r)));
            lines.push(format!("(({}){})", words.join(" AND "), roles.collect::<String>()));
        }
        lines.join("\n")
    }

    /// What is written, word by word.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.text.split_whitespace()
    }

    fn address(&self) -> Option<IpAddr> {
        self.text.trim().parse().ok()
    }

    /// This change answers the question, apart from the time and the account of the page.
    pub fn finds(&self, change: &Change) -> bool {
        let text = self.text.trim();
        self.about.is_none_or(|about| about.finds(change))
            && match self.address() {
                Some(_) => change.address.eq_ignore_ascii_case(text),
                None => {
                    let named = |role: &String| has(&change.whole, &role.to_lowercase());
                    self.words().all(|w| has(&change.whole, &w.to_lowercase())) || self.roles.iter().any(named)
                }
            }
    }

    /// `finds` answers exactly as Google does. In a text, Google can see more than this app.
    pub fn exact(&self) -> bool {
        self.text.trim().is_empty() || self.address().is_some()
    }

    /// Something other than the time is asked for.
    pub fn narrow(&self) -> bool {
        self.about.is_some() || !self.text.trim().is_empty()
    }
}

fn stamp(t: OffsetDateTime) -> String {
    let format = &time::format_description::well_known::Rfc3339;
    t.to_offset(time::UtcOffset::UTC).format(format).unwrap_or_default()
}

/// One answer of Google.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub changes: Vec<Change>,
    pub next: Option<String>,
}

/// What was asked for next, and what comes back.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub filter: String,
    pub token: Option<String>,
}

/// The search in the log of one level.
#[derive(Debug, Clone)]
pub struct Track {
    pub level: Level,
    pub changes: Vec<Change>,
    /// The moment that the search began. New entries don't move the pieces.
    now: OffsetDateTime,
    piece: usize,
    token: Option<String>,
    done: bool,
}

impl Track {
    pub fn new(level: Level, now: OffsetDateTime) -> Self {
        Self {
            level,
            changes: vec![],
            now,
            piece: 0,
            token: None,
            done: false,
        }
    }

    /// `None` when the whole time was searched.
    pub fn step(&self, ask: &Ask) -> Option<Step> {
        let pieces = ask.back.pieces();
        let days = pieces.get(self.piece).filter(|_| !self.done)?;
        let until = self.piece.checked_sub(1).map(|p| self.now - Duration::days(pieces[p]));
        Some(Step {
            filter: ask.filter(self.now - Duration::days(*days), until),
            token: self.token.clone(),
        })
    }

    pub fn take(&mut self, ask: &Ask, page: Page) {
        self.changes.extend(page.changes);
        self.token = page.next.filter(|t| !t.is_empty());
        // No entries with a next page is not the end.
        if self.token.is_none() {
            self.piece += 1;
            self.done = self.piece == ask.back.pieces().len();
        }
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// Everything that is newer than this was found. `None` when nothing is certain yet.
    pub fn reached(&self, ask: &Ask) -> Option<OffsetDateTime> {
        let piece = self.piece.checked_sub(1);
        let piece = piece.map(|p| self.now - Duration::days(ask.back.pieces()[p]));
        let last = self.changes.last().and_then(|c| c.at);
        // A piece is newest first, so its last entry shows how far it is.
        match (self.token.is_some(), last, piece) {
            (true, Some(last), Some(piece)) => Some(last.min(piece)),
            (true, last, piece) => last.or(piece),
            (false, _, piece) => piece,
        }
    }
}

/// How far back all of these have searched. `None` when one of them has not begun.
pub fn reached<'a>(tracks: impl IntoIterator<Item = &'a Track>, ask: &Ask) -> Option<OffsetDateTime> {
    let mut far: Option<OffsetDateTime> = None;
    for track in tracks {
        let at = track.reached(ask)?;
        far = Some(far.map_or(at, |f| f.max(at)));
    }
    far
}

/// Who got or lost what.
#[derive(Debug, Clone, PartialEq)]
pub struct Delta {
    /// Given, taken away, or a word that this app doesn't know.
    pub given: Option<bool>,
    pub role: String,
    pub member: String,
    pub condition: Option<Condition>,
}

/// One entry of the log.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub id: String,
    pub at: Option<OffsetDateTime>,
    pub who: String,
    /// The name of the key that was used, when Google tells it.
    pub key: Option<String>,
    pub address: String,
    /// What the program said of itself.
    pub program: String,
    pub service: String,
    pub method: String,
    pub on: String,
    /// Why it failed. `None` when it worked.
    pub failed: Option<String>,
    pub deltas: Vec<Delta>,
    /// What a role allows since then, and what it no longer allows.
    pub permissions: (Vec<String>, Vec<String>),
    /// The entry as Google sent it.
    pub whole: Value,
}

fn text(value: &Value, path: &str) -> String {
    value
        .pointer(path)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn texts(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|v| v.as_str().map(str::to_string)).collect()
}

impl Change {
    pub fn read(whole: Value) -> Self {
        let payload = &whole["protoPayload"];
        let say = |path: &str| text(payload, path);
        // Google moves from the first place to the second.
        let places = [&payload["serviceData"], &payload["metadata"]];
        let deltas = places.iter().find_map(|place| {
            let all = place["policyDelta"]["bindingDeltas"].as_array()?;
            (!all.is_empty()).then(|| all.iter().map(Delta::read).collect())
        });
        let permissions = places
            .iter()
            .map(|place| &place["permissionDelta"])
            .find(|d| d.is_object());
        let permissions = permissions.map(|d| (texts(&d["addedPermissions"]), texts(&d["removedPermissions"])));
        let code = payload["status"]["code"].as_i64().unwrap_or_default();
        let reason = say("/status/message");
        let failed = (code != 0).then(|| match reason.is_empty() {
            true => format!("Google gave the code {code} and no reason."),
            false => reason,
        });
        let label = |name: &str| text(&whole, &format!("/resource/labels/{name}"));
        let mut on = say("/resourceName");
        // The name often has the number of the account in it. The label has its address.
        if let (Some((before, after)), email) = (on.split_once("/serviceAccounts/"), label("email_id"))
            && !email.is_empty()
        {
            let rest = after
                .split_once('/')
                .map_or(String::new(), |(_, rest)| format!("/{rest}"));
            on = format!("{before}/serviceAccounts/{email}{rest}");
        }
        let subject = say("/authenticationInfo/principalSubject");
        let who = [say("/authenticationInfo/principalEmail"), subject];
        let key = say("/authenticationInfo/serviceAccountKeyName");
        let at = text(&whole, "/timestamp");
        Self {
            // The same number can stand in the logs of two levels.
            id: format!("{}|{}|{at}", text(&whole, "/logName"), text(&whole, "/insertId")),
            at: parse_time(&at),
            who: who.into_iter().find(|w| !w.is_empty()).unwrap_or_default(),
            key: Some(key).filter(|k| !k.is_empty()),
            address: say("/requestMetadata/callerIp"),
            program: say("/requestMetadata/callerSuppliedUserAgent"),
            service: say("/serviceName"),
            method: say("/methodName"),
            on,
            failed,
            deltas: deltas.unwrap_or_default(),
            permissions: permissions.unwrap_or_default(),
            whole,
        }
    }

    /// The last part of the name of the method.
    fn verb(&self) -> &str {
        self.method.rsplit('.').next().unwrap_or_default()
    }

    /// Who may do what is changed by this.
    pub fn is_access(&self) -> bool {
        let verb = self.verb().to_lowercase();
        verb.contains("setiampolicy") || verb.contains("setiampermissions")
    }

    /// So many lines it has in a list: one for each role that somebody got or lost, and one for
    /// anything else. People count these, not the entries of the log.
    pub fn lines(&self) -> usize {
        match self.failed {
            Some(_) => 1,
            None => self.deltas.len().max(1),
        }
    }

    /// Access was changed, and the entry does not say how.
    pub fn silent(&self) -> bool {
        self.is_access() && self.deltas.is_empty()
    }

    /// What was done, or tried, in words. A name that this app doesn't know stands as it is.
    pub fn deed(&self) -> String {
        let (did, to, what) = match self.verb() {
            _ if self.is_access() => ("Changed", "change", "access"),
            "CreateServiceAccount" => ("Made", "make", "a service account"),
            "DeleteServiceAccount" => ("Deleted", "delete", "a service account"),
            "UndeleteServiceAccount" => ("Brought back", "bring back", "a service account"),
            "EnableServiceAccount" => ("Switched on", "switch on", "a service account"),
            "DisableServiceAccount" => ("Switched off", "switch off", "a service account"),
            "PatchServiceAccount" | "UpdateServiceAccount" => ("Changed", "change", "a service account"),
            "CreateServiceAccountKey" => ("Made", "make", "a key"),
            "UploadServiceAccountKey" => ("Uploaded", "upload", "a key"),
            "DeleteServiceAccountKey" => ("Deleted", "delete", "a key"),
            "EnableServiceAccountKey" => ("Switched on", "switch on", "a key"),
            "DisableServiceAccountKey" => ("Switched off", "switch off", "a key"),
            "CreateRole" => ("Made", "make", "a role"),
            "UpdateRole" => ("Changed", "change", "a role"),
            "DeleteRole" => ("Deleted", "delete", "a role"),
            "UndeleteRole" => ("Brought back", "bring back", "a role"),
            _ if self.failed.is_some() => return format!("Tried {}", self.method),
            _ => return self.method.clone(),
        };
        match self.failed {
            Some(_) => format!("Tried to {to} {what}"),
            None => format!("{did} {what}"),
        }
    }

    /// The service account that this was done to, if it was one.
    pub fn account(&self) -> Option<&str> {
        let (_, rest) = self.on.split_once("/serviceAccounts/")?;
        rest.split('/').next()
    }

    /// What it was done to, short.
    pub fn thing(&self) -> String {
        if let Some(account) = self.account() {
            return match self.on.split_once("/keys/") {
                Some((_, key)) => format!("Key {} of {account}", start(key)),
                None => account.to_string(),
            };
        }
        match self.on.split_once("/roles/") {
            Some((_, role)) => role.to_string(),
            None => self.on.clone(),
        }
    }

    /// The account and the number of the key that was used.
    pub fn used_key(&self) -> Option<(&str, &str)> {
        let name = self.key.as_deref()?;
        let (_, rest) = name.split_once("/serviceAccounts/")?;
        let (account, key) = rest.split_once("/keys/")?;
        Some((account, short_name(key)))
    }
}

/// The first part of a number of a key, enough to tell it from others.
pub fn start(key: &str) -> String {
    match key.chars().count() > 8 {
        true => format!("{}…", key.chars().take(8).collect::<String>()),
        false => key.to_string(),
    }
}

impl Delta {
    fn read(value: &Value) -> Self {
        let action = text(value, "/action").to_uppercase();
        Self {
            given: match action.as_str() {
                "ADD" => Some(true),
                "REMOVE" => Some(false),
                _ => None,
            },
            role: text(value, "/role"),
            member: text(value, "/member"),
            condition: serde_json::from_value(value["condition"].clone()).ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-12-27 12:00 UTC);

    fn entry(payload: Value) -> Change {
        Change::read(json!({
            "insertId": "n1", "logName": "projects/p/logs/cloudaudit.googleapis.com%2Factivity",
            "timestamp": "2026-12-27T10:00:00Z", "protoPayload": payload,
        }))
    }

    fn ask(back: Back) -> Ask {
        Ask { back, ..Ask::default() }
    }

    fn found(at: &str, next: Option<&str>) -> Page {
        Page {
            changes: vec![Change::read(json!({"timestamp": at}))],
            next: next.map(str::to_string),
        }
    }

    #[test]
    fn what_changed_is_read_from_both_places() {
        let delta = json!({"policyDelta": {"bindingDeltas": [
            {"action": "ADD", "role": "roles/owner", "member": "user:a@b.example"},
            {"action": "Remove", "role": "roles/viewer", "member": "user:c@b.example"},
            {"action": "ACTION_UNSPECIFIED", "role": "roles/viewer", "member": "user:d@b.example"},
        ]}});
        for place in ["serviceData", "metadata"] {
            let c = entry(json!({"methodName": "SetIamPolicy", place: delta}));
            let given: Vec<_> = c.deltas.iter().map(|d| d.given).collect();
            assert_eq!(given, [Some(true), Some(false), None], "{place}");
            assert!(!c.silent());
        }
    }

    #[test]
    fn an_entry_that_does_not_say_what_changed_is_silent() {
        for method in [
            "SetIamPolicy",
            "google.iam.admin.v1.SetIAMPolicy",
            "storage.setIamPermissions",
        ] {
            assert!(entry(json!({"methodName": method})).silent(), "{method}");
        }
        assert!(!entry(json!({"methodName": "google.iam.admin.v1.CreateRole"})).silent());
    }

    #[test]
    fn what_failed_was_only_tried() {
        let status = json!({"code": 7, "message": "No permission"});
        let c = entry(json!({"methodName": "google.iam.admin.v1.CreateServiceAccountKey", "status": status}));
        assert_eq!(
            (c.deed().as_str(), c.failed.as_deref()),
            ("Tried to make a key", Some("No permission"))
        );
        let bare = entry(json!({"methodName": "X", "status": {"code": 3}}));
        assert!(bare.failed.is_some_and(|f| f.contains('3')));
        assert_eq!(
            entry(json!({"methodName": "a.v1.NewThing", "status": {}})).deed(),
            "a.v1.NewThing"
        );
    }

    #[test]
    fn the_number_of_an_account_gives_way_to_its_address() {
        let c = Change::read(json!({
            "resource": {"labels": {"email_id": "ci@p.iam.gserviceaccount.com"}},
            "protoPayload": {"resourceName": "projects/-/serviceAccounts/1187/keys/abcdef0123456789"},
        }));
        assert_eq!(c.account(), Some("ci@p.iam.gserviceaccount.com"));
        assert_eq!(c.thing(), "Key abcdef01… of ci@p.iam.gserviceaccount.com");
    }

    #[test]
    fn the_key_that_was_used_is_told() {
        let name = "//iam.googleapis.com/projects/p/serviceAccounts/ci@p.example/keys/abc";
        let c = entry(json!({"authenticationInfo": {"serviceAccountKeyName": name}}));
        assert_eq!(c.used_key(), Some(("ci@p.example", "abc")));
        assert_eq!(entry(json!({})).used_key(), None);
    }

    #[test]
    fn no_entries_with_a_next_page_is_not_the_end() {
        let ask = ask(Back::Week);
        let mut track = Track::new(Level::project("p"), NOW);
        let nothing = |next: Option<&str>| Page {
            changes: vec![],
            next: next.map(str::to_string),
        };
        track.take(&ask, nothing(Some("more")));
        assert!(!track.done() && track.reached(&ask).is_none());
        assert_eq!(track.step(&ask).unwrap().token.as_deref(), Some("more"));
        track.take(&ask, nothing(None));
        assert!(track.done() && track.step(&ask).is_none());
        assert_eq!(track.reached(&ask), Some(NOW - Duration::days(7)));
    }

    #[test]
    fn a_long_time_is_searched_in_pieces_without_a_hole() {
        let ask = ask(Back::All);
        let mut track = Track::new(Level::project("p"), NOW);
        let mut until = None;
        while let Some(step) = track.step(&ask) {
            let value = |start: &str| {
                let line = step.filter.lines().find(|l| l.starts_with(start));
                line.map(|l| l[start.len()..].to_string())
            };
            assert_eq!(value("timestamp<"), until);
            until = value("timestamp>=");
            track.take(&ask, Page::default());
        }
        assert_eq!(until, Some(format!("\"{}\"", stamp(NOW - Duration::days(400)))));
    }

    #[test]
    fn what_all_logs_have_reached_is_the_least_of_them() {
        let ask = ask(Back::Week);
        let mut near = Track::new(Level::project("p"), NOW);
        let mut far = near.clone();
        assert_eq!(reached([&near, &far], &ask), None);
        near.take(&ask, found("2026-12-26T00:00:00Z", Some("more")));
        assert_eq!(reached([&near, &far], &ask), None, "one has not begun");
        far.take(&ask, found("2026-12-22T00:00:00Z", None));
        assert_eq!(reached([&near, &far], &ask), Some(datetime!(2026-12-26 0:00 UTC)));
    }

    #[test]
    fn what_is_typed_can_not_change_the_question() {
        let text = |text: &str| Ask {
            text: text.into(),
            ..Ask::default()
        };
        let last = |t: &str| text(t).filter(NOW, None).lines().last().unwrap().to_string();
        assert_eq!(
            last(" 203.0.113.77 "),
            r#"protoPayload.requestMetadata.callerIp="203.0.113.77""#
        );
        assert_eq!(last("a@b.example"), r#""a@b.example""#);
        // Every word is a text of its own, so what is written stays a text.
        let lines = text(r#"x" OR "\"#).filter(NOW, None);
        let lines: Vec<&str> = lines.lines().skip(3).collect();
        assert_eq!(lines, [r#""x\"""#, r#""OR""#, r#""\"\\""#]);
        assert_eq!(text("  ").filter(NOW, None).lines().count(), 3);
    }

    #[test]
    fn a_role_is_asked_for_by_its_name_when_its_title_was_written() {
        let ask = Ask {
            text: " Cloud Run  Developer ".into(),
            roles: vec!["roles/run.developer".into(), r#"projects/p/roles/a"b"#.into()],
            ..Ask::default()
        };
        assert_eq!(
            ask.filter(NOW, None).lines().last().unwrap(),
            r#"(("Cloud" AND "Run" AND "Developer") OR "roles/run.developer" OR "projects/p/roles/a\"b")"#
        );
        let entry = |role: &str, who: &str| {
            Change::read(serde_json::json!({"protoPayload": {
                "authenticationInfo": {"principalEmail": who},
                "serviceData": {"policyDelta": {"bindingDeltas": [{"action": "ADD", "role": role, "member": "user:x@y.example"}]}},
            }}))
        };
        assert!(
            ask.finds(&entry("roles/run.developer", "a@b.example")),
            "by the name of the role"
        );
        assert!(!ask.finds(&entry("roles/run.viewer", "a@b.example")));
        assert!(
            ask.finds(&entry("roles/viewer", "cloud-run-developer@b.example")),
            "every word"
        );
        let words = Ask {
            roles: vec![],
            ..ask.clone()
        };
        assert!(
            !words.finds(&entry("roles/run.developer", "a@b.example")),
            "one word is missing"
        );
        let turned = Ask {
            text: "developer RUN".into(),
            ..words
        };
        assert!(
            turned.finds(&entry("roles/run.developer", "a@b.example")),
            "in any order"
        );
    }
}
