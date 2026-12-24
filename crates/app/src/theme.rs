//! The app's colours and type, light and dark. Views read them through `cx.theme()`.

use cloud_core::settings::Appearance;
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, SharedString, px};

pub fn init(cx: &mut App) {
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
        // Code sits a little smaller than text and follows the same zoom.
        theme.mono_font_size = px(font_size * 13.0 / 16.0);
    });
}
