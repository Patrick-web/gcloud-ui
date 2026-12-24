//! From names in a bucket to files on this Mac, without a way out of the chosen folder.

use std::path::PathBuf;

/// The path below the chosen folder. A name such as `../../x` stays inside it.
pub fn path_for(name: &str) -> PathBuf {
    let parts = name.split('/').filter(|p| !p.is_empty()).map(|p| match p {
        "." | ".." => p.replace('.', "_"),
        // The Finder shows a colon as a slash, and NUL cannot be in a name.
        p => cut(&p.replace(['\0', ':'], "_")),
    });
    let path: PathBuf = parts.collect();
    if path.as_os_str().is_empty() {
        PathBuf::from("_")
    } else {
        path
    }
}

/// A Mac allows 255 bytes for one name. The end is kept, because it says the type.
fn cut(part: &str) -> String {
    const MOST: usize = 240;
    if part.len() <= MOST {
        return part.to_string();
    }
    let end = part.rsplit_once('.').map(|(_, e)| e).filter(|e| e.len() < 16);
    let room = MOST - end.map_or(0, |e| e.len() + 1);
    let stop = (0..=room).rev().find(|i| part.is_char_boundary(*i)).unwrap_or(0);
    match end {
        Some(e) => format!("{}.{e}", &part[..stop]),
        None => part[..stop].to_string(),
    }
}

/// Another name for a file that exists already: `a.txt`, `a 2.txt`, `a 3.txt`.
pub fn another(name: &str, n: usize) -> String {
    let (folder, leaf) = name.rsplit_once('/').map_or(("", name), |(f, l)| (f, l));
    let leaf = match leaf.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() => format!("{stem} {n}.{end}"),
        _ => format!("{leaf} {n}"),
    };
    if folder.is_empty() {
        leaf
    } else {
        format!("{folder}/{leaf}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Component, Path};

    #[test]
    fn no_name_leaves_the_folder() {
        for name in ["../../etc/passwd", "/etc/passwd", "a/../../b", "..", "//", "", "a/./b"] {
            let path = path_for(name);
            assert!(!path.as_os_str().is_empty(), "{name}");
            assert!(
                path.components().all(|c| matches!(c, Component::Normal(_))),
                "{name}: {path:?}"
            );
        }
        assert_eq!(path_for("a/b c/año.txt"), Path::new("a/b c/año.txt"));
        assert_eq!(path_for("10:30.log"), Path::new("10_30.log"));
    }

    #[test]
    fn long_names_keep_their_ending() {
        let path = path_for(&format!("{}.json", "é".repeat(400)));
        let name = path.to_str().unwrap();
        assert!(name.len() <= 240 && name.ends_with(".json"));
    }

    #[test]
    fn another_name_keeps_the_ending() {
        assert_eq!(another("a/b.tar", 2), "a/b 2.tar");
        assert_eq!(another(".env", 2), ".env 2");
    }
}
