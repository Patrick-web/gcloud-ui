//! The diagram of a lesson: figures, zones, wires, messages and a table on a board that scales to its
//! place, with a speech bubble beside whoever speaks. It says in words what it shows.

use crate::ui::entrance::fade;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::learn::{
    BOARD, BUBBLE, COLUMNS, Item, MESSAGE, Mark, ROW, Rect, UNKNOWN, ZONE, describe, place_bubble, speaker_box, tail_to,
};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, Div, ElementId, Hsla, PathBuilder, Pixels, Point, Role,
    SharedString, TestSupportExt as _, Window, canvas, div, ease_in_out, point, px, relative, svg,
};
use std::time::Duration;

/// A message is on its way this long.
const TRAVEL: Duration = Duration::from_millis(1100);
/// Whoever a message is for takes colour as it arrives.
const ARRIVES: Duration = Duration::from_millis(900);
/// One word of a bubble after the other.
const WORD: Duration = Duration::from_millis(38);
/// The room for the words under or over something, in board units.
const WORDS: f32 = 170.;

fn across(x: f32) -> gpui_kit::DefiniteLength {
    relative(x / BOARD.0)
}

fn down(y: f32) -> gpui_kit::DefiniteLength {
    relative(y / BOARD.1)
}

/// A part with a place on the board.
fn placed(x: f32, y: f32, w: f32) -> Div {
    div().absolute().left(across(x)).top(down(y)).w(across(w))
}

/// A part with a place and a size.
fn boxed(r: Rect) -> Div {
    placed(r.x, r.y, r.w).h(down(r.h))
}

fn drawing(name: &str, colour: Hsla) -> impl IntoElement + use<> {
    svg()
        .path(SharedString::from(format!("icons/learn-{name}.svg")))
        .absolute()
        .size_full()
        .text_color(colour)
}

/// What a sentence is said by.
pub struct Bubble {
    /// The figure or zone it stands beside.
    pub by: String,
    /// The name over the words.
    pub name: String,
    pub say: &'static str,
}

#[derive(IntoElement)]
pub struct Board {
    id: &'static str,
    items: Vec<&'static Item>,
    /// Who has colour, and whether only once the message reaches them.
    lit: Vec<(String, bool)>,
    bubble: Option<Bubble>,
    /// Another move, and another playing of it, starts the movements again.
    turn: String,
}

impl Board {
    pub fn new(id: &'static str, items: Vec<&'static Item>) -> Self {
        Self {
            id,
            items,
            lit: vec![],
            bubble: None,
            turn: String::new(),
        }
    }

    pub fn lit(mut self, lit: Vec<(String, bool)>) -> Self {
        self.lit = lit;
        self
    }

    pub fn says(mut self, bubble: Option<Bubble>) -> Self {
        self.bubble = bubble;
        self
    }

    pub fn turn(mut self, turn: impl Into<String>) -> Self {
        self.turn = turn.into();
        self
    }

