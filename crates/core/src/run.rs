//! Cloud Run: what services, revisions, jobs and runs are, the words for their state, what
//! differs between two sets of settings, and the searches that find their logs.

use crate::copies::{is_secret, is_secret_name, pattern};
use crate::logging::read::{Span, Time};
use crate::logging::share::View;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Health {
    Ready,
    Failed,
    Deploying,
    #[default]
    Unknown,
}

impl Health {
    pub fn word(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Failed => "Failed",
            Self::Deploying => "Deploying",
            Self::Unknown => "Unknown",
        }
    }
}

/// A share of the visitors, or a test address, that a revision has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    /// The short name of the revision. For the share that follows the newest one, the newest
    /// that is ready.
    pub revision: String,
    /// The share moves on to each new revision.
    pub latest: bool,
    pub percent: u32,
    pub tag: String,
    /// The test address of the tag.
    pub uri: String,
}

/// One value of the settings. A secret is only pointed at, and its value is never read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Plain(String),
    Secret { name: String, version: String },
}

impl Value {
    pub fn words(&self) -> String {
        match self {
            Self::Plain(text) => text.clone(),
            Self::Secret { name, version } => format!("Secret {name}, version {version}"),
        }
    }
}

/// One thing a person can set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// "Container", "Variable", "Scaling" and the like.
    pub group: &'static str,
    pub name: String,
    pub value: Value,
    /// Said by the name it was set with, before anything was added to it, or by the value.
    secret: bool,
}

impl Setting {
    pub fn new(group: &'static str, name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::holding(group, name, Value::Plain(value.into()))
    }

    pub fn holding(group: &'static str, name: impl Into<String>, value: Value) -> Self {
        let name = name.into();
        // A value can carry a password under any name, such as a database address.
        let secret = is_secret_setting(&name)
            || matches!(&value, Value::Plain(text) if is_secret(text) || has_a_secret_flag(text));
        Self {
            group,
            name,
            value,
            secret,
        }
    }

    /// The same, set on a second container.
    pub fn on(mut self, container: &str) -> Self {
        self.name = format!("{} of {container}", self.name);
        self
    }

    /// A plain value that looks secret, which stays covered until asked for.
    pub fn covered(&self) -> bool {
        matches!(&self.value, Value::Plain(v) if !v.is_empty()) && self.secret
    }
}

/// The points of the last so many minutes as sixty stretches of equal length, the oldest first.
/// `None` is a stretch nothing was said about.
pub fn stretches(points: &[(i64, f64)], end: i64, minutes: u32) -> Vec<Option<f64>> {
    // Sixty of them, so each is as many seconds long as the time has minutes.
    let long = i64::from(minutes.max(1));
    let start = end - long * 60;
    let mut all = vec![None; 60];
    for (time, value) in points {
        // A point is named after the end of what it counts.
        let at = (time - start - 1).div_euclid(long);
        if let Some(slot) = usize::try_from(at).ok().and_then(|at| all.get_mut(at)) {
            *slot = Some(slot.map_or(*value, |old: f64| old.max(*value)));
        }
    }
    all
}

/// What a role lets somebody do with a service. Reading about it is not counted.
pub fn may(permissions: &[String]) -> Vec<&'static str> {
    let holds = |permission: &str| permissions.iter().any(|p| p == permission);
    let mut all = vec![];
    if holds("run.routes.invoke") {
        all.push("Call");
    }
    let manage = [
        "run.services.setIamPolicy",
        "run.services.update",
        "run.services.delete",
        // Who can change the access above can give themselves either.
        "resourcemanager.projects.setIamPolicy",
        "resourcemanager.folders.setIamPolicy",
        "resourcemanager.organizations.setIamPolicy",
    ];
    if manage.iter().any(|p| holds(p)) {
        all.push("Change");
    }
    all
}

