//! The longer explanation of a tab or a field: a card behind a "?", a sentence on the first visit,
//! and "What is this?", where a click explains instead of doing. The words are in `explain`.

use crate::state::AppState;
use crate::ui::controls::{Tone, icon_button};
use crate::ui::dialog;
use crate::ui::notice;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, Handler};
use cloud_core::explain::{self, Card, Picture};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Global, Role, SharedString, TestSupportExt as _, Window, div};

const ABOUT: &str = "what-is-this";

#[derive(Default)]
struct Asking {
    /// "What is this?" is on.
    what: bool,
    /// The card whose tab is to be shown as soon as its bar is on the screen.
    show: Option<&'static Card>,
}

impl Global for Asking {}

pub fn asking(cx: &App) -> bool {
    cx.try_global::<Asking>().is_some_and(|a| a.what)
}

pub fn ask(what: bool, window: &mut Window, cx: &mut App) {
    cx.default_global::<Asking>().what = what;
    // The message stays for as long as the mode does.
    if what {
        let text = "Click a tab or a ? to read about it. Escape leaves.".to_string();
        let leave = |window: &mut Window, cx: &mut App| window.defer(cx, |window, cx| ask(false, window, cx));
        notice::offer(ABOUT.into(), (Tone::Quiet, text), ("Leave", leave), window, cx);
    } else {
        window.defer(cx, |window, cx| notice::settled(ABOUT.into(), window, cx));
    }
    cx.refresh_windows();
}

/// Escape leaves "What is this?" before anything else hears it.
pub fn listen(cx: &mut App) {
    cx.intercept_keystrokes(|event, window, cx| {
        if event.keystroke.key == "escape" && asking(cx) {
            ask(false, window, cx);
            cx.stop_propagation();
        }
    })
    .detach();
}

/// Shows the tab of this card when its bar is next drawn.
pub fn show_me(card: &'static Card, cx: &mut App) {
    cx.default_global::<Asking>().show = Some(card);
    cx.refresh_windows();
}

/// All of a card. `now` is what is on the screen at this moment, when the card can say so.
pub fn body(card: &'static Card, now: Option<SharedString>, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let seen = now
        .as_ref()
        .map_or_else(String::new, |now| format!(" On screen now: {now}"));
    let spoken = format!("{}. {} {}{seen}", card.name, card.one, card.when);
    let lines = [
        Some(SharedString::from(card.when)),
        Some(format!("Where: {}", card.at).into()),
        now.map(|now| format!("On screen now: {now}").into()),
    ];
    v_flex()
        .id("card")
        .test_support()
        .role(Role::Article)
        .aria_label(spoken)
        .w_full()
        .gap(space::SM)
        .child(div().text_section().child(card.name))
        .child(div().text_body().child(card.one))
        .child(picture(card.picture, cx))
        .children(
            lines
                .into_iter()
                .flatten()
                .map(|line| div().text_body().text_color(muted).child(line)),
        )
        .into_any_element()
}

fn picture(picture: Picture, cx: &App) -> AnyElement {
    let (line, hot, quiet) = (cx.theme().border, cx.theme().primary, cx.theme().muted_foreground);
    let (parts, at) = match picture {
        Picture::Moments(parts, at) | Picture::Steps(parts, at) | Picture::Parts(parts, at) => (parts, at),
    };
    let colour = |i: usize| if i == at { hot } else { quiet };
    let drawn = parts.iter().enumerate().map(|(i, part)| {
        let word = div().text_label().text_color(colour(i)).child(*part);
        match picture {
            Picture::Moments(..) => v_flex()
                .flex_1()
                .items_center()
                .gap(space::XS)
                .child(div().size(space::SM).rounded_full().bg(colour(i)))
                .child(div().w_full().border_t_1().border_color(line))
                .child(word),
            Picture::Steps(..) => v_flex()
                .flex_1()
                .items_center()
                .justify_end()
                .gap(space::XS)
                .child(div().w_full().h(space::XS * (i + 1) as f32).bg(colour(i)))
                .child(word),
            Picture::Parts(..) => v_flex()
                .px(space::SM)
                .py(space::XS)
                .border_1()
                .border_color(if i == at { hot } else { line })
                .rounded(cx.theme().radius)
                .child(word),
        }
    });
    let row = h_flex().w_full().py(space::SM);
    match picture {
        Picture::Moments(..) => row.items_start(),
        Picture::Steps(..) => row.items_end().gap(space::XS),
        Picture::Parts(..) => row.flex_wrap().gap(space::SM),
    }
    .children(drawn)
    .into_any_element()
}

