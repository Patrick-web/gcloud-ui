//! The details of one thing: a head with its name, and a line for each of its fields.

use crate::ui::cards;
use crate::ui::controls::{Tone, line_icon};
use crate::ui::roles::roles;
use crate::ui::row::{RowStates as _, SQUARE, fold_icon};
use crate::ui::text::{breaking, marked};
use crate::ui::tokens::{TextStyle as _, height, space};
use cloud_core::explain;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Role, SharedString, Stateful, TestSupportExt as _, Window, div, relative};

/// The name of what is shown, and buttons that keep their place when the name is long.
#[derive(IntoElement)]
pub struct Head {
    id: SharedString,
    name: SharedString,
    shown: Option<SharedString>,
    icon: Option<IconName>,
    buttons: Vec<AnyElement>,
}

impl Head {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            shown: None,
            icon: None,
            buttons: vec![],
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The name cut in its middle, for names that differ at their ends. The whole name is still spoken.
    pub fn shown(mut self, shown: impl Into<SharedString>) -> Self {
        self.shown = Some(shown.into());
        self
    }

    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.buttons.push(button.into_any_element());
        self
    }
}

impl RenderOnce for Head {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = roles(cx).quiet;
        h_flex()
            .h(height::toolbar())
            .w_full()
            .flex_none()
            .pl(space::MD)
            .pr(space::SM)
            .gap(space::XS)
            .border_b_1()
            .border_color(cx.theme().border)
            .children(
                self.icon
                    .map(|i| Icon::new(i).small().flex_none().mr(space::XS).text_color(quiet)),
            )
            .child(
                div()
                    .id(self.id)
                    .test_support()
                    .role(Role::Heading)
                    .aria_label(self.name.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_heading()
                    .child(self.shown.unwrap_or(self.name)),
            )
            .children(self.buttons)
    }
}

/// Between two groups of fields. For nested data the name is its whole path.
pub fn group(id: impl Into<SharedString>, name: impl Into<SharedString>, cx: &App) -> ObservedElement<Stateful<Div>> {
    let name: SharedString = name.into();
    let help = cloud_core::explain::of(&name);
    div()
        .id(id.into())
        .test_support()
        .role(Role::Heading)
        .aria_label(name.clone())
        .px(space::MD)
        .pt(space::XXL)
        .pb(space::SM)
        .border_b_1()
        .border_color(cx.theme().input)
        .text_heading()
        .when_some(help, |heading, help| {
            heading.aria_description(help).tooltip(super::tip(help))
        })
        .child(name)
}

/// What a field holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// The column has nothing. Not the same as a text without letters.
    Null,
    Empty,
    Text(SharedString),
    /// A part of a tree, SQL or an address.
    Code(SharedString),
}

impl Value {
    pub fn text(text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        match text.is_empty() {
            true => Value::Empty,
            false => Value::Text(text),
        }
    }

    pub fn words(&self) -> SharedString {
        match self {
            Value::Null => "NULL".into(),
            Value::Empty => "empty text".into(),
            Value::Text(t) | Value::Code(t) => t.clone(),
        }
    }

    pub fn draw(&self, cx: &App) -> Div {
        self.draw_marked("", &[], cx)
    }

    /// The same with these words marked, such as those of a search.
    pub fn draw_marked(&self, id: &str, marks: &[SharedString], cx: &App) -> Div {
        let quiet = roles(cx).quiet;
        div()
            .w_full()
            .min_w_0()
            .map(|v| match self {
                Value::Null | Value::Empty => v.text_color(quiet),
                Value::Text(_) => v,
                Value::Code(_) => v.text_code(cx).line_height(height::LINE),
            })
            .map(|v| match marks.is_empty() {
                true => v.child(breaking(&self.words())),
                false => v.child(marked(format!("mark-{id}"), breaking(&self.words()), marks, cx)),
            })
    }
}

/// A name on the left with its type below it, a value on the right, and a thin line under both.
pub struct Field {
    id: SharedString,
    role: Role,
    spoken: Option<SharedString>,
    name: SharedString,
    kind: Option<SharedString>,
    value: Value,
    note: Option<AnyElement>,
    tip: Option<SharedString>,
    /// What the name means: on pointing at it, and for a screen reader.
    help: Option<SharedString>,
    tone: Tone,
    sign: Option<IconName>,
    end: Option<AnyElement>,
    way: Option<AnyElement>,
    /// For something with parts: whether they are shown.
    open: Option<bool>,
    depth: usize,
    chosen: bool,
    keyboard: bool,
    wide: bool,
    /// Whether Tab stops at its "?".
    stops: bool,
    marks: Vec<SharedString>,
}

const DEEPEST: usize = 8;

