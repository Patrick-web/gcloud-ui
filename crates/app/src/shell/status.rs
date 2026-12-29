//! Who is signed in and what runs, at the top right.

use super::view::Shell;
use crate::state::{Activity, AppState};
use crate::tools::TOOLS;
use crate::ui;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, icon_button};
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Rems, Role, SharedString, TestSupportExt as _, div, rems};

/// The longest that a title in the bar gets.
const TITLE: Rems = rems(12.);

/// What stands there, and how much room it takes, in rems.
#[derive(Default)]
pub(super) struct Status {
    pub elements: Vec<AnyElement>,
    pub room: f32,
}

impl Status {
    fn add(&mut self, element: impl IntoElement, room: f32) {
        self.elements.push(element.into_any_element());
        // With the gap after it.
        self.room += room + 0.5;
    }
}

impl Shell {
    /// `wordy`: the window has room for words beside the icons.
    pub(super) fn status(&self, wordy: bool, cx: &mut Context<Self>) -> Status {
        let mut out = Status::default();
        if self.current().is_some_and(|t| t.busy(cx) && t.has_data(cx)) {
            let cancel = icon_button("cancel-refresh", IconName::X, "Stop refreshing").on_click(cx.listener(
                |this, _, window, cx| {
                    if let Some(tool) = this.current() {
                        tool.cancel(window, cx);
                    }
                },
            ));
            let refreshing = h_flex()
                .id("refreshing")
                .test_support()
                .role(Role::Status)
                .aria_label("Refreshing")
                .flex_none()
                .gap(space::XS)
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new().xsmall())
                .when(wordy, |r| r.child("Refreshing"))
                .child(cancel);
            out.add(refreshing, if wordy { 7.5 } else { 3. });
        }
        // The tool on screen shows its own work better.
        let elsewhere = |a: &&Activity| {
            let home = a.home.as_ref();
            !home.is_some_and(|(p, t)| AppState::is_on_screen(cx, p, t))
        };
        let work: Vec<_> = AppState::activities(cx).iter().filter(elsewhere).cloned().collect();
        let titled = wordy && work.len() == 1;
        for a in work {
            out.add(self.activity(a, titled, cx), if titled { 16. } else { 4.5 });
        }
        let (text, tone) = self.account(cx);
        // Who it is matters little, until something is wrong.
        let words = wordy && tone != Tone::Quiet;
        let room = if words { 1.5 + super::path::wide(&text, cx) } else { 1.5 };
        let account = h_flex()
            .id("account")
            .test_support()
            .role(Role::Status)
            .aria_label(text.clone())
            .flex_none()
            .gap(space::XS)
            .text_body()
            .text_color(tone.text(cx))
            .child(Icon::new(IconName::CircleUser).small())
            .map(|a| match words {
                true => a.child(text),
                false => a.tooltip(ui::tip(text)),
            });
        out.add(account, room);
        out
    }

    fn account(&self, cx: &App) -> (SharedString, Tone) {
        let words = |e: &CloudError| match e.kind {
            ErrorKind::Offline => "no connection",
            ErrorKind::SessionExpired => "session expired",
            ErrorKind::GcloudMissing => "gcloud is not installed",
            _ => "not signed in",
        };
        let trouble = AppState::trouble(cx).filter(|e| e.is_login() || e.kind == ErrorKind::Offline);
        let trouble = trouble.or(self.state.account.error());
        let text = match (self.state.account.value(), trouble) {
            _ if self.state.signing_in => "Waiting for your browser".into(),
            (Some(a), Some(e)) => format!("{}, {}", a.email, words(e)),
            (Some(a), None) => a.email.clone(),
            _ if self.state.account.is_busy() => "Checking your login".into(),
            // The name of a command keeps its small letter.
            (None, Some(e)) if e.kind == ErrorKind::GcloudMissing => words(e).into(),
            (None, Some(e)) => cloud_core::format::sentence(words(e)),
            (None, None) => "Not signed in".into(),
        };
        let tone = if trouble.is_some() { Tone::Warning } else { Tone::Quiet };
        (text.into(), tone)
    }

    /// Work in another tool or project. A click leads there.
    fn activity(&self, a: Activity, titled: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let done = a.progress.map(|p| format!("{:.0}%", p * 100.));
        let spoken: SharedString = match &done {
            Some(done) => format!("{}, {done}", a.title).into(),
            None => a.title.clone(),
        };
        let home = a.home;
        h_flex()
            .id(("activity", a.id))
            .test_support()
            .role(Role::Status)
            .aria_label(spoken.clone())
            .flex_none()
            .child(
                Button::new(("activity-home", a.id))
                    .fitted()
                    .ghost()
                    .accessibility_label(format!("Go to: {}", a.title))
                    .tooltip(spoken)
                    .child(
                        h_flex()
                            .gap(space::SM)
                            .child(Spinner::new().xsmall())
                            .when(titled, |row| row.child(div().max_w(TITLE).truncate().child(a.title)))
                            .children(done.map(|d| div().font_features(ui::tabular()).child(d))),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let Some((project, tool)) = home.clone() else { return };
                        if let Some(at) = TOOLS.iter().position(|t| t.id == tool) {
                            this.go_to((project, at), window, cx);
                        }
                    })),
            )
    }
}
