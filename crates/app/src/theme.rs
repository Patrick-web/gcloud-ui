//! The app's colours and type, light and dark. Views read them through `cx.theme()` and `ui::roles`.
//!
//! `theme.json` has the palette of each mode, and which part of the toolkit gets which of its
//! colours. An accent adds one hue. See docs/DESIGN.md.

use crate::state::AppState;
use crate::ui::notice::floor;
use crate::ui::roles::{BothRoles, Roles};
use cloud_core::settings::{Accent, Appearance};
use gpui_kit::component::{Colorize as _, Theme, ThemeConfig, ThemeMode, oklch};
use gpui_kit::{Anchor, App, Hsla, Rgba, px};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::rc::Rc;

/// The interface font. One file per weight: see docs/decisions/0005-font.md.
pub const FONT: &str = "Google Sans Flex";

/// The accents that can be chosen, with their name, hue and strength.
/// None is near red, orange or yellow: those say danger and warning.
pub const ACCENTS: [(Accent, &str, f32, f32); 4] = [
    (Accent::Green, "Green", 157.5, 1.),
    (Accent::Blue, "Blue", 255., 1.),
    (Accent::Violet, "Violet", 295., 1.),
    (Accent::Grey, "Grey", 157.5, 0.),
];

type Palette = HashMap<String, String>;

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
    // Something to draw with until the settings are read.
    apply(Appearance::System, Accent::default(), 16., cx);
}

fn file() -> Value {
    serde_json::from_str(include_str!("theme.json")).expect("the bundled theme is valid")
}

/// The accent that is drawn for a mode: text and marks, or the fill of a button.
pub fn accent_colour(accent: Accent, dark: bool, fill: bool) -> Hsla {
    let (_, _, hue, strength) = ACCENTS.into_iter().find(|a| a.0 == accent).unwrap_or(ACCENTS[0]);
    let (light, chroma) = match (dark, fill) {
        (false, _) => (0.51, 0.12),
        (true, false) => (0.76, 0.15),
        (true, true) => (0.436, 0.11),
    };
    oklch(light, chroma * strength, hue)
}

fn palette(file: &Value, accent: Accent, dark: bool) -> Palette {
    let mut all: Palette =
        serde_json::from_value(file[if dark { "dark" } else { "light" }].clone()).expect("a palette holds colours");
    let (ink, fill) = (accent_colour(accent, dark, false), accent_colour(accent, dark, true));
    let soft = if dark { "33" } else { "26" };
    // Under the pointer the button comes forward: darker on a light page, lighter on a dark one.
    let step = |by: f32| fill.lightness((fill.l + if dark { by } else { -by }).clamp(0., 1.));
    all.extend([
        ("accent".into(), ink.to_hex()),
        ("accent-soft".into(), format!("{}{soft}", ink.to_hex())),
        ("focus".into(), ink.to_hex()),
        ("accent-fill".into(), fill.to_hex()),
        ("accent-fill-hover".into(), step(0.03).to_hex()),
        ("accent-fill-press".into(), step(0.05).to_hex()),
    ]);
    all
}

fn colour(palette: &Palette, name: &str) -> Hsla {
    let text = palette.get(name).unwrap_or_else(|| panic!("no colour {name}"));
    Rgba::try_from(text.as_str())
        .expect("the bundled colours are valid")
        .into()
}

/// The parts of the toolkit with the colours that belong there.
fn filled(parts: &Value, palette: &Palette, wrap: impl Fn(&str) -> Value) -> Map<String, Value> {
    let parts = parts.as_object().expect("a list of parts");
    let look_up = |name: &Value| {
        let name = name.as_str().expect("a part names a colour");
        palette.get(name).unwrap_or_else(|| panic!("no colour {name}"))
    };
    parts.iter().map(|(k, v)| (k.clone(), wrap(look_up(v)))).collect()
}

fn config(file: &Value, palette: &Palette, dark: bool) -> ThemeConfig {
    let plain = |c: &str| Value::from(c);
    let mut highlight = filled(&file["editor"], palette, plain);
    highlight.insert(
        "syntax".into(),
        filled(&file["syntax"], palette, |c| json!({ "color": c })).into(),
    );
    serde_json::from_value(json!({
        "name": if dark { "gcloud-ui Dark" } else { "gcloud-ui Light" },
        "mode": if dark { "dark" } else { "light" },
        "radius": 8, "radius.lg": 10,
        "font.family": FONT, "mono_font.family": "Menlo", "mono_font.size": 13,
        "colors": filled(&file["toolkit"], palette, plain),
        "highlight": highlight,
    }))
    .expect("the bundled theme is valid")
}

/// Draws everything the way the settings say.
pub fn follow_settings(cx: &mut App) {
    let s = AppState::settings(cx);
    let (appearance, accent, size) = (s.appearance, s.accent, s.font_size);
    apply(appearance, accent, size, cx);
}

