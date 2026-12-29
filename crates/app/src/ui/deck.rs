//! How the messages lie: each by itself, or on each other like a deck of cards.

use super::notice::{CloseMessage, FADE, MANY, Message, MessageAbove, MessageBelow, Messages, READ};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, badge};
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt as _;
use gpui_kit::base::motion::{Spring, spring};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, ElementId, Pixels, Role, TestSupportExt as _, Window, deferred, div, point, px, relative,
};
use std::time::Duration;

const MOVE: Duration = Duration::from_millis(200);
/// How many cards of a deck can be seen.
const SEEN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    /// From the lower edge of the pile.
    bottom: Pixels,
    height: Pixels,
    /// How many cards lie on it, as far as they can be seen.
    depth: usize,
    shown: bool,
}

/// Where cards of these heights lie, from the back to the front, and how high the pile is.
fn lay(heights: &[Pixels], apart: bool, gap: Pixels, peek: Pixels) -> (Vec<Place>, Pixels) {
    let mut places = vec![];
    let front = heights.last().copied().unwrap_or(px(0.));
    let mut bottom = px(0.);
    for (on_top, own) in heights.iter().rev().enumerate() {
        let depth = on_top.min(SEEN - 1);
        places.push(match apart {
            true => Place {
                bottom,
                height: *own,
                depth: 0,
                shown: true,
            },
            // All as high as the one in front, so that only an edge looks out.
            false => Place {
                bottom: peek * depth as f32,
                height: front,
                depth,
                shown: on_top < SEEN,
            },
        });
        bottom += *own + gap;
    }
    places.reverse();
    let total = match apart {
        true => (bottom - gap).max(px(0.)),
        false => front + peek * (heights.len().clamp(1, SEEN) - 1) as f32,
    };
    (places, total)
}

fn room(messages: &Messages, window: &Window, cx: &App) -> Pixels {
    let rem = window.rem_size();
    let more = if messages.count() >= MANY {
        space::XXL
    } else {
        space::SM
    };
    let taken = height::TOP_BAR.to_pixels(rem) + more.to_pixels(rem) + space::LG.to_pixels(rem);
    (window.viewport_size().height - cx.theme().notification.margins.bottom - taken).max(px(120.))
}

/// Scrolls until the whole card can be seen.
pub(super) fn show(messages: &Messages, message: usize, window: &Window) {
    let gap = space::SM.to_pixels(window.rem_size());
    let order = messages.order(true);
    let known = messages.heights.borrow();
    let height = |i: &usize| known.get(&messages.all[*i].id).copied().unwrap_or(px(0.));
    let heights: Vec<Pixels> = order.iter().map(height).collect();
    let (places, total) = lay(&heights, true, gap, px(0.));
    let Some(place) = order.iter().position(|i| *i == message).map(|at| places[at]) else {
        return;
    };
    let scroll = &messages.scroll;
    let seen = scroll.bounds().size.height;
    let top = total - place.bottom - place.height;
    let now = -scroll.offset().y;
    let to = now.min(top).max(top + place.height - seen).max(px(0.));
    scroll.set_offset(point(px(0.), -to));
}

