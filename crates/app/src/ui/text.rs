//! How wide a text is, and how to shorten it to fit.

use super::roles::roles;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, HighlightStyle, Role, SharedString, StyledText, TestSupportExt as _, div, font, px};
use std::collections::HashMap;
use std::ops::Range;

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

/// Where the words stand in the text, in capitals or not: the places to mark. No place twice.
pub fn marks(text: &str, words: &[SharedString]) -> Vec<Range<usize>> {
    // Only the case of plain letters is set aside, so that every place is one in `text` too.
    let lower = text.to_ascii_lowercase();
    let mut found: Vec<Range<usize>> = vec![];
    for word in words.iter().filter(|w| !w.is_empty()) {
        let word = word.to_ascii_lowercase();
        found.extend(lower.match_indices(&word).map(|(at, _)| at..at + word.len()));
    }
    found.sort_by_key(|r| (r.start, r.end));
    let mut all: Vec<Range<usize>> = vec![];
    for next in found {
        match all.last_mut() {
            Some(last) if next.start <= last.end => last.end = last.end.max(next.end),
            _ => all.push(next),
        }
    }
    all
}

/// The text with these words marked, such as the words of a search in what it found. Where a
/// word stands, the text can be found by this id and says what is marked in it.
pub fn marked(id: impl Into<SharedString>, text: SharedString, words: &[SharedString], cx: &App) -> AnyElement {
    let found = marks(&text, words);
    if found.is_empty() {
        return text.into_any_element();
    }
    let said: Vec<&str> = found.iter().map(|place| &text[place.clone()]).collect();
    let said = format!("Marked: {}", said.join(", "));
    let mark = HighlightStyle {
        // Strong enough to be found at a glance, with the text on it as it was.
        background_color: Some(roles(cx).warning_line),
        ..Default::default()
    };
    let places = found.into_iter().map(|place| (place, mark));
    div()
        .id(crate::ui::id(id.into()))
        .test_support()
        .role(Role::Mark)
        .aria_label(said)
        .min_w_0()
        .child(StyledText::new(text).with_highlights(places))
        .into_any_element()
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
    use super::{breaking, ends, marks, middle};
    use gpui_kit::SharedString;

    #[test]
    fn a_long_way_keeps_its_end() {
        let one = |_| 1.;
        assert_eq!(ends("a/b/", 4., 0.3, one), "a/b/");
        assert_eq!(ends("sales/year=2026/day=03/", 11., 0.3, one), "sal…day=03/");
        assert_eq!(ends("abc", 0.5, 0.3, one), "…");
    }

    #[test]
    fn the_words_are_found_without_their_case_and_joined_where_they_touch() {
        let found = |text: &str, words: &[&str]| {
            let words: Vec<SharedString> = words.iter().map(|w| w.to_string().into()).collect();
            marks(text, &words)
        };
        assert_eq!(found("Timeout, then TIMEOUT", &["timeout"]), [0..7, 14..21]);
        assert_eq!(found("checkout", &["check", "ckout"]), std::slice::from_ref(&(0..8)));
        assert_eq!(found("aaaa", &["aa"]), std::slice::from_ref(&(0..4)));
        assert!(found("überfällig", &["x", ""]).is_empty());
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
