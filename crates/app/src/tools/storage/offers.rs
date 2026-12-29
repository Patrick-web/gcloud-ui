//! What Cmd+K offers of this tool: its buckets, the places visited lately, and its commands.

use super::deeds::DEEDS;
use super::state::{Sheet, Spot, go_to};
use super::view::StorageView;
use crate::state::{Leads, PaletteEntry, PalettePage};
use cloud_core::Remote;
use cloud_core::storage::place::Place;
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Entity, SharedString, Window};
use std::rc::Rc;

const BUCKETS: PalettePage = PalettePage {
    name: "Buckets",
    find: "Find a bucket",
    no_match: "No bucket matches",
    none: "No buckets",
};

type Run = fn(&mut StorageView, &mut Window, &mut Context<StorageView>);

const CHANGES: [(&str, IconName, Run); 3] = [
    (
        "Change the settings of this bucket",
        IconName::Settings2,
        StorageView::edit_settings,
    ),
    (
        "Turn versioning on or off",
        IconName::Undo2,
        StorageView::switch_versioning,
    ),
    ("Add a lifecycle rule", IconName::Plus, StorageView::add_rule),
];

struct Offers<'a> {
    view: &'a Entity<StorageView>,
    list: Vec<PaletteEntry>,
}

impl Offers<'_> {
    fn add(
        &mut self,
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        icon: IconName,
        keys: Option<&'static str>,
        run: impl Fn(&mut StorageView, &mut Window, &mut Context<StorageView>) + 'static,
    ) -> &mut PaletteEntry {
        let view = self.view.clone();
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| view.update(cx, |v, cx| run(v, window, cx)))),
        });
        self.list.last_mut().expect("just added")
    }

    /// A line that opens a page of the palette.
    fn page(
        &mut self,
        label: &'static str,
        detail: String,
        icon: IconName,
        keys: Option<&'static str>,
        to: &'static PalettePage,
    ) {
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Page(to),
        });
    }

    fn place(&mut self, label: String, detail: &'static str, icon: IconName, place: Place) -> &mut PaletteEntry {
        self.add(label, detail, icon, None, move |v, window, cx| {
            v.go(Spot::at(place.clone()), window, cx);
            v.focus_files(window, cx);
        })
    }
}

impl StorageView {
    pub fn palette(&self, view: &Entity<Self>, cx: &App) -> Vec<PaletteEntry> {
        let mut out = Offers { view, list: vec![] };
        out.page(
            "Open another bucket…",
            String::new(),
            IconName::Archive,
            Some("cmd-o"),
            &BUCKETS,
        );
        for p in self.memory.recent.iter().filter(|p| !p.is_top()) {
            out.place(p.gs(), "Recent folder", IconName::Folder, p.clone());
        }
        out.add("All buckets", "", IconName::List, None, Self::all_buckets);
        let list = self.memory.list;
        let other = if list {
            "Show files in columns"
        } else {
            "Show files as a list"
        };
        out.add(other, "", IconName::Columns3, None, move |this, window, cx| {
            this.set_list(!list, window, cx)
        });
        if self.has_place(cx) {
            for (sheet, label, icon, keys) in [
                (Sheet::Files, "Files of this bucket", IconName::Folder, "alt-cmd-1"),
                (
                    Sheet::Settings,
                    "Settings of this bucket",
                    IconName::Settings,
                    "alt-cmd-2",
                ),
                (
                    Sheet::Access,
                    "Who has access to this bucket",
                    IconName::Users,
                    "alt-cmd-3",
                ),
            ] {
                if self.sheet(cx) != sheet {
                    let bucket = self.spot(cx).place.bucket.clone();
                    out.add(label, bucket, icon, Some(keys), move |v, window, cx| {
                        v.show_sheet(sheet, window, cx)
                    });
                }
            }
            let bucket = self.spot(cx).place.bucket.clone();
            if self.sheet(cx) == Sheet::Files && !self.spot(cx).deleted {
                let here = self.spot(cx).place.gs();
                out.add(
                    "Count the size of this folder",
                    here,
                    IconName::Sigma,
                    None,
                    Self::measure_here,
                );
            }
            if self.sheet(cx) == Sheet::Files {
                self.offer_looks(&mut out, cx);
            }
            for (label, icon, run) in CHANGES {
                out.add(label, bucket.clone(), icon, None, run);
            }
            let rules = self.shown_bucket(cx).map_or(0, |b| b.lifecycle.rule.len());
            for i in 0..rules {
                let label = format!("Remove lifecycle rule {}", i + 1);
                out.add(label, bucket.clone(), IconName::Trash, None, move |v, window, cx| {
                    v.remove_rule(i, window, cx)
                });
            }
            out.add(
                "Search this folder",
                "",
                IconName::Search,
                Some("cmd-f"),
                |v, window, cx| v.focus_search(None, window, cx),
            );
            out.add(
                "Search in subfolders too",
                "",
                IconName::Search,
                Some("cmd-shift-f"),
                |v, window, cx| v.focus_search(Some(true), window, cx),
            );
        }
        self.offer_deeds(&mut out, cx);
        for b in self.catalog.read(cx).list() {
            out.place(
                b.name.clone(),
                "Bucket",
                IconName::Archive,
                Place::new(b.name.clone(), ""),
            )
            .page = Some(&BUCKETS);
        }
        out.list
    }

