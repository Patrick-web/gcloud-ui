//! Files on their way in and out: where they go, and the question before an upload.

use super::catalog::api;
use super::deeds::Picked;
use super::files::icon;
use super::jobs::{Verb, downloads};
use super::preview::shelf;
use super::preview::still::{Source, stills};
use super::state::Sheet;
use super::transfers::Order;
use super::view::StorageView;
use crate::shell::questions;
use crate::ui::facts::Fact;
use crate::ui::files::{FileLine, Stills};
use crate::ui::prompt::Confirm;
use crate::ui::{disk, notice};
use cloud_core::format::{bytes, count, plural};
use cloud_core::storage::place::{self, leaf};
use cloud_core::storage::{kind, local};
use cloud_gcp::storage::jobs::{Work, everything, files_on_disk};
use cloud_gcp::storage::{At, Show};
use gpui_kit::{App, AppContext as _, Context, Window};
use std::path::{Path, PathBuf};

/// The chosen folder as one would say it: "Downloads", or the whole path.
fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// The first names, and how many more there are.
pub fn some_names(names: impl ExactSizeIterator<Item = impl Into<String>>) -> String {
    const MOST: usize = 8;
    let more = names.len().saturating_sub(MOST);
    let mut lines: Vec<String> = names.take(MOST).map(Into::into).collect();
    if more > 0 {
        lines.push(format!("and {} more", count(more as i128)));
    }
    lines.join("\n")
}

/// A file in a question: its kind, its name below where one is, and its size.
pub fn file_line(name: &str, below: &str, content_type: &str, size: u64) -> FileLine {
    FileLine {
        icon: icon(kind::kind(content_type, name)),
        name: place::below(name, below).to_string().into(),
        detail: bytes(size).into(),
    }
}

