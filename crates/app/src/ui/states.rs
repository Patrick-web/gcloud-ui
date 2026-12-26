//! What a region shows when it has no data to show: loading, empty, failed.

use super::{Handler, on_click};
use crate::shell::actions::{InstallGcloudHelp, SignIn};
use crate::ui::roles::roles;
use cloud_core::error::Remedy;
use cloud_core::format::ago;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, SharedString, TestSupportExt as _, Window, div, relative};
use time::OffsetDateTime;

/// Placeholder rows in the shape of what is coming.
pub fn loading_rows(label: &'static str, rows: usize) -> impl IntoElement {
    v_flex()
        .id(label)
        .test_support()
        .role(Role::Status)
        .aria_label(label)
        .w_full()
        .p_3()
        .gap_3()
        .children((0..rows).map(|i| {
            let width = [0.62, 0.45, 0.7, 0.38, 0.55][i % 5];
            h_flex()
                .gap_2()
                .child(Skeleton::new().size_4())
                .child(Skeleton::new().h_3().w(relative(width)))
        }))
}

struct Patience {
    over: bool,
    _task: gpui_kit::Task<()>,
}

/// True once this `key` has been on screen for a few seconds.
pub fn takes_long(key: impl Into<SharedString>, window: &mut Window, cx: &mut App) -> bool {
    let patience = window.use_keyed_state(key.into(), cx, |_, cx| Patience {
        over: false,
        _task: cx.spawn(async move |this: gpui_kit::WeakEntity<Patience>, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(4)).await;
            this.update(cx, |p, cx| {
                p.over = true;
                cx.notify();
            })
            .ok();
        }),
    });
    patience.read(cx).over
}

/// Placeholder rows. After a few seconds they say that it takes long, and offer to stop.
pub fn loading(
    label: &'static str,
    rows: usize,
    cancel: Handler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let over = takes_long(label, window, cx);
    let text = "This is taking longer than usual.";
    v_flex()
        .size_full()
        .when(over, |col| {
            col.child(
                h_flex()
                    .id("slow")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text)
                    .px_3()
                    .pt_3()
                    .gap_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
                    .child(
                        Button::new("cancel-loading")
                            .small()
                            .outline()
                            .label("Cancel")
                            .on_click(on_click(&cancel)),
                    ),
            )
        })
        .child(loading_rows(label, rows))
}

/// Nothing here because the user stopped it.
pub fn cancelled(again: Handler, cx: &App) -> impl IntoElement + use<> {
    empty("Loading was cancelled", "Nothing was changed.", cx).child(
        Button::new("load-again")
            .small()
            .label("Load again")
            .icon(IconName::RotateCw)
            .on_click(on_click(&again)),
    )
}

fn block(
    id: impl Into<SharedString>,
    title: &str,
) -> gpui_kit::base::ObservedElement<gpui_kit::Stateful<gpui_kit::Div>> {
    v_flex()
        .id(id.into())
        .test_support()
        .role(Role::Status)
        .aria_label(title.to_string())
        .size_full()
        .items_center()
        .justify_center()
        .p_6()
        .gap_2()
        .text_center()
}

/// Nothing here, and that is fine. Says what would be here.
pub fn empty(title: &str, text: &str, cx: &App) -> gpui_kit::base::ObservedElement<gpui_kit::Stateful<gpui_kit::Div>> {
    block(title.to_string(), title)
        .child(
            div()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(title.to_string()),
        )
        .child(
            div()
                .id("explanation")
                .test_support()
                .role(Role::Label)
                .aria_label(text.to_string())
                .max_w_96()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text.to_string()),
        )
}

fn icon(kind: &ErrorKind) -> IconName {
    match kind {
        ErrorKind::PermissionDenied { .. } => IconName::Lock,
        ErrorKind::ApiDisabled { .. } => IconName::PowerOff,
        ErrorKind::Offline => IconName::WifiOff,
        ErrorKind::GcloudMissing | ErrorKind::SignedOut | ErrorKind::SessionExpired => IconName::KeyRound,
        ErrorKind::Quota { .. } | ErrorKind::Timeout => IconName::Hourglass,
        ErrorKind::NotFound => IconName::SearchX,
        _ => IconName::TriangleAlert,
    }
}

