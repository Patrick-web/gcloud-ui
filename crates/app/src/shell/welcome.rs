//! What a new person sees once: what the app is, how it looks, whose login it uses, and the few keys
//! worth knowing. Nothing has to be answered: Skip is there until the last step.

use super::actions::{WelcomeBack, WelcomeEnter, WelcomeNext};
use super::view::{Leaving, Shell};
use super::{settings_view, setup, shortcuts, state::Screen, update_section};
use crate::state::AppState;
use crate::tools::TOOLS;
use crate::ui::controls::Fitted as _;
use crate::ui::page::{Section, Setting};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{entrance, roles};
use crate::{demo, updates};
use cloud_core::ErrorKind;
use cloud_core::platform::on_mac;
use cloud_core::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Global, Image, ImageFormat, Role, SharedString, TestSupportExt as _, Window, div, img,
    transparent_black,
};
use std::sync::Arc;
use std::time::Duration;

const STEPS: usize = 5;
/// How far one tile is behind the next.
const TILE_APART: Duration = Duration::from_millis(70);

struct FirstLaunch;

impl Global for FirstLaunch {}

/// Said by `main`, before the window opens. Tests and scripts that don't say it go straight to the app.
pub fn on_first_launch(cx: &mut App) {
    cx.set_global(FirstLaunch);
}

/// Whether this window starts with the welcome. Who has used the app before knows what it is.
pub(super) fn due(settings: &Settings, cx: &App) -> bool {
    cx.has_global::<FirstLaunch>() && !settings.onboarded && settings.last_project.is_none()
}

impl Shell {
    pub(super) fn welcome_go(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(step) = self.welcome else { return };
        match step.saturating_add_signed(by) {
            STEPS.. => self.welcome_done(cx),
            next => {
                self.welcome = Some(next);
                cx.notify();
            }
        }
    }

    fn welcome_done(&mut self, cx: &mut Context<Self>) {
        self.welcome = None;
        AppState::edit_settings(cx, |s| s.onboarded = true);
        cx.notify();
    }

    pub(super) fn try_sample_data(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        AppState::edit_settings(cx, |s| s.onboarded = true);
        // The app closes in a moment, before the usual save.
        AppState::save_now(cx);
        self.leave(Leaving::Sample(true), window, cx);
    }