impl Field {
    /// For a line of a list with a cursor: whether it is the one under it.
    pub fn stops(mut self, stops: bool) -> Self {
        self.stops = stops;
        self
    }

    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>, value: Value) -> Self {
        Self {
            id: id.into(),
            role: Role::ListItem,
            spoken: None,
            name: name.into(),
            kind: None,
            value,
            note: None,
            tip: None,
            help: None,
            stops: true,
            tone: Tone::Quiet,
            sign: None,
            end: None,
            way: None,
            open: None,
            depth: 0,
            chosen: false,
            keyboard: false,
            wide: false,
            marks: vec![],
        }
    }

    /// For a text of several lines: the name stands above it, and it has all the width.
    /// Words to mark in the value.
    pub fn marks(mut self, marks: Vec<SharedString>) -> Self {
        self.marks = marks;
        self
    }

    pub fn wide(mut self, wide: bool) -> Self {
        self.wide = wide;
        self
    }

    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// When there is more to say than the name and the value.
    pub fn spoken(mut self, spoken: impl Into<SharedString>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }

    /// The value to its last digit, when the pointer rests on it.
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// A line below the value.
    pub fn note(mut self, note: impl IntoElement) -> Self {
        self.note = Some(note.into_any_element());
        self
    }

    /// The value is something to watch out for. It gets an icon as well.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// This sign instead of the tone's own.
    pub fn sign(mut self, sign: IconName) -> Self {
        self.sign = Some(sign);
        self
    }

    /// A button for this field, at the far end. It shows under the pointer and on the chosen line.
    pub fn end(mut self, end: impl IntoElement) -> Self {
        self.end = Some(end.into_any_element());
        self
    }

    /// A button that leads somewhere, after all else. It always shows, so that one knows of it.
    pub fn way(mut self, way: impl IntoElement) -> Self {
        self.way = Some(way.into_any_element());
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn keyboard(mut self, keyboard: bool) -> Self {
        self.keyboard = keyboard;
        self
    }

    pub fn draw(self, cx: &App) -> ObservedElement<Stateful<Div>> {
        let quiet = roles(cx).quiet;
        let spoken = self
            .spoken
            .unwrap_or_else(|| format!("{}: {}", self.name, self.value.words()).into());
        let (group, quiet_end) = (self.id.clone(), !(self.chosen || self.keyboard));

        let ink = (self.tone != Tone::Quiet).then(|| self.tone.text(cx));
        // Parts keep the room of the arrow free, so that they start to the right of what holds them.
        let arrow = (self.open.is_some() || self.depth > 0).then(|| {
            div()
                .w(space::LG)
                .flex_none()
                .children(self.open.map(|open| line_icon(fold_icon(open)).text_color(quiet)))
        });
        let explained = explain::card("field", &self.name)
            .map(|card| cards::keyed(card, Some(self.value.words().to_string().into()), self.stops, cx));
        let name = h_flex()
            .flex_none()
            .items_start()
            .gap(space::XS)
            .pl(space::LG * self.depth.min(DEEPEST) as f32)
            .map(|name| match self.wide {
                true => name.flex_1().min_w_0().text_small().text_color(quiet),
                false => name.w(relative(0.38)).text_color(quiet),
            })
            .children(arrow)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id(crate::ui::id(format!("{}-name", self.id)))
                            .test_support()
                            .role(Role::Label)
                            .aria_label(self.name.clone())
                            .w_full()
                            .when_some(self.help, |name, help| {
                                name.aria_description(help.clone()).tooltip(super::tip(help))
                            })
                            .child(breaking(&self.name)),
                    )
                    .children(
                        self.kind
                            .map(|k| div().w_full().truncate().text_small().text_color(quiet).child(k)),
                    ),
            );
        let value = h_flex()
            .id(crate::ui::id(format!("{}-value", self.id)))
            .test_support()
            .min_w_0()
            .items_start()
            .gap(space::XS)
            .map(|v| match self.wide {
                true => v.w_full(),
                false => v.flex_1(),
            })
            .when_some(ink, |v, ink| v.text_color(ink))
            .when_some(self.tip, |v, tip| v.tooltip(super::tip(tip)))
            .children(ink.and(self.sign.or(self.tone.icon())).map(line_icon))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0() // What is folded shows only how it starts.
                    .child(
                        self.value
                            .draw_marked(&self.id, &self.marks, cx)
                            .when(self.open == Some(false), |v| v.truncate()),
                    )
                    .children(self.note.map(|n| div().text_small().text_color(quiet).child(n))),
            );
        let end = h_flex()
            .flex_none()
            .gap(space::XS)
            .children(self.end.map(|end| {
                div()
                    .when(quiet_end, |d| d.invisible().group_hover(group.clone(), |s| s.visible()))
                    .child(end)
            }))
            .children(self.way)
            // Last, so that Enter on a line goes to what can be done with it first.
            .children(explained);
        let row = h_flex()
            .id(self.id)
            .group(group)
            .test_support()
            .role(self.role)
            .aria_label(spoken)
            .aria_selected(self.chosen)
            .when_some(self.open, |row, open| row.aria_expanded(open))
            .w_full()
            .flex_none()
            .items_start()
            .px(space::MD)
            .py(space::line_pad(space::SM))
            .gap(space::MD)
            .border_b_1()
            .border_color(cx.theme().border)
            .text_body()
            .row_states(self.chosen, self.keyboard, SQUARE, cx);
        match self.wide {
            true => row
                .flex_col()
                .gap(space::XS)
                .child(h_flex().w_full().items_start().child(name).child(end))
                .child(value),
            false => row.child(name).child(value).child(end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_and_no_letters_are_told_apart() {
        assert_eq!(Value::text(""), Value::Empty);
        assert_ne!(Value::Null.words(), Value::Empty.words());
        // Somebody may have written the word itself.
        assert_ne!(Value::text("NULL"), Value::Null);
    }
}