impl Render for Messages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.all.is_empty() {
            return div().into_any_element();
        }
        let rem = window.rem_size();
        let margins = cx.theme().notification.margins.clone();
        let apart = self.apart(window, cx);
        let order = self.order(apart);
        let wide = width::TEXT
            .to_pixels(rem)
            .min(window.viewport_size().width - margins.left - margins.right);
        let (gap, peek) = (space::SM.to_pixels(rem), space::MD.to_pixels(rem));
        let known: Vec<Option<Pixels>> = {
            let heights = self.heights.borrow();
            order.iter().map(|i| heights.get(&self.all[*i].id).copied()).collect()
        };
        let heights: Vec<Pixels> = known.iter().map(|h| h.unwrap_or(px(0.))).collect();
        let (places, total) = lay(&heights, apart, gap, peek);
        let room = room(self, window, cx);
        let scrolls = apart && total > room;
        // While they come and go the pile already has the height it will have, or the scroll place would jump.
        let mut cards: Vec<AnyElement> = vec![];
        for ((i, place), known) in order.iter().zip(places).zip(known) {
            cards.push(self.render_card(*i, place, known.is_some(), wide, window, cx));
        }
        let pile = div().relative().w(wide).h(total).flex_none().children(cards);
        let more = (self.count() >= MANY).then(|| self.render_more(window, cx));
        let list = v_flex()
            .id("notices")
            .test_support()
            .key_context("Messages")
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label("Messages")
            .absolute()
            .right(margins.right)
            .bottom(margins.bottom)
            .w(wide)
            .items_end()
            .gap(space::SM)
            // What lies below them hears neither clicks nor the pointer.
            .occlude()
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if !over {
                    this.over = false;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &CloseMessage, window, cx| this.close_focused(window, cx)))
            .on_action(cx.listener(|this, _: &MessageAbove, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &MessageBelow, window, cx| this.step(false, window, cx)))
            .children(more)
            .child(
                div()
                    .id("notice-pile")
                    .w_full()
                    // Not the count above it, which would move away from the pointer.
                    .on_hover(cx.listener(|this, over: &bool, _, cx| {
                        if *over {
                            this.over = true;
                            cx.notify();
                        }
                    }))
                    .when(scrolls, |list| {
                        list.h(room).overflow_y_scroll().track_scroll(&self.scroll)
                    })
                    .when(!apart, |deck| {
                        deck.on_click(cx.listener(|this, _, _, cx| {
                            this.open = true;
                            cx.notify();
                        }))
                    })
                    .child(pile),
            );
        // Above a question: a failure may be about what was just confirmed. Below a menu, which opens
        // where it was asked for and has to be clicked now.
        let layer = if window.has_active_dialog(cx) {
            gpui_kit::base::TOP_PRIORITY
        } else {
            0
        };
        deferred(div().absolute().inset_0().child(list))
            .with_priority(layer)
            .into_any_element()
    }
}

impl Messages {
    fn render_more(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        // The pointer opens them only for as long as it is there, so that is no state to undo.
        let open = self.open || self.focus.contains_focused(window, cx);
        let (count, failures) = (self.count(), self.failures());
        let (text, bad) = match open {
            true => ("Stack them".to_string(), None),
            false if failures == 0 => (format!("{count} messages"), None),
            false => (format!("{count} messages,"), Some(format!("{failures} failed"))),
        };
        let spoken = match &bad {
            Some(bad) => format!("{text} {bad}"),
            None => text.clone(),
        };
        let button = Button::new("notice-more")
            .fitted()
            .outline()
            .track_focus(&self.more)
            .accessibility_label(spoken)
            .aria_expanded(open)
            .child(
                h_flex()
                    .gap(space::XS)
                    .child(text)
                    .children(bad.map(|bad| div().text_color(Tone::Danger.text(cx)).child(bad))),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open = !open;
                if open {
                    this.over = false;
                    if this.focus.contains_focused(window, cx) {
                        this.leave(window, cx);
                    }
                }
                cx.notify();
            }));
        let theme = cx.theme();
        div()
            .rounded(theme.radius)
            .bg(theme.popover)
            .shadow_md()
            .child(button)
            .into_any_element()
    }

    fn render_card(
        &self,
        message: usize,
        place: Place,
        measured: bool,
        wide: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = &self.all[message];
        let id = m.id;
        let key = |what: &'static str| (ElementId::NamedInteger("message".into(), id), what);
        let (moves, fades) = (Spring::new(MOVE).with_epsilon(0.1), Spring::new(FADE));
        // It rises from a little below, once its height is known.
        let start = if measured {
            px(0.)
        } else {
            space::LG.to_pixels(window.rem_size())
        };
        let bottom = spring(key("bottom"), place.bottom - start, moves, window, cx);
        let seen = measured && place.shown && !m.gone();
        let opacity = spring(key("seen"), if seen { 1. } else { 0. }, fades, window, cx);
        // Narrower the deeper it lies.
        let inset = spring(key("inset"), wide * (0.025 * place.depth as f32), moves, window, cx);
        let high = measured.then(|| spring(key("high"), place.height, moves, window, cx));
        let heights = self.heights.clone();
        let reachable = place.shown && place.depth == 0 && !m.gone();
        let content = render_content(m, reachable, cx).w(wide - px(2.));
        let theme = cx.theme();
        div()
            .id(("message", id))
            .track_focus(&m.card)
            .absolute()
            .bottom(bottom)
            .left(inset)
            .right(inset)
            .when_some(high, |card, high| card.h(high))
            .overflow_hidden()
            .opacity(opacity)
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_lg()
            .child(content.on_prepaint(move |bounds, window, _| {
                let high = bounds.size.height + px(2.);
                if heights.borrow_mut().insert(id, high) != Some(high) {
                    window.refresh();
                }
            }))
            .into_any_element()
    }
}

