//! What this version brought, shown once after an update. The text is the one of the release.

use crate::ui::dialog::{self, Frame as _};
use crate::ui::tokens::{TextStyle as _, space, width};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, TestSupportExt as _, Window, div};

/// A version without its text doesn't build.
const NOTES: &str = include_str!(concat!("../../../../docs/releases/v", env!("CARGO_PKG_VERSION"), ".md"));
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn open(window: &mut Window, cx: &mut App) {
    crate::state::open_layer(window, cx, move |dialog, window, cx| {
        let title = format!("What's new in {VERSION}");
        dialog.titled(title.clone(), width::DIALOG, window, cx).child(
            dialog::body().child(
                v_flex()
                    .id("whats-new")
                    .test_support()
                    .role(Role::Group)
                    .aria_label(title)
                    .gap(space::SM)
                    .children(NOTES.lines().filter(|l| !l.trim().is_empty()).map(line)),
            ),
        )
    });
}

/// The notes use three things: a heading, a point of a list and a sentence.
fn line(text: &'static str) -> gpui_kit::AnyElement {
    let cx_free = |t: &'static str| div().text_body().child(t);
    if let Some(point) = text.strip_prefix("- ") {
        let mark = div().text_body().child("•");
        let words = cx_free(point).flex_1().min_w_0();
        return h_flex()
            .items_start()
            .gap(space::SM)
            .child(mark)
            .child(words)
            .into_any_element();
    }
    cx_free(text).into_any_element()
}
