//! Something to know before going on, beside the thing it is about.

use crate::ui::controls::{Tone, line_icon};
use crate::ui::tokens::{TextStyle as _, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Role, SharedString, TestSupportExt as _, Window, div, rems};

/// Stands in the flow of a question or a panel. As a `strip` it goes from edge to edge, above what
/// it is about.
#[derive(IntoElement)]
pub struct Note {
    id: SharedString,
    text: SharedString,
    title: Option<SharedString>,
    tone: Tone,
    icon: Option<IconName>,
    role: Role,
    strip: bool,
    code: bool,
    button: Option<AnyElement>,
}

impl Note {
    pub fn new(id: impl Into<SharedString>, tone: Tone, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            title: None,
            tone,
            icon: tone.icon(),
            role: Role::Note,
            strip: false,
            code: false,
            button: None,
        }
    }

    /// What it is in a few words, before the rest.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// `Status` for what changes by itself, `Alert` for what must be heard at once.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Tells more than the icon of the tone, such as that there is no connection.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn strip(mut self) -> Self {
        self.strip = true;
        self
    }

    /// With corners of its own, for a place where nothing touches it.
    pub fn apart(mut self) -> Self {
        self.strip = false;
        self
    }

    /// The words are a statement to copy, not a sentence.
    pub fn code(mut self) -> Self {
        self.code = true;
        self
    }

    /// What helps. In a narrow place it goes below the words.
    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.button = Some(button.into_any_element());
        self
    }
}

impl RenderOnce for Note {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let spoken = match &self.title {
            Some(title) => format!("{title}. {}", self.text).into(),
            None => self.text.clone(),
        };
        let (soft, line, ink) = (self.tone.soft(cx), self.tone.line(cx), self.tone.text(cx));
        let radius = cx.theme().radius;
        h_flex()
            .id(self.id)
            .test_support()
            .role(self.role)
            .aria_label(spoken)
            .w_full()
            .flex_none()
            .flex_wrap()
            .justify_end()
            .gap(space::SM)
            .px(space::MD)
            .py(space::SM)
            .bg(soft)
            .border_color(line)
            .text_body()
            .map(|note| match self.strip {
                true => note.border_b_1(),
                false => note.border_1().rounded(radius),
            })
            .child(
                h_flex()
                    .flex_1()
                    // Narrower than this, the button takes a line of its own.
                    .flex_basis(rems(14.))
                    .min_w_0()
                    .items_start()
                    .gap(space::SM)
                    .children(self.icon.map(|i| line_icon(i).text_color(ink)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .children(self.title.map(|t| div().text_heading().child(t)))
                            .child(match self.code {
                                true => div().text_code(cx).child(self.text).into_any_element(),
                                false => self.text.into_any_element(),
                            }),
                    ),
            )
            .children(self.button.map(|b| div().flex_none().child(b)))
    }
}
