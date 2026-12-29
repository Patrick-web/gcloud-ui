//! What is on screen: where one is, how one came there, and the rows of a folder.

use cloud_core::format::{bytes, count, plural};
use cloud_core::storage::place::{Address, Place, address, anywhere, below, leaf, parent};
use cloud_core::storage::{Object, Page};
use cloud_gcp::storage::{Listing, Show};
use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Sorting needs every row. More than this would take too long to load and to hold.
pub const MOST: usize = 100_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sheet {
    #[default]
    Files,
    Settings,
    Access,
}

/// A place, and how one looks at it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub place: Place,
    pub sheet: Sheet,
    pub search: String,
    /// The search looks below this folder too.
    pub deep: bool,
    /// Shows what was deleted here.
    pub deleted: bool,
    /// Keys of the selected rows.
    pub selected: Vec<String>,
}

impl Spot {
    pub fn at(place: Place) -> Self {
        Self {
            place,
            ..Self::default()
        }
    }

    /// The top of a bucket.
    pub fn bucket(name: &str) -> Self {
        Self::at(Place::new(name, ""))
    }

    pub fn listing(&self) -> Listing {
        let folder = &self.place.folder;
        let show = match self.deleted {
            true => Show::SoftDeleted,
            false => Show::Live,
        };
        let text = self.search.trim();
        match self.deep && !text.is_empty() {
            true => Listing {
                prefix: folder.clone(),
                deep: true,
                glob: Some(anywhere(folder, text)),
                show,
            },
            false => Listing {
                prefix: format!("{folder}{text}"),
                show,
                ..Listing::default()
            },
        }
    }

    pub fn is_search(&self) -> bool {
        !self.search.trim().is_empty()
    }

    /// The same rows, whatever is selected.
    fn same_rows(&self, other: &Spot) -> bool {
        (&self.place, self.search.trim(), self.deep, self.deleted)
            == (&other.place, other.search.trim(), other.deep, other.deleted)
    }
}

/// The places on the way here, as in a browser.
#[derive(Debug, Default)]
pub struct Trail {
    back: Vec<Spot>,
    forward: Vec<Spot>,
}

impl Trail {
    /// Leaves `from` for a new place.
    pub fn leave(&mut self, from: Spot) {
        const LONGEST: usize = 100;
        self.forward.clear();
        if self.back.last().is_none_or(|last| !last.same_rows(&from)) {
            self.back.push(from);
        }
        if self.back.len() > LONGEST {
            self.back.remove(0);
        }
    }

    pub fn can(&self, back: bool) -> bool {
        !if back { &self.back } else { &self.forward }.is_empty()
    }

    pub fn step(&mut self, back: bool, from: Spot) -> Option<Spot> {
        let (take, give) = match back {
            true => (&mut self.back, &mut self.forward),
            false => (&mut self.forward, &mut self.back),
        };
        let to = take.pop()?;
        give.push(from);
        Some(to)
    }
}

/// What is kept between two starts of the app, for one project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub spot: Option<Spot>,
    /// The newest first.
    pub recent: Vec<Place>,
    pub details: bool,
    pub details_width: f32,
    /// The files as a table. Without it they are shown as columns.
    pub list: bool,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            spot: None,
            recent: vec![],
            details: false,
            list: false,
            details_width: 26.,
        }
    }
}

impl Memory {
    pub fn visit(&mut self, place: &Place) {
        self.recent.retain(|p| p != place);
        self.recent.insert(0, place.clone());
        self.recent.truncate(20);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum By {
    Name,
    Size,
    Type,
    Changed,
    Class,
}

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub object: Object,
    /// Stays the same while rows are sorted or loaded again.
    pub key: SharedString,
}

impl File {
    fn new(object: Object) -> Self {
        let key = match object.is_live() {
            true => object.name.clone(),
            false => format!("{}#{}", object.name, object.generation),
        };
        Self {
            object,
            key: key.into(),
        }
    }

