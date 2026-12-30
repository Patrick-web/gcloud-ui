//! What is known about a transfer while it runs and after it ended. No drawing.

use cloud_core::format::{bytes, count, date_time, plural};
use cloud_core::storage::place::{below, leaf};
use cloud_core::storage::{Object, local, words};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::storage::At;
use cloud_gcp::storage::jobs::{Existing, Meter, Report, Work};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use time::UtcOffset;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Download,
    /// Downloads into a private folder, and opens it there.
    Open,
    Upload,
    Copy,
    Move,
    Rename,
    Delete,
    Class,
    Restore,
}

impl Verb {
    /// As it is asked for: "Copy".
    pub fn plain(self) -> &'static str {
        match self {
            Verb::Download => "Download",
            Verb::Open => "Open",
            Verb::Upload => "Upload",
            Verb::Copy => "Copy",
            Verb::Move => "Move",
            Verb::Rename => "Rename",
            Verb::Delete => "Delete",
            Verb::Class => "Change class of",
            Verb::Restore => "Restore",
        }
    }

    pub fn doing(self) -> &'static str {
        match self {
            Verb::Download => "Downloading",
            Verb::Open => "Opening",
            Verb::Upload => "Uploading",
            Verb::Copy => "Copying",
            Verb::Move => "Moving",
            Verb::Rename => "Renaming",
            Verb::Delete => "Deleting",
            Verb::Class => "Changing class of",
            Verb::Restore => "Restoring",
        }
    }

    pub fn done(self) -> &'static str {
        match self {
            Verb::Download => "Downloaded",
            Verb::Open => "Opened",
            Verb::Upload => "Uploaded",
            Verb::Copy => "Copied",
            Verb::Move => "Moved",
            Verb::Rename => "Renamed",
            Verb::Delete => "Deleted",
            Verb::Class => "Changed class of",
            Verb::Restore => "Restored",
        }
    }

    /// Whether files in a bucket are other ones afterwards.
    pub fn changes(self) -> bool {
        !matches!(self, Verb::Download | Verb::Open)
    }
}

/// How fast it goes, from the last few seconds.
#[derive(Default)]
pub struct Speed(VecDeque<(Duration, u64)>);

impl Speed {
    const LOOK_BACK: Duration = Duration::from_secs(5);

    /// `at` counts from the start of the work.
    pub fn add(&mut self, at: Duration, done: u64) {
        if self.0.back().is_some_and(|(_, before)| done < *before) {
            // A file had to start again.
            self.0.clear();
        }
        self.0.push_back((at, done));
        while self.0.len() > 2 && at - self.0[1].0 >= Self::LOOK_BACK {
            self.0.pop_front();
        }
    }

    /// Per second. Nothing before it can be told.
    pub fn now(&self) -> Option<f64> {
        let ((t0, a), (t1, b)) = (self.0.front()?, self.0.back()?);
        let time = (*t1 - *t0).as_secs_f64();
        (time >= 1. && b > a).then(|| (b - a) as f64 / time)
    }
}

