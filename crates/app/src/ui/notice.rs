//! Short messages in the corner. They read well to screen readers, which plain ones do not.

use crate::ui::tokens::{TextStyle as _, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Theme, WindowExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Pixels, Role, SharedString, TestSupportExt as _, Window, div, px};
use std::rc::Rc;

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// Without the kit's own message, whose empty line would push the text below its icon.
fn plain(kind: NotificationType) -> Notification {
    Notification::new().with_type(kind)
}

/// Above the bars at the bottom of every window.
pub fn floor(font_size: f32) -> Pixels {
    px(font_size * 5.)
}

/// Messages stay above something as high as this, such as a strip with buttons.
pub fn lift(by: Pixels, cx: &mut App) {
    let floor = floor(cx.theme().font_size.as_f32());
    if (cx.theme().notification.margins.bottom - floor - by).abs() > px(0.5) {
        cx.defer(move |cx| Theme::update(cx, |theme| theme.notification.margins.bottom = floor + by));
    }
}

fn push(
    note: Notification,
    text: SharedString,
    action: Option<(SharedString, Run)>,
    stays: bool,
    window: &mut Window,
    cx: &mut App,
) {
    // The kit shows its own way to close only under the pointer.
    let note = note.autohide(!stays).closable(!stays);
    let note = note.content(move |_, _, cx| {
        let action = action.clone();
        h_flex()
            .id("notice")
            .test_support()
            .role(Role::Alert)
            .aria_label(text.clone())
            .w_full()
            .gap(space::MD)
            .text_body()
            .child(div().flex_1().min_w_0().child(text.clone()))
            .children(action.map(|(label, run)| {
                Button::new("notice-action")
                    .small()
                    .outline()
                    .label(label)
                    .on_click(cx.listener(move |note, _, window, cx| {
                        run(window, cx);
                        note.dismiss(window, cx);
                    }))
            }))
            .when(stays, |row| {
                row.child(
                    Button::new("notice-close")
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .accessibility_label("Close the message")
                        .on_click(cx.listener(|note, _, window, cx| note.dismiss(window, cx))),
                )
            })
            .into_any_element()
    });
    window.push_notification(note, cx);
}

pub fn done(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push(plain(NotificationType::Success), text.into(), None, false, window, cx);
}

/// Done, with one thing that makes sense next, such as showing the file.
pub fn done_with(
    text: impl Into<SharedString>,
    label: impl Into<SharedString>,
    run: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let action = Some((label.into(), Rc::new(run) as Run));
    push(plain(NotificationType::Success), text.into(), action, true, window, cx);
}

/// Why the last command did nothing. Goes away by itself.
pub fn warn(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push(plain(NotificationType::Warning), text.into(), None, false, window, cx);
}

/// Something that happened while nobody may have been looking. Stays until it is closed.
pub fn important(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push(plain(NotificationType::Warning), text.into(), None, true, window, cx);
}

/// The same, until `settled` is called for what it is about.
pub fn important_about(about: SharedString, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let note = plain(NotificationType::Warning).id1::<About>(about);
    push(note, text.into(), None, true, window, cx);
}

/// Takes the message away that is no longer true.
pub fn settled(about: SharedString, window: &mut Window, cx: &mut App) {
    window.remove_notification1::<About>(about, cx);
}

/// Messages that are about one piece of work.
struct About;

/// Stays until it is closed.
pub fn failed(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    push(plain(NotificationType::Error), text.into(), None, true, window, cx);
}