    pub fn when(&self) -> &str {
        let o = &self.object;
        [&o.soft_delete_time, &o.time_deleted, &o.updated]
            .into_iter()
            .find(|t| !t.is_empty())
            .map_or("", |t| t)
    }
}

pub enum Line<'a> {
    Folder(&'a SharedString),
    File(&'a File),
}

impl Line<'_> {
    pub fn key(&self) -> SharedString {
        match self {
            Line::Folder(name) => (*name).clone(),
            Line::File(f) => f.key.clone(),
        }
    }

    /// The full name in the bucket.
    pub fn name(&self) -> &str {
        match self {
            Line::Folder(name) => name,
            Line::File(f) => &f.object.name,
        }
    }
}

/// The rows that have arrived, folders first.
#[derive(Default, Clone)]
pub struct Rows {
    /// The folder that is shown. Names are written without it.
    base: String,
    folders: Vec<SharedString>,
    files: Vec<File>,
    pub next: Option<String>,
    pub pages: usize,
    /// Whether anything was deleted in the folders is not known.
    pub unsure: bool,
    pub sort: Option<(By, bool)>,
    /// Places in `files`, in the order of the screen.
    order: Vec<u32>,
    /// How much of their folder all files share, when some are in folders below this one.
    shared: Option<usize>,
}

impl Rows {
    pub fn new(base: &str, sort: Option<(By, bool)>) -> Self {
        Self {
            base: base.to_string(),
            sort,
            ..Self::default()
        }
    }

    pub fn len(&self) -> usize {
        self.folders.len() + self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Nothing more to load, and nothing left out.
    pub fn complete(&self) -> bool {
        self.next.is_none()
    }

    pub fn wants_all(&self) -> bool {
        self.sort.is_some_and(|s| s != (By::Name, false)) && !self.complete() && self.len() < MOST
    }

    pub fn add(&mut self, page: Page, pages: usize) {
        for name in page.folders {
            self.add_folder(name);
        }
        for o in page.files {
            if !o.is_folder_marker() {
                self.files.push(File::new(o));
            } else if o.name != self.base {
                self.add_folder(o.name);
            }
        }
        self.next = page.next;
        self.pages += pages;
        self.shared = shared(self.files.iter().map(|f| parent(self.short(&f.object.name))));
        self.arrange();
    }

    /// How many bytes of the folder of a file are the same in all rows. None when all files are in
    /// the folder on screen.
    pub fn shared(&self) -> Option<usize> {
        self.shared
    }

    fn add_folder(&mut self, name: String) {
        // The same folder can be named by two pages.
        if self.folders.iter().rev().take(2000).all(|f| f.as_ref() != name) {
            self.folders.push(name.into());
        }
    }

    pub fn arrange(&mut self) {
        // Folders have a name only, so only that turns them around.
        let down = self.sort == Some((By::Name, true));
        self.folders.sort_by(|a, b| if down { b.cmp(a) } else { a.cmp(b) });
        let files = &self.files;
        self.order = (0..files.len() as u32).collect();
        // Half of the names in another order would only confuse.
        let Some((by, down)) = self.sort.filter(|_| !self.wants_all()) else {
            return;
        };
        self.order.sort_by(|a, b| {
            let (a, b) = (&files[*a as usize], &files[*b as usize]);
            compare(a, b, by, down).then_with(|| a.key.cmp(&b.key))
        });
    }

    pub fn line(&self, row: usize) -> Option<Line<'_>> {
        match row.checked_sub(self.folders.len()) {
            None => self.folders.get(row).map(Line::Folder),
            Some(i) => Some(Line::File(&self.files[*self.order.get(i)? as usize])),
        }
    }

    pub fn find(&self, key: &str) -> Option<usize> {
        (0..self.len()).find(|i| self.line(*i).is_some_and(|l| l.key() == key))
    }

    /// The name as it is shown in this folder.
    pub fn short<'a>(&self, name: &'a str) -> &'a str {
        match below(name, &self.base) {
            "" => leaf(name),
            rest => rest,
        }
    }

    /// The line below the table.
    pub fn summary(&self, spot: &Spot) -> String {
        let mut parts = vec![];
        if !self.folders.is_empty() {
            parts.push(plural(self.folders.len() as i128, "folder", "folders"));
        }
        if !self.files.is_empty() || parts.is_empty() {
            parts.push(plural(self.files.len() as i128, "file", "files"));
        }
        let what = parts.join(" and ");
        let what = match (spot.deleted, spot.is_search()) {
            (true, _) if self.unsure => {
                let folders = plural(self.folders.len() as i128, "folder", "folders");
                let files = plural(self.files.len() as i128, "file", "files");
                format!("{files} deleted here, and {folders} that may hold deleted files")
            }
            (true, _) => format!("{what} deleted here"),
            (_, true) => format!("Found {what}"),
            _ => what,
        };
        match self.complete() {
            true => format!("{what}, all loaded"),
            false if self.len() >= MOST && self.sort.is_some() => {
                format!("{what} loaded. There are more: only these are sorted")
            }
            false => format!("{what} so far, more below"),
        }
    }
}

