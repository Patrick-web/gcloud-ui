//! The pictures of a lesson: a person, a bucket with a file, a gate, a key and a bunch of keys,
//! and the stage where they stand. Each reads as a still, and says in words what it shows.

use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::learn::Gate;
use cloud_core::learn::{Request, Scene};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, BorderStyle, Bounds, ElementId, Hsla, PathBuilder, Pixels, Rems,
    Role, SharedString, TestSupportExt as _, Window, canvas, div, ease_in_out, point, px, quad, relative, rems, size,
};
use std::time::Duration;

/// The room of the person and of the bucket, with their names. Both sides are as wide, so that the
/// gate stands in the middle.
const SIDE: Rems = rems(11.);
/// A figure.
const FIGURE_WIDE: Rems = rems(5.);
const FIGURE_HIGH: Rems = rems(5.5);
/// The room above the figures for the keys: the longest bunch has four.
const BUNCH: Rems = rems(11.5);
/// The request.
const DOT: Rems = rems(1.);
/// How far along the way the gate stops the request.
const AT_THE_GATE: f32 = 0.40;
const TRAVEL: Duration = Duration::from_millis(600);

/// What the figures are drawn on: a plain box of this many units, scaled to its place.
const UNITS: (f32, f32) = (80., 88.);
/// The line around a figure, in units.
const LINE: f32 = 1.5;

/// Draws in units.
struct Pen {
    bounds: Bounds<Pixels>,
    unit: f32,
    line: Hsla,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> gpui_kit::Point<Pixels> {
        self.bounds.origin + point(px(x * self.unit), px(y * self.unit))
    }

    /// A closed shape, filled and then outlined.
    fn shape(&self, fill: Hsla, window: &mut Window, draw: impl Fn(&Self, &mut PathBuilder)) {
        for (mut path, colour) in [
            (PathBuilder::fill(), fill),
            (PathBuilder::stroke(px(LINE * self.unit)), self.line),
        ] {
            draw(self, &mut path);
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
        }
    }

    /// An open line.
    fn stroke(&self, window: &mut Window, from: (f32, f32), to: (f32, f32)) {
        let mut path = PathBuilder::stroke(px(LINE * self.unit));
        path.move_to(self.at(from.0, from.1));
        path.line_to(self.at(to.0, to.1));
        if let Ok(path) = path.build() {
            window.paint_path(path, self.line);
        }
    }

    fn polygon(&self, fill: Hsla, window: &mut Window, corners: &[(f32, f32)]) {
        self.shape(fill, window, |pen, path| {
            for (i, (x, y)) in corners.iter().enumerate() {
                match i {
                    0 => path.move_to(pen.at(*x, *y)),
                    _ => path.line_to(pen.at(*x, *y)),
                }
            }
        });
    }
}

/// Outline, light fill and shaded fill.
#[derive(Clone, Copy)]
struct Inks {
    line: Hsla,
    light: Hsla,
    shade: Hsla,
}

fn inks(cx: &App) -> Inks {
    Inks {
        line: cx.theme().muted_foreground,
        light: roles(cx).card,
        shade: cx.theme().secondary,
    }
}

fn figure(cx: &App, paint: impl Fn(&Pen, Inks, &mut Window) + 'static) -> AnyElement {
    let inks = inks(cx);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let unit = f32::from(bounds.size.width) / UNITS.0;
            let pen = Pen {
                bounds,
                unit,
                line: inks.line,
            };
            paint(&pen, inks, window);
        },
    )
    .w(FIGURE_WIDE)
    .h(FIGURE_HIGH)
    .into_any_element()
}

/// The name of a figure, and what kind of thing it is.
fn named(drawing: impl IntoElement, name: SharedString, about: SharedString, cx: &App) -> AnyElement {
    v_flex()
        .w(SIDE)
        .flex_none()
        .items_center()
        .gap(space::XS)
        .child(drawing)
        .child(div().text_body().child(name))
        .child(
            div()
                .text_small()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(about),
        )
        .into_any_element()
}

pub fn person(name: impl Into<SharedString>, about: impl Into<SharedString>, cx: &App) -> AnyElement {
    let body = figure(cx, |pen, inks, window| {
        let head = Bounds::new(pen.at(24., 8.), size(px(32. * pen.unit), px(32. * pen.unit)));
        window.paint_quad(quad(
            head,
            head.size.width / 2.,
            inks.light,
            px(LINE * pen.unit),
            inks.line,
            BorderStyle::Solid,
        ));
        pen.shape(inks.shade, window, |pen, path| {
            path.move_to(pen.at(10., 84.));
            path.line_to(pen.at(10., 70.));
            path.cubic_bezier_to(pen.at(40., 46.), pen.at(10., 56.), pen.at(22., 46.));
            path.cubic_bezier_to(pen.at(70., 70.), pen.at(58., 46.), pen.at(70., 56.));
            path.line_to(pen.at(70., 84.));
        });
    });
    named(body, name.into(), about.into(), cx).into_any_element()
}

