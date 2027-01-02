//! What was copied in the app: kept for a while on this Mac, never a secret.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use time::{Duration, OffsetDateTime};

/// How long a copy that is not pinned stays.
pub const DAYS: i64 = 7;
/// The most bytes of one copy that are kept.
pub const LARGEST: usize = 256 * 1024;
/// The most copies. The oldest that is not pinned goes first.
pub const MOST: usize = 200;

/// Where a copy was made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Origin {
    /// The id of the tool, such as "storage". Empty when it was no tool.
    pub tool: String,
    pub project: String,
    /// The thing on screen, such as the name of a bucket.
    pub of: String,
    /// What of it, such as "File path".
    pub what: String,
    /// Where the tool was, in its own words, so that it can go back there.
    pub place: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copy {
    pub id: u64,
    pub text: String,
    /// Seconds since 1970.
    pub at: i64,
    #[serde(default)]
    pub from: Origin,
    #[serde(default)]
    pub pinned: bool,
    /// Only the start was kept.
    #[serde(default)]
    pub cut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Json,
    Table,
    Text,
}

impl Copy {
    pub fn kind(&self) -> Kind {
        let text = self.text.trim_start();
        if text.starts_with(['{', '[']) && serde_json::from_str::<serde_json::Value>(text).is_ok() {
            return Kind::Json;
        }
        let rows = rows(text, 4);
        let cells = rows.first().map_or(0, Vec::len);
        if cells > 1 && rows.len() > 1 && rows.iter().all(|r| r.len() == cells) {
            return Kind::Table;
        }
        Kind::Text
    }
}

/// The first rows of a text with commas between its values. A value in quotes can hold commas,
/// line breaks and, doubled, quotes.
pub fn rows(text: &str, most: usize) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let (mut row, mut cell, mut quoted) = (Vec::new(), String::new(), false);
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '"' if quoted && letters.peek() == Some(&'"') => {
                letters.next();
                cell.push('"');
            }
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            ',' if !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                if rows.len() == most {
                    return rows;
                }
            }
            _ => cell.push(letter),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

/// JSON with one value in a line, or `None` when it is no JSON.
pub fn laid_out(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// For two texts, which lines of each are not in the other, in the same order.
pub fn differing(left: &str, right: &str) -> (Vec<bool>, Vec<bool>) {
    let (a, b): (Vec<&str>, Vec<&str>) = (left.lines().collect(), right.lines().collect());
    // Texts too long for the table below are compared line by line.
    if a.len().saturating_mul(b.len()) > 4_000_000 {
        let mark = |x: &[&str], y: &[&str]| x.iter().enumerate().map(|(i, l)| y.get(i) != Some(l)).collect();
        return (mark(&a, &b), mark(&b, &a));
    }
    // How many lines can still be matched from each pair of places.
    let wide = b.len() + 1;
    let mut most = vec![0u32; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            most[i * wide + j] = match a[i] == b[j] {
                true => most[(i + 1) * wide + j + 1] + 1,
                false => most[(i + 1) * wide + j].max(most[i * wide + j + 1]),
            };
        }
    }
    let (mut left, mut right) = (vec![true; a.len()], vec![true; b.len()]);
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            (left[i], right[j]) = (false, false);
            (i, j) = (i + 1, j + 1);
        } else if most[(i + 1) * wide + j] >= most[i * wide + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (left, right)
}

/// Whether the text opens a door for whoever reads it. Such a text is never written to disk.
pub fn is_secret(text: &str) -> bool {
    if looks_secret(text) || has_a_secret_column(text) {
        return true;
    }
    // A place is saved as a link or as JSON, and a table doubles the quotes of the JSON in a cell.
    // One can be inside another, so each way of writing is taken off in turn until nothing changes.
    let ways: [fn(&str) -> String; 3] = [
        |t| t.replace("\"\"", "\""),
        super::console::decode,
        |t| t.replace("\\\"", "\"").replace("\\\\", "\\"),
    ];
    let mut plain = text.to_string();
    for _ in 0..4 {
        let before = plain.clone();
        for way in ways {
            let next = way(&plain);
            if next != plain && looks_secret(&next) {
                return true;
            }
            plain = next;
        }
        if plain == before {
            break;
        }
    }
    false
}

