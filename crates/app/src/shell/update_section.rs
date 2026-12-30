//! The part of the settings about new versions: which one this is, what is going on, and the one
//! thing to do about it.

use super::actions::RestartToUpdate;
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone};
use crate::ui::dialog;
use crate::ui::page::{Section, Setting};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::updates::{self, State};
use cloud_core::format::ago;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Window};
use time::OffsetDateTime;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What is said, how serious it is, and what can be done.
fn status(cx: &App) -> (String, Tone, Option<Button>) {
    if !updates::works(cx) {
        return ("This build doesn't update itself".into(), Tone::Quiet, Some(page()));
    }
    let check = |label: &'static str| {
        Button::new("check-updates")
            .fitted()
            .outline()
            .label(label)
            .on_click(|_, _, cx| updates::check(cx))
    };
    match updates::state(cx) {
        State::Idle => (
            checked(cx).unwrap_or("Not checked yet".into()),
            Tone::Quiet,
            Some(check("Check now")),
        ),
        State::Checking => (
            "Looking for a newer version…".into(),
            Tone::Busy,
            Some(check("Check now").loading(true)),
        ),
        State::Newest => {
            let when = checked(cx).map(|c| format!(" {c}.")).unwrap_or_default();
            (
                format!("You have the newest version.{when}"),
                Tone::Good,
                Some(check("Check now")),
            )
        }
        State::Available(found) => (
            format!("Version {} is available", found.version),
            Tone::Quiet,
            Some(
                Button::new("download-update")
                    .fitted()
                    .primary()
                    .label("Download and install")
                    .on_click(|_, _, cx| updates::download(cx)),
            ),
        ),
        State::Downloading(found, percent) => (format!("Downloading {}: {percent}%", found.version), Tone::Quiet, None),
        State::Ready(found) => (
            format!("{} is installed. It starts when the app restarts.", found.version),
            Tone::Good,
            Some(
                Button::new("restart-update")
                    .fitted()
                    .primary()
                    .label("Restart to update")
                    .on_click(restart),
            ),
        ),
        State::Blocked(found, why) => (
            format!("Version {} can't be installed here. {why}", found.version),
            Tone::Warning,
            Some(page()),
        ),
        State::Failed(why) => (
            format!("The update didn't work. {why}"),
            Tone::Danger,
            Some(check("Try again")),
        ),
    }
}

fn restart(_: &ClickEvent, window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::new(RestartToUpdate), cx);
}

fn page() -> Button {
    Button::new("download-page")
        .fitted()
        .outline()
        .label("Open the download page")
        .on_click(|_, _, cx| cx.open_url(updates::DOWNLOAD_PAGE))
}

/// When a new version was last looked for.
fn checked(cx: &App) -> Option<String> {
    let at = OffsetDateTime::from_unix_timestamp(AppState::settings(cx).last_update_check?).ok()?;
    Some(format!("Checked {}", ago(at, crate::clock::now())))
}

pub(super) fn section(cx: &App) -> Section {
    let (words, tone, button) = status(cx);
    let bar = match updates::state(cx) {
        State::Downloading(_, percent) => Some(
            Progress::new("update-progress")
                .value(f32::from(*percent))
                .accessibility_label("Download of the new version"),
        ),
        _ => None,
    };
    let control = v_flex()
        .w(width::PANEL)
        .gap(space::SM)
        .text_body()
        .child(dialog::says("update-status", tone, words, cx))
        .children(bar)
        .children(button.map(|b| h_flex().child(b)));
    let section = Section::new("Updates").child(Setting::new(
        format!("Version {VERSION}"),
        "New versions come from the project's releases on GitHub. Their signature is checked before they are installed.",
        control,
    ));
    if !updates::works(cx) {
        return section;
    }
    section.child(automatic(cx))
}

pub(super) fn automatic(cx: &App) -> Setting {
    let switch = Switch::new("auto-update")
        .accessibility_label("Update automatically")
        .checked(!AppState::settings(cx).manual_updates)
        .on_change(|next, _, cx| {
            let manual = !*next;
            AppState::edit_settings(cx, |s| s.manual_updates = manual);
        });
    Setting::new(
        "Update automatically",
        "Looks every few hours and downloads in the background. The app never restarts by itself.",
        switch,
    )
}
