//! The app's colours and type, light and dark. Views read them through `cx.theme()`.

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
        theme.notification.margins.bottom = px(font_size * 5.);
        // Code sits a little smaller than text and follows the same zoom.
        theme.mono_font_size = px(font_size * 13.0 / 16.0);
    });
}
