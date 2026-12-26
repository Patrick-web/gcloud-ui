//! The whole tool for one project: the buckets on the left, the folder beside them.

use super::ID;
use super::about::About;
use super::actions::*;
use super::ask::{self, Ask};
use super::buckets::{Buckets, BucketsEvent};
use super::catalog::Catalog;
use super::deeds::{DEEDS, Deed, Picked};
use super::details::{Details, DetailsEvent};
use super::edit::{Edit, Subject};
use super::files::{Files, FilesEvent};
use super::link::Link;
use super::state::{Memory, Sheet, Spot, Trail, go_to};
use super::transfers::{Transfers, TransfersEvent};
use crate::state::AppState;
use crate::tools::PathPart;
use crate::ui::controls::Tone;
use crate::ui::controls::{search_field, segments};
use crate::ui::roles::roles;
use crate::ui::text::{TEXT, measure, middle};
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, notice, states};
use cloud_core::console;
use cloud_core::storage::place::{Place, leaf};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, Toggle, ToggleVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, ExternalPaths, FocusHandle, Focusable, Pixels, Role, Subscription, Task, TestSupportExt as _,
    Window, div, rems,
};
use std::rc::Rc;
use std::time::Duration;

const SHEETS: [(Sheet, &str); 3] = [
    (Sheet::Files, "Files"),
    (Sheet::Settings, "Settings"),
    (Sheet::Access, "Access"),
];

#[derive(Default, Clone, Copy)]
struct Hides {
    files: bool,
    buckets: bool,
}

pub struct StorageView {
    pub(super) project: String,
    pub(super) catalog: Entity<Catalog>,
    pub(super) memory: Memory,
    trail: Trail,
    focus: FocusHandle,
    pub(super) buckets: Entity<Buckets>,
    pub(super) files: Entity<Files>,
    pub(super) details: Entity<Details>,
    about: Entity<About>,
    pub(super) transfers: Entity<Transfers>,
    search: Entity<InputState>,
    /// Looks for what a question is about.
    pub(super) planning: Option<Task<()>>,
    /// Waits until the typing pauses.
    typing: Option<Task<()>>,
    panes: Entity<ResizableState>,
    /// The text size and the panes that were laid out.
    laid_out: (Pixels, bool, bool),
    /// What the details hide, for lack of room or because they fill the window.
    hides: Hides,
    _subscriptions: Vec<Subscription>,
}