/// Whether a field or a column of this name, or one it is inside of, holds a secret.
pub fn is_secret_name(path: &str) -> bool {
    const NAMES: [&str; 9] = [
        "password",
        "passwd",
        "pwd",
        "secret",
        "secretaccesskey",
        "apikey",
        "privatekey",
        "authorization",
        "cookie",
    ];
    path.split('.').any(|part| {
        // Quotes, spaces, signs and a place in a list are not part of the name.
        let part: String = part.chars().filter(|c| c.is_alphanumeric()).collect();
        let part = part.to_ascii_lowercase();
        let part = part.trim_end_matches(|c: char| c.is_ascii_digit());
        part.ends_with("token") || NAMES.iter().any(|n| part.ends_with(n))
    })
}

/// Rows copied as a table or as SQL, with a column whose name says that it is secret.
fn has_a_secret_column(text: &str) -> bool {
    static INSERT: LazyLock<regex::Regex> =
        LazyLock::new(|| pattern(r"(?is)\binsert\b[^(]{0,200}\(([^)]*)\)\s*values"));
    let listed = INSERT.captures(text).map(|c| c[1].to_string());
    if listed.is_some_and(|l| l.split(',').any(|c| is_secret_name(c.trim()))) {
        return true;
    }
    let first = text.lines().next().unwrap_or_default();
    // A first line of plain names, whatever follows it: rows of uneven length, or a rule under it.
    let mut cells = first
        .split([',', '\t', '|'])
        .map(|c| c.trim().trim_matches(['"', '`']))
        .filter(|c| !c.is_empty())
        .peekable();
    let plain = |c: &str| c.chars().all(|c| c.is_alphanumeric() || "_-.".contains(c));
    if cells.peek().is_some() && text.lines().nth(1).is_some() {
        let cells: Vec<&str> = cells.collect();
        if cells.iter().all(|c| plain(c)) && cells.iter().any(|c| is_secret_name(c)) {
            return true;
        }
    }
    // A first line with other names in it. Prose seldom has as many commas in its second line.
    let split = |sign: char| {
        let cells = |l: &str| l.split(sign).map(str::to_string).collect();
        text.lines().take(2).map(cells).collect::<Vec<Vec<String>>>()
    };
    [rows(text, 2), split('\t'), split('|')].iter().any(|top| {
        let [head, second] = &top[..] else {
            return false;
        };
        head.len() > 1 && head.len() == second.len() && head.iter().any(|c| is_secret_name(c))
    })
}

fn looks_secret(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    // A link that carries its own permission.
    let signed = [
        "x-goog-signature=",
        "x-goog-credential=",
        "x-amz-signature=",
        "&signature=",
        "?signature=",
    ];
    if signed.iter().any(|s| low.contains(s)) {
        return true;
    }
    SHAPED.iter().any(|r| r.is_match(text))
}

/// A pattern of this app's own. Compiling one costs far more than using it, so each is kept in a
/// `LazyLock`: every setting of every revision is looked at.
pub(crate) fn pattern(text: &str) -> regex::Regex {
    regex::Regex::new(text).expect("a pattern written in the code")
}

