//! What a colour is for, where the toolkit has no name for it. The values stand in `theme.json`.

use gpui_kit::component::ActiveTheme as _;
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

/// Those of both modes, so that they are right however the mode was changed.
pub struct BothRoles {
    pub light: Roles,
    pub dark: Roles,
}

impl Global for BothRoles {}

/// For what is painted by hand: it stands back while something else is chosen.
pub fn stand_back(colour: Hsla) -> Hsla {
    colour.opacity(0.45)
}

pub fn roles(cx: &App) -> &Roles {
    let both = cx.global::<BothRoles>();
    match cx.theme().mode.is_dark() {
        true => &both.dark,
        false => &both.light,
    }
}