impl StorageView {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let memory: Memory = AppState::settings(cx)
            .tool_state(&project, ID)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let catalog = cx.new(|cx| Catalog::new(&project, cx));
        let buckets = {
            let (project, catalog) = (project.clone(), catalog.clone());
            cx.new(|cx| Buckets::new(project, catalog, window, cx))
        };
        let files = {
            let catalog = catalog.clone();
            cx.new(|cx| Files::new(catalog, window, cx))
        };
        let details = {
            let catalog = catalog.clone();
            cx.new(|cx| Details::new(catalog, window, cx))
        };
        let about = {
            let catalog = catalog.clone();
            cx.new(|cx| About::new(catalog, cx))
        };
        let transfers = {
            let (project, catalog) = (project.clone(), catalog.clone());
            cx.new(|_| Transfers::new(project, catalog, window))
        };
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search this folder"));
        let subscriptions = vec![
            cx.observe(&catalog, |_, _, cx| cx.notify()),
            cx.observe(&files, |_, _, cx| cx.notify()),
            cx.subscribe_in(&buckets, window, |this, _, e: &BucketsEvent, window, cx| {
                let (bucket, enter) = match e {
                    BucketsEvent::Open { bucket, enter } => (bucket, *enter),
                    BucketsEvent::Go(spot) => {
                        this.go_hunting(spot.clone(), window, cx);
                        this.focus_files(window, cx);
                        return;
                    }
                };
                if this.spot(cx).place != Place::new(bucket, "") || this.spot(cx).is_search() {
                    this.go(Spot::at(Place::new(bucket, "")), window, cx);
                }
                if enter {
                    this.focus_files(window, cx);
                }
            }),
            cx.subscribe_in(&files, window, Self::on_files),
            cx.observe(&details, |_, _, cx| cx.notify()),
            cx.subscribe_in(&details, window, Self::on_details),
            cx.observe(&transfers, |_, _, cx| cx.notify()),
            cx.subscribe_in(&transfers, window, Self::on_transfers),
            cx.subscribe_in(&search, window, Self::on_search),
        ];
        let mut this = Self {
            project,
            catalog,
            memory,
            trail: Trail::default(),
            focus: cx.focus_handle(),
            buckets,
            files,
            details,
            about,
            transfers,
            search,
            planning: None,
            typing: None,
            panes: cx.new(|_| ResizableState::default()),
            laid_out: (window.rem_size(), true, false),
            hides: Hides::default(),
            _subscriptions: subscriptions,
        };
        if let Some(spot) = this.memory.start() {
            this.land(spot, false, window, cx);
        }
        this
    }

    pub(super) fn save(&self, cx: &mut Context<Self>) {
        let state = serde_json::to_value(&self.memory).unwrap_or_default();
        let project = self.project.clone();
        AppState::edit_settings(cx, |s| s.set_tool_state(&project, ID, state));
    }

    pub(super) fn spot<'a>(&self, cx: &'a App) -> &'a Spot {
        &self.files.read(cx).spot
    }

    pub(super) fn has_place(&self, cx: &App) -> bool {
        !self.spot(cx).place.bucket.is_empty()
    }

    // Moving

    /// Goes to a place, and can come back.
    pub fn go(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
        self.land(spot, false, window, cx);
    }

    /// The same for a pasted address, whose file may be far down in its folder.
    pub fn go_hunting(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
        self.land(spot, true, window, cx);
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.has_place(cx) {
            let here = self.files.read(cx).here(cx);
            self.trail.leave(here);
        }
    }

    fn land(&mut self, spot: Spot, hunt: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.typing = None;
        self.memory.visit(&spot.place);
        self.search.update(cx, |s, cx| {
            if s.value().as_ref() != spot.search {
                s.set_value(spot.search.clone(), window, cx);
            }
        });
        let bucket = spot.place.bucket.clone();
        self.catalog.update(cx, |c, cx| c.need_access(&bucket, cx));
        self.buckets.update(cx, |b, cx| b.set_shown(Some(bucket), window, cx));
        let sheet = spot.sheet;
        self.files.update(cx, |f, cx| f.show(spot, hunt, cx));
        let bucket = self.spot(cx).place.bucket.clone();
        self.about.update(cx, |a, cx| a.show(&bucket, sheet, cx));
        self.remember(cx);
        cx.notify();
    }

    /// The files of the bucket, its settings, or who has access.
    pub(super) fn show_sheet(&mut self, sheet: Sheet, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_place(cx) {
            return;
        }
        if self.spot(cx).sheet != sheet {
            let spot = Spot {
                sheet,
                ..self.files.read(cx).here(cx)
            };
            self.go(spot, window, cx);
        }
        self.focus_files(window, cx);
    }

    pub(super) fn sheet(&self, cx: &App) -> Sheet {
        self.spot(cx).sheet
    }

    /// The selected rows, as long as one sees them.
    pub(super) fn picked(&self, cx: &App) -> Picked {
        match self.sheet(cx) {
            Sheet::Files => self.files.read(cx).picked(cx),
            _ => Picked::default(),
        }
    }

    fn remember(&mut self, cx: &mut Context<Self>) {
        self.memory.spot = Some(self.files.read(cx).here(cx));
        self.save(cx);
    }

    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.files.read(cx).here(cx);
        if let Some(spot) = self.trail.step(back, here) {
            self.land(spot, false, window, cx);
            self.focus_files(window, cx);
        }
    }

    pub(super) fn folder_above(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spot = self.spot(cx);
        let (from, deleted) = (spot.place.folder.clone(), spot.deleted);
        if let Some(place) = spot.place.up() {
            let spot = Spot {
                selected: vec![from],
                deleted,
                ..Spot::at(place)
            };
            self.go(spot, window, cx);
            self.focus_files(window, cx);
        }
    }

    fn on_search(
        &mut self,
        search: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.typing = Some(cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    this.update_in(cx, |this, window, cx| this.search_now(window, cx)).ok();
                }));
            }
            InputEvent::PressEnter { .. } => {
                let text = search.read(cx).value().to_string();
                if let Some(spot) = go_to(&text) {
                    self.go_hunting(spot, window, cx);
                } else {
                    self.search_now(window, cx);
                }
                self.focus_files(window, cx);
            }
            _ => {}
        }
    }

    fn search_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typing = None;
        let text = self.search.read(cx).value().to_string();
        let spot = self.spot(cx).clone();
        if text == spot.search || !self.has_place(cx) {
            return;
        }
        if let Some(to) = go_to(&text) {
            self.go_hunting(to, window, cx);
            self.focus_files(window, cx);
            return;
        }
        // Each letter is not a place to come back to, but the folder without a search is.
        if !spot.is_search() {
            self.leave(cx);
        }
        self.land(Spot { search: text, ..spot }, false, window, cx);
    }

    fn set_deep(&mut self, deep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.search.read(cx).value().to_string();
        let spot = Spot {
            deep,
            search: text,
            ..self.spot(cx).clone()
        };
        self.land(spot, false, window, cx);
    }

    pub(super) fn set_deleted(&mut self, deleted: bool, window: &mut Window, cx: &mut Context<Self>) {
        let spot = Spot {
            deleted,
            ..self.spot(cx).clone()
        };
        self.go(spot, window, cx);
        self.focus_files(window, cx);
    }

    fn on_files(&mut self, _: &Entity<Files>, event: &FilesEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FilesEvent::Picked | FilesEvent::Loaded => {
                self.remember(cx);
                self.fill_details(window, cx);
            }
            FilesEvent::Do(deed) => self.do_it(*deed, window, cx),
            FilesEvent::ClearSearch => self.clear_search(window, cx),
            FilesEvent::Missing(name) => {
                let place = &self.spot(cx).place;
                let folder = match leaf(&place.folder) {
                    "" => &place.bucket,
                    folder => folder,
                };
                notice::warn(format!("There is no {} in {folder}", leaf(name)), window, cx);
            }
            FilesEvent::SearchDeeper => {
                self.set_deep(true, window, cx);
                self.focus_files(window, cx);
            }
        }
        cx.notify();
    }

    fn on_details(&mut self, _: &Entity<Details>, event: &DetailsEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            DetailsEvent::Close => self.close_details(window, cx),
            DetailsEvent::Step(by) => self.files.update(cx, |f, cx| f.step(*by, cx)),
            DetailsEvent::Whole => self.toggle_whole(window, cx),
            DetailsEvent::Do(deed, None) => self.do_it(*deed, window, cx),
            DetailsEvent::Do(deed, Some(version)) => {
                let picked = Picked {
                    files: vec![(**version).clone()],
                    ..Picked::default()
                };
                self.do_with(*deed, picked, window, cx);
            }
        }
    }

    fn on_transfers(
        &mut self,
        _: &Entity<Transfers>,
        event: &TransfersEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let TransfersEvent::Changed { buckets, gone } = event;
        self.changed(buckets, gone.clone(), window, cx);
    }

    /// Files of these buckets may be other ones: nothing old is shown for them.
    fn changed(&mut self, buckets: &[String], gone: Option<Vec<String>>, _: &mut Window, cx: &mut Context<Self>) {
        let here = buckets.contains(&self.spot(cx).place.bucket);
        self.files.update(cx, |f, cx| {
            f.forget_others();
            match gone {
                Some(becomes) if here => f.reload_near(becomes, cx),
                None if here => f.reload(cx),
                _ => {}
            }
        });
        if here {
            self.details.update(cx, |d, cx| d.reload_versions(cx));
        }
    }

    fn fill_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.memory.details {
            let picked = self.files.read(cx).picked(cx);
            let here = self.spot(cx).place.clone();
            self.details.update(cx, |d, cx| d.show(picked, here, window, cx));
        }
    }

    pub(super) fn open_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.details = true;
        self.fill_details(window, cx);
        self.save(cx);
        cx.notify();
    }

    fn close_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.details = false;
        self.details.update(cx, |d, cx| d.close(cx));
        self.focus_files(window, cx);
        self.save(cx);
        cx.notify();
    }

    /// Puts the details away, so that one sees what is below them.
    fn uncover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.details.update(cx, |d, _| d.whole = false);
        self.close_details(window, cx);
        self.hides = Hides::default();
    }

    pub(super) fn toggle_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.memory.details {
            true => self.close_details(window, cx),
            false => self.open_details(window, cx),
        }
    }

    pub(super) fn toggle_whole(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let whole = !self.details.read(cx).whole;
        if whole && self.files.read(cx).picked(cx).one_file().is_none() {
            notice::warn("Select one file first", window, cx);
            return;
        }
        if whole && !self.memory.details {
            self.open_details(window, cx);
        }
        self.details.update(cx, |d, cx| {
            d.whole = whole;
            cx.notify();
        });
        match whole {
            true => self.details.update(cx, |d, cx| d.enter(window, cx)),
            false => self.focus_files(window, cx),
        }
        cx.notify();
    }

    /// Does something with the selected rows.
    pub fn do_it(&mut self, deed: Deed, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.picked(cx);
        self.do_with(deed, picked, window, cx);
    }

    fn do_with(&mut self, deed: Deed, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        match deed {
            Deed::Open => match (&picked.folders[..], picked.one_file()) {
                ([folder], _) if picked.files.is_empty() => {
                    let spot = self.spot(cx);
                    let to = Spot {
                        deleted: spot.deleted,
                        ..Spot::at(Place::new(&spot.place.bucket, folder.clone()))
                    };
                    self.go(to, window, cx);
                    self.focus_files(window, cx);
                }
                (_, Some(_)) => self.open_details(window, cx),
                _ => {}
            },
            Deed::Download => self.download(picked, None, window, cx),
            Deed::DownloadTo => self.choose_folder(picked, window, cx),
            Deed::OpenElsewhere => self.open_elsewhere(picked, window, cx),
            Deed::CopyAddress => {
                let bucket = &self.spot(cx).place.bucket;
                let mut all: Vec<String> = picked.folders.iter().map(|f| format!("gs://{bucket}/{f}")).collect();
                all.extend(picked.files.iter().map(cloud_core::storage::Object::gs));
                if all.is_empty() {
                    all.push(self.spot(cx).place.gs());
                }
                let text = match all.len() {
                    1 => format!("Copied {}", all[0]),
                    n => format!("Copied {n} addresses"),
                };
                ui::copy(all.join("\n"), cx);
                notice::done(text, window, cx);
            }
            Deed::CopyPublic => {
                let Some(o) = picked.one_file() else {
                    notice::warn("Select one file first", window, cx);
                    return;
                };
                ui::copy(o.public_address(), cx);
                match self.catalog.read(cx).is_public(&o.bucket) {
                    true => notice::done("Copied the public address", window, cx),
                    false => notice::warn(
                        "Copied the public address. It opens only for people with access, because the bucket is not public. \
                         Make a link to share the file with others.",
                        window,
                        cx,
                    ),
                }
            }
            Deed::MakeLink => match picked.one_file() {
                Some(o) if picked.is_readable() => Link::open(self.at(cx), o.clone(), window, cx),
                _ => notice::warn("Select one file to make a link", window, cx),
            },
            Deed::CopyTo => self.ask(ask::Kind::Copy, picked, window, cx),
            Deed::MoveTo => self.ask(ask::Kind::Move, picked, window, cx),
            Deed::Rename => self.ask(ask::Kind::Rename, picked, window, cx),
            Deed::ChangeClass => self.ask(ask::Kind::Class, picked, window, cx),
            Deed::Delete => self.ask(ask::Kind::Delete, picked, window, cx),
            Deed::EditDetails => self.edit_details(picked, window, cx),
            Deed::Measure => self.measure(window, cx),
            Deed::Restore => self.restore(picked, window, cx),
            Deed::DeleteVersion => self.delete_version(&picked, window, cx),
        }
    }

    fn measure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_details(window, cx);
        let size = self.details.read(cx).size.clone();
        size.update(cx, |s, cx| s.start(cx));
    }

    /// The folder that is shown, whatever is selected in it.
    pub(super) fn measure_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.update(cx, |f, cx| f.select_none(cx));
        self.measure(window, cx);
    }

    fn edit_details(&mut self, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        let Some(object) = picked.one_file().filter(|o| o.is_live()).cloned() else {
            notice::warn("Select one file to edit", window, cx);
            return;
        };
        let again = picked.clone();
        if !self.may_change(move |v, w, cx| v.edit_details(again.clone(), w, cx), window, cx) {
            return;
        }
        let view = cx.weak_entity();
        let bucket = object.bucket.clone();
        let name = leaf(&object.name).to_string();
        let done = move |_: Subject, window: &mut Window, cx: &mut App| {
            notice::done(format!("Saved {name}"), window, cx);
            view.update(cx, |this, cx| {
                this.changed(std::slice::from_ref(&bucket), None, window, cx)
            })
            .ok();
        };
        Edit::open(self.at(cx), Subject::File(object.into()), done, window, cx);
    }

    fn ask(&mut self, kind: ask::Kind, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        if picked.is_empty() {
            notice::warn("Select what to change first", window, cx);
            return;
        }
        if !picked.is_live() {
            notice::warn("Restore deleted files first", window, cx);
            return;
        }
        let again = picked.clone();
        if !self.may_change(move |v, w, cx| v.ask(kind, again.clone(), w, cx), window, cx) {
            return;
        }
        let req = ask::Request {
            kind,
            project: self.project.clone(),
            at: self.at(cx),
            base: self.spot(cx).place.folder.clone(),
            picked,
            catalog: self.catalog.clone(),
            transfers: self.transfers.clone(),
        };
        Ask::open(req, window, cx);
    }

    // The keyboard

    /// Into the files, or into what is shown of the bucket instead.
    pub(super) fn focus_files(&self, window: &mut Window, cx: &mut App) {
        match self.sheet(cx) {
            Sheet::Files => self.files.focus_handle(cx),
            _ => self.about.focus_handle(cx),
        }
        .focus(window, cx);
    }

    pub fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        if self.has_place(cx) {
            self.focus_files(window, cx);
        } else {
            self.buckets.update(cx, |b, cx| b.focus_search(window, cx));
        }
    }

    /// The bucket, where another can be chosen.
    pub fn path(this: &Entity<Self>, cx: &App) -> Vec<PathPart> {
        let view = this.read(cx);
        let bucket = view.spot(cx).place.bucket.clone();
        if bucket.is_empty() {
            return vec![];
        }
        let public = view.catalog.read(cx).is_public(&bucket);
        let to = this.downgrade();
        vec![PathPart {
            id: "path-bucket",
            spoken: format!("Bucket {bucket}{}", if public { ", public" } else { "" }).into(),
            name: bucket.into(),
            icon: IconName::Archive,
            mark: public.then_some((Tone::Warning, "Public")),
            choice: true,
            open: Rc::new(move |window, cx| {
                to.update(cx, |v, cx| v.find_bucket(window, cx)).ok();
            }),
        }]
    }

    pub(super) fn find_bucket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hides.buckets {
            self.uncover(window, cx);
        }
        if !self.memory.buckets {
            self.toggle_buckets(window, cx);
        }
        self.buckets.update(cx, |b, cx| b.focus_search(window, cx));
    }

    pub(super) fn toggle_buckets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.buckets = !self.memory.buckets;
        if !self.memory.buckets && self.has_place(cx) {
            self.focus_files(window, cx);
        }
        self.save(cx);
        cx.notify();
    }

    pub(super) fn focus_search(&mut self, deep: Option<bool>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_place(cx) {
            self.find_bucket(window, cx);
            return;
        }
        if self.hides.files {
            self.uncover(window, cx);
        }
        self.show_sheet(Sheet::Files, window, cx);
        if let Some(deep) = deep.filter(|d| *d != self.spot(cx).deep) {
            self.set_deep(deep, window, cx);
        }
        self.search.update(cx, |s, cx| {
            s.focus(window, cx);
            let end = s.value().len();
            s.set_selected_range(0..end, cx);
        });
    }

    /// Escape: one thing at a time, the newest first.
    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.details.read(cx).whole {
            self.toggle_whole(window, cx);
            return;
        }
        if self.details.focus_handle(cx).contains_focused(window, cx) {
            self.close_details(window, cx);
            return;
        }
        if self.files.update(cx, |f, cx| f.cancel(cx)) {
            return;
        }
        if !self.search.read(cx).value().is_empty() {
            self.clear_search(window, cx);
        } else if self.memory.details {
            self.close_details(window, cx);
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        let spot = Spot {
            search: String::new(),
            ..self.spot(cx).clone()
        };
        self.land(spot, false, window, cx);
        self.focus_files(window, cx);
    }

    // For the shell

    pub fn busy(&self, cx: &App) -> bool {
        self.files.read(cx).is_busy()
            || self.planning.is_some()
            || self.details.read(cx).is_busy(cx)
            || self.catalog.read(cx).is_busy()
    }

    pub fn has_data(&self, cx: &App) -> bool {
        self.files.read(cx).has_data(cx) || self.catalog.read(cx).buckets.get().is_some()
    }

    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.memory.details {
            self.details.update(cx, |d, cx| d.reload(window, cx));
        }
        let bucket = self.spot(cx).place.bucket.clone();
        self.catalog.update(cx, |c, cx| {
            c.load_buckets(cx);
            if !bucket.is_empty() {
                c.load_access(&bucket, cx);
            }
        });
        self.files.update(cx, |f, cx| f.reload(cx));
        self.about.update(cx, |a, cx| a.reload(cx));
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.files.update(cx, |f, cx| f.cancel(cx));
        self.catalog.update(cx, |c, cx| c.cancel(cx));
    }

    pub fn console_url(&self, cx: &App) -> String {
        let place = &self.spot(cx).place;
        if place.bucket.is_empty() {
            return console::storage_buckets(&self.project);
        }
        match self.picked(cx).one_file() {
            Some(o) => console::storage_object(&self.project, &place.bucket, &o.name),
            None => console::storage_folder(&self.project, &place.bucket, &place.folder),
        }
    }

    // Drawing

    /// Bucket, folders, and the ones that do not fit behind "…".
    fn render_way(&self, room: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let place = self.spot(cx).place.clone();
        let mut all = vec![(place.bucket.clone(), Place::new(&place.bucket, ""))];
        all.extend(place.crumbs());
        let last = all.len() - 1;
        let widths: Vec<f32> = {
            let mut wide = measure(&cx.theme().font_family, TEXT, cx);
            all.iter().map(|(n, _)| wide(n).min(18.) + 2.).collect()
        };
        // The bucket and the end of the way say the most.
        let mut hidden = 0;
        let mut total: f32 = widths.iter().sum();
        while total > room && hidden + 1 < last {
            hidden += 1;
            total -= widths[hidden];
            if hidden == 1 {
                total += 2.5;
            }
        }
        // What is still too much is taken from the longest of the two that stay.
        let mut fits: Vec<f32> = widths.iter().map(|w| w - 2.).collect();
        while total > room && (fits[0] > 4. || fits[last] > 4.) {
            let i = if fits[0] > fits[last] { 0 } else { last };
            fits[i] -= 0.5;
            total -= 0.5;
        }
        let names: Vec<String> = {
            let mut wide = measure(&cx.theme().font_family, TEXT, cx);
            let mut buffer = [0; 4];
            let mut shorten = |(i, (name, _)): (usize, &(String, Place))| {
                // A little more than measured, as the last one is bold.
                middle(name, fits[i] + 0.2, |c| wide(c.encode_utf8(&mut buffer)))
            };
            all.iter().enumerate().map(&mut shorten).collect()
        };
        let muted = cx.theme().muted_foreground;
        let view = cx.entity();
        let between: Vec<_> = all[1..=hidden].to_vec();
        let crumb = |i: usize, name: &str, to: Place, cx: &mut Context<Self>| {
            let label = if i == last {
                format!("{name}, this folder")
            } else {
                name.to_string()
            };
            Button::new(("crumb", i))
                .ghost()
                .small()
                .px(space::XS)
                .max_w(rems(18.))
                .accessibility_label(label)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .when(i == last, |d| d.text_heading())
                        .child(names[i].clone()),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.spot(cx).place != to {
                        this.go(Spot::at(to.clone()), window, cx);
                    }
                    this.focus_files(window, cx);
                }))
        };
        let slash = move || Icon::new(IconName::ChevronRight).xsmall().flex_none().text_color(muted);
        let mut row = h_flex()
            .id("way")
            .test_support()
            .role(Role::Group)
            .aria_label(place.gs())
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .gap(space::XXS)
            .child(crumb(0, &all[0].0, all[0].1.clone(), cx));
        if hidden > 0 {
            row = row.child(slash()).child(
                Button::new("crumbs-more")
                    .ghost()
                    .small()
                    .px(space::XS)
                    .label("…")
                    .accessibility_label("Folders in between")
                    .dropdown_menu(move |menu, _, _| {
                        between.iter().fold(menu, |menu, (name, to)| {
                            let (view, to) = (view.clone(), to.clone());
                            menu.item(PopupMenuItem::new(name.clone()).icon(IconName::Folder).on_click(
                                move |_, window, cx| {
                                    view.update(cx, |v, cx| v.go(Spot::at(to.clone()), window, cx));
                                },
                            ))
                        })
                    }),
            );
        }
        for (i, (name, to)) in all.iter().enumerate().skip(hidden + 1) {
            row = row.child(slash()).child(crumb(i, name, to.clone(), cx));
        }
        row
    }

    fn render_head(&self, room: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let picked = self.picked(cx);
        let files = self.sheet(cx) == Sheet::Files;
        let theme = cx.theme();
        let (muted, warning) = (theme.muted_foreground, theme.warning);
        let bucket = self.spot(cx).place.bucket.clone();
        let catalog = self.catalog.read(cx);
        let public = catalog.is_public(&bucket);
        let pays = catalog.at(&bucket).pays;
        let wide = room > 48.;
        // A mark loses its words before the way loses its names.
        let (public_said, pays_said) = (room > 30., room > 70.);
        let taken = |on: bool, said: bool, width: f32| match (on, said) {
            (false, _) => 0.,
            (true, false) => 1.6,
            (true, true) => width,
        };
        let marks = taken(public, public_said, 5.) + taken(pays, pays_said, 22.);
        let beside = match (files, wide) {
            (false, _) => 6.,
            (true, false) => 11.5,
            (true, true) => 27.,
        };
        // Deleted files can only be brought back.
        let deleted = self.spot(cx).deleted;
        let can_download = picked.is_readable();
        let can_upload = self.can_upload(cx);
        let action = |id: &'static str, icon, label: &'static str, on: bool| {
            Button::new(id)
                .outline()
                .small()
                .icon(icon)
                .accessibility_label(label)
                .when(wide, |b| b.label(label))
                .disabled(!on)
        };
        let view = cx.entity();
        let keys = self.files.focus_handle(cx);
        let arrow = |id: &'static str, icon, label: &'static str, on: bool| {
            Button::new(id)
                .ghost()
                .small()
                .icon(icon)
                .accessibility_label(label)
                .disabled(!on)
        };
        let mark = |id: &'static str, icon, text: String, said: bool, colour| {
            h_flex()
                .id(id)
                .test_support()
                .role(Role::Note)
                .aria_label(text.clone())
                .flex_none()
                .gap(space::XS)
                .text_body()
                .text_color(colour)
                .child(Icon::new(icon).small())
                .map(|m| match said {
                    true => m.child(text),
                    false => m.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx)),
                })
        };
        h_flex()
            .h_12()
            .flex_none()
            .px(space::MD)
            .gap(space::XS)
            .child(
                arrow("back", IconName::ChevronLeft, "Back", self.trail.can(true))
                    .tooltip_with_action("Back", &Back, Some("Storage"))
                    .on_click(cx.listener(|this, _, window, cx| this.step(true, window, cx))),
            )
            .child(
                arrow("forward", IconName::ChevronRight, "Forward", self.trail.can(false))
                    .tooltip_with_action("Forward", &Forward, Some("Storage"))
                    .on_click(cx.listener(|this, _, window, cx| this.step(false, window, cx))),
            )
            .child(self.render_way(room - marks - beside, cx))
            .when(public, |row| {
                row.child(mark("public", IconName::Globe, "Public".into(), public_said, warning))
            })
            .when(pays, |row| {
                let text = format!("{} pays for requests", self.project);
                row.child(mark("payer", IconName::CreditCard, text, pays_said, muted))
            })
            .child(div().w_1())
            .when(files && deleted, |row| {
                row.child(
                    action("restore", IconName::ArchiveRestore, "Restore", !picked.is_empty())
                        .tooltip_with_action("Bring the selected rows back", &Restore, Some("Files"))
                        .on_click(cx.listener(|this, _, window, cx| this.do_it(Deed::Restore, window, cx))),
                )
            })
            .when(files && !deleted, |row| {
                row.child(
                    action("download", IconName::Download, "Download", can_download)
                        .tooltip_with_action("Download the selected rows", &Download, Some("Storage"))
                        .on_click(cx.listener(|this, _, window, cx| this.do_it(Deed::Download, window, cx))),
                )
                .child(
                    action("upload", IconName::Upload, "Upload", can_upload)
                        .tooltip_with_action("Upload into this folder", &Upload, Some("Storage"))
                        .on_click(cx.listener(|this, _, window, cx| this.choose_uploads(window, cx))),
                )
            })
            .when(files, |row| {
                row.child(
                    Button::new("more-actions")
                        .ghost()
                        .small()
                        .icon(IconName::Ellipsis)
                        .accessibility_label("More actions")
                        .tooltip("More actions for the selected rows")
                        .disabled(picked.is_empty())
                        .dropdown_menu(move |menu, _, _| {
                            // Some keys only work in the list, so they are looked up there.
                            let menu = menu.action_context(keys.clone());
                            let mut first = true;
                            DEEDS.iter().filter(|d| (d.fits)(&picked)).fold(menu, |menu, d| {
                                let (view, deed) = (view.clone(), d.deed);
                                let menu = if d.part && !first { menu.separator() } else { menu };
                                first = false;
                                menu.item(
                                    PopupMenuItem::new(d.label)
                                        .icon(d.icon)
                                        .when_some(deed.action(), PopupMenuItem::action)
                                        .on_click(move |_, window, cx| {
                                            view.update(cx, |v, cx| v.do_it(deed, window, cx))
                                        }),
                                )
                            })
                        }),
                )
            })
    }

    /// What is shown of the bucket.
    fn render_sheets(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .flex_none()
            .px(space::MD)
            .pb(space::SM)
            .gap(space::SM)
            .child(segments(
                "bucket-pages",
                SHEETS,
                self.sheet(cx),
                cx.listener(|this, sheet: &Sheet, window, cx| {
                    this.show_sheet(*sheet, window, cx);
                }),
            ))
            .when(self.sheet(cx) == Sheet::Settings, |row| {
                row.child(div().flex_1()).child(self.render_change(cx))
            })
    }

    fn render_tools(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let spot = self.spot(cx).clone();
        h_flex()
            .key_context("SearchLine")
            .flex_none()
            .px(space::MD)
            .pb(space::SM)
            .gap(space::SM)
            .child(div().flex_1().min_w_0().max_w(rems(36.)).child(search_field(
                &self.search,
                "Search this folder",
                cx,
            )))
            .child(
                Toggle::new("deep")
                    .small()
                    .outline()
                    .label("In subfolders too")
                    .tooltip("Look for the text anywhere in the names below this folder")
                    .checked(spot.deep)
                    .on_click(cx.listener(|this, on: &bool, window, cx| this.set_deep(*on, window, cx))),
            )
            .child(
                Toggle::new("deleted")
                    .small()
                    .outline()
                    .label("Deleted")
                    .tooltip("Show the files that were deleted here and can come back")
                    .checked(spot.deleted)
                    .on_click(cx.listener(|this, on: &bool, window, cx| this.set_deleted(*on, window, cx))),
            )
    }

    fn render_start(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let load = &self.catalog.read(cx).buckets;
        let none = load.get().is_some_and(Vec::is_empty);
        if none {
            let url = console::storage_buckets(&self.project);
            return states::empty(
                "This project has no buckets",
                "Buckets are created in the web console, where you also choose where the files are kept.",
                cx,
            )
            .child(
                Button::new("console-buckets")
                    .small()
                    .icon(IconName::ExternalLink)
                    .label("Open the web console")
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            );
        }
        if load.value.error().is_some() {
            return states::empty(
                "Open a bucket by its address",
                "The buckets could not be listed, but one you know can still be opened. Type its gs:// address.",
                cx,
            )
            .child(
                Button::new("type-address")
                    .small()
                    .label("Type an address")
                    .on_click(cx.listener(|this, _, window, cx| this.find_bucket(window, cx))),
            );
        }
        states::empty(
            "Choose a bucket",
            "Or paste a gs:// address into Cmd+K to go straight to a file.",
            cx,
        )
    }

    /// The table, which also takes files that are dropped on it.
    fn render_files(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (here, can) = (roles(cx).accent_soft, self.can_upload(cx));
        div()
            .id("drop-here")
            .test_support()
            .flex_1()
            .min_h_0()
            .when(can, |area| {
                area.drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(here))
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                        this.ask_upload(paths.paths().to_vec(), window, cx)
                    }))
            })
            .child(self.files.clone())
    }

    fn render_work(&self, room: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if !self.has_place(cx) {
            return self.render_start(cx).into_any_element();
        }
        v_flex()
            .size_full()
            .min_w_0()
            .child(self.render_head(room, cx))
            .child(self.render_sheets(cx))
            .when(self.spot(cx).sheet == Sheet::Files, |col| {
                col.child(self.render_tools(cx)).child(self.render_files(cx))
            })
            .when(self.sheet(cx) != Sheet::Files, |col| {
                col.child(div().flex_1().min_h_0().child(self.about.clone()))
            })
            .into_any_element()
    }
}