/// Keys and tokens with a shape of their own.
static SHAPED: LazyLock<Vec<regex::Regex>> = LazyLock::new(|| {
    [
        r"-----BEGIN [A-Z ]*PRIVATE KEY",
        r"\bya29\.[0-9A-Za-z_-]{20,}",
        r"\b1//[0-9A-Za-z_-]{20,}",
        r"\bAIza[0-9A-Za-z_-]{30,}",
        r"\bGOCSPX-[0-9A-Za-z_-]{10,}",
        r"\beyJ[0-9A-Za-z_-]{8,}\.eyJ[0-9A-Za-z_-]{8,}\.[0-9A-Za-z_-]{8,}",
        r"(?i)\bbearer\s+[0-9A-Za-z._~+/-]{20,}",
        r"\bBasic\s+[A-Za-z0-9+/]{16,}={0,2}",
        r"\bgh[pousr]_[0-9A-Za-z]{10,}|\bgithub_pat_[0-9A-Za-z_]{10,}",
        r"\bxox[abprs]-[0-9A-Za-z-]{8,}",
        r"\b(AKIA|ASIA)[0-9A-Z]{16}\b",
        // A password given to a command.
        r"(?s)\bcurl\b.*?\s(-u|--user)[ =]?['\x22]?[^\s:'\x22]+:[^\s'\x22]",
        r"\bmysql[a-z]*\b[^\n]*\s-p[^\s-]\S{2,}",
        // A password written after its name. It has a digit or a sign in it: "password reset" does not.
        r"(?i)\b(password|passwd|pwd)(\s+is)?\s+([a-z_-]+[0-9!@#$%^&*]\S*|[0-9]{4,})",
        r"\b[a-z][a-z0-9+.-]*://[^/\s:@]*:[^/\s@]+@",
        // A field whose name says that its value is secret, with a value.
        r#"(?i)["']?[a-z0-9_.-]*(password|passwd|pwd|secret|secret_access_key|private_key|api[_-]?key|token|authorization|cookie)["']?\s*[:=]\s*["']?[^\s"',{}\[\]]{3,}"#,
    ]
    .map(pattern)
    .into()
});

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Copies {
    /// The newest first.
    items: Vec<Copy>,
    last: u64,
    /// Secrets by their field, not by their look. Never saved.
    /// Only their fingerprints: a secret value is not held on to.
    #[serde(skip)]
    refused: Vec<u64>,
}

impl Copies {
    /// Reads a saved file, entry by entry: one that is broken does not take the others with it.
    /// Says whether all of them could be read. `None` when it is no such file at all.
    pub fn read(file: &[u8]) -> Option<(Self, bool)> {
        #[derive(Deserialize)]
        struct Saved {
            #[serde(default)]
            items: Vec<serde_json::Value>,
            #[serde(default)]
            last: u64,
        }
        let saved: Saved = serde_json::from_slice(file).ok()?;
        let count = saved.items.len();
        let items: Vec<Copy> = saved
            .items
            .into_iter()
            .filter_map(|i| serde_json::from_value(i).ok())
            .collect();
        let last = items.iter().map(|c| c.id).fold(saved.last, u64::max);
        let whole = items.len() == count;
        let refused = vec![];
        Some((Self { items, last, refused }, whole))
    }

    /// Takes the text out, and keeps it out for as long as the app runs.
    pub fn refuse(&mut self, text: &str) {
        self.items.retain(|c| c.text != text);
        self.refused.push(fingerprint(text));
    }

    pub fn all(&self) -> &[Copy] {
        &self.items
    }

    pub fn get(&self, id: u64) -> Option<&Copy> {
        self.items.iter().find(|c| c.id == id)
    }

    /// Keeps a copy. Returns its id, or `None` when it may not be kept.
    pub fn add(&mut self, text: &str, from: Origin, now: OffsetDateTime) -> Option<u64> {
        if text.trim().is_empty() || is_secret(text) || self.refused.contains(&fingerprint(text)) {
            return None;
        }
        let (text, cut) = start_of(text, LARGEST);
        let mut from = from;
        if is_secret(&from.place) {
            from.place.clear();
        }
        // The same text again is the same copy, now newer.
        let alike =
            |o: &Origin| (&o.tool, &o.project, &o.of, &o.what) == (&from.tool, &from.project, &from.of, &from.what);
        let same = self.items.iter().position(|c| c.text == text && alike(&c.from));
        let (id, pinned) = match same.map(|i| self.items.remove(i)) {
            Some(before) => (before.id, before.pinned),
            None => {
                self.last += 1;
                (self.last, false)
            }
        };
        let at = now.unix_timestamp();
        self.items.insert(
            0,
            Copy {
                id,
                text: text.to_string(),
                at,
                from,
                pinned,
                cut,
            },
        );
        while self.items.len() > MOST {
            match self.items.iter().rposition(|c| !c.pinned) {
                Some(oldest) => self.items.remove(oldest),
                None => break,
            };
        }
        Some(id)
    }

