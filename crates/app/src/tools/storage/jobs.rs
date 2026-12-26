//! What is known about a transfer while it runs and after it ended. No drawing.

use cloud_core::format::{bytes, count, plural};
use cloud_core::storage::place::{below, leaf};
use cloud_core::storage::{Object, local, words};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::storage::At;
use cloud_gcp::storage::jobs::{Meter, Report, Work};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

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
    /// Left alone, because the name exists.
    pub existing: Vec<Work>,
    /// It could not even begin.
    pub error: Option<CloudError>,
}

impl Outcome {
    pub fn add(&mut self, report: Report, bytes: u64) {
        self.done += report.done;
        self.bytes += bytes;
        self.failed.extend(report.failed);
        self.existing.extend(report.existing);
    }

    pub fn is_clean(&self) -> bool {
        self.failed.is_empty() && self.existing.is_empty() && self.error.is_none()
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
        if !self.failed.is_empty() {
            out.push(format!("{} failed", count(self.failed.len() as i128)));
        }
        if !self.existing.is_empty() {
            let n = self.existing.len() as i128;
            out.push(match n {
                1 => "1 name exists already, and was left alone".into(),
                _ => format!("{} names exist already, and were left alone", count(n)),
            });
        }
        out.join(". ")
    }

    /// One line for each file that needs a decision.
    pub fn lines(&self) -> Vec<(String, String)> {
        let existing = self
            .existing
            .iter()
            .map(|w| (w.goes_to(), "exists already".to_string()));
        let why = |e: &CloudError| match e.kind {
            // Said about this very file, by the job or by this Mac.
            ErrorKind::Conflict | ErrorKind::Invalid if !e.detail.is_empty() => e.detail.clone(),
            _ => format!("{}. {}", e.title(), e.explanation()),
        };
        let failed = self.failed.iter().map(|(w, e)| (w.name().to_string(), why(e)));
        existing.chain(failed).collect()
    }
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
            Work::Download { at, object, to } => Work::Download {
                at,
                object,
                to: free(to),
            },
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        o.existing.push(work);
        let text = o.summary(Verb::Download, false);
        assert!(text.contains(". 1 failed. 1 name exists already"), "{text}");
        assert!(
            o.summary(Verb::Download, true)
                .starts_with("Stopped. Downloaded 2 files")
        );
        assert_eq!(o.lines().len(), 2);
    }
}
