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

/// The text, or its start and its end around "…" when it is wider than there is room for.
/// `width` gives the width of one letter.
pub fn middle(text: &str, room: f32, mut width: impl FnMut(char) -> f32) -> String {
    if text.chars().map(&mut width).sum::<f32>() <= room {
        return text.to_string();
    }
    let half = (room - width('…')).max(0.) / 2.;
    let mut keep = |letters: &mut dyn Iterator<Item = (usize, char)>| {
        let mut used = 0.;
        letters
            .take_while(|(_, c)| {
                used += width(*c);
                used <= half
            })
            .last()
    };
    let start = keep(&mut text.char_indices()).map_or(0, |(i, c)| i + c.len_utf8());
    let end = keep(&mut text.char_indices().rev()).map_or(text.len(), |(i, _)| i);
    format!("{}…{}", &text[..start], &text[end..])
}

/// The text, or only its end after "…".
pub fn end(text: &str, room: f32, mut width: impl FnMut(char) -> f32) -> String {
    if text.chars().map(&mut width).sum::<f32>() <= room {
        return text.to_string();
    }
    let mut left = room - width('…');
    let fits = text.char_indices().rev().take_while(|(_, c)| {
        left -= width(*c);
        left >= 0.
    });
    let from = fits.last().map_or(text.len(), |(i, _)| i);
    format!("…{}", &text[from..])
}

#[cfg(test)]
mod tests {
    use super::{end, middle};

    #[test]
    fn a_long_way_keeps_its_end() {
        let one = |_| 1.;
        assert_eq!(end("a/b/", 4., one), "a/b/");
        assert_eq!(end("year=2026/day=03/", 8., one), "…day=03/");
        assert_eq!(end("abc", 0.5, one), "…");
    }

    #[test]
    fn a_long_name_keeps_its_start_and_its_end() {
        let one = |_| 1.;
        assert_eq!(middle("report.pdf", 10., one), "report.pdf");
        assert_eq!(middle("quarterly-report-2026.pdf", 11., one), "quart…6.pdf");
        assert_eq!(middle("überlängenträger", 5., one), "üb…er");
        assert_eq!(middle("name", 0., one), "…");
    }
}
