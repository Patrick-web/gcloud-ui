//! The icons of the app: Phosphor in two tones, the user's decision. The toolkit looks an icon up by its
//! file name, so its own arrows and signs change along.

use super::phosphor::ICONS;
use anyhow::Result;
use gpui_kit::assets::AllAssets;
use gpui_kit::{AssetSource, SharedString};
use std::borrow::Cow;

/// The thin pictures of the lessons, a pale fill under a fine line.
const LEARN: &[(&str, &[u8])] = &[
    ("learn-answer", include_bytes!("../../assets/phosphor/learn/answer.svg")),
    (
        "learn-browser",
        include_bytes!("../../assets/phosphor/learn/browser.svg"),
    ),
    (
        "learn-database",
        include_bytes!("../../assets/phosphor/learn/database.svg"),
    ),
    ("learn-done", include_bytes!("../../assets/phosphor/learn/done.svg")),
    ("learn-off", include_bytes!("../../assets/phosphor/learn/off.svg")),
    ("learn-person", include_bytes!("../../assets/phosphor/learn/person.svg")),
    (
        "learn-request",
        include_bytes!("../../assets/phosphor/learn/request.svg"),
    ),
    ("learn-server", include_bytes!("../../assets/phosphor/learn/server.svg")),
];

/// Phosphor where there is one, otherwise what the toolkit has.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let name = path.strip_prefix("icons/").and_then(|p| p.strip_suffix(".svg"));
        let own = name.and_then(|n| ICONS.iter().chain(LEARN).find(|(name, _)| *name == n));
        match own {
            Some((_, svg)) => Ok(Some(Cow::Borrowed(svg))),
            None => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        AllAssets.list(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn named_in(folder: &Path, out: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                named_in(&path, out);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                let names = text.split("IconName::").skip(1);
                let names = names.map(|t| t.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>());
                out.extend(names.filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase())));
            }
        }
    }

    /// `Table2` is the file `table-2`.
    fn file(name: &str) -> String {
        let mut out = String::new();
        let mut before = ' ';
        for c in name.chars() {
            if !out.is_empty() && (c.is_ascii_uppercase() || c.is_ascii_digit() && !before.is_ascii_digit()) {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
            before = c;
        }
        out
    }

    #[test]
    fn every_icon_that_the_app_names_is_a_phosphor_icon() {
        let mut names = BTreeSet::new();
        named_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut names);
        assert!(names.len() > 80, "the search found them");
        let missing: Vec<_> = names
            .iter()
            .filter(|n| {
                let svg = Assets.load(&format!("icons/{}.svg", file(n))).ok().flatten();
                !svg.is_some_and(|s| String::from_utf8_lossy(&s).contains("viewBox=\"0 0 256 256\""))
            })
            .collect();
        assert!(missing.is_empty(), "add them to scripts/phosphor.py: {missing:?}");
    }

    #[test]
    fn the_names_are_in_order_and_others_come_from_the_toolkit() {
        assert!(ICONS.is_sorted_by_key(|(name, _)| name), "they are searched by halves");
        assert!(Assets.load("icons/anchor.svg").unwrap().is_some());
    }
}
