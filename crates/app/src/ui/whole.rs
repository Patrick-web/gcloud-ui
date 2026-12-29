//! All of a text that is cut where it stands: wrapped, scrolled when it is long, and copied.
//! JSON in it is laid out; what is copied is the text as it is.

use crate::ui::controls::Fitted as _;
use crate::ui::tokens::{space, width};
use crate::ui::{self, Handler, dialog, notice};
use cloud_core::embedded;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, Window, rems};

/// `acts` are what else can be done with the value, as its menu offers where it is not cut.
pub fn show(
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    acts: Vec<(&'static str, Handler)>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, text): (SharedString, SharedString) = (title.into(), text.into());
    let shown: SharedString = match embedded::find(&text) {
        Some(found) => found.laid_out().into(),
        None => text.clone(),
    };
    window.open_dialog(cx, move |dialog, window, cx| {
        use dialog::Frame as _;
        let copied = text.clone();
        let close = Button::new("whole-close")
            .label("Close")
            .on_click(|_, window, cx| window.close_dialog(cx));
        let copy = Button::new("whole-copy")
            .primary()
            .label("Copy")
            .on_click(move |_, window, cx| {
                ui::copy("Text", copied.to_string(), cx);
                notice::done("Copied the text", window, cx);
            });
        let acts = acts.iter().map(|(name, run)| {
            let run = run.clone();
            let button = Button::new(*name).fitted().outline().label(*name);
            button.on_click(move |_, window, cx| run(window, cx))
        });
        dialog
            .titled(title.clone(), width::DIALOG, window, cx)
            .child(
                dialog::body()
                    .child(dialog::code("whole-text", shown.clone(), rems(20.)))
                    .child(h_flex().flex_wrap().gap(space::SM).children(acts)),
            )
            .answers(dialog::buttons(close, [copy]), cx)
    });
}
