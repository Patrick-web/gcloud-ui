//! What a colour is for, where the toolkit has no name for it. The values stand in `theme.json`.

use gpui_kit::{App, Global, Hsla};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Roles {
    /// Lifts the open tab, the editor and cards off the page.
    pub card: Hsla,
    /// Types, units and other small print. `muted_foreground` is one step stronger.
    pub quiet: Hsla,
    /// Links and small marks. The toolkit's `primary` is the fill of the main button.
    pub accent: Hsla,
    pub accent_soft: Hsla,
    /// Behind a warning, and the line around it.
    pub warning_soft: Hsla,
    pub warning_line: Hsla,
    /// Behind something dangerous, and the line around it.
    pub danger_soft: Hsla,
    pub danger_line: Hsla,
    /// The production mark and the button that deletes. The toolkit's `danger` is for text.
    pub danger_fill: Hsla,
    pub on_danger_fill: Hsla,
}

impl Global for Roles {}

pub fn roles(cx: &App) -> &Roles {
    cx.global::<Roles>()
}