    /// Other ways to look at the folder.
    fn offer_looks(&self, out: &mut Offers, cx: &App) {
        let deleted = self.spot(cx).deleted;
        let (label, icon) = match deleted {
            true => ("Show the files that are there", IconName::Folder),
            false => ("Show deleted files", IconName::ArchiveRestore),
        };
        out.add(label, "", icon, None, move |v, window, cx| {
            v.set_deleted(!deleted, window, cx)
        });
        out.add(
            "Show or hide the details",
            "",
            IconName::PanelRight,
            Some("space"),
            Self::toggle_details,
        );
        if !self.spot(cx).place.folder.is_empty() {
            out.add(
                "Go to the folder above",
                "",
                IconName::ArrowUp,
                Some("cmd-up"),
                Self::folder_above,
            );
        }
    }

    /// What fits the selected rows, and what always does.
    fn offer_deeds(&self, out: &mut Offers, cx: &App) {
        let picked = self.picked(cx);
        if !picked.is_empty() {
            for d in DEEDS.iter().filter(|d| (d.fits)(&picked)) {
                let deed = d.deed;
                out.add(d.label, picked.name(), d.icon, d.keys, move |v, window, cx| {
                    v.do_it(deed, window, cx)
                });
            }
        }
        if self.can_upload(cx) {
            let here = self.spot(cx).place.gs();
            out.add(
                "Upload files or folders",
                here,
                IconName::Upload,
                Some("cmd-u"),
                Self::choose_uploads,
            );
        }
        let transfers = self.transfers.read(cx);
        if !transfers.running().is_empty() {
            out.add("Stop every transfer", "", IconName::CircleX, None, |v, _, cx| {
                v.transfers.update(cx, |t, cx| t.stop_all(cx))
            });
        }
        if transfers.has_finished() {
            out.add("Clear the finished transfers", "", IconName::X, None, |v, _, cx| {
                v.transfers.update(cx, |t, cx| t.clear_finished(cx))
            });
        }
    }

    /// `gs://…` and the web addresses of Cloud Storage.
    pub fn read_address(view: &Entity<Self>, text: &str) -> Option<PaletteEntry> {
        let to = go_to(text)?;
        let name = to.selected.first().cloned().unwrap_or_else(|| to.place.folder.clone());
        let view = view.clone();
        Some(PaletteEntry {
            label: format!("Go to gs://{}/{name}", to.place.bucket).into(),
            detail: "Address".into(),
            icon: IconName::ArrowRight,
            production: false,
            keys: None,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| {
                view.update(cx, |v, cx| {
                    v.go_hunting(to.clone(), window, cx);
                    v.focus_files(window, cx);
                })
            })),
        })
    }

    /// The folder on screen, or the one file that is selected in it.
    pub fn place(&self, cx: &App) -> Option<String> {
        let spot = self.spot(cx);
        let bucket = &spot.place.bucket;
        if bucket.is_empty() {
            return None;
        }
        let file = self.picked(cx).one_file().map(cloud_core::storage::Object::gs);
        Some(file.unwrap_or_else(|| spot.place.gs()))
    }

    pub fn return_to(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(to) = go_to(place) {
            self.go_hunting(to, window, cx);
            self.focus_files(window, cx);
        }
    }

    pub fn palette_gap(&self, cx: &App) -> Option<String> {
        match &self.catalog.read(cx).buckets.value {
            Remote::Failed(_, None) => Some("The buckets could not be loaded, so they are missing here.".into()),
            v if v.value().is_none() => Some("Buckets are still loading.".into()),
            _ => None,
        }
    }
}
