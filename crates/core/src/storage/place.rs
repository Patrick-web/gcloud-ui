//! Where one is: a bucket and a folder in it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Place {
    pub bucket: String,
    /// Empty, or ending in a slash.
    pub folder: String,
}

/// What an address points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    Folder(Place),
    File { bucket: String, name: String },
}

impl Place {
    pub fn new(bucket: impl Into<String>, folder: impl Into<String>) -> Self {
        Self {
            bucket: bucket.into(),
            folder: folder.into(),
        }
    }

    pub fn is_top(&self) -> bool {
        self.folder.is_empty()
    }

    pub fn up(&self) -> Option<Place> {
        (!self.is_top()).then(|| Place::new(&self.bucket, parent(&self.folder)))
    }

    /// Each folder on the way, with its name and its place.
    pub fn crumbs(&self) -> Vec<(String, Place)> {
        let mut out = vec![];
        let mut end = 0;
        for part in self.folder.split_inclusive('/') {
            end += part.len();
            out.push((leaf(part).to_string(), Place::new(&self.bucket, &self.folder[..end])));
        }
        out
    }

    pub fn gs(&self) -> String {
        format!("gs://{}/{}", self.bucket, self.folder)
    }
}

/// The folder that holds a name, with its slash.
pub fn parent(name: &str) -> &str {
    let inner = name.strip_suffix('/').unwrap_or(name);
    inner.rfind('/').map_or("", |i| &name[..=i])
}

/// The deepest folder that holds all of them, with its slash.
pub fn together<'a>(names: impl IntoIterator<Item = &'a str>) -> &'a str {
    let mut names = names.into_iter();
    let first = names.next().map_or("", parent);
    names.fold(first, |mut folder, name| {
        while !name.starts_with(folder) {
            folder = parent(folder);
        }
        folder
    })
}

/// The last part of a name. A folder without a name shows as a slash.
pub fn leaf(name: &str) -> &str {
    let inner = name.strip_suffix('/').unwrap_or(name);
    match inner.rfind('/') {
        Some(i) if i + 1 < inner.len() => &inner[i + 1..],
        None if !inner.is_empty() => inner,
        _ => "/",
    }
}

/// Reads `gs://…` and the addresses of the web console and of storage.googleapis.com.
pub fn address(text: &str) -> Option<Address> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("gs://") {
        return split(rest);
    }
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"))?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    match host {
        "storage.googleapis.com" | "storage.cloud.google.com" => split(&decode(path)),
        "console.cloud.google.com" => {
            let path = path.strip_prefix("storage/browser/")?;
            // The console adds settings to the last part, such as `;tab=objects`.
            let path = path.split(';').next().unwrap_or(path);
            match path.strip_prefix("_details/") {
                Some(file) => split(&decode(file)),
                None => match split(&decode(path))? {
                    Address::File { bucket, name } => Some(Address::Folder(Place::new(bucket, name + "/"))),
                    folder => Some(folder),
                },
            }
        }
        host => {
            let bucket = host.strip_suffix(".storage.googleapis.com")?;
            split(&format!("{bucket}/{}", decode(path)))
        }
    }
}

fn split(path: &str) -> Option<Address> {
    let (bucket, name) = path.split_once('/').unwrap_or((path, ""));
    let fits = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    if bucket.is_empty() || !bucket.chars().all(fits) {
        return None;
    }
    Some(if name.is_empty() || name.ends_with('/') {
        Address::Folder(Place::new(bucket, name))
    } else {
        Address::File {
            bucket: bucket.into(),
            name: name.into(),
        }
    })
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3)).flatten();
        if let Some(b) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The part of a name below a folder, for a search that goes deeper.
pub fn below<'a>(name: &'a str, folder: &str) -> &'a str {
    name.strip_prefix(folder).unwrap_or(name)
}

/// A pattern for names below a folder that hold a text. Signs with a meaning in patterns lose it.
pub fn anywhere(folder: &str, text: &str) -> String {
    let plain = |s: &str| -> String {
        s.chars()
            .map(|c| match c {
                '*' | '?' | '[' | ']' | '{' | '}' | '\\' => format!("\\{c}"),
                c => c.to_string(),
            })
            .collect()
    };
    format!("{}**{}**", plain(folder), plain(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_taken_apart_also_the_odd_ones() {
        assert_eq!((parent("a/b/c.txt"), leaf("a/b/c.txt")), ("a/b/", "c.txt"));
        assert_eq!((parent("a/b/"), leaf("a/b/")), ("a/", "b"));
        assert_eq!((parent("a"), leaf("a")), ("", "a"));
        // Names may start with a slash or hold two in a row: a folder without a name.
        assert_eq!((parent("/a"), leaf("/a")), ("/", "a"));
        assert_eq!((parent("a//"), leaf("a//")), ("a/", "/"));
        assert_eq!((parent("/"), leaf("/")), ("", "/"));
    }

    #[test]
    fn the_way_to_a_folder_and_back() {
        let p = Place::new("b", "logs//2026/");
        let crumbs: Vec<_> = p.crumbs().into_iter().map(|(n, p)| (n, p.folder)).collect();
        let want = [("logs", "logs/"), ("/", "logs//"), ("2026", "logs//2026/")];
        assert_eq!(crumbs, want.map(|(a, b)| (a.to_string(), b.to_string())));
        let up = p.up().unwrap();
        assert_eq!(up.folder, "logs//");
        assert_eq!(up.up().unwrap().folder, "logs/");
        assert_eq!(up.up().unwrap().up().unwrap().up(), None);
    }

    #[test]
    fn addresses_of_every_kind_are_read() {
        let folder = |b: &str, f: &str| Some(Address::Folder(Place::new(b, f)));
        let file = |b: &str, n: &str| {
            Some(Address::File {
                bucket: b.into(),
                name: n.into(),
            })
        };
        assert_eq!(address(" gs://media/a/b.png "), file("media", "a/b.png"));
        assert_eq!(address("gs://media"), folder("media", ""));
        assert_eq!(address("gs://media/a b/50%/"), folder("media", "a b/50%/"));
        assert_eq!(
            address("https://storage.googleapis.com/media/a%20b.png?x=1"),
            file("media", "a b.png")
        );
        assert_eq!(
            address("https://media.storage.googleapis.com/a.png"),
            file("media", "a.png")
        );
        assert_eq!(
            address("https://console.cloud.google.com/storage/browser/media/logs/2026;tab=objects?project=p"),
            folder("media", "logs/2026/")
        );
        assert_eq!(
            address("https://console.cloud.google.com/storage/browser/_details/media/a.png?project=p"),
            file("media", "a.png")
        );
        for no in ["invoice", "https://example.com/a", "gs://", "gs://bad bucket/x"] {
            assert_eq!(address(no), None, "{no}");
        }
    }

    #[test]
    fn a_pattern_takes_signs_literally() {
        assert_eq!(anywhere("a/", "x*[1]"), r"a/**x\*\[1\]**");
    }

    #[test]
    fn names_share_a_folder() {
        assert_eq!(together(["a/b/c.txt"]), "a/b/");
        assert_eq!(together(["a/b/c.txt", "a/b/d/e.txt"]), "a/b/");
        assert_eq!(together(["a/b/c.txt", "a/bcd/e.txt"]), "a/");
        assert_eq!(together(["gs://one/x/a", "gs://one/y/b"]), "gs://one/");
        assert_eq!(together(["a.txt", "b.txt"]), "");
        assert_eq!(together([]), "");
    }
}
