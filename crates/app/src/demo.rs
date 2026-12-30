//! Sample data: the app works against a stand-in that runs inside it, so it can be tried without a
//! Google account. Going there and back starts the app again, so the two never share anything.

use gpui_kit::{App, Global};
use std::rc::Rc;

/// Starts the app again, with the sample data or without it.
pub type Switch = Rc<dyn Fn(bool, &mut App)>;

struct Demo {
    sample: bool,
    switch: Switch,
}

impl Global for Demo {}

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
