//! What can be done with the selected rows: one list for the toolbar, the menu, the keys and Cmd+K.

use cloud_core::storage::Object;
use gpui_kit::assets::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Open,
    Download,
    OpenElsewhere,
    CopyAddress,
}

/// The rows that something is done with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    pub folders: Vec<String>,
    pub files: Vec<Object>,
    /// Rows of deleted files.
    pub deleted: bool,
}

impl Picked {
    pub fn len(&self) -> usize {
        self.folders.len() + self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn one_file(&self) -> Option<&Object> {
        match (&self.folders[..], &self.files[..]) {
            ([], [o]) => Some(o),
            _ => None,
        }
    }
}

pub struct About {
    pub deed: Deed,
    pub label: &'static str,
    pub icon: IconName,
    pub keys: Option<&'static str>,
    /// Begins a new part of the menu.
    pub part: bool,
    pub fits: fn(&Picked) -> bool,
}

const fn a(
    deed: Deed,
    label: &'static str,
    icon: IconName,
    keys: Option<&'static str>,
    fits: fn(&Picked) -> bool,
) -> About {
    About {
        deed,
        label,
        icon,
        keys,
        part: false,
        fits,
    }
}

const fn new_part(mut about: About) -> About {
    about.part = true;
    about
}

pub const DEEDS: &[About] = &[
    a(Deed::Open, "Open", IconName::ArrowRight, Some("enter"), |p| {
        p.len() == 1
    }),
    new_part(a(
        Deed::CopyAddress,
        "Copy the gs:// address",
        IconName::Copy,
        Some("cmd-shift-c"),
        |p| !p.is_empty(),
    )),
];
