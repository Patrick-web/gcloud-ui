use serde::Deserialize;
use std::sync::Mutex;

/// Makes requests misbehave. `matches` is compared with `METHOD host/path?query`.
#[derive(Debug, Clone, Deserialize)]
pub struct Fault {
    pub matches: String,
    pub kind: FaultKind,
    /// How many requests to affect. `None` means all of them.
    #[serde(default)]
    pub times: Option<u32>,
    /// How many requests to leave alone first.
    #[serde(default)]
    pub skip: u32,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FaultKind {
    /// Wait this many milliseconds, then answer normally.
    Slow(u64),
    Forbidden,
    /// The service was never enabled for the project.
    SwitchedOff,
    Quota,
    Expired,
    Unavailable,
    /// An HTML page, as a proxy sends.
    BadGateway,
    /// Do the work, then drop the connection without an answer.
    DropAfter,
    /// An empty list.
    Empty,
    /// A page of a log with nothing in it, and the word that there is more.
    NotYet,
    /// Another transaction got in the way.
    Aborted,
    /// Every session is forgotten, as after an hour without use.
    SessionsLost,
    /// A streamed answer ends after its first part.
    Cut,
    /// Wait this many milliseconds between the parts of a streamed answer.
    Drip(u64),
    /// A stream of new log lines first says that so many were left out.
    LeftOut(u64),
}

impl Fault {
    pub fn new(matches: &str, kind: FaultKind) -> Self {
        Self {
            matches: matches.into(),
            kind,
            times: None,
            skip: 0,
        }
    }

    pub fn times(mut self, times: u32) -> Self {
        self.times = Some(times);
        self
    }
}

#[derive(Default)]
pub struct Faults(Mutex<Vec<Fault>>);

impl Faults {
    pub fn add(&self, fault: Fault) {
        self.0.lock().unwrap().push(fault);
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }

    /// The faults for this request. Each matching one is used up by one.
    pub fn take(&self, request: &str) -> Vec<FaultKind> {
        let mut faults = self.0.lock().unwrap();
        let mut hit = vec![];
        for f in faults.iter_mut().filter(|f| request.contains(&f.matches)) {
            if f.skip > 0 {
                f.skip -= 1;
                continue;
            }
            if let Some(n) = &mut f.times {
                if *n == 0 {
                    continue;
                }
                *n -= 1;
            }
            hit.push(f.kind.clone());
        }
        faults.retain(|f| f.times != Some(0));
        hit
    }
}
