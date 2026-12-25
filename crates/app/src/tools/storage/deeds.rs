//! What can be done with the selected rows: one list for the toolbar, the menu, the keys and Cmd+K.

use cloud_core::storage::Object;
use cloud_core::storage::place::leaf;
use cloud_core::storage::words::things;
use gpui_kit::assets::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Open,
    Download,
    DownloadTo,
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

    /// A softly deleted file has to be restored before it can be read.
    pub fn is_readable(&self) -> bool {
        !self.is_empty()
            && self.files.iter().all(|o| o.soft_delete_time.is_empty())
            && (!self.deleted || self.folders.is_empty())
    }

    /// "invoices/", "a.pdf" or "3 files".
    pub fn name(&self) -> String {
        match (&self.folders[..], &self.files[..]) {
            ([], [o]) => leaf(&o.name).to_string(),
            ([f], []) => leaf(f).to_string(),
            (f, o) => things(f.len(), o.len()),
        }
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
    a(
        Deed::OpenElsewhere,
        "Open with another app",
        IconName::ExternalLink,
        None,
        |p| p.one_file().is_some() && p.is_readable(),
    ),
    new_part(a(
        Deed::Download,
        "Download",
        IconName::Download,
        Some("cmd-d"),
        Picked::is_readable,
    )),
    a(
        Deed::DownloadTo,
        "Download to another folder",
        IconName::FolderDown,
        Some("cmd-shift-d"),
        Picked::is_readable,
    ),
    new_part(a(
        Deed::CopyAddress,
        "Copy the gs:// address",
        IconName::Copy,
        Some("cmd-shift-c"),
        |p| !p.is_empty(),
    )),
];
