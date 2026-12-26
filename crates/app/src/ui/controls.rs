//! Small controls that look the same everywhere. Each gives back the toolkit's own element, so a
//! caller goes on with it as usual: `icon_button(…).tooltip(…).on_click(…)`.

use crate::ui::Handler;
use crate::ui::roles::roles;
use crate::ui::tokens::{height, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Entity, Hsla, Rems, SharedString, TestSupportExt as _, Window, div};
use std::rc::Rc;

/// How serious something is. It never stands alone: a word or an icon always says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Quiet,
    Good,
    /// Still going on.
    Busy,
    Warning,
    /// Production, and what cannot be undone.
    Danger,
}

impl Tone {
    pub fn text(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Tone::Quiet => theme.muted_foreground,
            Tone::Good => theme.success,
            Tone::Busy => theme.info,
            Tone::Warning => theme.warning,
            Tone::Danger => theme.danger,
        }
    }

    /// Behind a text of this tone.
    pub fn soft(self, cx: &App) -> Hsla {
        match self {
            Tone::Quiet | Tone::Good | Tone::Busy => cx.theme().muted,
            Tone::Warning => roles(cx).warning_soft,
            Tone::Danger => roles(cx).danger_soft,
        }
    }

    /// Around it.
    pub fn line(self, cx: &App) -> Hsla {
        match self {
            Tone::Quiet | Tone::Good | Tone::Busy => cx.theme().border,
            Tone::Warning => roles(cx).warning_line,
            Tone::Danger => roles(cx).danger_line,
        }
    }

    /// Nothing special has no icon.
    pub fn icon(self) -> Option<IconName> {
        match self {
            Tone::Quiet => None,
            Tone::Good => Some(IconName::CircleCheck),
            Tone::Busy => Some(IconName::Hourglass),
            Tone::Warning | Tone::Danger => Some(IconName::TriangleAlert),
        }
    }
}

/// One or two words about a thing, beside its name.
pub fn badge(tone: Tone, text: impl Into<SharedString>, cx: &App) -> Tag {
    let (fill, ink, line) = match tone {
        // Production has to be seen from the corner of the eye, so it alone is filled.
        Tone::Danger => (roles(cx).danger_fill, roles(cx).on_danger_fill, roles(cx).danger_fill),
        _ => (tone.soft(cx), tone.text(cx), tone.line(cx)),
    };
    Tag::custom(fill, ink, line).small().child(text.into())
}

/// The mark of a production project, the same wherever its name stands.
pub fn production(cx: &App) -> Tag {
    badge(Tone::Danger, "PRODUCTION", cx)
}

/// A button without a word on it. `name` is spoken, and shown when the pointer rests on it.
pub fn icon_button(id: impl Into<gpui_kit::ElementId>, icon: IconName, name: impl Into<SharedString>) -> Button {
    let name: SharedString = name.into();
    Button::new(id)
        .ghost()
        .small()
        .flex_none()
        .icon(icon)
        .accessibility_label(name.clone())
        .tooltip(name)
}

/// An icon beside the first line of a text that can have several.
pub fn line_icon(icon: impl Into<Icon>) -> Div {
    h_flex().flex_none().h(height::LINE).child(icon.into().small())
}

/// Narrows down what is below it. `name` says what it looks through.
pub fn search_field(state: &Entity<InputState>, name: impl Into<SharedString>, cx: &App) -> Input {
    let icon = Icon::new(IconName::Search).small().text_color(roles(cx).quiet);
    Input::new(state).small().cleanable(true).aria_label(name).prefix(icon)
}

/// What a choice shows, and what a screen reader says when that is more.
pub struct Way {
    shown: SharedString,
    spoken: SharedString,
    mark: Option<Hsla>,
}

impl Way {
    /// With a dot in this colour before the word.
    pub fn marked(name: &'static str, colour: Hsla) -> Self {
        Self {
            mark: Some(colour),
            ..name.into()
        }
    }
}

impl From<&'static str> for Way {
    fn from(name: &'static str) -> Self {
        Self {
            shown: name.into(),
            spoken: name.into(),
            mark: None,
        }
    }
}