    fn key(&self, what: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("{}-{what}", self.id).into())
    }

    /// A picture that is grey, with its colour coming in over it when its owner takes part.
    fn tinted(&self, id: &str, icon: &str, cx: &App) -> Vec<AnyElement> {
        let mut layers = vec![drawing(icon, cx.theme().muted_foreground).into_any_element()];
        if let Some((_, late)) = self.lit.iter().find(|(x, _)| x == id) {
            let waits = if *late { ARRIVES } else { Duration::ZERO };
            let over = div().absolute().size_full().child(drawing(icon, roles(cx).accent));
            layers.push(fade(self.key(format_args!("lit-{id}-{}", self.turn)), waits, over));
        }
        layers
    }

    /// Fades in when it is new to the picture.
    fn arrive(&self, what: impl std::fmt::Display, part: Div) -> AnyElement {
        fade(self.key(what), Duration::ZERO, part)
    }

    fn part(&self, item: &'static Item, cx: &App) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let centred = |x: f32, y: f32, w: f32| placed(x - w / 2., y, w).flex().flex_col().items_center();
        match item {
            Item::Wire { .. } => vec![],
            Item::Figure {
                id,
                icon,
                at,
                size,
                name,
                sub,
                off,
            } => {
                let picture = boxed(Rect::around(*at, *size, *size)).children(self.tinted(id, icon, cx));
                let words = centred(at.0, at.1 + size / 2. + 2., WORDS)
                    .child(div().text_body().text_center().child(SharedString::from(name.as_str())))
                    .when(!sub.is_empty(), |w| {
                        w.child(
                            div()
                                .text_small()
                                .text_center()
                                .text_color(muted)
                                .child(SharedString::from(sub.as_str())),
                        )
                    });
                vec![
                    self.arrive(format_args!("{id}-{off}"), picture),
                    self.arrive(format_args!("{id}-{name}-words"), words),
                ]
            }
            Item::Zone {
                id,
                at,
                name,
                sub,
                off,
                done,
            } => {
                let lit = self.lit.iter().any(|(x, _)| x == id);
                let edge = match (*off, lit) {
                    (true, _) => theme.danger,
                    (false, true) => roles(cx).accent,
                    (false, false) => theme.border,
                };
                let sign = |icon: &str, colour| {
                    div()
                        .relative()
                        .flex_none()
                        .size(space::XL)
                        .child(drawing(icon, colour))
                };
                let zone = boxed(Rect {
                    x: at.0,
                    y: at.1,
                    w: ZONE.0,
                    h: ZONE.1,
                })
                .flex()
                .items_center()
                .gap(space::MD)
                .px(space::MD)
                .border_1()
                .border_color(edge)
                .when(*off, |z| z.border_dashed())
                .rounded(theme.radius_lg)
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .w(relative(0.22))
                        .h(relative(0.55))
                        .children(self.tinted(id, "database", cx)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_body().child(SharedString::from(name.as_str())))
                        .child(
                            div()
                                .text_small()
                                .text_color(muted)
                                .child(SharedString::from(sub.as_str())),
                        ),
                )
                .when(*off, |z| z.child(sign("off", theme.danger)))
                .when(*done, |z| z.child(sign("done", theme.success)));
                vec![self.arrive(format_args!("{id}-{off}-{done}"), zone)]
            }
            Item::Message { icon, from, to, text } => {
                let (from, to) = (*from, *to);
                let holder = centred(from.0, from.1 - MESSAGE / 2., WORDS)
                    .child(
                        div()
                            .relative()
                            .w(relative(MESSAGE / WORDS))
                            .h(space::XL)
                            .child(drawing(icon, roles(cx).accent)),
                    )
                    .child(
                        div()
                            .text_small()
                            .whitespace_nowrap()
                            .child(SharedString::from(text.as_str())),
                    );
                let travels = holder.with_animation(
                    self.key(format_args!("message-{text}-{}-{}", to.0, self.turn)),
                    Animation::new(TRAVEL).with_easing(ease_in_out),
                    move |el, t| {
                        el.left(across(from.0 + (to.0 - from.0) * t - WORDS / 2.))
                            .top(down(from.1 + (to.1 - from.1) * t - MESSAGE / 2.))
                    },
                );
                vec![travels.into_any_element()]
            }
            Item::Note { at, text } => {
                let note = centred(at.0, at.1 - 17., WORDS * 1.4).child(
                    div()
                        .px(space::MD)
                        .py(space::XS)
                        .border_1()
                        .border_color(theme.border)
                        .rounded(theme.radius_lg)
                        .bg(roles(cx).card)
                        .text_body()
                        .whitespace_nowrap()
                        .child(SharedString::from(text.as_str())),
                );
                vec![self.arrive(format_args!("note-{text}-{}", self.turn), note)]
            }
            Item::Unknown { at, text } => {
                let hole = boxed(Rect {
                    x: at.0,
                    y: at.1,
                    w: UNKNOWN.0,
                    h: UNKNOWN.1,
                })
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_dashed()
                .border_color(muted)
                .rounded(theme.radius_lg)
                .text_title()
                .text_color(muted)
                .child("?");
                let words = centred(at.0 + UNKNOWN.0 / 2., at.1 + UNKNOWN.1 + 8., WORDS * 1.2).child(
                    div()
                        .text_small()
                        .whitespace_nowrap()
                        .text_color(muted)
                        .child(SharedString::from(text.as_str())),
                );
                vec![self.arrive("unknown", hole), self.arrive("unknown-words", words)]
            }
            Item::Table { at, head, rows, hits } => {
                let wide: f32 = COLUMNS.iter().sum();
                let line = |cells: &'static [String; 3], quiet: bool, picked: bool| {
                    h_flex()
                        .flex_1()
                        .w_full()
                        .border_t_1()
                        .border_color(theme.border)
                        .when(quiet, |r| r.text_color(muted))
                        .when(picked, |r| r.bg(roles(cx).accent.opacity(0.18)))
                        .children(cells.iter().zip(COLUMNS).map(|(cell, w)| {
                            div()
                                .w(relative(w / wide))
                                .px(space::SM)
                                .text_small()
                                .child(SharedString::from(cell.as_str()))
                        }))
                };
                let table = boxed(Rect {
                    x: at.0,
                    y: at.1,
                    w: wide,
                    h: ROW * (rows.len() + 1) as f32,
                })
                .flex()
                .flex_col()
                .border_1()
                .border_color(theme.border)
                .child(line(head, true, false))
                .children(
                    rows.iter()
                        .enumerate()
                        .map(|(i, row)| line(row, false, hits.contains(&i))),
                );
                vec![self.arrive(format_args!("table-{}-{hits:?}", rows.len()), table)]
            }
            Item::Mark { icon, at, size } => {
                let (name, colour) = match icon {
                    Mark::Off => ("off", theme.danger),
                    Mark::Done => ("done", theme.success),
                };
                let mark = boxed(Rect::around(*at, *size, *size)).child(drawing(name, colour));
                vec![self.arrive(format_args!("mark-{name}-{}", at.0), mark)]
            }
        }
    }

    /// The dashed wires, and the tail that points from the bubble to whoever speaks.
    fn lines(&self, tail: Option<(Rect, (Rect, bool))>, cx: &App) -> impl IntoElement + use<> {
        let wires: Vec<_> = self
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Wire { from, to } => Some((*from, *to)),
                _ => None,
            })
            .collect();
        let (wire, edge, ground) = (cx.theme().muted_foreground, cx.theme().muted_foreground, roles(cx).card);
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                let at = |(x, y): (f32, f32)| -> Point<Pixels> {
                    bounds.origin + point(bounds.size.width * (x / BOARD.0), bounds.size.height * (y / BOARD.1))
                };
                for (from, to) in &wires {
                    let mut path = PathBuilder::stroke(px(1.5)).dash_array(&[px(4.), px(5.)]);
                    path.move_to(at(*from));
                    path.line_to(at(*to));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, wire);
                    }
                }
                let Some((bubble, way)) = tail else { return };
                let [from, tip, to] = tail_of(bubble, way);
                for (mut path, colour) in [(PathBuilder::fill(), ground), (PathBuilder::stroke(px(1.)), edge)] {
                    path.move_to(at(from));
                    path.line_to(at(tip));
                    path.line_to(at(to));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, colour);
                    }
                }
            },
        )
        .absolute()
        .size_full()
    }

    fn bubble(&self, bubble: &Bubble, place: Rect, speaker: Option<Rect>, cx: &App) -> AnyElement {
        let theme = cx.theme();
        // Held by the edge that is nearest the speaker, so that the words grow away from them.
        let above = speaker.is_none_or(|s| place.y < s.y);
        let turn = format!("{}-{}", self.turn, bubble.say);
        let words = bubble.say.split(' ').enumerate().map(|(i, word)| {
            fade(
                self.key(format_args!("word-{i}-{turn}")),
                WORD * i as u32,
                div().child(word),
            )
        });
        let card = placed(place.x, 0., BUBBLE)
            .map(|b| match above {
                true => b.top_auto().bottom(down(BOARD.1 - place.y - place.h)),
                false => b.top(down(place.y)),
            })
            .flex()
            .flex_col()
            .px(space::MD)
            .py(space::SM)
            .border_1()
            .border_color(theme.muted_foreground)
            .rounded(theme.radius_lg)
            .bg(roles(cx).card)
            .child(
                div()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(SharedString::from(bubble.name.clone())),
            )
            .child(h_flex().flex_wrap().gap_x(space::XS).text_body().children(words));
        fade(self.key(format_args!("bubble-{turn}")), Duration::ZERO, card)
    }
}

