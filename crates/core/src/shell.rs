//! Words for a command that somebody copies into a terminal. Names come from Google Cloud, so none
//! of them may be read as more than a name.

/// A word that no shell reads anything into. `None` for one with a character that a terminal
/// could act on by itself, such as the end of a line.
pub fn quoted(text: &str) -> Option<String> {
    let safe = !text.is_empty() && !text.chars().any(hidden);
    safe.then(|| format!("'{}'", text.replace('\'', r"'\''")))
}

/// Not seen, or shown in another order than it is run in.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// The same for a word that stands alone: a dash in front would make it an option.
pub fn alone(text: &str) -> Option<String> {
    (!text.starts_with('-')).then(|| quoted(text)).flatten()
}

/// Like `alone`, with no quotes around a word that needs none, so that it reads well.
pub fn word(text: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./_-".contains(c);
    match !text.is_empty() && !text.starts_with(['-', '=']) && text.chars().all(plain) {
        true => Some(text.to_string()),
        false => alone(text),
    }
}