/// With one file in it.
pub fn bucket(name: impl Into<SharedString>, about: impl Into<SharedString>, cx: &App) -> AnyElement {
    let body = figure(cx, |pen, inks, window| {
        pen.polygon(
            inks.light,
            window,
            &[(27., 8.), (47., 8.), (57., 18.), (57., 50.), (27., 50.)],
        );
        pen.stroke(window, (47., 8.), (47., 18.));
        pen.stroke(window, (47., 18.), (57., 18.));
        pen.stroke(window, (33., 24.), (49., 24.));
        pen.stroke(window, (33., 32.), (49., 32.));
        // A pail: a wide rim, and a body that narrows.
        pen.polygon(inks.shade, window, &[(14., 50.), (66., 50.), (59., 86.), (21., 86.)]);
        pen.polygon(inks.shade, window, &[(8., 40.), (72., 40.), (72., 50.), (8., 50.)]);
    });
    named(body, name.into(), about.into(), cx).into_any_element()
}

/// Google Cloud, as the door between somebody and a thing. Shut, the door fills its frame. Open, it
/// has swung aside, and a mark above says whether that is good.
pub fn gate(state: Gate, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (icon, colour) = match state {
        Gate::Open => (IconName::Check, theme.success),
        Gate::TooWide => (IconName::TriangleAlert, theme.warning),
        Gate::Shut => (IconName::X, theme.danger),
        Gate::Unasked => (IconName::X, gpui_kit::transparent_black()),
    };
    let shut = matches!(state, Gate::Shut | Gate::Unasked);
    let door = figure(cx, move |pen, inks, window| {
        if shut {
            pen.polygon(inks.shade, window, &[(22., 24.), (58., 24.), (58., 86.), (22., 86.)]);
            pen.polygon(inks.line, window, &[(48., 54.), (52., 54.), (52., 58.), (48., 58.)]);
        } else {
            pen.stroke(window, (22., 24.), (58., 24.));
            pen.stroke(window, (58., 24.), (58., 86.));
            pen.polygon(inks.shade, window, &[(22., 24.), (33., 32.), (33., 80.), (22., 86.)]);
        }
    });
    let drawing = div().relative().child(door).child(
        h_flex()
            .absolute()
            .top_0()
            .w_full()
            .justify_center()
            .child(Icon::new(icon).size(space::XL).text_color(colour)),
    );
    named(drawing, "Google Cloud".into(), "checks every request".into(), cx)
}

/// One permission: a key with what it lets somebody do.
pub fn key(label: impl Into<SharedString>, held: bool, cx: &App) -> AnyElement {
    let colour = if held {
        roles(cx).accent
    } else {
        cx.theme().muted_foreground
    };
    h_flex()
        .gap(space::SM)
        .child(Icon::new(IconName::KeyRound).size(space::LG).text_color(colour))
        .child(div().text_body().child(label.into()))
        .into_any_element()
}

/// The empty place over somebody, where their role will stand.
fn no_role(who: &str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .px(space::MD)
        .py(space::LG)
        .border_2()
        .border_dashed()
        .border_color(theme.muted_foreground)
        .rounded(theme.radius_lg)
        .text_small()
        .text_color(theme.muted_foreground)
        .child(format!("Nothing given to {who} yet"))
}

/// Keys, and when they are a role, a frame with its name around them.
pub fn bunch(
    role: Option<&'static str>,
    keys: &'static [String],
    caption: &'static str,
    held: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let list = v_flex()
        .gap(space::XS)
        .children(keys.iter().map(|k| key(k.as_str(), held, cx)));
    let under = div()
        .text_small()
        .whitespace_nowrap()
        .text_color(theme.muted_foreground)
        .child(caption);
    let Some(role) = role else {
        return v_flex().items_center().gap(space::XS).child(list).child(under);
    };
    // A held role has its caption over it, so the line under it reaches the frame.
    let (over, under) = if held { (Some(under), None) } else { (None, Some(under)) };
    v_flex()
        .items_center()
        .gap(space::XS)
        .children(over)
        .child(
            v_flex()
                .px(space::LG)
                .py(space::SM)
                .gap(space::XS)
                .border_2()
                .border_color(theme.muted_foreground)
                .when(!held, |frame| frame.border_dashed())
                .rounded(theme.radius_lg)
                .child(div().text_heading().whitespace_nowrap().child(role))
                .child(list),
        )
        .children(under)
}

/// The person, the gate and the bucket in a row, with the keys above and the request on its way.
#[derive(IntoElement)]
pub struct Stage {
    id: &'static str,
    who: &'static str,
    scene: &'static Scene,
}

impl Stage {
    pub fn new(id: &'static str, who: &'static str, scene: &'static Scene) -> Self {
        Self { id, who, scene }
    }

