//! Small controls that look the same everywhere. Each gives back the toolkit's own element, so a
//! caller goes on with it as usual: `icon_button(…).tooltip(…).on_click(…)`.

use crate::ui::roles::roles;
use crate::ui::tokens::{height, space};
use gpui_kit::assets::IconName;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Entity, Hsla, SharedString, TestSupportExt as _, Window, div};

/// How serious something is. It never stands alone: a word or an icon always says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Quiet,
    Good,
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
            Tone::Warning => theme.warning,
            Tone::Danger => theme.danger,
        }
    }

    /// Behind a text of this tone.
    pub fn soft(self, cx: &App) -> Hsla {
        match self {
            Tone::Quiet | Tone::Good => cx.theme().muted,
            Tone::Warning => roles(cx).warning_soft,
            Tone::Danger => roles(cx).danger_soft,
        }
    }

    /// Around it.
    pub fn line(self, cx: &App) -> Hsla {
        match self {
            Tone::Quiet | Tone::Good => cx.theme().border,
            Tone::Warning => roles(cx).warning_line,
            Tone::Danger => roles(cx).danger_line,
        }
    }

    /// Nothing special has no icon.
    pub fn icon(self) -> Option<IconName> {
        match self {
            Tone::Quiet => None,
            Tone::Good => Some(IconName::CircleCheck),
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

/// Two to five ways to look at the same thing, one of them chosen.
pub fn segments<T: Copy + PartialEq + 'static>(
    id: &'static str,
    ways: impl IntoIterator<Item = (T, impl Into<SharedString>)>,
    chosen: T,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    let (values, names): (Vec<T>, Vec<SharedString>) = ways.into_iter().map(|(v, name)| (v, name.into())).unzip();
    let at = values.iter().position(|v| *v == chosen).unwrap_or(0);
    // In a row, so that it is only as wide as its words also when it stands in a column.
    let bar = TabBar::new("ways")
        .segmented()
        .small()
        .selected_index(at)
        .children(
            names
                .into_iter()
                .map(|name| Tab::new().px(space::SM).aria_label(name.clone()).label(name)),
        )
        .on_click(move |i, window, cx| {
            if let Some(value) = values.get(*i) {
                choose(value, window, cx)
            }
        });
    h_flex().flex_none().child(div().id(id).test_support().child(bar))
}