/// The button that helps with this error, if there is one.
pub fn remedy_button(id: impl Into<SharedString>, error: &CloudError, retry: &Handler) -> Option<Button> {
    remedy(id, error, retry, "Try again")
}

fn remedy(id: impl Into<SharedString>, error: &CloudError, retry: &Handler, label: &'static str) -> Option<Button> {
    let id: SharedString = id.into();
    let button = Button::new(id).small();
    Some(match error.remedy() {
        Remedy::Retry => button.label(label).icon(IconName::RotateCw).on_click(on_click(retry)),
        Remedy::SignIn => button
            .label("Sign in")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(SignIn), cx)),
        Remedy::InstallGcloud => button
            .label("How to install")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(InstallGcloudHelp), cx)),
        Remedy::EnableApi(url) => button
            .label("Enable in the console")
            .icon(IconName::ExternalLink)
            .on_click(move |_, _, cx| cx.open_url(&url)),
        Remedy::None => return None,
    })
}

/// A failure that leaves the region with nothing else to show.
pub fn error(id: &'static str, error: &CloudError, retry: Handler, cx: &App) -> impl IntoElement + use<> {
    error_with(id, error, retry, ("Try again", None), cx)
}

/// The same, with other words on the button and a line about what the button does.
pub fn error_with(
    id: &'static str,
    error: &CloudError,
    retry: Handler,
    (label, note): (&'static str, Option<&str>),
    cx: &App,
) -> impl IntoElement + use<> {
    let enable = matches!(error.remedy(), Remedy::EnableApi(_));
    block(id, &error.title())
        .child(
            Icon::new(icon(&error.kind))
                .size_6()
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child(error.title()))
        .child(
            div()
                .max_w_96()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(error.explanation()),
        )
        .children(error.extra_detail().map(|d| {
            div()
                .max_w_96()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().muted_foreground)
                .child(d.chars().take(300).collect::<String>())
        }))
        .child(
            h_flex()
                .pt_2()
                .gap_2()
                .children(remedy(format!("{id}-action"), error, &retry, label))
                .when(enable, |row| {
                    row.child(
                        Button::new(SharedString::from(format!("{id}-retry")))
                            .small()
                            .ghost()
                            .label(label)
                            .on_click(on_click(&retry)),
                    )
                }),
        )
        .children(note.map(|n| {
            div()
                .max_w_96()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(n.to_string())
        }))
}

/// A failed refresh above data that is still readable.
pub fn stale_bar(
    id: &'static str,
    error: &CloudError,
    loaded: OffsetDateTime,
    retry: Handler,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    if error.is_login() || error.kind == ErrorKind::Offline {
        // The shell tells this once, for every tool.
        return None;
    }
    let missing = match &error.kind {
        ErrorKind::PermissionDenied {
            permission: Some(p), ..
        } => format!(" (permission {p})"),
        _ => String::new(),
    };
    let age = ago(loaded, OffsetDateTime::now_utc());
    let text = format!("{}{missing}. Showing what was loaded {age}.", error.title());
    Some(
        h_flex()
            .id(id)
            .test_support()
            .role(Role::Status)
            .aria_label(text.clone())
            .w_full()
            .px_3()
            .py_1()
            .gap_2()
            // In a narrow list the button goes below the words.
            .flex_wrap()
            .justify_end()
            .text_sm()
            .bg(roles(cx).warning_soft)
            .child(
                h_flex()
                    .flex_1()
                    .flex_basis(gpui_kit::rems(14.))
                    .min_w_0()
                    .gap_2()
                    .items_start()
                    .child(
                        div()
                            .pt_0p5()
                            .child(Icon::new(icon(&error.kind)).small().text_color(cx.theme().warning)),
                    )
                    .child(div().flex_1().min_w_0().child(text)),
            )
            .children(remedy_button(format!("{id}-action"), error, &retry)),
    )
}
