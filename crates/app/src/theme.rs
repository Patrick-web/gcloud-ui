//! The app's colours and type, light and dark. Views read them through `cx.theme()`.

use crate::ui::notice::floor;
use cloud_core::settings::Appearance;
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{Anchor, App, SharedString, px};

/// The interface font. One file per weight: see docs/decisions/0005-font.md.
pub const FONT: &str = "Google Sans Flex";

pub fn init(cx: &mut App) {
    cx.text_system()
        .add_fonts(vec![
            include_bytes!("../assets/fonts/GoogleSansFlex-Regular.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/GoogleSansFlex-Medium.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/GoogleSansFlex-SemiBold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/GoogleSansFlex-Bold.ttf")
                .as_slice()
                .into(),
        ])
        .expect("the bundled fonts are valid");
    let registry = ThemeRegistry::global_mut(cx);
    registry
        .load_themes_from_str(include_str!("theme.json"))
        .expect("the bundled theme is valid");
    let find = |name: &'static str| registry.themes()[&SharedString::from(name)].clone();
    let (light, dark) = (find("gcloud-ui Light"), find("gcloud-ui Dark"));
    Theme::update(cx, |theme| {
        theme.light_theme = light;
        theme.dark_theme = dark;
    });
}

pub fn apply(appearance: Appearance, font_size: f32, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(None, cx),
        Appearance::Light => Theme::change(ThemeMode::Light, None, cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
    Theme::update(cx, |theme| {
        theme.font_size = px(font_size);
        // Notices can stay for a while: they lie over content, never over a toolbar or the bars below.
        theme.notification.placement = Anchor::BottomRight;
        theme.notification.margins.bottom = floor(font_size);
        // Code sits a little smaller than text and follows the same zoom.
        theme.mono_font_size = px(font_size * 13.0 / 16.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;

    /// A theme without its own editor colours gets those of the light one, also in the dark.
    #[gpui_kit::test]
    fn the_editor_follows_light_and_dark(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            for appearance in [Appearance::Light, Appearance::Dark] {
                apply(appearance, 16., cx);
                let theme = cx.theme();
                let editor = theme.highlight_theme.style.editor_background;
                assert_eq!(editor, Some(theme.background), "{appearance:?}");
            }
        });
    }
}
