//! What Cmd+K offers of this tool: its buckets, the places visited lately, and its commands.

use super::deeds::DEEDS;
use super::state::{Sheet, Spot, go_to};
use super::view::StorageView;
use crate::state::PaletteEntry;
use cloud_core::Remote;
use cloud_core::storage::place::Place;
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Entity, SharedString, Window};
use std::rc::Rc;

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
    ) {
        let view = self.view.clone();
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys,
            run: Rc::new(move |window, cx| view.update(cx, |v, cx| run(v, window, cx))),
        });
    }

    fn place(&mut self, label: String, detail: &'static str, icon: IconName, place: Place) {
        self.add(label, detail, icon, None, move |v, window, cx| {
            v.go(Spot::at(place.clone()), window, cx);
            v.focus_files(window, cx);
        });
    }
}

impl StorageView {
    pub fn palette(&self, view: &Entity<Self>, cx: &App) -> Vec<PaletteEntry> {
        let mut out = Offers { view, list: vec![] };
        for p in self.memory.recent.iter().filter(|p| !p.is_top()) {
            out.place(p.gs(), "Recent folder", IconName::Folder, p.clone());
        }
        out.add("Find a bucket", "", IconName::Search, Some("cmd-o"), Self::find_bucket);
        out.add(
            "Show or hide the buckets",
            "",
            IconName::PanelLeft,
            Some("cmd-b"),
            Self::toggle_buckets,
        );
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
            for (label, icon, run) in CHANGES {
                out.add(label, bucket.clone(), icon, None, run);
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
            );
        }
        out.list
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
            run: Rc::new(move |window, cx| {
                view.update(cx, |v, cx| {
                    v.go_hunting(to.clone(), window, cx);
                    v.focus_files(window, cx);
                })
            }),
        })
    }

    pub fn palette_gap(&self, cx: &App) -> Option<String> {
        match &self.catalog.read(cx).buckets.value {
            Remote::Failed(_, None) => Some("The buckets could not be loaded, so they are missing here.".into()),
            v if v.value().is_none() => Some("Buckets are still loading.".into()),
            _ => None,
        }
    }
}
