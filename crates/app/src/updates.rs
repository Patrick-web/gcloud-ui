//! New versions of the app. A new one is downloaded and put in place while the app runs, and starts
//! when the user restarts it: the app never restarts by itself.

mod releases;
pub use releases::releases;

use crate::state::AppState;
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::{App, BorrowAppContext as _, Global, Task};
use std::sync::Arc;
use std::time::Duration;

pub const FIRST_CHECK: Duration = Duration::from_secs(10);
pub const EVERY: Duration = Duration::from_secs(4 * 60 * 60);
pub const DOWNLOAD_PAGE: &str = "https://github.com/Patrick-web/gcloud-ui/releases/latest";

/// A newer version than this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub version: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// It may work another time.
    Failed(String),
    /// It can't be installed where the app is, so trying again changes nothing.
    Blocked(String),
}

/// Where new versions come from. Every call but `restart` may take long, and is made off the
/// interface thread.
pub trait Updater: Send + Sync + 'static {
    fn check(&self) -> Result<Option<Found>, Problem>;
    /// Downloads, verifies and installs what the last `check` found. `progress` is in percent.
    fn install(&self, progress: &mut dyn FnMut(u8)) -> Result<(), Problem>;
    fn restart(&self, cx: &mut App);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Newest,
    /// Found, but not downloaded: automatic updates are off.
    Available(Found),
    Downloading(Found, u8),
    /// Installed. It starts with the next start of the app.
    Ready(Found),
    Blocked(Found, String),
    Failed(String),
}

pub struct Updates {
    /// `None` in a build that can't update itself, such as one built from the source.
    backend: Option<Arc<dyn Updater>>,
    state: State,
    work: Option<Task<()>>,
    _schedule: Option<Task<()>>,
}

impl Global for Updates {}

/// Takes `backend` as the place where new versions come from, and starts looking.
pub fn install(backend: Option<Arc<dyn Updater>>, cx: &mut App) {
    let schedule = backend.is_some().then(|| {
        cx.spawn(async move |cx| {
            let mut wait = FIRST_CHECK;
            loop {
                cx.background_executor().timer(wait).await;
                wait = EVERY;
                cx.update(|cx| {
                    if !AppState::settings(cx).manual_updates {
                        check(cx);
                    }
                });
            }
        })
    });
    cx.set_global(Updates {
        backend,
        state: State::Idle,
        work: None,
        _schedule: schedule,
    });
}

pub fn state(cx: &App) -> &State {
    &cx.global::<Updates>().state
}

/// Whether this build can update itself at all.
pub fn works(cx: &App) -> bool {
    cx.global::<Updates>().backend.is_some()
}

fn set(state: State, cx: &mut App) {
    cx.update_global::<Updates, _>(|u, _| u.state = state);
}

/// Looks for a newer version, and with automatic updates on also installs it.
pub fn check(cx: &mut App) {
    if matches!(state(cx), State::Checking | State::Downloading(..) | State::Ready(_)) {
        return;
    }
    let Some(backend) = cx.global::<Updates>().backend.clone() else {
        return;
    };
    set(State::Checking, cx);
    run(
        cx,
        move |_| backend.check(),
        |_, _| {},
        |answer, cx| match answer {
            Ok(found) => {
                let now = crate::clock::now().unix_timestamp();
                AppState::edit_settings(cx, |s| s.last_update_check = Some(now));
                match found {
                    None => set(State::Newest, cx),
                    Some(found) => {
                        let manual = AppState::settings(cx).manual_updates;
                        set(State::Available(found), cx);
                        if !manual {
                            download(cx);
                        }
                    }
                }
            }
            Err(Problem::Failed(why) | Problem::Blocked(why)) => set(State::Failed(why), cx),
        },
    );
}

/// Installs the version that was found.
pub fn download(cx: &mut App) {
    let State::Available(found) = state(cx).clone() else {
        return;
    };
    let Some(backend) = cx.global::<Updates>().backend.clone() else {
        return;
    };
    set(State::Downloading(found.clone(), 0), cx);
    let shown = found.clone();
    run(
        cx,
        move |progress| backend.install(progress),
        move |percent, cx| set(State::Downloading(shown.clone(), percent), cx),
        move |answer, cx| {
            let state = match answer {
                Ok(()) => State::Ready(found),
                Err(Problem::Blocked(why)) => State::Blocked(found, why),
                Err(Problem::Failed(why)) => State::Failed(why),
            };
            set(state, cx);
        },
    );
}

/// Starts the new version. Whoever calls this has asked about unsaved work already.
pub fn restart(cx: &mut App) {
    if let Some(backend) = cx.global::<Updates>().backend.clone() {
        backend.restart(cx);
    }
}

enum Step<T> {
    At(u8),
    Done(T),
}

/// Runs `work` on a thread of its own, because it blocks for as long as a download takes.
fn run<T: Send + 'static>(
    cx: &mut App,
    work: impl FnOnce(&mut dyn FnMut(u8)) -> T + Send + 'static,
    at: impl Fn(u8, &mut App) + 'static,
    done: impl FnOnce(T, &mut App) + 'static,
) {
    let (tx, mut rx) = mpsc::unbounded();
    std::thread::spawn(move || {
        let mut last = 0;
        let answer = work(&mut |percent| {
            if percent != last {
                last = percent;
                tx.unbounded_send(Step::At(percent)).ok();
            }
        });
        tx.unbounded_send(Step::Done(answer)).ok();
    });
    let task = cx.spawn(async move |cx| {
        while let Some(step) = rx.next().await {
            match step {
                Step::At(percent) => cx.update(|cx| at(percent, cx)),
                Step::Done(answer) => return cx.update(|cx| done(answer, cx)),
            }
        }
        cx.update(|cx| set(State::Failed("The update stopped unexpectedly.".into()), cx));
    });
    // `download` is called from the end of `check`, which must not be dropped by it.
    if let Some(before) = cx.global_mut::<Updates>().work.replace(task) {
        before.detach();
    }
}
