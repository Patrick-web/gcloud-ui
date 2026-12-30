//! What a region shows when it has no data to show: loading, empty, failed.

use super::{Handler, on_click};
use crate::clock;
use crate::shell::actions::{InstallGcloudHelp, SignIn};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::error::Remedy;
use cloud_core::format::ago;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, SharedString, TestSupportExt as _, Window, div, relative};
use time::OffsetDateTime;

/// Looks old, but stays readable: what was here before, while the new is on its way.
pub fn dimmed<E: Styled>(place: E, old: bool) -> E {
    match old {
        true => place.opacity(0.55),
        false => place,
    }
}

/// Placeholder rows in the shape of what is coming.
pub fn loading_rows(label: &'static str, rows: usize) -> impl IntoElement {
    v_flex()
        .id(label)
        .test_support()
        .role(Role::Status)
        .aria_label(label)
        .w_full()
        .p(space::MD)
        .gap(space::MD)
        .children((0..rows).map(|i| {
            let width = [0.62, 0.45, 0.7, 0.38, 0.55][i % 5];
            h_flex()
                .gap(space::SM)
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
            cx.background_executor().timer(std::time::Duration::from_secs(10)).await;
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
    let text = over.then_some(SharedString::from("This is taking longer than usual."));
    waiting(label, rows, text, over.then_some(cancel), cx)
}

/// The same, with what is being loaded in words and a button to stop from the start.
pub fn loading_stoppable(
    label: &'static str,
    rows: usize,
    cancel: Handler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let text = match takes_long(label, window, cx) {
        true => "This is taking longer than usual.".into(),
        false => SharedString::from(format!("{label}…")),
    };
    waiting(label, rows, Some(text), Some(cancel), cx)
}

fn waiting(
    label: &'static str,
    rows: usize,
    text: Option<SharedString>,
    cancel: Option<Handler>,
    cx: &App,
) -> impl IntoElement + use<> {
    v_flex()
        .size_full()
        .when_some(text.zip(cancel), |col, (text, cancel)| {
            col.child(
                h_flex()
                    .id("slow")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .px(space::MD)
                    .pt(space::MD)
                    .gap(space::MD)
                    .flex_wrap()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(div().min_w_0().child(text))
                    .child(
                        Button::new("cancel-loading")
                            .fitted()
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
            .fitted()
            .label("Load again")
            .icon(IconName::RotateCw)
            .on_click(on_click(&again)),
    )
}

pub(crate) fn block(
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
        .p(space::XL)
        .gap(space::SM)
        .text_center()
}

/// Nothing here, and that is fine. Says what would be here.
pub fn empty(title: &str, text: &str, cx: &App) -> gpui_kit::base::ObservedElement<gpui_kit::Stateful<gpui_kit::Div>> {
    block(title.to_string(), title)
        .child(div().text_heading().child(title.to_string()))
        .child(
            div()
                .id("explanation")
                .test_support()
                .role(Role::Label)
                .aria_label(text.to_string())
                .max_w_96()
                .text_body()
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
    let button = Button::new(id).fitted();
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
        .child(div().text_heading().child(error.title()))
        .child(
            div()
                .id("explanation")
                .test_support()
                .role(Role::Label)
                .aria_label(error.explanation())
                .max_w_96()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(error.explanation()),
        )
        .children(error.extra_detail().map(|d| {
            div()
                .max_w_96()
                .text_code(cx)
                .text_color(cx.theme().muted_foreground)
                .child(d.chars().take(300).collect::<String>())
        }))
        .child(
            h_flex()
                .pt(space::SM)
                .gap(space::SM)
                .children(remedy(format!("{id}-action"), error, &retry, label))
                .when(enable, |row| {
                    row.child(
                        Button::new(SharedString::from(format!("{id}-retry")))
                            .fitted()
                            .ghost()
                            .label(label)
                            .on_click(on_click(&retry)),
                    )
                }),
        )
        .children(note.map(|n| {
            div()
                .max_w_96()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(n.to_string())
        }))
}

/// The shell tells this once, for every tool. It stops when something else was answered.
pub fn told(error: &CloudError, cx: &App) -> bool {
    AppState::trouble(cx).is_some_and(|told| told.kind == error.kind || (told.is_login() && error.is_login()))
}

/// A failed refresh above data that is still readable.
pub fn stale_bar(
    id: &'static str,
    error: &CloudError,
    loaded: OffsetDateTime,
    retry: Handler,
    cx: &App,
) -> Option<Note> {
    if told(error, cx) {
        return None;
    }
    let missing = match &error.kind {
        ErrorKind::PermissionDenied {
            permission: Some(p), ..
        } => format!(" (permission {p})"),
        _ => String::new(),
    };
    let age = ago(loaded, clock::now());
    let text = format!("{}{missing}. Showing what was loaded {age}.", error.title());
    let mut note = Note::new(id, Tone::Warning, text)
        .icon(icon(&error.kind))
        .role(Role::Status)
        .strip();
    if let Some(button) = remedy_button(format!("{id}-action"), error, &retry) {
        note = note.button(button);
    }
    Some(note)
}