/// A card under others is only an edge: nothing in it can be reached or read out.
fn render_content(m: &Message, reachable: bool, cx: &mut Context<Messages>) -> gpui_kit::Div {
    let id = m.id;
    let action = m.action.clone();
    let has_action = action.is_some();
    let close = Button::new("notice-close")
        .ghost()
        .xsmall()
        .icon(IconName::X)
        .accessibility_label("Close the message")
        .tooltip_with_action("Close", &CloseMessage, Some("Messages"))
        .when(!has_action, |b| b.track_focus(&m.button))
        .on_click(cx.listener(move |this, _, window, cx| this.close(id, window, cx)));
    let messages = cx.entity();
    let action = action.map(|(label, run)| {
        h_flex().pt(space::XS).child(
            Button::new("notice-action")
                .fitted()
                .outline()
                .label(label)
                .track_focus(&m.button)
                .on_click(move |_, window, cx| {
                    // Closed first: what it does may ask a question, which then has the keyboard.
                    messages.update(cx, |this, cx| this.close(id, window, cx));
                    run(window, cx);
                }),
        )
    });
    let icon = m.tone.icon().map(|icon| Icon::new(icon).text_color(m.tone.text(cx)));
    let times = (m.times > 1).then(|| badge(Tone::Quiet, format!("{} times", m.times), cx));
    let text = v_flex()
        .flex_1()
        .min_w_0()
        .gap(space::XS)
        .child(div().text_body().child(m.text.clone()))
        .children(times.map(|t| h_flex().child(t)))
        .children(action);
    let row = h_flex()
        .id("notice")
        .w_full()
        .items_start()
        .gap(space::SM)
        .p(space::MD)
        .child(h_flex().h(height::LINE).flex_none().children(icon))
        .child(text)
        .child(h_flex().h(height::LINE).flex_none().child(close));
    // How long it stays. What stays until it is closed has no bar.
    let bar = m.left.filter(|_| reachable).map(|left| {
        div()
            .id(crate::ui::id(format!("notice-left-{id}")))
            .test_support()
            .h(space::XXS)
            .w(relative(left.as_secs_f32() / READ.as_secs_f32()))
            .bg(roles(cx).quiet)
    });
    div()
        .when(!reachable, |c| c.invisible())
        .child(match reachable {
            true => row
                .test_support()
                .role(Role::Alert)
                .aria_label(m.spoken())
                .into_any_element(),
            false => row.into_any_element(),
        })
        .children(bar)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHTS: [Pixels; 4] = [px(80.), px(40.), px(60.), px(50.)];

    #[test]
    fn cards_that_stand_apart_keep_their_height_and_a_gap() {
        let (places, total) = lay(&HEIGHTS, true, px(8.), px(12.));
        let bottoms: Vec<_> = places.iter().map(|p| p.bottom).collect();
        assert_eq!(bottoms, [px(174.), px(126.), px(58.), px(0.)]);
        assert!(places.iter().zip(HEIGHTS).all(|(p, h)| p.height == h && p.shown));
        assert_eq!(total, px(254.));
    }

    #[test]
    fn a_deck_shows_the_front_card_and_two_edges() {
        let (places, total) = lay(&HEIGHTS, false, px(8.), px(12.));
        assert!(
            places.iter().all(|p| p.height == px(50.)),
            "no card is higher than the front one"
        );
        let bottoms: Vec<_> = places.iter().map(|p| p.bottom).collect();
        assert_eq!(bottoms, [px(24.), px(24.), px(12.), px(0.)]);
        assert_eq!(
            places.iter().map(|p| p.shown).collect::<Vec<_>>(),
            [false, true, true, true]
        );
        assert_eq!(total, px(74.));
        assert_eq!(lay(&[], false, px(8.), px(12.)), (vec![], px(0.)));
    }
}