impl Focusable for StorageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for StorageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let transfers = Some(self.transfers.clone()).filter(|t| !t.read(cx).is_empty());
        let panes = self.render_panes(window, cx);
        if transfers.is_none() {
            notice::lift(gpui_kit::px(0.), cx);
        }
        // Messages stay clear of the strip, whose buttons ask something.
        let transfers = transfers.map(|t| {
            let measured = gpui_kit::canvas(|b, _, cx| notice::lift(b.size.height, cx), |_, _, _, _| {});
            div()
                .relative()
                .flex_none()
                .child(measured.absolute().size_full())
                .child(t)
        });
        v_flex()
            .id("storage")
            .key_context("Storage")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &FindBucket, window, cx| this.find_bucket(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleBuckets, window, cx| this.toggle_buckets(window, cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.focus_search(None, window, cx)))
            .on_action(cx.listener(|this, _: &FindBelow, window, cx| this.focus_search(Some(true), window, cx)))
            .on_action(cx.listener(|this, _: &FolderAbove, window, cx| this.folder_above(window, cx)))
            .on_action(cx.listener(|this, _: &Back, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &Forward, window, cx| this.step(false, window, cx)))
            .on_action(cx.listener(|this, _: &ToggleDetails, window, cx| this.toggle_details(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleWhole, window, cx| this.toggle_whole(window, cx)))
            .on_action(cx.listener(|this, _: &Download, window, cx| this.do_it(Deed::Download, window, cx)))
            .on_action(cx.listener(|this, _: &DownloadTo, window, cx| this.do_it(Deed::DownloadTo, window, cx)))
            .on_action(cx.listener(|this, _: &Upload, window, cx| this.choose_uploads(window, cx)))
            .on_action(cx.listener(|this, _: &CopyAddress, window, cx| this.do_it(Deed::CopyAddress, window, cx)))
            .on_action(cx.listener(|this, _: &CopyTo, window, cx| this.do_it(Deed::CopyTo, window, cx)))
            .on_action(cx.listener(|this, _: &MoveTo, window, cx| this.do_it(Deed::MoveTo, window, cx)))
            .on_action(cx.listener(|this, _: &Rename, window, cx| this.do_it(Deed::Rename, window, cx)))
            .on_action(cx.listener(|this, _: &ChangeClass, window, cx| this.do_it(Deed::ChangeClass, window, cx)))
            .on_action(cx.listener(|this, _: &MakeLink, window, cx| this.do_it(Deed::MakeLink, window, cx)))
            .on_action(cx.listener(|this, _: &EditDetails, window, cx| this.do_it(Deed::EditDetails, window, cx)))
            .on_action(cx.listener(|this, _: &Delete, window, cx| this.do_it(Deed::Delete, window, cx)))
            .on_action(cx.listener(|this, _: &Restore, window, cx| this.do_it(Deed::Restore, window, cx)))
            .on_action(cx.listener(|this, _: &ShowFiles, window, cx| this.show_sheet(Sheet::Files, window, cx)))
            .on_action(cx.listener(|this, _: &ShowSettings, window, cx| this.show_sheet(Sheet::Settings, window, cx)))
            .on_action(cx.listener(|this, _: &ShowAccess, window, cx| this.show_sheet(Sheet::Access, window, cx)))
            // From the search box into what it found.
            .on_action(cx.listener(|this, _: &CursorDown, window, cx| this.focus_files(window, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| this.stop(window, cx)))
            .child(div().flex_1().min_h_0().child(panes))
            .children(transfers)
    }
}

