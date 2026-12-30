//! The last part of the settings: what the app is, and where to say that something is wrong.

use super::actions::{ReportProblem, ShowWhatsNew, TrySampleData};
use crate::demo;
use crate::report::REPOSITORY;
use crate::ui::controls::Fitted as _;
use crate::ui::page::{Section, Setting};
use crate::ui::tokens::space;
use gpui_kit::App;
use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;

pub(super) fn section(cx: &App) -> Section {
    let button = |id, label| Button::new(id).fitted().outline().label(label);
    let buttons = h_flex()
        .gap(space::SM)
        .child(
            button("show-whats-new", "What's new")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowWhatsNew), cx)),
        )
        .child(
            button("report-problem", "Report a problem")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ReportProblem), cx)),
        )
        .child(
            button("licences", "Licences")
                .on_click(|_, _, cx| cx.open_url(&format!("{REPOSITORY}/blob/main/docs/NOTICES.md"))),
        );
    let about = Section::new("About").child(Setting::new(
        "Not made by Google",
        "GCloud UI is free software. It tracks nothing, and sends no report by itself.",
        buttons,
    ));
    if !demo::offered(cx) || demo::showing(cx) {
        return about;
    }
    let sample = button("sample-data", "Try with sample data")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(TrySampleData), cx));
    about.child(Setting::new(
        "Sample data",
        "Made-up projects inside the app. The app starts again to show them.",
        sample,
    ))
}