/// Whether a setting of this name is likely to hold a secret. Wider than for a column of a
/// table, where "key" is an everyday name.
fn is_secret_setting(name: &str) -> bool {
    if is_secret_name(name) {
        return true;
    }
    let low = name.to_ascii_lowercase();
    // A number or a version at the end says nothing about what it is.
    let mut before = "";
    let mut key = false;
    for word in low.split(|c: char| !c.is_alphanumeric()) {
        let word = word.trim_end_matches(|c: char| c.is_ascii_digit());
        // A public key is for everybody to see, and only where "public" says so of the key itself.
        let public = word.starts_with("publickey") || before == "public";
        key |= !public && (word.ends_with("key") || word.ends_with("keys"));
        before = word;
    }
    key || low.contains("credential")
}

/// A secret given to a command, as in `--api-key abc`.
fn has_a_secret_flag(text: &str) -> bool {
    const FLAG: &str = r"(?i)(^|\s)--?[a-z0-9_.-]*(password|passwd|pwd|secret|token|key|credentials?)(=\S|\s+[^-\s])";
    static FOUND: LazyLock<regex::Regex> = LazyLock::new(|| pattern(FLAG));
    FOUND.is_match(text)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Service {
    /// The whole name, `projects/…/locations/…/services/…`.
    pub name: String,
    pub id: String,
    pub location: String,
    pub description: String,
    pub uri: String,
    /// Who can reach it from the network, in words.
    pub ingress: String,
    /// The check of who calls is switched off: whoever reaches the service can call it.
    pub sign_in_off: bool,
    pub modifier: String,
    /// RFC 3339.
    pub updated: String,
    pub health: Health,
    /// Why it is not ready. Empty when it is.
    pub reason: String,
    pub latest_ready: String,
    pub latest_created: String,
    pub traffic: Vec<Target>,
    pub settings: Vec<Setting>,
}

impl Service {
    /// A newer revision than the one that is ready did not make it.
    pub fn newest_is_not_ready(&self) -> bool {
        !self.latest_created.is_empty() && self.latest_created != self.latest_ready
    }

    /// The share of the visitors that a revision has.
    pub fn percent(&self, revision: &str) -> u32 {
        let of = self.traffic.iter().filter(|t| t.revision == revision);
        of.map(|t| t.percent).sum()
    }

    pub fn tags(&self, revision: &str) -> Vec<&str> {
        let of = self.traffic.iter().filter(|t| t.revision == revision);
        of.map(|t| t.tag.as_str()).filter(|t| !t.is_empty()).collect()
    }

    /// Who gets the visitors, as one line: "api-00042 90%, api-00041 10%".
    pub fn split(&self) -> String {
        let mut shares: Vec<(&str, u32)> = vec![];
        for t in self.traffic.iter().filter(|t| t.percent > 0) {
            match shares.iter_mut().find(|(r, _)| *r == t.revision) {
                Some((_, p)) => *p += t.percent,
                None => shares.push((&t.revision, t.percent)),
            }
        }
        shares.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(a.0)));
        match &shares[..] {
            [] => String::new(),
            [(revision, 100)] => (*revision).to_string(),
            all => all
                .iter()
                .map(|(r, p)| format!("{r} {p}%"))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Revision {
    pub id: String,
    /// RFC 3339.
    pub created: String,
    pub health: Health,
    pub reason: String,
    pub settings: Vec<Setting>,
}

impl Revision {
    pub fn image(&self) -> String {
        image(&self.settings)
    }
}

/// The image of the first container, without where it is kept.
pub fn image(settings: &[Setting]) -> String {
    let found = settings.iter().find(|s| s.name == "Image");
    let Some(Value::Plain(whole)) = found.map(|s| &s.value) else {
        return String::new();
    };
    whole.rsplit('/').next().unwrap_or(whole).to_string()
}

/// What became of one setting between two revisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Same,
    Changed,
    Added,
    Removed,
}

impl Change {
    pub fn word(self) -> &'static str {
        match self {
            Self::Same => "Same",
            Self::Changed => "Changed",
            Self::Added => "Added",
            Self::Removed => "Removed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub change: Change,
    pub group: &'static str,
    pub name: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
    /// Either side is a value that stays covered.
    pub covered: bool,
}

/// Every setting of the two, in the order of the newer one, with what only the older one had
/// at the end of its group.
pub fn compare(before: &[Setting], after: &[Setting]) -> Vec<Difference> {
    let find = |all: &[Setting], s: &Setting| all.iter().find(|o| o.group == s.group && o.name == s.name).cloned();
    let mut all: Vec<Difference> = after
        .iter()
        .map(|s| {
            let old = find(before, s);
            let covered = s.covered() || old.as_ref().is_some_and(Setting::covered);
            let old = old.map(|o| o.value);
            Difference {
                covered,
                change: match &old {
                    None => Change::Added,
                    Some(v) if *v == s.value => Change::Same,
                    Some(_) => Change::Changed,
                },
                group: s.group,
                name: s.name.clone(),
                before: old,
                after: Some(s.value.clone()),
            }
        })
        .collect();
    for s in before.iter().filter(|s| find(after, s).is_none()) {
        let removed = Difference {
            change: Change::Removed,
            covered: s.covered(),
            group: s.group,
            name: s.name.clone(),
            before: Some(s.value.clone()),
            after: None,
        };
        let at = all.iter().rposition(|d| d.group == s.group);
        all.insert(at.map_or(all.len(), |i| i + 1), removed);
    }
    all
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RunState {
    #[default]
    Pending,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl RunState {
    pub fn word(self) -> &'static str {
        match self {
            Self::Pending => "Waiting",
            Self::Running => "Running",
            Self::Succeeded => "Succeeded",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Job {
    pub name: String,
    pub id: String,
    pub location: String,
    pub modifier: String,
    pub updated: String,
    pub health: Health,
    pub reason: String,
    /// How many runs there were.
    pub runs: u64,
    /// The newest run, with when it started, if there was one.
    pub last: Option<(String, RunState, String)>,
    pub settings: Vec<Setting>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Execution {
    pub name: String,
    pub id: String,
    pub created: String,
    pub started: String,
    pub completed: String,
    pub state: RunState,
    pub reason: String,
    pub tasks: u64,
    pub running: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub cancelled: u64,
    pub retried: u64,
}

impl Execution {
    /// "7 of 10 succeeded, 3 failed".
    pub fn counts(&self) -> String {
        let mut words = format!("{} of {} succeeded", self.succeeded, self.tasks);
        for (n, what) in [
            (self.failed, "failed"),
            (self.running, "running"),
            (self.cancelled, "cancelled"),
        ] {
            if n > 0 {
                words.push_str(&format!(", {n} {what}"));
            }
        }
        words
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Task {
    pub index: u64,
    pub name: String,
    pub started: String,
    pub completed: String,
    pub state: RunState,
    /// The code the program ended with, when it ended by itself.
    pub exit: Option<i64>,
    pub reason: String,
    pub retried: u64,
}

/// Failed tasks first, then the running ones, each in the order of their number.
pub fn order_tasks(tasks: &mut [Task]) {
    let rank = |s: RunState| match s {
        RunState::Failed => 0,
        RunState::Running => 1,
        RunState::Cancelled => 2,
        RunState::Pending => 3,
        RunState::Succeeded => 4,
    };
    tasks.sort_by_key(|t| (rank(t.state), t.index));
}

/// "4.2 s", "3 min 5 s", "2 h 4 min". Empty when one of the two times is not there.
pub fn duration(started: &str, completed: &str) -> String {
    let read = |t: &str| time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).ok();
    let Some((a, b)) = read(started).zip(read(completed)) else {
        return String::new();
    };
    let seconds = (b - a).whole_seconds().max(0);
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

/// What of a service or a job to read the log of.
#[derive(Debug, Clone, Copy)]
pub enum Logs<'a> {
    Service(&'a str),
    Revision {
        service: &'a str,
        revision: &'a str,
    },
    Job(&'a str),
    Run {
        job: &'a str,
        execution: &'a str,
    },
    Task {
        job: &'a str,
        execution: &'a str,
        task: &'a str,
    },
}

/// The search that finds the log of it.
pub fn log_query(of: Logs, location: &str) -> String {
    let (kind, mut lines) = match of {
        Logs::Service(s) => ("cloud_run_revision", vec![("resource.labels.service_name", s)]),
        Logs::Revision { service, revision } => (
            "cloud_run_revision",
            vec![
                ("resource.labels.service_name", service),
                ("resource.labels.revision_name", revision),
            ],
        ),
        Logs::Job(j) => ("cloud_run_job", vec![("resource.labels.job_name", j)]),
        Logs::Run { job, execution } => (
            "cloud_run_job",
            vec![
                ("resource.labels.job_name", job),
                ("labels.\"run.googleapis.com/execution_name\"", execution),
            ],
        ),
        Logs::Task { job, execution, task } => (
            "cloud_run_job",
            vec![
                ("resource.labels.job_name", job),
                ("labels.\"run.googleapis.com/execution_name\"", execution),
                ("labels.\"run.googleapis.com/task_index\"", task),
            ],
        ),
    };
    lines.push(("resource.labels.location", location));
    let lines = lines.iter().map(|(key, value)| format!("\n{key}=\"{value}\""));
    format!("resource.type=\"{kind}\"{}", lines.collect::<String>())
}

/// Where the Logs tool goes to show it: the last day for a service, the last week for a job.
pub fn log_link(project: &str, of: Logs, location: &str) -> String {
    let span = match of {
        Logs::Service(_) | Logs::Revision { .. } => Span::Day1,
        Logs::Job(_) | Logs::Run { .. } | Logs::Task { .. } => Span::Day7,
    };
    View {
        project: project.to_string(),
        query: log_query(of, location),
        time: Time::Span(span),
        line: None,
    }
    .link()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(revision: &str, percent: u32, tag: &str) -> Target {
        Target {
            revision: revision.into(),
            percent,
            tag: tag.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_split_names_the_largest_share_first_and_one_alone_without_a_number() {
        let mut s = Service {
            traffic: vec![target("api-2", 100, "")],
            ..Default::default()
        };
        assert_eq!(s.split(), "api-2");
        s.traffic = vec![
            target("api-1", 10, ""),
            target("api-2", 60, ""),
            target("api-3", 0, "canary"),
            target("api-2", 30, "stable"),
        ];
        assert_eq!(s.split(), "api-2 90%, api-1 10%");
        assert_eq!(s.percent("api-2"), 90);
        assert_eq!(s.tags("api-3"), ["canary"]);
    }

    #[test]
    fn only_a_plain_value_with_a_secret_name_is_covered() {
        assert!(Setting::new("Variable", "DB_PASSWORD", "x").covered());
        assert!(!Setting::new("Variable", "DB_PASSWORD", "").covered());
        assert!(!Setting::new("Variable", "REGION", "x").covered());
        // On a second container the name says which one, and the value stays covered.
        let there = Setting::new("Variable", "DB_PASSWORD", "x").on("proxy");
        assert_eq!(there.name, "DB_PASSWORD of proxy");
        assert!(there.covered());
        let pointer = Setting::holding(
            "Variable",
            "DB_PASSWORD",
            Value::Secret {
                name: "db".into(),
                version: "latest".into(),
            },
        );
        assert!(!pointer.covered());
    }

    #[test]
    fn two_revisions_are_compared_by_group_and_name() {
        let before = [
            Setting::new("Container", "Image", "a:1"),
            Setting::new("Variable", "OLD", "1"),
            Setting::new("Scaling", "Most instances", "10"),
        ];
        let after = [
            Setting::new("Container", "Image", "a:2"),
            Setting::new("Variable", "NEW", "2"),
            Setting::new("Scaling", "Most instances", "10"),
        ];
        let found: Vec<_> = compare(&before, &after)
            .into_iter()
            .map(|d| (d.name, d.change.word()))
            .collect();
        let want = [
            ("Image", "Changed"),
            ("NEW", "Added"),
            ("OLD", "Removed"),
            ("Most instances", "Same"),
        ];
        assert_eq!(found, want.map(|(n, c)| (n.to_string(), c)));
    }

    #[test]
    fn failed_tasks_stand_first() {
        let task = |index, state| Task {
            index,
            state,
            ..Default::default()
        };
        let mut all = vec![
            task(0, RunState::Succeeded),
            task(2, RunState::Failed),
            task(1, RunState::Failed),
            task(3, RunState::Running),
        ];
        order_tasks(&mut all);
        assert_eq!(all.iter().map(|t| t.index).collect::<Vec<_>>(), [1, 2, 3, 0]);
    }

    #[test]
    fn a_duration_reads_in_the_largest_unit() {
        let at = |s: &str| format!("2026-12-31T{s}Z");
        assert_eq!(duration(&at("10:00:00"), &at("10:00:04")), "4 s");
        assert_eq!(duration(&at("10:00:00"), &at("10:03:05")), "3 min 5 s");
        assert_eq!(duration(&at("10:00:00"), &at("12:04:00")), "2 h 4 min");
        assert_eq!(duration(&at("10:00:00"), ""), "");
    }

    #[test]
    fn the_log_of_a_run_is_found_by_job_run_and_region() {
        let query = log_query(
            Logs::Run {
                job: "nightly",
                execution: "nightly-x7k2",
            },
            "europe-west1",
        );
        assert_eq!(
            query,
            "resource.type=\"cloud_run_job\"\nresource.labels.job_name=\"nightly\"\n\
             labels.\"run.googleapis.com/execution_name\"=\"nightly-x7k2\"\n\
             resource.labels.location=\"europe-west1\""
        );
        assert!(log_query(Logs::Service("api"), "us-central1").contains("service_name=\"api\""));
    }
}

#[cfg(test)]
mod compare_tests {
    use super::*;

    #[test]
    fn points_are_put_into_sixty_stretches_of_the_time() {
        let all = stretches(&[(3600, 2.0), (60, 1.0), (0, 9.0), (3601, 9.0)], 3600, 60);
        assert_eq!(all.len(), 60);
        assert_eq!((all[0], all[59], all[30]), (Some(1.0), Some(2.0), None));
        assert_eq!(all.iter().flatten().count(), 2);
    }

    #[test]
    fn a_password_inside_a_value_is_covered_whatever_its_name() {
        for (name, value) in [
            ("DATABASE_URL", "postgres://orders:not-a-real-pass-4481@10.0.0.1/orders"),
            ("Arguments", "serve --password=not-a-real-pass-4481"),
            ("SIGNING_KEY", "abc123"),
            ("GOOGLE_CREDENTIALS", "abc123"),
            ("ENCRYPTION_KEY_2", "abc123"),
            ("SIGNING_KEY_V2", "abc123"),
            ("SIGNINGKEY", "abc123"),
            ("REDIS_URL", "redis://:not-a-real-pass-4481@10.0.0.1:6379"),
            ("Arguments", "serve --password not-a-real-pass-4481"),
            ("Command", "run -api-key abc123"),
            ("PUBLIC_API_SIGNING_KEY", "abc123"),
            ("REPUBLIC_HMAC_KEY", "abc123"),
            ("Arguments", "serve --auth.token abcdef"),
            ("Arguments", "serve --signing-key=-Xy12abc"),
        ] {
            let of = Setting::new("Variable", name, value.to_string());
            assert!(of.covered(), "{name}");
            assert!(compare(&[], &[of])[0].covered, "{name}");
        }
        for (name, value) in [
            ("LOG_LEVEL", "info"),
            ("PUBLIC_KEY", "abc123"),
            ("Arguments", "serve --secret-name orders"),
        ] {
            assert!(!Setting::new("Variable", name, value.to_string()).covered(), "{name}");
        }
    }

    #[test]
    fn a_secret_of_a_second_container_stays_covered_when_compared() {
        let of = |value: &str| Setting::new("Variable", "DB_PASSWORD", value.to_string()).on("proxy");
        let found = compare(&[of("one")], &[of("two")]);
        assert!(found[0].covered);
        assert!(compare(&[of("one")], &[])[0].covered);
    }
}