fn shared<'a>(mut folders: impl Iterator<Item = &'a str>) -> Option<usize> {
    let first = folders.next()?;
    let (mut same, mut below) = (first.len(), !first.is_empty());
    for f in folders {
        below |= !f.is_empty();
        let bytes = first[..same].bytes().zip(f.bytes());
        let n = bytes.take_while(|(a, b)| a == b).count();
        // Only whole folders.
        same = first.as_bytes()[..n]
            .iter()
            .rposition(|b| *b == b'/')
            .map_or(0, |i| i + 1);
    }
    below.then_some(same)
}

fn compare(a: &File, b: &File, by: By, down: bool) -> Ordering {
    let turn = |o: Ordering| if down { o.reverse() } else { o };
    let text = |a: &str, b: &str| match (a.is_empty(), b.is_empty()) {
        (false, false) => turn(a.cmp(b)),
        // Nothing stays last, whichever way it goes.
        (a, b) => a.cmp(&b),
    };
    match by {
        By::Name => turn(a.key.cmp(&b.key)),
        By::Size => turn(a.object.size.cmp(&b.object.size)),
        By::Type => text(&a.object.content_type, &b.object.content_type),
        By::Changed => text(a.when(), b.when()),
        By::Class => text(&a.object.storage_class, &b.object.storage_class),
    }
}

/// What the selected rows are together: "2 folders and 3 files, 1.2 MB".
pub fn picked(folders: usize, files: &[&Object]) -> String {
    let size = files.iter().map(|o| o.size).sum();
    match (folders, files.len()) {
        (0, n) => format!("{}, {}", plural(n as i128, "file", "files"), bytes(size)),
        (f, 0) => plural(f as i128, "folder", "folders"),
        (f, n) => format!(
            "{} and {}, {}",
            plural(f as i128, "folder", "folders"),
            plural(n as i128, "file", "files"),
            bytes(size)
        ),
    }
}

/// How far a sort that needs every name is.
pub fn loading_all(have: usize) -> String {
    format!("Loading every name to sort them: {} so far", count(have as i128))
}