pub fn apply(appearance: Appearance, accent: Accent, font_size: f32, cx: &mut App) {
    let file = file();
    let [light, dark] = [false, true].map(|dark| palette(&file, accent, dark));
    let themes = [
        Rc::new(config(&file, &light, false)),
        Rc::new(config(&file, &dark, true)),
    ];
    Theme::update(cx, |theme| [theme.light_theme, theme.dark_theme] = themes);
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
    cx.set_global(BothRoles {
        light: roles_of(&light),
        dark: roles_of(&dark),
    });
}

fn roles_of(palette: &Palette) -> Roles {
    let of = |name| colour(palette, name);
    Roles {
        card: of("card"),
        quiet: of("quiet"),
        accent: of("accent"),
        accent_soft: of("accent-soft"),
        warning_soft: of("warning-soft"),
        warning_line: of("warning-line"),
        danger_soft: of("danger-soft"),
        danger_line: of("danger-line"),
        danger_fill: of("danger-fill"),
        on_danger_fill: of("on-danger-fill"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::roles::roles;
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;

    fn all() -> impl Iterator<Item = (Accent, bool)> {
        ACCENTS.into_iter().flat_map(|a| [(a.0, false), (a.0, true)])
    }

    fn bright(c: Hsla) -> f32 {
        let part = |v: f32| match v <= 0.04045 {
            true => v / 12.92,
            false => ((v + 0.055) / 1.055).powf(2.4),
        };
        let c = Rgba::from(c);
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (bright(a), bright(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_is_readable_on_everything_it_stands_on() {
        let file = file();
        for (accent, dark) in all() {
            let p = palette(&file, accent, dark);
            let of = |name: &str| colour(&p, name);
            let check = |text: &str, on: Hsla, place: &str| {
                let c = contrast(on.blend(of(text)), on);
                assert!(c >= 4.5, "{accent:?} dark={dark}: {text} on {place} is only {c:.2}");
            };
            for base in ["page", "card", "popup"] {
                for text in ["text", "muted", "quiet", "accent", "good", "busy", "warning", "danger"] {
                    check(text, of(base), base);
                    check(text, of(base).blend(of("hover")), "hover");
                    check(text, of(base).blend(of("selected")), "selected");
                }
                check("warning", of(base).blend(of("warning-soft")), "warning-soft");
                check("text", of(base).blend(of("danger-soft")), "danger-soft");
                check("muted", of(base).blend(of("danger-soft")), "danger-soft");
                check("danger", of(base).blend(of("danger-soft")), "danger-soft");
            }
            for name in p.keys().filter(|k| k.starts_with("code-")) {
                check(name, of("card").blend(of("hover")), "the editor");
            }
            for fill in ["accent-fill", "accent-fill-hover", "accent-fill-press"] {
                check("on-accent-fill", of(fill), fill);
            }
            for fill in ["danger-fill", "danger-fill-hover", "danger-fill-press"] {
                check("on-danger-fill", of(fill), fill);
            }
            check("on-danger", of("danger"), "danger");
            check("on-warning", of("warning"), "warning");
        }
    }

    #[test]
    fn danger_looks_the_same_in_every_theme_and_no_theme_looks_like_danger() {
        let file = file();
        for dark in [false, true] {
            let reds = ACCENTS.map(|a| palette(&file, a.0, dark)["danger-fill"].clone());
            assert!(reds.iter().all(|r| *r == reds[0]), "{reds:?}");
        }
        for (_, name, hue, strength) in ACCENTS {
            assert!(strength == 0. || (120. ..330.).contains(&hue), "{name}");
        }
    }

    #[gpui_kit::test]
    fn each_accent_colours_the_toolkit_and_the_roles_alike(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            let mut seen = vec![];
            for (accent, dark) in all() {
                let appearance = if dark { Appearance::Dark } else { Appearance::Light };
                apply(appearance, accent, 16., cx);
                assert_eq!(cx.theme().mode.is_dark(), dark);
                assert_eq!(cx.theme().link, roles(cx).accent, "{accent:?}");
                // Something else than our settings can change the mode, too.
                Theme::change(if dark { ThemeMode::Light } else { ThemeMode::Dark }, None, cx);
                assert_eq!(
                    cx.theme().link,
                    roles(cx).accent,
                    "{accent:?} after a change of the mode"
                );
                apply(appearance, accent, 16., cx);
                assert!(
                    !seen.contains(&(dark, cx.theme().link)),
                    "{accent:?} looks like another"
                );
                seen.push((dark, cx.theme().link));
            }
        });
    }

    /// A theme without its own editor colours gets those of the light one, also in the dark.
    #[gpui_kit::test]
    fn the_editor_follows_light_and_dark(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            for appearance in [Appearance::Light, Appearance::Dark] {
                apply(appearance, Accent::Green, 16., cx);
                let editor = cx.theme().highlight_theme.style.editor_background;
                assert_eq!(editor, Some(roles(cx).card), "{appearance:?}");
            }
        });
    }
}