    pub(super) fn render_welcome(&mut self, step: usize, cx: &mut Context<Self>) -> AnyElement {
        let (title, about, content): (&str, &str, AnyElement) = match step {
            0 => (
                "GCloud UI",
                "The everyday parts of Google Cloud, made simple.",
                tools(cx),
            ),
            1 => (
                "Make it yours",
                "You can change this at any time in Settings.",
                look(cx),
            ),
            2 => (
                "Your Google Cloud login",
                on_mac(
                    "The app uses the login of the gcloud on this Mac. It keeps no password or key.",
                    "The app uses the login of the gcloud on this computer. It keeps no password or key.",
                ),
                self.connection(cx),
            ),
            3 => (
                "A few keys go a long way",
                "Nothing changes in your projects until you switch editing on.",
                keys(cx),
            ),
            _ => ("You're ready", "", ready(cx)),
        };
        let last = step + 1 == STEPS;
        let next = Button::new("welcome-next")
            .primary()
            .label(if last { "Open GCloud UI" } else { "Continue" })
            .on_click(cx.listener(|this, _, _, cx| this.welcome_go(1, cx)));
        // At the end it is the only thing to do, so it stands in the middle and not in the corner.
        let (next, open) = match last {
            true => (None, Some(next)),
            false => (Some(next), None),
        };
        let muted = cx.theme().muted_foreground;
        let dots = h_flex()
            .id("welcome-step")
            .test_support()
            .role(Role::Status)
            .aria_label(format!("Step {} of {STEPS}", step + 1))
            .gap(space::SM)
            .children((0..STEPS).map(|n| {
                div()
                    .h(space::SM)
                    .w(if n == step { space::XL } else { space::SM })
                    .rounded_full()
                    .bg(if n == step {
                        cx.theme().link
                    } else {
                        cx.theme().muted_foreground
                    })
            }));
        let footer = h_flex()
            .w_full()
            .p(space::XL)
            .justify_between()
            .child(
                // On the last step there is nothing left to skip.
                h_flex().flex_1().when(step + 1 < STEPS, |row| {
                    row.child(
                        Button::new("welcome-skip")
                            .ghost()
                            .label("Skip")
                            .on_click(cx.listener(|this, _, _, cx| this.welcome_done(cx))),
                    )
                }),
            )
            .child(dots)
            .child(
                h_flex()
                    .flex_1()
                    .justify_end()
                    .gap(space::SM)
                    .when(step > 0, |row| {
                        row.child(
                            Button::new("welcome-back")
                                .label("Back")
                                .on_click(cx.listener(|this, _, _, cx| this.welcome_go(-1, cx))),
                        )
                    })
                    .children(next),
            );
        let body = v_flex()
            .w_full()
            .max_w(width::DIALOG)
            .items_center()
            .gap(space::XL)
            .child(div().id("welcome-mark").test_support().child(mark(step, cx)))
            .child(
                v_flex()
                    .items_center()
                    .text_center()
                    .gap(space::SM)
                    .child(div().text_title().child(SharedString::from(title)))
                    .when(!about.is_empty(), |col| {
                        col.child(
                            div()
                                .id("welcome-about")
                                .test_support()
                                .role(Role::Status)
                                .aria_label(about)
                                .text_body()
                                .text_color(muted)
                                .child(SharedString::from(about)),
                        )
                    }),
            )
            .child(content)
            .children(open);
        v_flex()
            .id("welcome")
            .test_support()
            .role(Role::Group)
            .aria_label(title)
            .key_context("Welcome")
            .track_focus(&self.focus)
            .size_full()
            // A wash of the chosen theme from the top: picking another one is seen at once.
            .bg(roles::wash(cx))
            .text_color(cx.theme().foreground)
            // The arrow looks ahead. Only the button, or Enter, ends the welcome.
            .on_action(cx.listener(move |this, _: &WelcomeNext, _, cx| {
                if step + 1 < STEPS {
                    this.welcome_go(1, cx);
                }
            }))
            // On a button, Enter is that button's.
            .on_action(cx.listener(|this, _: &WelcomeEnter, window, cx| {
                if this.focus.is_focused(window) {
                    this.welcome_go(1, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &WelcomeBack, _, cx| this.welcome_go(-1, cx)))
            .child(TitleBar::new().bg(transparent_black()).border_b_0())
            .child(
                v_flex()
                    .id("welcome-body")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(space::XL)
                    .child(
                        // Room above and below shares what is left, so that it stands in the middle
                        // and still scrolls when the window is low.
                        v_flex()
                            .my_auto()
                            .w_full()
                            .items_center()
                            .py(space::LG)
                            .child(entrance::rise(("welcome-arrives", step), body)),
                    ),
            )
            .child(footer)
            .into_any_element()
    }

    /// Whose login this is, and the one thing to do when there is none.
    fn connection(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let screen = self.screen();
        let account = self.state.account.value().map(|a| a.email.clone());
        let line = |icon: Option<IconName>, text: SharedString, cx: &App| {
            h_flex()
                .id("welcome-account")
                .test_support()
                .role(Role::Status)
                .aria_label(text.clone())
                .gap(space::SM)
                .justify_center()
                .map(|row| match icon {
                    Some(icon) => row.child(Icon::new(icon).text_color(cx.theme().link)),
                    None => row.child(Spinner::new()),
                })
                .child(div().text_body().child(text))
        };
        let buttons = || h_flex().gap(space::SM).justify_center();
        let again = || {
            Button::new("check-again")
                .label("Check again")
                .on_click(cx.listener(|this, _, window, cx| this.check_login(window, cx)))
        };
        let status = v_flex().w_full().items_center().gap(space::MD);
        let status = match &screen {
            _ if self.state.signing_in => status
                .child(line(None, "Finish signing in in your browser".into(), cx))
                .child(
                    Button::new("cancel-sign-in")
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_sign_in(cx))),
                ),
            Screen::Checking => status.child(line(None, "Looking for gcloud".into(), cx)),
            Screen::Setup(error) if error.kind == ErrorKind::GcloudMissing => status
                .child(line(Some(IconName::Terminal), "gcloud is not installed".into(), cx))
                .child(setup::command(setup::INSTALL_COMMAND, cx))
                .child(
                    buttons().child(again()).child(
                        Button::new("other-ways")
                            .ghost()
                            .label("Other ways to install")
                            .icon(IconName::ExternalLink)
                            .on_click(|_, _, cx| cx.open_url(setup::INSTALL_URL)),
                    ),
                ),
            Screen::Setup(_) => status
                .child(line(Some(IconName::KeyRound), "Not signed in yet".into(), cx))
                .child(
                    buttons()
                        .child(
                            Button::new("sign-in")
                                .label("Sign in with your browser")
                                .on_click(cx.listener(|this, _, window, cx| this.sign_in(window, cx))),
                        )
                        .child(again()),
                ),
            _ => {
                let text = match account {
                    Some(email) => format!("Signed in as {email}"),
                    None => "Signed in".to_string(),
                };
                status.child(line(Some(IconName::CircleCheck), text.into(), cx))
            }
        };
        v_flex()
            .w_full()
            .items_center()
            .gap(space::XL)
            .child(status)
            .when(demo::offered(cx) && !demo::showing(cx), |col| {
                col.child(
                    v_flex()
                        .w_full()
                        .items_center()
                        .gap(space::XS)
                        .pt(space::LG)
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(
                            Button::new("sample-data")
                                .outline()
                                .label("Try with sample data")
                                .on_click(cx.listener(|this, _, window, cx| this.try_sample_data(window, cx))),
                        )
                        .child(
                            div()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child("Made-up projects inside the app. You can sign in later."),
                        ),
                )
            })
            .into_any_element()
    }
}

/// What a step is about, at its top: the app itself first, then one sign for each.
fn mark(step: usize, cx: &App) -> AnyElement {
    let sign = match step {
        0 => return logo().into_any_element(),
        1 => IconName::Palette,
        2 => IconName::CircleUser,
        3 => IconName::Keyboard,
        _ => IconName::CircleCheck,
    };
    // A box as large as the app's icon, so that the titles start at the same height.
    h_flex()
        .size(width::LOGO)
        .justify_center()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(Icon::new(sign).size(space::XXL).text_color(cx.theme().link))
        .into_any_element()
}

/// The icon of the app, at the size of a greeting.
fn logo() -> impl IntoElement {
    let picture = Arc::new(Image::from_bytes(ImageFormat::Png, crate::icon::PICTURE.to_vec()));
    // Absolute inside a box of its size: a picture does not keep to a height on its own.
    div()
        .relative()
        .size(width::LOGO)
        .child(img(picture).absolute().size_full())
}

/// What is in the app, one tile after the other.
fn tools(cx: &App) -> AnyElement {
    div()
        .w_full()
        .grid()
        .grid_cols(2)
        .gap(space::SM)
        .children(TOOLS.iter().enumerate().map(|(n, tool)| {
            let tile = h_flex()
                .id(crate::ui::id(format!("welcome-tool-{}", tool.id)))
                .test_support()
                .role(Role::Status)
                .aria_label(tool.name)
                .gap(space::MD)
                .px(space::LG)
                .py(space::MD)
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(Icon::new(tool.icon).text_color(cx.theme().link))
                .child(div().text_body().child(tool.name));
            // Each waits for the ones before it.
            entrance::after(("welcome-tile", n), TILE_APART * n as u32, tile)
        }))
        .into_any_element()
}

fn look(cx: &App) -> AnyElement {
    div()
        .w_full()
        .child(
            Section::new("Look")
                .child(Setting::new(
                    "Appearance",
                    "System follows your computer.",
                    settings_view::appearance_choice(cx),
                ))
                .child(Setting::new(
                    "Theme",
                    "Red is kept for danger.",
                    settings_view::theme_choice(cx),
                )),
        )
        .into_any_element()
}

fn keys(cx: &App) -> AnyElement {
    let rows = [
        ("cmd-k", "Find anything: a table, a bucket, a project"),
        ("cmd-1", "Go to Spanner. 2 to 9 go to the next tools"),
        ("cmd-shift-e", "Switch editing on or off"),
        ("cmd-/", "See every shortcut"),
    ];
    v_flex()
        .w_full()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .children(rows.into_iter().enumerate().map(|(n, (combination, what))| {
            h_flex()
                .id(("welcome-key", n))
                .test_support()
                .role(Role::Status)
                .aria_label(what)
                .justify_between()
                .gap(space::LG)
                .px(space::LG)
                .py(space::MD)
                .when(n > 0, |row| row.border_t_1().border_color(cx.theme().border))
                .child(div().text_body().child(what))
                .children(shortcuts::keys(combination))
        }))
        .into_any_element()
}

fn ready(cx: &mut Context<Shell>) -> AnyElement {
    let learn = Button::new("welcome-learn")
        .fitted()
        .outline()
        .icon(IconName::BookOpen)
        .label("Learn the basics")
        .on_click(cx.listener(|this, _, window, cx| {
            this.welcome_done(cx);
            this.open_learn(window, cx);
        }));
    // A copy that can't update itself has nothing to set here.
    let updates = updates::works(cx).then(|| {
        div()
            .w_full()
            .child(Section::new("Updates").child(update_section::automatic(cx)))
    });
    v_flex()
        .w_full()
        .items_center()
        .gap(space::LG)
        .child(learn)
        .children(updates)
        .into_any_element()
}