    /// Takes away what is too old. Says whether anything went.
    pub fn prune(&mut self, now: OffsetDateTime) -> bool {
        let before = self.items.len();
        let oldest = (now - Duration::days(DAYS)).unix_timestamp();
        self.items.retain(|c| c.pinned || c.at > oldest);
        self.items.len() != before
    }

    pub fn pin(&mut self, id: u64, pinned: bool) {
        if let Some(c) = self.items.iter_mut().find(|c| c.id == id) {
            c.pinned = pinned;
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|c| c.id != id);
    }

    /// Takes away everything, pinned copies too.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Pinned first, then the newest, of one tool or of all, with the words in their text or origin.
    pub fn find(&self, tool: Option<&str>, words: &str) -> Vec<&Copy> {
        let words = words.trim().to_lowercase();
        let mut found: Vec<&Copy> = self
            .items
            .iter()
            .filter(|c| tool.is_none_or(|t| c.from.tool == t))
            .filter(|c| {
                let from = &c.from;
                let all = [&c.text, &from.what, &from.of, &from.project, &from.tool];
                words.is_empty() || all.iter().any(|s| s.to_lowercase().contains(&words))
            })
            .collect();
        found.sort_by_key(|c| !c.pinned);
        found
    }
}

fn start_of(text: &str, most: usize) -> (&str, bool) {
    if text.len() <= most {
        return (text, false);
    }
    let end = (0..=most).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
    (&text[..end], true)
}