impl StorageView {
    /// False when the question to switch editing on has to be answered first. After it comes `again`.
    pub(super) fn may_change(
        &self,
        again: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let view = cx.weak_entity();
        let again = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| again(this, window, cx)).ok();
        };
        questions::may_change(&self.project, again, window, cx)
    }

    pub(super) fn at(&self, cx: &App) -> At {
        self.catalog.read(cx).at(&self.spot(cx).place.bucket)
    }

    // Out

    pub(super) fn download(
        &mut self,
        picked: Picked,
        to: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if picked.is_empty() {
            notice::warn("Select what to download first", window, cx);
            return;
        }
        if !picked.is_readable() {
            notice::warn("Restore deleted files first, then download them", window, cx);
            return;
        }
        let dir = to.unwrap_or_else(|| disk::whole_path(&disk::downloads(cx)));
        let (api, at) = (api(cx), self.at(cx));
        let base = self.spot(cx).place.folder.clone();
        let one = picked.one_file().is_some();
        let what = picked.name();
        // One thing is shown itself, several are shown in their folder.
        let show = match (one, &picked.folders[..]) {
            (true, _) => dir.join(local::path_for(&what)),
            (false, [_]) if picked.files.is_empty() => dir.join(local::path_for(&what)),
            _ => dir.clone(),
        };
        let order = Order {
            verb: Verb::Download,
            what: format!("{} to {}", what.trim_end_matches('/'), folder_name(&dir)),
            buckets: vec![],
            becomes: vec![],
            folder: Some(show),
            prepare: Box::new(move |meter| {
                Box::pin(async move {
                    let mut all = picked.files;
                    for folder in &picked.folders {
                        all.extend(everything(api.as_ref(), &at, folder, Show::Live, &meter).await?);
                    }
                    Ok(downloads(&at, all, &base, one, &dir))
                })
            }),
        };
        self.transfers.update(cx, |t, cx| t.start(order, cx));
    }

    pub(super) fn choose_folder(&mut self, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        if !picked.is_readable() {
            self.download(picked, None, window, cx);
            return;
        }
        let answer = disk::pick(false, true, false, "Download here", cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(paths) = answer.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                // The next download goes there too.
                disk::remember_downloads(&dir, cx);
                this.download(picked, Some(dir), window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Downloads one file into a private folder and opens it with the app the Mac has for it.
    pub(super) fn open_elsewhere(&mut self, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        let Some(object) = picked.one_file().filter(|_| picked.is_readable()).cloned() else {
            return;
        };
        let dir = match shelf(cx).and_then(|s| tempfile::Builder::new().tempdir_in(s)) {
            Ok(dir) => dir.keep(),
            Err(e) => {
                notice::failed(format!("This Mac has no room to open the file: {e}"), window, cx);
                return;
            }
        };
        let at = self.at(cx);
        let work = downloads(&at, vec![object], "", true, &dir);
        let path = work.first().map(|w| PathBuf::from(w.goes_to()));
        let order = Order {
            verb: Verb::Open,
            what: picked.name(),
            buckets: vec![],
            becomes: vec![],
            folder: path,
            prepare: Box::new(move |_| Box::pin(async move { Ok(work) })),
        };
        self.transfers.update(cx, |t, cx| t.start(order, cx));
    }

    // In

    pub(super) fn can_upload(&self, cx: &App) -> bool {
        self.has_place(cx) && !self.spot(cx).deleted && self.sheet(cx) == Sheet::Files
    }

    pub(super) fn choose_uploads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_upload(cx) {
            notice::warn("Open the folder to upload into first", window, cx);
            return;
        }
        if !self.may_change(Self::choose_uploads, window, cx) {
            return;
        }
        let answer = disk::pick(true, true, true, "Choose", cx);
        cx.spawn_in(window, async move |this, cx| {
            if let Some(paths) = answer.await {
                this.update_in(cx, |this, window, cx| this.ask_upload(paths, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// Says what goes where before anything is sent.
    pub(super) fn ask_upload(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let again = paths.clone();
        if !self.may_change(move |v, w, cx| v.ask_upload(again.clone(), w, cx), window, cx) {
            return;
        }
        let place = self.spot(cx).place.clone();
        let at = self.at(cx);
        let folder = place.folder.clone();
        let look = cx.background_spawn(async move { files_on_disk(&paths, &folder) });
        cx.spawn_in(window, async move |this, cx| {
            let found = look.await;
            this.update_in(cx, |this, window, cx| {
                let files = match found {
                    Ok(files) if files.is_empty() => {
                        notice::warn("There are no files in it", window, cx);
                        return;
                    }
                    Ok(files) => files,
                    Err(e) => {
                        notice::failed(format!("The files could not be read: {e}"), window, cx);
                        return;
                    }
                };
                let size: u64 = files.iter().map(|(_, size, _)| size).sum();
                let many = plural(files.len() as i128, "file", "files");
                let (what, action) = match &files[..] {
                    [(_, _, name)] => (leaf(name).to_string(), "Upload".to_string()),
                    _ => (many.clone(), format!("Upload {many}")),
                };
                let lines = files
                    .iter()
                    .take(Stills::most())
                    .map(|(_, size, name)| file_line(name, &place.folder, kind::content_type(name), *size))
                    .collect();
                let sources = files.iter().map(|(from, size, _)| Source::local(from.clone(), *size));
                let pictures = stills(sources, cx);
                let work: Vec<Work> = files
                    .into_iter()
                    .map(|(from, size, name)| Work::Upload {
                        at: at.clone(),
                        from,
                        size,
                        name,
                        over: None,
                    })
                    .collect();
                let transfers = this.transfers.clone();
                let (files, bucket) = (work.len(), place.bucket.clone());
                Confirm::new(format!("Upload {what}?"), action)
                    .fact("To", Fact::Place(place.gs().into()))
                    .fact("Size", bytes(size))
                    .files(lines, files)
                    .stills(pictures)
                    .ask(
                        move |_, cx| {
                            let work = work.clone();
                            let order = Order {
                                verb: Verb::Upload,
                                what: format!("{what} to {}", place.gs()),
                                buckets: vec![bucket.clone()],
                                becomes: vec![],
                                folder: None,
                                prepare: Box::new(move |_| Box::pin(async move { Ok(work) })),
                            };
                            transfers.update(cx, |t, cx| t.start(order, cx));
                        },
                        window,
                        cx,
                    );
            })
            .ok();
        })
        .detach();
    }
}
