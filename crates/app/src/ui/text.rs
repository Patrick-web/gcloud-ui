//! How wide a text is, and how to shorten it to fit.

use gpui_kit::{App, SharedString, font, px};
use std::collections::HashMap;

/// Sizes of the text in a cell, in rems: `text_sm` and `text_xs`.
pub const TEXT: f32 = 0.875;
pub const CODE: f32 = 0.75;

/// Gives the width of a text in this font, in rems.
pub fn measure<'a>(family: &SharedString, size: f32, cx: &'a App) -> impl FnMut(&str) -> f32 + use<'a> {
    let text = cx.text_system();
    let font = text.resolve_font(&font(family.clone()));
    let mut known: HashMap<char, f32> = HashMap::new();
    move |s: &str| -> f32 {
        s.chars()
            .take(80)
            .map(|c| {
                *known.entry(c).or_insert_with(|| {
                    // A letter of another font, such as Chinese, is about as wide as it is high.
                    let wide = text.advance(font, px(100.), c).map(|a| a.width / px(100.));
                    wide.unwrap_or(1.) * size
                })
            })
            .sum()
    }
}

/// The text with places to go on at the next line: after an "@" and after a dot inside a name, so
/// that a long address or role is not cut in the middle of a word. Only for drawing.
pub fn breaking(text: &SharedString) -> SharedString {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '@' || (c == '.' && chars.peek().is_some_and(|next| next.is_alphabetic())) {
            out.push('\u{200b}');
        }
    }
    out.into()
}

/// The text, or its start and its end around "…" when it is wider than there is room for.
/// `width` gives the width of one letter.
pub fn middle(text: &str, room: f32, width: impl FnMut(char) -> f32) -> String {
    ends(text, room, 0.5, width)
}

/// The same with a chosen part of the room for the start.
pub fn ends(text: &str, room: f32, share: f32, mut width: impl FnMut(char) -> f32) -> String {
    if text.chars().map(&mut width).sum::<f32>() <= room {
        return text.to_string();
    }
    let room = (room - width('…')).max(0.);
    let mut keep = |letters: &mut dyn Iterator<Item = (usize, char)>, part: f32| {
        let mut used = 0.;
        letters
            .take_while(|(_, c)| {
                used += width(*c);
                used <= room * part
            })
            .last()
    };
    let start = keep(&mut text.char_indices(), share).map_or(0, |(i, c)| i + c.len_utf8());
    let end = keep(&mut text.char_indices().rev(), 1. - share).map_or(text.len(), |(i, _)| i);
    format!("{}…{}", &text[..start], &text[end..])
}

#[cfg(test)]
mod tests {
    use super::{breaking, ends, middle};

    #[test]
    fn a_long_way_keeps_its_end() {
        let one = |_| 1.;
        assert_eq!(ends("a/b/", 4., 0.3, one), "a/b/");
        assert_eq!(ends("sales/year=2026/day=03/", 11., 0.3, one), "sal…day=03/");
        assert_eq!(ends("abc", 0.5, 0.3, one), "…");
    }

    #[test]
    fn a_long_name_keeps_its_start_and_its_end() {
        let one = |_| 1.;
        assert_eq!(middle("report.pdf", 10., one), "report.pdf");
        assert_eq!(middle("quarterly-report-2026.pdf", 11., one), "quart…6.pdf");
        assert_eq!(middle("überlängenträger", 5., one), "üb…er");
        assert_eq!(middle("name", 0., one), "…");
    }

    #[test]
    fn an_address_may_go_on_after_its_at_sign_and_its_dots() {
        assert_eq!(breaking(&"ada@example.com".into()), "ada@\u{200b}example.\u{200b}com");
        assert_eq!(breaking(&"Read 1.5 GB. Not more.".into()), "Read 1.5 GB. Not more.");
    }
}