/// The card in a dialog.
pub fn open(card: &'static Card, window: &mut Window, cx: &mut App) {
    cx.default_global::<Asking>().what = false;
    window.open_dialog(cx, move |dialog, window, cx| {
        use dialog::Frame as _;
        let close = Button::new("card-close")
            .label("Close")
            .on_click(|_, window, cx| window.close_dialog(cx));
        dialog
            .titled("What is this?", width::DIALOG, window, cx)
            .child(dialog::body().child(body(card, None, cx)))
            .answers(dialog::buttons(close, []), cx)
    });
    cx.refresh_windows();
}

/// The "?" that opens a card.
pub fn button(card: &'static Card, now: Option<SharedString>, cx: &App) -> AnyElement {
    keyed(card, now, true, cx)
}

/// The "?" of one line of a list: Tab stops at it only for the line under the cursor.
pub fn keyed(card: &'static Card, now: Option<SharedString>, stop: bool, cx: &App) -> AnyElement {
    let outline = cx.theme().primary;
    let label = format!("What is {}?", card.name);
    let trigger = icon_button(
        ui::id(format!("card-{}", card.key())),
        IconName::CircleQuestionMark,
        label,
    )
    .tab_stop(stop);
    let popover = Popover::new(ui::id(format!("card-of-{}", card.key())))
        .trigger(trigger)
        .content(move |_, _, cx| div().w(width::PANEL).child(body(card, now.clone(), cx)));
    let framed = div().flex_none().child(popover);
    match asking(cx) {
        true => framed
            .border_1()
            .border_dashed()
            .border_color(outline)
            .rounded(cx.theme().radius),
        false => framed,
    }
    .into_any_element()
}

/// The first sentence of a card, at the top of what it explains until it is put away.
pub fn strip(bar: &str, tab: &str, cx: &App) -> Option<AnyElement> {
    let card = explain::card(bar, tab)?;
    let key = card.key();
    if AppState::settings(cx).read_cards.contains(&key) {
        return None;
    }
    Some(note(
        card,
        move |_, cx| {
            let key = key.clone();
            AppState::edit_settings(cx, move |s| {
                s.read_cards.insert(key);
            });
            cx.refresh_windows();
        },
        cx,
    ))
}

/// The first sentence of a card on a line of its own, with a way to put it away.
pub fn note(card: &'static Card, put_away: impl Fn(&mut Window, &mut App) + 'static, cx: &App) -> AnyElement {
    let dismiss =
        icon_button("card-strip-dismiss", IconName::X, "Got it").on_click(move |_, window, cx| put_away(window, cx));
    h_flex()
        .id("card-strip")
        .test_support()
        .role(Role::Note)
        .aria_label(card.one)
        .flex_none()
        .w_full()
        .items_start()
        .gap(space::SM)
        .px(space::MD)
        .py(space::SM)
        .bg(cx.theme().muted)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().flex_1().min_w_0().text_body().child(card.one))
        .child(dismiss)
        .into_any_element()
}

/// The "?" after a bar of tabs, for the tab that is shown.
#[derive(IntoElement)]
pub struct Mark {
    bar: &'static str,
    now: Option<SharedString>,
    tabs: Vec<(&'static Card, Handler)>,
}

impl Mark {
    pub fn new(
        bar: &'static str,
        now: Option<SharedString>,
        tabs: impl Iterator<Item = (&'static Card, Handler)>,
    ) -> Self {
        Self {
            bar,
            now,
            tabs: tabs.collect(),
        }
    }
}

impl RenderOnce for Mark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let wanted = cx.try_global::<Asking>().and_then(|a| a.show);
        if let Some((_, go)) = self.tabs.iter().find(|(card, _)| wanted == Some(card)) {
            cx.default_global::<Asking>().show = None;
            let go = go.clone();
            window.defer(cx, move |window, cx| go(window, cx));
        }
        let card = self.now.as_ref().and_then(|now| explain::card(self.bar, now));
        // What the tab says beyond its name, such as how many it holds.
        let more = |card: &Card| self.now.clone().filter(|now| now.as_ref() != card.tab);
        div().children(card.map(|card| button(card, more(card), cx)))
    }
}