    /// What stands over the figures: the role somebody has, the keys they lack, or an empty place.
    fn above(&self, cx: &App) -> AnyElement {
        let scene = self.scene;
        // As wide as the figure it stands over.
        let room = v_flex().w(SIDE).items_center();
        if scene.keys.is_empty() {
            return room.child(no_role(self.who, cx)).into_any_element();
        }
        room.child(bunch(
            scene.role.as_deref(),
            &scene.keys,
            &scene.caption,
            scene.given,
            cx,
        ))
        // A line down to whoever holds it.
        .when(scene.given, |room| {
            let line = cx.theme().muted_foreground;
            room.child(div().h(space::MD).border_l_2().border_color(line))
        })
        .into_any_element()
    }

    /// The dashed way from the person to the bucket, with the request on it.
    fn way(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let dot = self.scene.request.map(|request| {
            let (end, colour) = match request {
                Request::Stopped => (AT_THE_GATE, theme.danger),
                Request::Arrives => (1., theme.success),
            };
            // A new picture sends a new request.
            let journey = ElementId::Name(format!("{}-request-{}", self.id, self.scene.describe(self.who)).into());
            div()
                .absolute()
                .top(-(DOT * 0.5))
                .size(DOT)
                .rounded_full()
                .bg(colour)
                .with_animation(
                    journey,
                    Animation::new(TRAVEL).with_easing(ease_in_out),
                    move |dot, t| dot.left(relative(end * t)),
                )
        });
        div()
            .absolute()
            .left(SIDE * 0.75)
            .right(SIDE * 0.75)
            .top(FIGURE_HIGH * 0.6)
            .border_t_1()
            .border_dashed()
            .border_color(theme.muted_foreground)
            .children(dot)
    }
}

impl RenderOnce for Stage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let way = self.way(cx).into_any_element();
        v_flex()
            .id(self.id)
            .test_support()
            .role(Role::Image)
            .aria_label(self.scene.describe(self.who))
            .w_full()
            .gap(space::SM)
            .child(
                // As high without keys, so that the figures never move.
                v_flex()
                    .h(BUNCH)
                    .justify_end()
                    .map(|room| match self.scene.given || self.scene.keys.is_empty() {
                        true => room.items_start(),
                        false => room.items_center(),
                    })
                    .child(self.above(cx)),
            )
            .child(
                h_flex()
                    .relative()
                    .w_full()
                    .items_start()
                    .justify_between()
                    .child(way)
                    .child(person(self.who, "a person", cx))
                    .child(gate(self.scene.gate, cx))
                    .child(bucket(
                        self.scene.bucket.as_str(),
                        format!("a bucket holding {}", self.scene.file),
                        cx,
                    )),
            )
    }
}

/// How far somebody is: a dash for each step, and the count in words.
pub fn dashes(id: &'static str, step: usize, of: usize, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let said = format!("Step {} of {of}", step + 1);
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(said)
        .gap(space::SM)
        .child(h_flex().gap(space::XS).children((0..of).map(|i| {
            let colour = if i <= step { roles(cx).accent } else { theme.border };
            div().w(space::XL).h(space::XS).rounded_full().bg(colour)
        })))
        .child(
            div()
                .text_small()
                .text_color(theme.muted_foreground)
                .child(format!("{} of {of}", step + 1)),
        )
}

/// Where somebody is among the moves of a step: a dot for each, the one shown as a wide one.
pub fn moves(id: &'static str, at: usize, of: usize, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(format!("Move {} of {of}", at + 1))
        .gap(space::XS)
        .children((0..of).map(|i| {
            let dot = div().h(space::SM).rounded_full();
            match i.cmp(&at) {
                std::cmp::Ordering::Less => dot.w(space::SM).bg(roles(cx).accent),
                std::cmp::Ordering::Equal => dot.w(space::XL).bg(roles(cx).accent),
                std::cmp::Ordering::Greater => dot.w(space::SM).bg(theme.border),
            }
        }))
}

/// What follows a pick, as an icon, a word and a colour. A guess that was not right is neither: `None`.
pub fn verdict(id: &'static str, right: Option<bool>, text: &str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (icon, word, colour) = match right {
        Some(true) => (IconName::CircleCheck, "Right", theme.success),
        Some(false) => (IconName::CircleSlash, "Not this one", theme.danger),
        None => (IconName::Info, "Not quite", theme.muted_foreground),
    };
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(format!("{word}. {text}"))
        .items_start()
        .justify_center()
        .gap(space::SM)
        .text_body()
        .child(
            Icon::new(icon)
                .flex_none()
                .size(space::LG)
                .mt(space::XXS)
                .text_color(colour),
        )
        .child(div().text_color(colour).child(format!("{word}. {text}")))
}

/// The idea of a lesson as one row of a table: a heading over each part.
pub fn answer(id: &'static str, parts: &[(&'static str, &'static str)], cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let said: Vec<_> = parts.iter().map(|(head, value)| format!("{head}: {value}")).collect();
    let column = |i: usize| {
        let (head, value) = parts[i];
        v_flex()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .px(space::MD)
                    .py(space::SM)
                    .border_b_1()
                    .border_color(theme.border)
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(head),
            )
            .child(div().px(space::MD).py(space::SM).text_body().child(value))
    };
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Group)
        .aria_label(said.join(". "))
        .w_full()
        .items_start()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius_lg)
        .children((0..parts.len()).map(column))
}
