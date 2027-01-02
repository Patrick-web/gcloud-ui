//! The tools, and the contract between a tool and the shell. See docs/decisions/0003-crates-and-tools.md.

pub mod bigquery;
pub mod iam;
pub mod logging;
pub mod pubsub;
pub mod registry;
pub mod run;
pub mod scheduler;
pub mod secrets;
pub mod spanner;
pub mod storage;

use crate::shell::actions::Shortcut;
use crate::state::{PaletteAction, PaletteEntry};
use crate::ui::controls::Tone;
use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, FocusHandle, SharedString, Subscription, Window};
use std::rc::Rc;
use std::time::Duration;

pub struct ToolInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: IconName,
    /// Opens the tool for one project. Called once per project; the result is kept.
    pub open: fn(&str, &mut Window, &mut App) -> Box<dyn Tool>,
    pub bind_keys: fn(&mut App),
    /// For the list of shortcuts.
    pub shortcuts: &'static [Shortcut],
}

/// One step of the way to what is on screen, after the project: an instance, a database, a bucket.
pub struct PathPart {
    pub id: &'static str,
    pub name: SharedString,
    /// With what it is, such as "Database orders in Commerce main".
    pub spoken: SharedString,
    pub icon: IconName,
    /// What one should know of it, such as that it is public.
    pub mark: Option<(Tone, &'static str)>,
    /// Goes to the page of this one.
    pub open: PaletteAction,
    /// Where there are others of its kind.
    pub switch: Option<Switch>,
}

/// The button beside a name in the path, which opens the list of the others.
pub struct Switch {
    pub id: &'static str,
    /// Such as "Switch database".
    pub spoken: &'static str,
    pub open: Switching,
}

/// Opens the list. After a choice, the keyboard goes back to the button it is given.
pub type Switching = Rc<dyn Fn(FocusHandle, &mut Window, &mut App)>;

/// An open tool, in one project.
pub trait Tool {
    fn view(&self) -> AnyView;
    /// The way to what is on screen, after the project.
    fn path(&self, cx: &App) -> Vec<PathPart>;
    /// Goes to where the tool starts: everything of its kind in the project.
    fn home(&self, window: &mut Window, cx: &mut App);
    /// Moves the keyboard into the tool.
    fn focus(&self, window: &mut Window, cx: &mut App);
    /// The tool is not on screen: drops what must not stay in memory unseen.
    fn conceal(&self, _cx: &mut App) {}
    /// Loads again what is on screen.
    fn refresh(&self, window: &mut Window, cx: &mut App);
    /// True while something on screen is being loaded.
    fn busy(&self, cx: &App) -> bool;
    /// True when there is data on screen that must survive a failure.
    fn has_data(&self, cx: &App) -> bool;
    /// Stops loading and keeps what is there.
    fn cancel(&self, window: &mut Window, cx: &mut App);
    /// What would be lost by quitting now, one line each.
    fn unsaved(&self, cx: &App) -> Vec<String>;
    /// How long the oldest change waits to be saved.
    fn unsaved_for(&self, cx: &App) -> Option<Duration>;
    /// Work that quitting would break off, one line each.
    fn running(&self, _cx: &App) -> Vec<String> {
        vec![]
    }
    /// Work that goes on and changes something in the project, one line each.
    fn changing(&self, _cx: &App) -> Vec<String> {
        vec![]
    }
    /// Begins nothing new in that work until it is let go again, or stopped.
    fn hold_changing(&self, _hold: bool, _cx: &mut App) {}
    /// Breaks that work off. What is done already stays done. False when nothing was left to stop.
    fn stop_changing(&self, _cx: &mut App) -> bool {
        false
    }
    /// Gives up what is not saved and stops what runs, before the app quits.
    fn abandon(&self, cx: &mut App);
    /// Resources and actions for the palette.
    fn palette(&self, cx: &App) -> Vec<PaletteEntry>;
    /// Where a pasted address leads, when this tool understands it.
    fn read_address(&self, _text: &str, _cx: &App) -> Option<PaletteEntry> {
        None
    }
    /// The palette is open: loads what it offers, and tells when that changes.
    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription;
    /// What the palette may miss, and why.
    fn palette_gap(&self, cx: &App) -> Option<String>;
    /// The page of the web console that shows the same thing.
    fn console_url(&self, cx: &App) -> String;
    /// Where one is, in words that `return_to` takes. None where the tool starts.
    fn place(&self, _cx: &App) -> Option<String> {
        None
    }
    /// Goes back to a place that `place` gave.
    fn return_to(&self, _place: &str, _window: &mut Window, _cx: &mut App) {}
}

/// In the order of the tool rail. Only finished tools belong here.
pub const TOOLS: &[ToolInfo] = &[
    spanner::INFO,
    storage::INFO,
    iam::INFO,
    logging::INFO,
    registry::INFO,
    scheduler::INFO,
    secrets::INFO,
    run::INFO,
    pubsub::INFO,
    bigquery::INFO,
];