/// Shown, then spoken.
impl From<(String, String)> for Way {
    fn from((shown, spoken): (String, String)) -> Self {
        Self {
            shown: shown.into(),
            spoken: spoken.into(),
            mark: None,
        }
    }
}

/// A choice between two to five values, such as how to look at a result.
pub fn segments<T: Copy + PartialEq + 'static>(
    id: &'static str,
    values: impl IntoIterator<Item = (T, impl Into<Way>)>,
    chosen: T,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    ways(TabBar::new("ways").segmented(), id, space::SM, values, chosen, choose)
}

/// The parts of one thing, such as its data and its schema. A line marks the one that is shown.
pub fn views<T: Copy + PartialEq + 'static>(
    id: &'static str,
    parts: impl IntoIterator<Item = (T, impl Into<Way>)>,
    shown: T,
    show: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    ways(TabBar::new("ways").underline(), id, space::SM, parts, shown, show)
}

/// The same with less room around the words, for many parts in a small window with large text.
pub fn tight_views<T: Copy + PartialEq + 'static>(
    id: &'static str,
    parts: impl IntoIterator<Item = (T, impl Into<Way>)>,
    shown: T,
    show: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    ways(TabBar::new("ways").underline(), id, space::XS, parts, shown, show)
}

fn ways<T: Copy + PartialEq + 'static>(
    bar: TabBar,
    id: &'static str,
    room: Rems,
    ways: impl IntoIterator<Item = (T, impl Into<Way>)>,
    chosen: T,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    let (values, names): (Vec<T>, Vec<Way>) = ways.into_iter().map(|(v, name)| (v, name.into())).unzip();
    let at = values.iter().position(|v| *v == chosen).unwrap_or(0);
    // In a row, so that it is only as wide as its words also when it stands in a column.
    let bar = bar
        .small()
        .selected_index(at)
        .children(names.into_iter().map(|way| {
            let dot = |colour| div().size(space::SM).mr(space::SM).rounded_full().bg(colour);
            let tab = Tab::new().px(room).aria_label(way.spoken).label(way.shown);
            tab.when_some(way.mark, |tab, colour| tab.prefix(dot(colour)))
        }))
        .on_click(move |i, window, cx| {
            if let Some(value) = values.get(*i) {
                choose(value, window, cx)
            }
        });
    h_flex().flex_none().child(div().id(id).test_support().child(bar))
}

/// The mark of a row, such as its icon or its number. A tick box takes its place while the pointer is
/// on the row, and for as long as several rows are selected.
#[derive(IntoElement)]
pub struct Tick {
    row: usize,
    name: SharedString,
    mark: AnyElement,
    group: &'static str,
    selected: bool,
    several: bool,
    on_click: Option<Handler>,
}

impl Tick {
    pub fn new(row: usize, name: impl Into<SharedString>, mark: impl IntoElement) -> Self {
        Self {
            row,
            name: name.into(),
            mark: mark.into_any_element(),
            group: "",
            selected: false,
            several: false,
            on_click: None,
        }
    }

    /// The name of the group that the whole row is.
    pub fn group(mut self, group: &'static str) -> Self {
        self.group = group;
        self
    }

    pub fn selected(mut self, selected: bool, several: bool) -> Self {
        self.selected = selected;
        self.several = several;
        self
    }

    pub fn on_click(mut self, on_click: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }
}

impl RenderOnce for Tick {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let stays = self.selected && self.several;
        let on_click = self.on_click;
        h_flex()
            .relative()
            .size_full()
            .justify_center()
            .px(space::SM)
            .child(
                div()
                    .when(stays, |d| d.invisible())
                    .group_hover(self.group, |s| s.invisible())
                    .child(self.mark),
            )
            .child(
                h_flex()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .when(!stays, |d| d.invisible())
                    .group_hover(self.group, |s| s.visible())
                    .child(
                        Checkbox::new(crate::ui::id(format!("tick-{}", self.row)))
                            .small()
                            .checked(self.selected)
                            .accessibility_label(self.name)
                            .tab_stop(false)
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                if let Some(on_click) = &on_click {
                                    on_click(window, cx)
                                }
                            }),
                    ),
            )
    }
}
