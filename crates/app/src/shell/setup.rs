//! The page shown when there is no working login yet: exactly one thing to do.

use super::actions::{OpenLearn, TrySampleData};
use super::view::Shell;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::{demo, ui};
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Role, TestSupportExt as _, div};

pub const INSTALL_URL: &str = "https://cloud.google.com/sdk/docs/install";
pub(super) const INSTALL_COMMAND: &str = "brew install --cask gcloud-cli";
const LOGIN_COMMAND: &str = "gcloud auth login";

pub fn render(error: &CloudError, signing_in: bool, cx: &mut Context<Shell>) -> impl IntoElement + use<> {
    let missing = error.kind == ErrorKind::GcloudMissing;
    let command = if missing { INSTALL_COMMAND } else { LOGIN_COMMAND };
    let theme = cx.theme();
    let text = if signing_in {
        "Finish signing in in your browser. This page moves on by itself.".to_string()
    } else if error.kind == ErrorKind::SessionExpired {
        "Sign in again with your browser, or run the command in a terminal.".into()
    } else {
        error.explanation()
    };
    let title = if signing_in {
        "Waiting for your browser".into()
    } else {
        error.title()
    };
    let check = ui::handler(cx, |shell: &mut Shell, window, cx| shell.check_login(window, cx));
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .p(space::XXL)
        .child(
            v_flex()
                .id("setup")
                .test_support()
                .role(Role::Group)
                .aria_label(title.clone())
                .w_full()
                .max_w(width::PROMPT)
                .gap(space::LG)
                .child(
                    Icon::new(if missing {
                        IconName::Terminal
                    } else {
                        IconName::KeyRound
                    })
                    .size(space::XXL)
                    .text_color(theme.link),
                )
                .child(
                    v_flex()
                        .gap(space::XS)
                        .child(div().text_title().child(title))
                        .child(div().text_color(theme.muted_foreground).child(text)),
                )
                .when(!signing_in, |col| col.child(self::command(command, cx)))
                .child(h_flex().gap(space::SM).map(|row| {
                    if signing_in {
                        row.child(
                            Button::new("cancel-sign-in")
                                .label("Cancel")
                                .on_click(cx.listener(|this, _, _, cx| this.cancel_sign_in(cx))),
                        )
                        .child(
                            Button::new("sign-in-again")
                                .ghost()
                                .label("Open the browser again")
                                .on_click(cx.listener(|this, _, window, cx| this.sign_in(window, cx))),
                        )
                    } else if missing {
                        row.child(
                            Button::new("check-again")
                                .primary()
                                .label("Check again")
                                .on_click(ui::on_click(&check)),
                        )
                        .child(
                            Button::new("other-ways")
                                .ghost()
                                .label("Other ways to install")
                                .icon(IconName::ExternalLink)
                                .on_click(|_, _, cx| cx.open_url(INSTALL_URL)),
                        )
                    } else {
                        row.child(
                            Button::new("sign-in")
                                .primary()
                                .label("Sign in with your browser")
                                .on_click(cx.listener(|this, _, window, cx| this.sign_in(window, cx))),
                        )
                        .child(
                            Button::new("check-again")
                                .ghost()
                                .label("Check again")
                                .on_click(ui::on_click(&check)),
                        )
                    }
                }))
                // Who only wants to look or to learn needs no login.
                .when(!signing_in, |col| {
                    let sample = (demo::offered(cx) && !demo::showing(cx)).then(|| {
                        Button::new("sample-data")
                            .outline()
                            .label("Try with sample data")
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(TrySampleData), cx))
                    });
                    let learn = Button::new("learn-basics")
                        .ghost()
                        .icon(IconName::BookOpen)
                        .label("Learn the basics")
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenLearn), cx));
                    col.child(h_flex().gap(space::SM).children(sample).child(learn))
                }),
        )
}

/// A command to run in a terminal, with a button that copies it.
pub(super) fn command(command: &'static str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .justify_between()
        .gap(space::MD)
        .px(space::MD)
        .py(space::SM)
        .rounded(theme.radius)
        .bg(theme.muted)
        .font_family(theme.mono_font_family.clone())
        .text_body()
        .child(command)
        .child(
            Clipboard::new("copy-command")
                .value(command)
                .accessibility_label("Copy the command"),
        )
}
