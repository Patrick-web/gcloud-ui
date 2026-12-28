//! What was known before stays when it can't be read again, with the reason and the time it is from.
//! In an incident, a warning that disappears looks like good news. Nothing here draws.

use super::state::need;
use crate::load::Load;
use crate::ui::{local_offset, states};
use cloud_core::format::at_time;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::App;
use time::OffsetDateTime;

/// Why something is from an earlier time, and from when.
#[derive(Debug, Clone)]
pub struct Older {
    pub why: CloudError,
    pub at: OffsetDateTime,
}

/// In one short text, because it stands above a list that must keep its room. Each name is in the
/// plural and starts with a small letter. `None` when nothing is older.
pub fn say(all: &[(String, Older)]) -> Option<String> {
    let oldest = all.iter().map(|(_, o)| o.at).min()?;
    let mut names: Vec<&str> = all.iter().map(|(name, _)| name.as_str()).collect();
    names.dedup();
    let (mut rights, mut others) = (vec![], vec![]);
    for (_, older) in all {
        let (list, why) = match &older.why.kind {
            ErrorKind::PermissionDenied {
                permission: Some(p), ..
            } => (&mut rights, p.clone()),
            _ => (&mut others, need(&older.why)),
        };
        if !list.contains(&why) {
            list.push(why);
        }
    }
    let rights: Vec<&str> = rights.iter().map(String::as_str).collect();
    if !rights.is_empty() {
        others.push(format!("You need {}.", and(&rights)));
    }
    let names = and(&names);
    let mut letters = names.chars();
    let first = letters.next()?.to_uppercase();
    Some(format!(
        "{first}{} could not be read again and are from {}. {}",
        letters.as_str(),
        at_time(oldest, local_offset()),
        others.join(" ")
    ))
}

/// The same for a bar. The shell tells it once when nothing at all can be read, so when nothing else
/// has to be said (`alone`), the bar is left out.
pub fn news(all: &[(String, Older)], alone: bool, cx: &App) -> Option<String> {
    let told = alone && all.iter().all(|(_, o)| states::told(&o.why, cx));
    say(all).filter(|_| !told)
}

pub fn and(all: &[&str]) -> String {
    match all {
        [before @ .., last] if !before.is_empty() => format!("{} and {last}", before.join(", ")),
        _ => all.join(""),
    }
}

/// The new answer. When it is an error, the answer from before, which was read at that time.
pub fn keep<T: Clone>(
    new: Result<T, CloudError>,
    before: Option<&Result<T, CloudError>>,
    older: Option<&Older>,
    at: OffsetDateTime,
) -> (Result<T, CloudError>, Option<Older>) {
    match (new, before) {
        (Err(why), Some(Ok(known))) => {
            // After a second failure it is as old as it was.
            let at = older.map_or(at, |o| o.at);
            (Ok(known.clone()), Some(Older { why, at }))
        }
        (new, _) => (new, None),
    }
}

/// The same for a value that was asked for as a whole.
pub fn older<T>(load: &Load<T>) -> Option<Older> {
    let why = load.value.error().filter(|_| load.get().is_some())?.clone();
    Some(Older { why, at: load.at })
}