/// "40 seconds left".
fn left(seconds: f64) -> String {
    match seconds {
        s if s < 1. => "almost done".into(),
        s if s < 60. => format!("{} left", plural(s.ceil() as i128, "second", "seconds")),
        s if s < 3600. => format!("{} left", plural((s / 60.).ceil() as i128, "minute", "minutes")),
        s => format!("{} left", plural((s / 3600.).round().max(1.) as i128, "hour", "hours")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The files below the chosen folders are being listed.
    Counting,
    Running,
    Stopped,
    Ended,
}

impl Stage {
    pub fn is_over(self) -> bool {
        matches!(self, Stage::Stopped | Stage::Ended)
    }
}

/// The numbers of one look at a running job.
#[derive(Debug, Clone, Copy, Default)]
pub struct Numbers {
    pub files: u64,
    pub files_done: u64,
    pub bytes: u64,
    pub bytes_done: u64,
}

impl Numbers {
    pub fn of(m: &Meter) -> Self {
        Self {
            files: m.files.load(Relaxed),
            files_done: m.files_done.load(Relaxed),
            bytes: m.bytes.load(Relaxed),
            bytes_done: m.bytes_done.load(Relaxed),
        }
    }

    /// Work without bytes, such as a delete, is counted in files.
    fn pair(self) -> (u64, u64) {
        match self.bytes {
            0 => (self.files_done, self.files),
            _ => (self.bytes_done, self.bytes),
        }
    }

    pub fn measured(self) -> u64 {
        self.pair().0
    }

    /// 0 to 1.
    pub fn part(self) -> f32 {
        match self.pair() {
            (_, 0) => 0.,
            (done, all) => (done as f64 / all as f64).clamp(0., 1.) as f32,
        }
    }

    /// "1.2 of 2.0 GB, 34 of 214 files, 12.0 MB a second, 2 minutes left".
    pub fn progress(self, speed: Option<f64>) -> String {
        let mut out = vec![];
        if self.bytes > 0 {
            out.push(format!("{} of {}", bytes(self.bytes_done), bytes(self.bytes)));
        }
        if self.files > 1 || self.bytes == 0 {
            out.push(format!(
                "{} of {}",
                count(self.files_done),
                plural(self.files, "file", "files")
            ));
        }
        if let Some(speed) = speed {
            let (done, all) = self.pair();
            if self.bytes > 0 {
                out.push(format!("{} a second", bytes(speed as u64)));
            }
            out.push(left(all.saturating_sub(done) as f64 / speed));
        }
        out.join(", ")
    }
}

/// What happened so far, over all the tries of one job.
#[derive(Default)]
pub struct Outcome {
    pub done: usize,
    pub bytes: u64,
    pub failed: Vec<(Work, CloudError)>,
    pub existing: Vec<Existing>,
    /// What a delete took so far.
    pub removed: Vec<(At, Object)>,
    /// It could not even begin.
    pub error: Option<CloudError>,
}

impl Outcome {
    pub fn add(&mut self, report: Report, bytes: u64) {
        self.done += report.done;
        self.bytes += bytes + report.copied_before;
        self.failed.extend(report.failed);
        self.existing.extend(report.existing);
        self.removed.extend(report.removed);
        // They come in the order in which they ended.
        self.failed.sort_by(|a, b| a.0.name().cmp(b.0.name()));
        self.existing.sort_by(|a, b| a.work.name().cmp(b.work.name()));
    }

    pub fn is_clean(&self) -> bool {
        self.failed.is_empty() && self.existing.is_empty() && self.error.is_none()
    }

    /// The files that failed for a reason that can pass. What changed or went away since it was
    /// counted stays as it is, however often it is tried.
    pub fn repeatable(&self) -> impl Iterator<Item = &(Work, CloudError)> {
        self.failed.iter().filter(|(_, e)| e.kind != ErrorKind::Conflict)
    }

    pub fn take_repeatable(&mut self) -> Vec<Work> {
        let all = std::mem::take(&mut self.failed);
        let (hopeless, again) = all.into_iter().partition(|(_, e)| e.kind == ErrorKind::Conflict);
        self.failed = hopeless;
        again.into_iter().map(|(work, _)| work).collect()
    }

    /// Something every tool should know: the login or the connection is gone.
    pub fn trouble(&self) -> Option<&CloudError> {
        let all = self.error.iter().chain(self.failed.iter().map(|(_, e)| e));
        all.into_iter().find(|e| e.is_login() || e.kind == ErrorKind::Offline)
    }

    /// All of it went well, and the title says what: how much it was, unless `said` tells that already.
    pub fn amount(&self, said: &str) -> String {
        let files = plural(self.done as i128, "file", "files");
        match (self.bytes, said.starts_with(&files)) {
            (0, false) => files,
            (0, true) => "Done".into(),
            (b, false) => words::amount(self.done, b),
            (b, true) => bytes(b),
        }
    }

    /// "Downloaded 212 files, 1.9 GB. 2 failed".
    pub fn summary(&self, verb: Verb, stopped: bool) -> String {
        if let Some(e) = &self.error {
            return format!("{}. {}", e.title(), e.explanation());
        }
        let mut out = vec![];
        if stopped {
            out.push("Stopped".to_string());
        }
        if self.done > 0 || (self.is_clean() && !stopped) {
            let amount = match self.bytes {
                0 => plural(self.done as i128, "file", "files"),
                b => words::amount(self.done, b),
            };
            out.push(format!("{} {amount}", verb.done()));
        }
        let left = self.failed.iter().filter(|(w, _)| is_left(w)).count();
        if left > 0 {
            let files = match left {
                1 => "1 file was copied, but the old one is".into(),
                n => format!("{} files were copied, but the old ones are", count(n as i128)),
            };
            out.push(format!("{files} still there"));
        }
        if self.failed.len() > left {
            out.push(format!("{} failed", count((self.failed.len() - left) as i128)));
        }
        let changed = self.existing.iter().filter(|e| e.changed).count();
        match self.existing.len() - changed {
            0 => {}
            1 => out.push("1 name exists already, and was left alone".into()),
            n => out.push(format!("{} names exist already, and were left alone", count(n as i128))),
        }
        match changed {
            0 => {}
            1 => out.push("1 file there changed meanwhile, and was left alone".into()),
            n => out.push(format!(
                "{} files there changed meanwhile, and were left alone",
                count(n as i128)
            )),
        }
        out.join(". ")
    }

    /// One line for each file that needs a decision.
    pub fn lines(&self) -> Vec<(String, String)> {
        let existing = self.existing.iter().map(|e| {
            let there = e.there.is_some() || e.here.is_some();
            let why = match (e.changed, there) {
                _ if is_folder(e) => cloud_core::platform::on_mac(
                    "A folder on this Mac has this name.",
                    "A folder on this computer has this name.",
                ),
                (false, _) => "exists already",
                (true, true) => "The file there changed meanwhile, so it was kept.",
                (true, false) => "The file there went away meanwhile.",
            };
            (e.work.goes_to(), why.to_string())
        });
        let why = |e: &CloudError| match e.kind {
            // Said about this very file, by the job or by this Mac.
            ErrorKind::Conflict | ErrorKind::Invalid if !e.detail.is_empty() => e.detail.clone(),
            _ => format!("{}. {}", e.title(), e.explanation()),
        };
        let failed = self.failed.iter().map(|(w, e)| {
            let why = match is_left(w) && e.kind != ErrorKind::Conflict {
                true => format!("Copied, but the old file could not be removed. {}", why(e)),
                false => why(e),
            };
            (w.name().to_string(), why)
        });
        existing.chain(failed).collect()
    }
}

/// A folder on this Mac is never replaced by a file.
pub fn is_folder(e: &Existing) -> bool {
    e.here.as_ref().is_some_and(|h| h.folder)
}

/// The copy of a move is made, and the old file is still there.
pub fn is_left(work: &Work) -> bool {
    matches!(work, Work::Finish { .. })
}

/// How large and how new the files are that go away. Nothing when none is known.
pub fn there_now<'a>(files: impl Iterator<Item = &'a Object>, zone: UtcOffset) -> Option<String> {
    let (mut n, mut size, mut newest) = (0, 0, "");
    for o in files {
        n += 1;
        size += o.size;
        newest = newest.max(&o.updated);
    }
    let when = date_time(newest, zone);
    match n {
        0 => None,
        1 => Some(format!("{}, changed {when}", bytes(size))),
        _ => Some(format!("{}. The newest was changed {when}", words::amount(n, size))),
    }
}

/// Files with the reason why they need a decision. A long reason that several share is said once.
#[derive(Debug, PartialEq)]
pub struct Group {
    pub shared: Option<String>,
    pub files: Vec<(String, String)>,
}

pub fn grouped(lines: Vec<(String, String)>) -> Vec<Group> {
    const LONG: usize = 30;
    let mut times: HashMap<&str, usize> = HashMap::new();
    for (_, why) in &lines {
        *times.entry(why).or_default() += 1;
    }
    let shared: HashSet<String> = times
        .into_iter()
        .filter(|(why, n)| *n > 1 && why.len() > LONG)
        .map(|(why, _)| why.to_string())
        .collect();
    let mut out: Vec<Group> = vec![];
    for (name, why) in lines {
        let same = shared.contains(&why).then(|| why.clone());
        let why = if same.is_some() { String::new() } else { why };
        match out.iter_mut().find(|g| g.shared == same) {
            Some(g) => g.files.push((name, why)),
            None => out.push(Group {
                shared: same,
                files: vec![(name, why)],
            }),
        }
    }
    out
}

/// Where each file goes on this Mac. One file goes straight into `dir`, more keep their folders.
pub fn downloads(at: &At, objects: Vec<Object>, base: &str, one: bool, dir: &Path) -> Vec<Work> {
    // Two names that differ in case only are the same file on most Macs.
    let mut taken: HashSet<String> = HashSet::new();
    objects
        .into_iter()
        .map(|object| {
            let name = match one {
                true => leaf(&object.name),
                false => below(&object.name, base),
            };
            let folder = object.is_folder_marker();
            let key = |p: &Path| p.to_string_lossy().to_lowercase();
            let mut path = local::path_for(name);
            let mut n = 2;
            while !folder && !taken.insert(key(&path)) {
                path = local::path_for(&local::another(name, n));
                n += 1;
            }
            Work::Download {
                at: at.clone(),
                object,
                to: dir.join(path),
                over: None,
            }
        })
        .collect()
}

/// The same downloads under names that are free.
pub fn keep_both(work: Vec<Work>) -> Vec<Work> {
    let free = |to: PathBuf| {
        let name = to.file_name().unwrap_or_default().to_string_lossy().to_string();
        (2..)
            .map(|n| to.with_file_name(local::another(&name, n)))
            .find(|p| !p.exists())
            .expect("some number is free")
    };
    work.into_iter()
        .map(|w| match w {
            Work::Download { at, object, to, .. } => Work::Download {
                at,
                object,
                to: free(to),
                over: None,
            },
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_gcp::storage::Target;

    fn at() -> At {
        At {
            project: "p".into(),
            bucket: "b".into(),
            pays: false,
        }
    }

    fn paths(names: &[&str], base: &str, one: bool) -> Vec<String> {
        let objects = names.iter().map(|n| Object {
            name: n.to_string(),
            size: 1,
            ..Object::default()
        });
        downloads(&at(), objects.collect(), base, one, Path::new("/d"))
            .iter()
            .map(Work::goes_to)
            .collect()
    }

    #[test]
    fn folders_are_kept_below_the_chosen_one() {
        assert_eq!(paths(&["a/b/c.txt"], "a/", true), ["/d/c.txt"]);
        assert_eq!(paths(&["a/b/c.txt", "a/d"], "a/", false), ["/d/b/c.txt", "/d/d"]);
        assert_eq!(paths(&["../../x", "/etc/y"], "", false), ["/d/__/__/x", "/d/etc/y"]);
    }

    #[test]
    fn names_that_are_one_file_on_a_mac_do_not_meet() {
        assert_eq!(
            paths(&["A.txt", "a.txt", "a 2.txt"], "", false),
            ["/d/A.txt", "/d/a 2.txt", "/d/a 2 2.txt"]
        );
    }

    #[test]
    fn the_time_left_comes_from_the_last_seconds() {
        let mut s = Speed::default();
        s.add(Duration::ZERO, 0);
        assert_eq!(s.now(), None);
        for t in 1..=10 {
            s.add(Duration::from_secs(t), if t <= 5 { 0 } else { (t - 5) * 1000 });
        }
        assert_eq!(s.now(), Some(1000.));
        let n = Numbers {
            files: 3,
            files_done: 1,
            bytes: 100_000,
            bytes_done: 5_000,
        };
        assert!(
            n.progress(Some(1000.)).ends_with("2 minutes left"),
            "{}",
            n.progress(Some(1000.))
        );
        assert!(n.progress(None).ends_with("1 of 3 files"));
        s.add(Duration::from_secs(11), 10);
        assert_eq!(s.now(), None, "a file started again");
    }

    #[test]
    fn the_summary_never_hides_what_went_wrong() {
        let mut o = Outcome::default();
        assert_eq!(o.summary(Verb::Upload, false), "Uploaded 0 files");
        o.done = 2;
        o.bytes = 2048;
        let failed = CloudError::invalid("no");
        let work = Work::Delete {
            at: at(),
            object: Object::default(),
        };
        o.failed.push((work.clone(), failed));
        o.existing.push(Existing {
            work,
            there: None,
            here: None,
            changed: false,
        });
        let text = o.summary(Verb::Download, false);
        assert!(text.contains(". 1 failed. 1 name exists already"), "{text}");
        assert!(
            o.summary(Verb::Download, true)
                .starts_with("Stopped. Downloaded 2 files")
        );
        assert_eq!(o.lines().len(), 2);
        // The second half of a move: the copy is there.
        let Work::Delete { at, object } = o.failed.remove(0).0 else {
            unreachable!()
        };
        let to = Target {
            bucket: "b".into(),
            name: "moved".into(),
            class: None,
            over: None,
        };
        let half = Work::Finish { at, object, to };
        o.failed.push((half, CloudError::invalid("no")));
        let text = o.summary(Verb::Move, false);
        assert!(
            text.contains("1 file was copied, but the old one is still there"),
            "{text}"
        );
        assert!(!text.contains("failed"), "{text}");
        let (_, why) = o.lines().pop().unwrap();
        assert!(
            why.starts_with("Copied, but the old file could not be removed"),
            "{why}"
        );
    }

    #[test]
    fn what_changed_meanwhile_is_not_tried_again() {
        let work = |name: &str| Work::Delete {
            at: at(),
            object: Object {
                name: name.into(),
                ..Object::default()
            },
        };
        let mut o = Outcome::default();
        o.failed
            .push((work("a"), CloudError::new(ErrorKind::Conflict, "It changed")));
        o.failed.push((work("b"), CloudError::new(ErrorKind::Offline, "")));
        assert_eq!(o.repeatable().count(), 1);
        let again = o.take_repeatable();
        assert_eq!((again.len(), again[0].name()), (1, "b"));
        assert_eq!((o.failed.len(), o.failed[0].0.name()), (1, "a"), "it stays in the list");
    }

    #[test]
    fn files_that_failed_are_listed_by_name() {
        let work = |name: &str| Work::Delete {
            at: at(),
            object: Object {
                name: name.into(),
                ..Object::default()
            },
        };
        let mut o = Outcome::default();
        let failed = ["b", "c", "a"].map(|n| (work(n), CloudError::invalid("no")));
        let report = Report {
            failed: failed.to_vec(),
            ..Report::default()
        };
        o.add(report, 0);
        let names: Vec<_> = o.lines().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["a", "b", "c"]);
    }

    #[test]
    fn a_long_reason_is_said_once() {
        let long = "You don't have access to this. Somebody can grant it.";
        let line = |n: &str, why: &str| (n.to_string(), why.to_string());
        let all = grouped(vec![line("a", long), line("b", "exists already"), line("c", long)]);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].shared.as_deref(), Some(long));
        assert_eq!(all[0].files, [line("a", ""), line("c", "")]);
        assert_eq!(all[1].files, [line("b", "exists already")]);
        // Alone, it stays with its file.
        assert_eq!(grouped(vec![line("a", long)])[0].files, [line("a", long)]);
    }

    #[test]
    fn it_says_what_goes_away() {
        let o = |size, updated: &str| Object {
            size,
            updated: updated.into(),
            ..Object::default()
        };
        let (a, b) = (o(22, "2026-12-26T09:50:00Z"), o(10, "2026-01-02T00:00:00Z"));
        let say = |all: &[&Object]| there_now(all.iter().copied(), UtcOffset::UTC);
        assert_eq!(say(&[]), None);
        assert_eq!(say(&[&a]).unwrap(), "22 B, changed 26 Dec 2026, 09:50");
        assert_eq!(
            say(&[&b, &a]).unwrap(),
            "2 files, 32 B. The newest was changed 26 Dec 2026, 09:50"
        );
    }
}