impl StorageView {
    fn render_panes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let rem = window.rem_size();
        let room = window.viewport_size().width / rem;
        let shown = self.memory.details && self.has_place(cx) && self.spot(cx).sheet == Sheet::Files;
        // Without room for all of it the details cover the files, and with a little more only the buckets go.
        let covered = shown && (self.details.read(cx).whole || room < 56.);
        self.hides = Hides {
            files: covered,
            buckets: shown && (covered || room < 76.),
        };
        if covered {
            // Keys go nowhere from something that is not on screen.
            if self.files.focus_handle(cx).is_focused(window) {
                let details = self.details.clone();
                window.defer(cx, move |window, cx| details.update(cx, |d, cx| d.enter(window, cx)));
            }
            return self.details.clone().into_any_element();
        }
        let buckets = self.memory.buckets && !self.hides.buckets;
        if !buckets && !shown {
            return self.render_work(room - 5., cx);
        }
        if self.laid_out != (rem, buckets, shown) {
            // The panes keep pixels, and larger text needs a wider list.
            self.laid_out = (rem, buckets, shown);
            self.panes = cx.new(|_| ResizableState::default());
        }
        // The list leaves most of a small window to the work.
        let list = self.memory.buckets_width.min((room * 0.3).max(13.));
        let beside = self.memory.details_width.clamp(20., (room * 0.5).max(20.));
        let left = room - 5. - if buckets { list } else { 0. } - if shown { beside } else { 0. };
        let work = self.render_work(left, cx);
        let view = cx.entity().downgrade();
        let px = |w: f32| rems(w).to_pixels(rem);
        h_resizable("storage-panes")
            .with_state(&self.panes)
            .when(buckets, |panes| {
                panes.child(
                    resizable_panel()
                        .fixed()
                        .size(px(list))
                        .size_range(px(13.)..px(32.))
                        .child(self.buckets.clone()),
                )
            })
            .child(resizable_panel().child(work))
            .when(shown, |panes| {
                panes.child(
                    resizable_panel()
                        .fixed()
                        .size(px(beside))
                        .size_range(px(20.)..px(80.))
                        .child(self.details.clone()),
                )
            })
            .on_resize(move |state, window, cx| {
                let sizes: Vec<f32> = state.read(cx).sizes().iter().map(|w| *w / window.rem_size()).collect();
                view.update(cx, |this, cx| {
                    if let Some(w) = sizes.first().filter(|_| buckets) {
                        this.memory.buckets_width = *w;
                    }
                    if let Some(w) = sizes.last().filter(|_| shown) {
                        this.memory.details_width = *w;
                    }
                    this.save(cx);
                })
                .ok();
            })
            .into_any_element()
    }
}