/// The place an address in the search box points at, with the row to select.
pub fn go_to(text: &str) -> Option<Spot> {
    Some(match address(text)? {
        Address::Folder(place) => Spot::at(place),
        Address::File { bucket, name } => Spot {
            selected: vec![name.clone()],
            ..Spot::at(Place::new(bucket, parent(&name)))
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_folders_of_all_files_share_is_known() {
        let of = |all: &[&str]| shared(all.iter().copied());
        assert_eq!(of(&[]), None);
        assert_eq!(of(&["", ""]), None);
        assert_eq!(of(&["", "a/"]), Some(0));
        assert_eq!(of(&["a/bee/x/", "a/be/", "a/bee/y/"]), Some(2));
        assert_eq!(of(&["é/a/", "è/a/"]), Some(0), "whole letters only");
        assert_eq!(of(&["a/b/"]), Some(4));
    }

    fn file(name: &str, size: u64, kind: &str) -> Object {
        Object {
            name: name.into(),
            size,
            content_type: kind.into(),
            updated: format!("2026-01-0{}T00:00:00Z", size % 9 + 1),
            ..Object::default()
        }
    }

    fn page(folders: &[&str], files: Vec<Object>, next: Option<&str>) -> Page {
        Page {
            folders: folders.iter().map(|f| f.to_string()).collect(),
            files,
            next: next.map(Into::into),
        }
    }

    fn names(r: &Rows) -> Vec<String> {
        (0..r.len()).map(|i| r.line(i).unwrap().name().to_string()).collect()
    }

    #[test]
    fn folders_come_first_and_the_marker_of_the_folder_is_left_out() {
        let mut r = Rows::new("a/", None);
        r.add(
            page(&["a/z/"], vec![file("a/", 0, ""), file("a/1", 5, "")], Some("t")),
            1,
        );
        r.add(page(&["a/z/"], vec![file("a/2", 1, "")], None), 1);
        assert_eq!(names(&r), ["a/z/", "a/1", "a/2"]);
        assert_eq!(r.short("a/z/"), "z/");
        assert_eq!(r.summary(&Spot::default()), "1 folder and 2 files, all loaded");
    }

    #[test]
    fn sorting_keeps_folders_first_and_nothing_last() {
        let files = vec![file("a", 5, ""), file("b", 9, "x/y"), file("c", 1, "a/b")];
        let mut r = Rows::new("", None);
        r.add(page(&["f/", "g/"], files, None), 1);
        let mut by = |b, down| {
            r.sort = Some((b, down));
            r.arrange();
            names(&r).join(" ")
        };
        assert_eq!(by(By::Size, false), "f/ g/ c a b");
        assert_eq!(by(By::Size, true), "f/ g/ b a c");
        assert_eq!(by(By::Type, false), "f/ g/ c b a");
        assert_eq!(by(By::Type, true), "f/ g/ b c a");
        assert_eq!(by(By::Name, true), "g/ f/ c b a");
    }

    #[test]
    fn a_sort_waits_for_every_name() {
        let mut r = Rows::new("", Some((By::Size, false)));
        r.add(page(&[], vec![file("a", 5, ""), file("b", 1, "")], Some("t")), 1);
        assert!(r.wants_all());
        assert_eq!(names(&r), ["a", "b"], "not in a half order");
        r.add(page(&[], vec![file("c", 0, "")], None), 1);
        assert!(!r.wants_all());
        assert_eq!(names(&r), ["c", "b", "a"]);
    }

    #[test]
    fn a_search_asks_the_server_for_the_right_names() {
        let mut s = Spot::at(Place::new("b", "logs/"));
        s.search = " 2026".into();
        assert_eq!((s.listing().prefix.as_str(), s.listing().deep), ("logs/2026", false));
        s.deep = true;
        assert_eq!(s.listing().glob.as_deref(), Some("logs/**2026**"));
        s.search.clear();
        assert_eq!((s.listing().prefix.as_str(), s.listing().glob), ("logs/", None));
    }

    #[test]
    fn back_and_forward_keep_what_was_selected() {
        let spot = |f: &str| Spot::at(Place::new("b", f));
        let mut t = Trail::default();
        t.leave(Spot {
            selected: vec!["x/".into()],
            ..spot("")
        });
        let back = t.step(true, spot("x/")).unwrap();
        assert_eq!((back.place.folder.as_str(), back.selected.len()), ("", 1));
        assert!(!t.can(true) && t.can(false));
        assert_eq!(t.step(false, back.clone()).unwrap().place.folder, "x/");
        t.leave(spot("x/"));
        assert!(!t.can(false), "a new way forgets the old one");
    }

    #[test]
    fn an_address_opens_the_folder_with_the_file_selected() {
        let s = go_to("gs://media/a/b.png").unwrap();
        assert_eq!(
            (s.place, s.selected),
            (Place::new("media", "a/"), vec!["a/b.png".to_string()])
        );
        assert!(go_to("invoice").is_none());
    }

    #[test]
    fn recent_places_have_no_doubles() {
        let mut m = Memory::default();
        for f in ["a/", "b/", "a/"] {
            m.visit(&Place::new("x", f));
        }
        let folders: Vec<_> = m.recent.iter().map(|p| p.folder.as_str()).collect();
        assert_eq!(folders, ["a/", "b/"]);
    }

    #[test]
    fn a_hundred_thousand_rows_are_sorted_in_a_moment() {
        let files = (0..100_000)
            .map(|i| file(&format!("f{i:06}"), i * 7919 % 99_991, ""))
            .collect();
        let mut r = Rows::new("", Some((By::Size, true)));
        let started = std::time::Instant::now();
        r.add(page(&[], files, None), 100);
        assert!(started.elapsed().as_millis() < 1500);
        let size = |i| match r.line(i) {
            Some(Line::File(f)) => f.object.size,
            _ => 0,
        };
        assert!(size(0) > size(50_000) && size(50_000) > size(99_999));
    }
}
