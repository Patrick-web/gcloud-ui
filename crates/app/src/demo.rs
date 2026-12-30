//! Sample data: the app works against a stand-in that runs inside it, so it can be tried without a
//! Google account. Going there and back starts the app again, so the two never share anything.

use crate::store;
use gpui_kit::{App, Global};
use std::path::Path;
use std::rc::Rc;

/// Starts the app again, with the sample data or without it.
pub type Switch = Rc<dyn Fn(bool, &mut App)>;

struct Demo {
    sample: bool,
    switch: Switch,
}

impl Global for Demo {}

/// Writes the settings of the sample data before it starts. What was done there stays, but how the
/// app looks and how new versions come are the person's choice, taken from their own settings.
pub fn seed(real: &Path, sample: &Path, project: &str) {
    let mine = store::load(real).0;
    let first = !sample.join("settings.json").exists();
    let mut there = store::load(sample).0;
    there.onboarded = true;
    there.appearance = mine.appearance;
    there.accent = mine.accent;
    there.density = mine.density;
    there.font_size = mine.font_size;
    there.twelve_hours = mine.twelve_hours;
    there.manual_updates = mine.manual_updates;
    there.last_update_check = mine.last_update_check;
    if first {
        there.visit(project);
    }
    store::save(sample, &there).ok();
}

/// `sample`: this run shows the sample data.
pub fn install(sample: bool, switch: Switch, cx: &mut App) {
    cx.set_global(Demo { sample, switch });
}

/// Whether there is a way there at all.
pub fn offered(cx: &App) -> bool {
    cx.try_global::<Demo>().is_some()
}

pub fn showing(cx: &App) -> bool {
    cx.try_global::<Demo>().is_some_and(|d| d.sample)
}

pub fn switch(sample: bool, cx: &mut App) {
    if let Some(switch) = cx.try_global::<Demo>().map(|d| d.switch.clone()) {
        switch(sample, cx);
    }
}