/// Enough to know a text again without keeping it.
pub fn fingerprint(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A service with hundreds of revisions asks this of thousands of settings at once.
    #[test]
    fn thousands_of_settings_are_judged_without_a_wait() {
        let started = std::time::Instant::now();
        for i in 0..20_000 {
            assert!(!is_secret(&format!("europe-docker.pkg.dev/shop/web:{i}")));
        }
        let took = started.elapsed();
        assert!(took.as_secs() < 5, "{took:?}");
    }

    fn now() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap()
    }

    fn from(tool: &str) -> Origin {
        Origin {
            tool: tool.into(),
            project: "northwind-prod-4481".into(),
            of: "invoices".into(),
            what: "Path".into(),
            place: String::new(),
        }
    }

    #[test]
    fn a_copy_stays_seven_days_and_a_pinned_one_for_ever() {
        let mut c = Copies::default();
        let old = c.add("old", from("storage"), now()).unwrap();
        let kept = c.add("kept", from("storage"), now()).unwrap();
        c.pin(kept, true);
        assert!(!c.prune(now() + Duration::days(DAYS) - Duration::seconds(1)));
        assert!(c.prune(now() + Duration::days(DAYS)));
        assert_eq!(c.get(old), None);
        assert!(c.get(kept).is_some());
    }

    #[test]
    fn secrets_and_signed_links_are_never_kept() {
        let secrets = [
            "https://storage.googleapis.com/b/o?X-Goog-Algorithm=GOOG4&X-Goog-Signature=0a1b2c",
            "-----BEGIN PRIVATE KEY-----\nMIIE",
            "ya29.A0ARrdaM_abcdefghijklmnopqrst",
            "Authorization: Bearer abcdefghijklmnopqrstuvwxyz",
            "postgres://admin:hunter2@10.0.0.4/orders",
            r#"{"db":{"password":"correct-horse"}}"#,
            "API_KEY=sk_live_0123456789",
            r#"{"private_key_id":"a","private_key":"-----BEGIN PRIVATE KEY-----"}"#,
            "eyJhbGciOiJSUzI1.eyJpc3MiOiJodHRw.c2lnbmF0dXJl",
        ];
        let mut c = Copies::default();
        for s in secrets {
            assert_eq!(c.add(s, from("logging"), now()), None, "{s}");
        }
        let plain = [
            "gs://northwind-invoices/2026/12/invoice.pdf",
            "roles/secretmanager.secretAccessor",
            "projects/northwind-prod-4481/secrets/api-key",
            "ci-deployer@northwind-prod-4481.iam.gserviceaccount.com",
            "SELECT * FROM users WHERE password IS NULL",
        ];
        for s in plain {
            assert!(c.add(s, from("iam"), now()).is_some(), "{s}");
        }
    }

    #[test]
    fn keys_tokens_and_passwords_of_every_shape_are_never_kept() {
        // All invented.
        let secrets = [
            "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            "github_pat_11ABCDEFG0abcdefghijkl_mnopqrstuvwxyz",
            "xoxb-1234567890-abcdefghij",
            "AKIAIOSFODNN7EXAMPLE",
            "aws_secret_access_key=wJalrXUtnFEMI/K7MDENG",
            "Basic YWRtaW46aHVudGVyMg==",
            "Cookie: session=abc123def456",
            "x-goog-api-key: 0123456789abcdef",
            "token: 8f3a9c1d2e",
            r#"{"credentials":{"private_key":"abc"}}"#,
            r#"{"pwd":"hunter2"}"#,
            "curl -u admin:hunter2 https://example.test/x",
            "mysql -u root -phunter2 shop",
            "password hunter2",
            "the password is hunter2",
        ];
        for s in secrets {
            assert!(is_secret(s), "{s}");
        }
        let plain = [
            "password reset failed for 3 users",
            "Basic configuration of the service",
            "docker run -u 1000:1000 app",
            "SELECT token_count FROM usage",
            "mkdir -p build/out",
            "the cookie banner is shown",
        ];
        for s in plain {
            assert!(!is_secret(s), "{s}");
        }
    }

    #[test]
    fn one_broken_entry_does_not_lose_the_others() {
        let mut c = Copies::default();
        c.add("a", from("storage"), now());
        c.add("b", from("storage"), now());
        let mut file = serde_json::to_value(&c).unwrap();
        file["items"][0]["from"]["of"] = serde_json::Value::Null;
        let (mut read, whole) = Copies::read(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert!(!whole);
        assert_eq!(read.all().iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["a"]);
        // A new copy does not take the number of one that is there.
        assert_eq!(read.add("c", from("storage"), now()), Some(3));
        assert!(Copies::read(b"not json").is_none());
    }

    #[test]
    fn a_very_large_copy_is_cut_between_letters() {
        let mut c = Copies::default();
        let id = c.add(&"é".repeat(LARGEST), from("spanner"), now()).unwrap();
        let copy = c.get(id).unwrap();
        assert!(copy.cut && copy.text.len() <= LARGEST && copy.text.ends_with('é'));
    }

    #[test]
    fn the_same_copy_again_moves_up_and_keeps_its_pin() {
        let mut c = Copies::default();
        let first = c.add("a", from("storage"), now()).unwrap();
        c.add("b", from("storage"), now());
        c.pin(first, true);
        assert_eq!(c.add("a", from("storage"), now()), Some(first));
        assert_eq!(c.all().len(), 2);
        assert!(c.all()[0].pinned && c.all()[0].text == "a");
    }

    #[test]
    fn the_oldest_makes_room_but_a_pinned_one_does_not() {
        let mut c = Copies::default();
        let pinned = c.add("pinned", from("storage"), now()).unwrap();
        c.pin(pinned, true);
        for i in 0..MOST {
            c.add(&i.to_string(), from("storage"), now());
        }
        assert_eq!(c.all().len(), MOST);
        assert!(c.get(pinned).is_some());
        assert!(!c.all().iter().any(|c| c.text == "0"));
    }

    #[test]
    fn search_looks_in_text_and_origin_and_pinned_come_first() {
        let mut c = Copies::default();
        let a = c.add("alpha", from("storage"), now()).unwrap();
        c.add("beta", from("iam"), now());
        c.pin(a, true);
        let texts = |v: Vec<&Copy>| v.iter().map(|c| c.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(c.find(None, "")), ["alpha", "beta"]);
        assert_eq!(texts(c.find(None, "BET")), ["beta"]);
        assert_eq!(texts(c.find(Some("iam"), "invoices")), ["beta"]);
    }

    #[test]
    fn a_line_that_was_put_in_marks_only_itself() {
        assert_eq!(
            differing("a\nc", "a\nb\nc"),
            (vec![false, false], vec![false, true, false])
        );
        assert_eq!(differing("a\nx", "a\ny"), (vec![false, true], vec![false, true]));
    }

    #[test]
    fn a_value_with_a_line_break_or_a_comma_stays_in_its_cell() {
        let text = "\"Id\",\"Note\"\r\n\"1\",\"Ring twice,\nthen \"\"knock\"\"\"\r\n";
        assert_eq!(rows(text, 9)[1], ["1", "Ring twice,\nthen \"knock\""]);
        assert_eq!(rows(text, 1).len(), 1);
        let copy = Copy {
            id: 1,
            text: text.into(),
            at: 0,
            from: Origin::default(),
            pinned: false,
            cut: false,
        };
        assert_eq!(copy.kind(), Kind::Table);
    }

    #[test]
    fn json_tables_and_text_are_told_apart_and_json_is_laid_out() {
        let copy = |text: &str| Copy {
            id: 1,
            text: text.into(),
            at: 0,
            from: from(""),
            pinned: false,
            cut: false,
        };
        assert_eq!(copy(r#"{"a":1}"#).kind(), Kind::Json);
        assert_eq!(copy("a,b\n1,2").kind(), Kind::Table);
        assert_eq!(copy("Hello, you").kind(), Kind::Text);
        assert_eq!(laid_out(r#"{"a":1}"#).unwrap(), "{\n  \"a\": 1\n}");
        assert_eq!(laid_out("not json"), None);
    }

    #[test]
    fn a_secret_is_found_in_an_encoded_text_and_under_a_column() {
        // All invented.
        let secrets = [
            "https://console.cloud.google.com/logs/query;query=password%3Dhunter22",
            r#"{"Query":{"sql":"SELECT * FROM t WHERE x = '{\"password\":\"hunter22\"}'"}}"#,
            "UserId,Password\n1,hunter22",
            " Id | Password\n----+----------\n  1 | hunter22",
            "Id,Password\n1,hunter22,extra",
            "User Id\tPass word\tpassword\n1\tx\thunter22",
            r#""1","{""a"":""{\""password\"":\""hunter22\""}""}""#,
            "\"Id\",\"Config\"\r\n\"1\",\"{\"\"password\"\":\"\"hunter22\"\"}\"",
            "User Id,email (work),Password\n1,ada@example.com,hunter22",
            "\"UserId\"\t\"api_key\"\n1\t8f3a9c",
            "| Id | client_secret |\n| --- | --- |\n| 1 | hunter22 |",
            "INSERT INTO `Users` (`Id`, `Password`) VALUES (1, 'hunter22');",
        ];
        for s in secrets {
            assert!(is_secret(s), "{s}");
        }
        assert!(!is_secret("UserId,Name\n1,Ada"));
        assert!(!is_secret("Reset your token, then sign in.\nIt is quick."));
        for name in [
            "Password",
            "api_key",
            "auth.client-secret",
            "headers.Authorization",
            r#"jsonPayload.headers."x-api-key""#,
            r#"labels."example.com/client-secret""#,
            "Api Key",
            "password[0]",
        ] {
            assert!(is_secret_name(name), "{name}");
        }
        for name in ["Name", "secretId.version", "password_changed_at", ""] {
            assert!(!is_secret_name(name), "{name}");
        }
    }

    #[test]
    fn a_refused_text_is_not_kept_whoever_copies_it_next() {
        let mut c = Copies::default();
        assert!(c.add("hunter22", from("spanner"), now()).is_some());
        c.refuse("hunter22");
        assert!(c.all().is_empty());
        assert_eq!(c.add("hunter22", from("spanner"), now()), None);
    }
}