/// A place on the board.
type Spot = (f32, f32);

/// The two ends of the tail on the edge of the bubble, and its tip towards the speaker.
fn tail_of(bubble: Rect, (gap, upright): (Rect, bool)) -> [Spot; 3] {
    const HALF: f32 = 8.;
    const LONG: f32 = 14.;
    let along =
        |v: f32, size: f32, from: f32, across: f32| (v + size / 2.).clamp(from + HALF * 2., from + across - HALF * 2.);
    if upright {
        let x = along(gap.x, gap.w, bubble.x, bubble.w);
        let (y, way) = match bubble.y < gap.y {
            true => (bubble.y + bubble.h - 1., 1.),
            false => (bubble.y + 1., -1.),
        };
        [(x - HALF, y), (x, y + way * LONG), (x + HALF, y)]
    } else {
        let y = along(gap.y, gap.h, bubble.y, bubble.h);
        let (x, way) = match bubble.x < gap.x {
            true => (bubble.x + bubble.w - 1., 1.),
            false => (bubble.x + 1., -1.),
        };
        [(x, y - HALF), (x + way * LONG, y), (x, y + HALF)]
    }
}

impl RenderOnce for Board {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let spoken = self.bubble.as_ref().map(|b| {
            let place = place_bubble(&self.items, &b.by, b.say);
            (place, speaker_box(&self.items, &b.by).map(|(r, _)| r))
        });
        let tail = self
            .bubble
            .as_ref()
            .zip(spoken)
            .and_then(|(b, (place, _))| Some((place, tail_to(&self.items, place, &b.by)?)));
        let parts: Vec<_> = self.items.iter().flat_map(|item| self.part(item, cx)).collect();
        let said = describe(&self.items);
        let bubble = self.bubble.as_ref().zip(spoken).map(|(b, (place, speaker))| {
            div()
                .id("learn-say")
                .test_support()
                .role(Role::Status)
                .aria_label(format!("{}: {}", b.name, b.say))
                .absolute()
                .size_full()
                .child(self.bubble(b, place, speaker, cx))
        });
        // Which movement is on show: the tests can't see it move, but they can see it start again.
        let turn = div()
            .id(crate::ui::id(format!("{}-turn-{}", self.id, self.turn)))
            .test_support()
            .absolute();
        let mut picture = div()
            .id(self.id)
            .test_support()
            .role(Role::Image)
            .aria_label(said)
            .relative()
            .w_full()
            .child(self.lines(tail, cx))
            .children(parts)
            .children(bubble)
            .child(turn);
        picture.style().aspect_ratio = Some(BOARD.0 / BOARD.1);
        picture
    }
}
