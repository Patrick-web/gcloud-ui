//! One dialog for copy, move, rename, delete and changing storage class.
//! Counts everything first, and changes only what was counted.

use super::catalog::{Catalog, api};
use super::deeds::Picked;
use super::jobs::Verb;
use super::preview::still::{Source, stills};
use super::transfers::{Order, Transfers};
use super::upload::{file_line, some_names};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::dialog::{self, Frame as _};
use crate::ui::facts::{Fact, Facts};
use crate::ui::files::{FileLine, Look, Stills, file_list, file_picture};
use crate::ui::note::Note;
use crate::ui::tokens::{space, width};
use cloud_core::format::{bytes, count};
use cloud_core::storage::place::{below, leaf, parent};
use cloud_core::storage::{Bucket, CLASSES, Object, words};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::StorageApi;
use cloud_gcp::storage::jobs::{Meter, Work, everything};
use cloud_gcp::storage::{At, Listing, Show, Target};
use gpui_kit::Focusable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, FocusHandle, Rems, Role, SharedString, Subscription, Task, TestSupportExt as _, Window,
    div, rems,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

/// More of what will happen scrolls.
const SOME_LINES: Rems = rems(12.5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Copy,
    Move,
    Rename,
    Delete,
    Class,
}

impl Kind {
    fn verb(self) -> Verb {
        match self {
            Kind::Copy => Verb::Copy,
            Kind::Move => Verb::Move,
            Kind::Rename => Verb::Rename,
            Kind::Delete => Verb::Delete,
            Kind::Class => Verb::Class,
        }
    }

    fn action(self) -> &'static str {
        match self {
            Kind::Copy => "Copy",
            Kind::Move => "Move",
            Kind::Rename => "Rename",
            Kind::Delete => "Delete",
            Kind::Class => "Change class",
        }
    }

    fn title(self, picked: &Picked) -> String {
        let what = match picked.len() == 1 && picked.files.is_empty() {
            true => format!("the folder {}", picked.name()),
            false => picked.name(),
        };
        match self {
            Kind::Class => format!("Change storage class of {what}?"),
            _ => format!("{} {what}?", self.action()),
        }
    }
}

/// Where one counted object should end up.
#[derive(Debug, Clone, PartialEq)]
pub struct Aim {
    pub object: Object,
    pub bucket: String,
    pub name: String,
}

/// Parses `gs://bucket` or `gs://bucket/path`.
fn parse_target(text: &str) -> Result<(String, String), String> {
    let text = text.trim();
    let Some(rest) = text.strip_prefix("gs://") else {
        return Err("Start the address with gs://".into());
    };
    let (bucket, path) = rest.split_once('/').unwrap_or((rest, ""));
    let valid = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    if bucket.is_empty() || !bucket.chars().all(valid) {
        return Err("Enter a valid bucket name after gs://".into());
    }
    if path.split('/').any(|part| part == "gs:") {
        return Err("There are two addresses in one: keep only one gs://".into());
    }
    Ok((bucket.to_string(), path.to_string()))
}

/// Pure mapping from counted objects to their destinations.
pub fn aims(kind: Kind, objects: &[Object], picked: &Picked, base: &str, to: &str) -> Result<Vec<Aim>, String> {
    match kind {
        Kind::Copy | Kind::Move => {
            let (bucket, path) = parse_target(to)?;
            let many = picked.len() > 1 || !picked.folders.is_empty();
            let into_folder = path.is_empty() || path.ends_with('/');
            if many && !into_folder {
                return Err("End the address with / to put them in a folder.".into());
            }
            let same_bucket = objects
                .first()
                .is_some_and(|o| o.bucket == bucket || (o.bucket.is_empty() && !bucket.is_empty()));
            if into_folder && same_bucket {
                for folder in &picked.folders {
                    if path.starts_with(folder.as_str()) {
                        return Err("A folder cannot go into itself.".into());
                    }
                }
            }
            let mut out = Vec::with_capacity(objects.len());
            for object in objects {
                let name = if into_folder {
                    if picked.one_file().is_some() {
                        format!("{path}{}", leaf(&object.name))
                    } else {
                        format!("{path}{}", below(&object.name, base))
                    }
                } else {
                    path.clone()
                };
                if object.bucket == bucket && object.name == name {
                    return Err("That is the same place. Choose another name or folder.".into());
                }
                out.push(Aim {
                    object: object.clone(),
                    bucket: bucket.clone(),
                    name,
                });
            }
            Ok(out)
        }
        Kind::Rename => {
            let name = to.trim();
            if name.is_empty() {
                return Err("Enter a new name.".into());
            }
            if name.contains('/') {
                return Err("A name cannot contain /.".into());
            }
            if matches!(name, "." | "..") {
                return Err("Choose another name.".into());
            }
            if let Some(file) = picked.one_file() {
                let new_name = format!("{}{name}", parent(&file.name));
                if new_name == file.name {
                    return Err("That is already its name.".into());
                }
                let object = objects.first().cloned().unwrap_or_else(|| file.clone());
                return Ok(vec![Aim {
                    bucket: object.bucket.clone(),
                    name: new_name,
                    object,
                }]);
            }
            let [old_prefix] = &picked.folders[..] else {
                return Err("Rename one file or folder at a time.".into());
            };
            let new_prefix = format!("{}{name}/", parent(old_prefix));
            if &new_prefix == old_prefix {
                return Err("That is already its name.".into());
            }
            Ok(objects
                .iter()
                .map(|o| {
                    let rel = below(&o.name, old_prefix);
                    Aim {
                        object: o.clone(),
                        bucket: o.bucket.clone(),
                        name: format!("{new_prefix}{rel}"),
                    }
                })
                .collect())
        }
        Kind::Delete => Ok(objects
            .iter()
            .map(|o| Aim {
                object: o.clone(),
                bucket: o.bucket.clone(),
                name: o.name.clone(),
            })
            .collect()),
        Kind::Class => {
            if !CLASSES.contains(&to) {
                return Err("Choose a storage class.".into());
            }
            if !objects.is_empty() && objects.iter().all(|o| o.storage_class == to) {
                return Err(format!("Already in {}.", words::class(to)));
            }
            // One that is there already is not written again.
            Ok(objects
                .iter()
                .filter(|o| o.storage_class != to)
                .map(|o| Aim {
                    object: o.clone(),
                    bucket: o.bucket.clone(),
                    name: o.name.clone(),
                })
                .collect())
        }
    }
}

/// The name that must be typed before deleting in a production project: of the file, of the folder,
/// or of the place that holds all of it.
pub fn typed_name(production: bool, bucket: &str, base: &str, picked: &Picked) -> Option<String> {
    if !production {
        return None;
    }
    let one = match picked.len() {
        1 => picked.name(),
        _ => leaf(base).to_string(),
    };
    Some(one.trim_end_matches('/').to_string()).map(|n| if n.is_empty() { bucket.into() } else { n })
}

/// The same for files that are known by their whole gs:// addresses.
pub fn typed_for(bucket: &str, addresses: &[String]) -> String {
    let place = |a: &String| parent(a).to_string();
    let word = match addresses {
        [one] => leaf(one).to_string(),
        [first, others @ ..] if others.iter().all(|a| place(a) == place(first)) => leaf(&place(first)).to_string(),
        _ => bucket.to_string(),
    };
    word.trim_end_matches('/').to_string()
}

enum Counting {
    Running { meter: Arc<Meter>, _task: Task<()> },
    Ready(Vec<Object>),
    Failed(CloudError),
}

/// Arguments needed to open the question.
pub struct Request {
    pub kind: Kind,
    /// The picture of the one file, when it is on the screen already.
    pub seen: Option<Source>,
    pub project: String,
    pub at: At,
    pub base: String,
    pub picked: Picked,
    pub catalog: Entity<Catalog>,
    pub transfers: Entity<Transfers>,
}

/// What will be changed, ready to be shown.
struct Says {
    files: usize,
    size: u64,
    /// From where to where, when there are several.
    lines: String,
    /// The first of them.
    list: Vec<FileLine>,
    /// Where the only one goes.
    goes_to: Option<String>,
}

pub struct Ask {
    kind: Kind,
    at: At,
    base: String,
    picked: Picked,
    what: String,
    api: Arc<dyn StorageApi>,
    catalog: Entity<Catalog>,
    transfers: Entity<Transfers>,
    bucket_names: Vec<String>,
    bucket: Option<Bucket>,
    typed: Option<String>,
    counting: Counting,
    /// Keeps the progress numbers fresh while counting folders.
    _tick: Option<Task<()>>,
    input: Option<Entity<InputState>>,
    typed_input: Option<Entity<InputState>>,
    class: String,
    /// What the answer would do, worked out once for each change of it: there can be 100,000 files.
    says: Option<Result<Says, String>>,
    held: Option<String>,
    still: Option<Entity<Stills>>,
    /// Of everything that was counted.
    size: u64,
    /// Looks whether the bucket exists, before anything is started.
    looking: Option<Task<()>>,
    /// Buckets that were looked for, and whether they exist.
    looked: HashMap<String, bool>,
    /// What the folder at an address means for this, once it was looked for. It is said before anything starts.
    around: HashMap<String, Option<String>>,
    /// The answer was changed. Before that, nothing in it is a mistake.
    touched: bool,
    cancel_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Ask {
    pub fn open(req: Request, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let entity = cx.new(|cx| Self::new(req, window, cx));
        let title = entity.read(cx).kind.title(&entity.read(cx).picked);
        let focus = entity.read(cx).focus_target(cx);
        let shown = entity.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            dialog
                .titled(title.clone(), width::DIALOG, window, cx)
                .child(shown.clone())
                .answers(shown.update(cx, |ask, cx| ask.answers(cx)), cx)
        });
        match focus {
            FocusTarget::Input(input, select_all) => input.update(cx, |s, cx| {
                s.focus(window, cx);
                let end = s.value().len();
                let range = if select_all { 0..end } else { end..end };
                s.set_selected_range(range, cx);
            }),
            FocusTarget::Handle(handle) => handle.focus(window, cx),
        }
    }

    fn new(req: Request, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let what = req.picked.name();
        let production = AppState::settings(cx).is_production(&req.project);
        let typed = match req.kind {
            Kind::Delete => typed_name(production, &req.at.bucket, &req.base, &req.picked),
            _ => None,
        };
        let bucket = req.catalog.read(cx).bucket(&req.at.bucket).cloned();
        let bucket_names: Vec<String> = req.catalog.read(cx).list().iter().map(|b| b.name.clone()).collect();
        let class = req
            .picked
            .files
            .first()
            .map(|o| o.storage_class.clone())
            .filter(|c| CLASSES.contains(&c.as_str()))
            .unwrap_or_else(|| "STANDARD".into());
        let input = match req.kind {
            Kind::Copy | Kind::Move => {
                let start = format!("gs://{}/{}", req.at.bucket, req.base);
                Some(cx.new(|cx| InputState::new(window, cx).default_value(start)))
            }
            Kind::Rename => {
                let start = what.trim_end_matches('/').to_string();
                Some(cx.new(|cx| InputState::new(window, cx).default_value(start)))
            }
            Kind::Delete | Kind::Class => None,
        };
        let typed_input = typed.as_ref().map(|_| cx.new(|cx| InputState::new(window, cx)));
        let mut subscriptions = vec![];
        for field in input.iter().chain(typed_input.iter()) {
            subscriptions.push(
                cx.subscribe_in(field, window, |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.submit(window, cx),
                    InputEvent::Change => {
                        this.touched = true;
                        this.check(cx);
                    }
                    _ => {}
                }),
            );
        }
        let still = req.seen.map(|seen| stills([Some(seen)].into_iter(), cx));
        subscriptions.extend(still.as_ref().map(|s| cx.observe(s, |_, _, cx| cx.notify())));
        let mut this = Self {
            kind: req.kind,
            at: req.at,
            base: req.base,
            picked: req.picked,
            what,
            api: api(cx),
            catalog: req.catalog,
            transfers: req.transfers,
            bucket_names,
            bucket,
            typed,
            counting: Counting::Ready(vec![]),
            _tick: None,
            input,
            typed_input,
            class,
            says: None,
            held: None,
            still,
            size: 0,
            touched: false,
            looking: None,
            looked: HashMap::new(),
            around: HashMap::new(),
            cancel_focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.start_count(cx);
        this
    }

    fn focus_target(&self, _: &App) -> FocusTarget {
        if let Some(input) = &self.input {
            // All of it is selected, so that a pasted address takes its place.
            return FocusTarget::Input(input.clone(), true);
        }
        if let Some(typed) = &self.typed_input {
            return FocusTarget::Input(typed.clone(), false);
        }
        FocusTarget::Handle(self.cancel_focus.clone())
    }

    fn start_count(&mut self, cx: &mut Context<Self>) {
        let need_bucket = self.kind == Kind::Delete && self.bucket.is_none();
        let need_folders = !self.picked.folders.is_empty();
        if !need_bucket && !need_folders {
            self._tick = None;
            self.counted(self.picked.files.clone(), cx);
            return;
        }
        let meter = Arc::new(Meter::default());
        meter.files.store(self.picked.files.len() as u64, Relaxed);
        meter
            .bytes
            .store(self.picked.files.iter().map(|o| o.size).sum(), Relaxed);
        let (api, at, files, folders) = (
            self.api.clone(),
            self.at.clone(),
            self.picked.files.clone(),
            self.picked.folders.clone(),
        );
        let counted_meter = meter.clone();
        let call = AppState::cloud(cx).runtime.run(async move {
            let bucket = match need_bucket {
                true => Some(api.bucket(&at).await?),
                false => None,
            };
            let mut all = files;
            for folder in &folders {
                all.extend(everything(api.as_ref(), &at, folder, Show::Live, &counted_meter).await?);
            }
            Ok::<_, CloudError>((all, bucket))
        });
        let task = cx.spawn(async move |this, cx| {
            let result = call.await;
            this.update(cx, |this, cx| {
                this._tick = None;
                match result {
                    Ok((objects, bucket)) => {
                        if let Some(b) = bucket {
                            this.catalog.update(cx, |c, cx| c.put(b.clone(), cx));
                            this.bucket = Some(b);
                        }
                        this.counted(objects, cx);
                    }
                    Err(e) => {
                        this.counting = Counting::Failed(e);
                        cx.notify();
                    }
                }
            })
            .ok();
        });
        self.says = None;
        self.counting = Counting::Running { meter, _task: task };
        self._tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let keep = this.update(cx, |this, cx| {
                    cx.notify();
                    matches!(this.counting, Counting::Running { .. })
                });
                if !keep.unwrap_or(false) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    fn counted(&mut self, objects: Vec<Object>, cx: &mut Context<Self>) {
        if self.kind == Kind::Delete {
            let mut held = objects.iter().filter_map(words::held);
            self.held = held.next().map(|first| match held.count() {
                0 => first,
                more => {
                    let n = count(more as i128 + 1);
                    format!("{n} files are protected by a hold or a retention policy, and will be refused.")
                }
            });
        }
        self.size = objects.iter().map(|o| o.size).sum();
        self.counting = Counting::Ready(objects);
        self.check(cx);
    }

    /// Works out what would happen now.
    fn check(&mut self, cx: &mut Context<Self>) {
        self.says = self.plan(cx).map(|plan| {
            plan.map(|aims| {
                let line = |a: &Aim| match self.kind {
                    Kind::Rename => format!("{} → {}", below(&a.object.name, &self.base), below(&a.name, &self.base)),
                    Kind::Copy | Kind::Move => {
                        format!("{} → gs://{}/{}", below(&a.object.name, &self.base), a.bucket, a.name)
                    }
                    Kind::Delete | Kind::Class => below(&a.object.name, &self.base).to_string(),
                };
                Says {
                    files: aims.len(),
                    size: aims.iter().map(|a| a.object.size).sum(),
                    lines: some_names(aims.iter().map(line)),
                    list: aims
                        .iter()
                        .take(Stills::most())
                        .map(|a| file_line(&a.object.name, &self.base, &a.object.content_type, a.object.size))
                        .collect(),
                    goes_to: match &aims[..] {
                        [a] => Some(format!("gs://{}/{}", a.bucket, a.name)),
                        _ => None,
                    },
                }
            })
        });
        cx.notify();
    }

    fn target_value(&self, cx: &App) -> String {
        match self.kind {
            Kind::Class => self.class.clone(),
            Kind::Copy | Kind::Move | Kind::Rename => self
                .input
                .as_ref()
                .map(|i| i.read(cx).value().to_string())
                .unwrap_or_default(),
            Kind::Delete => String::new(),
        }
    }

    fn typed_ok(&self, cx: &App) -> bool {
        self.typed.as_ref().is_none_or(|expected| {
            self.typed_input
                .as_ref()
                .is_some_and(|i| i.read(cx).value().trim() == expected.as_str())
        })
    }

    fn plan(&self, cx: &App) -> Option<Result<Vec<Aim>, String>> {
        let Counting::Ready(objects) = &self.counting else {
            return None;
        };
        if objects.is_empty() {
            return Some(Err("There are no files in this selection.".into()));
        }
        let to = self.target_value(cx);
        let missing = self.bucket_in(&to).filter(|b| self.looked.get(b) == Some(&false));
        if let Some(bucket) = missing {
            return Some(Err(format!("There is no bucket named {bucket}.")));
        }
        Some(aims(self.kind, objects, &self.picked, &self.base, &to))
    }

    fn bucket_in(&self, to: &str) -> Option<String> {
        matches!(self.kind, Kind::Copy | Kind::Move)
            .then(|| parse_target(to).ok())
            .flatten()
            .map(|(bucket, _)| bucket)
    }

    /// True when the bucket has to be looked for first. Then it goes on by itself.
    fn look_for_bucket(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let to = self.target_value(cx);
        let Some(bucket) = self
            .bucket_in(&to)
            .filter(|b| *b != self.at.bucket && !self.bucket_names.contains(b) && !self.looked.contains_key(b))
        else {
            return false;
        };
        let (api, at) = (self.api.clone(), self.at.other(&bucket));
        let call = AppState::cloud(cx).runtime.run(async move { api.bucket(&at).await });
        self.looking = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.looking = None;
                // Any other answer is no proof: then the files say what is wrong.
                let exists = !result.is_err_and(|e| e.kind == ErrorKind::NotFound);
                this.looked.insert(bucket, exists);
                this.check(cx);
                if this.target_value(cx) == to {
                    this.submit(window, cx);
                }
            })
            .ok();
        }));
        cx.notify();
        true
    }

    /// The folders that this would put files into or stand beside, with the name to say.
    fn neighbours(&self, planned: &[Aim]) -> Vec<(At, String)> {
        if !matches!(self.kind, Kind::Copy | Kind::Move | Kind::Rename) {
            return vec![];
        }
        if self.picked.one_file().is_some() {
            return planned
                .iter()
                .map(|a| (self.at.other(&a.bucket), format!("{}/", a.name)))
                .collect();
        }
        let of = |folder: &String| {
            let aim = planned.iter().find(|a| a.object.name.starts_with(folder.as_str()))?;
            let into = aim.name.strip_suffix(&aim.object.name[folder.len()..])?;
            into.ends_with('/')
                .then(|| (self.at.other(&aim.bucket), into.to_string()))
        };
        self.picked.folders.iter().filter_map(of).collect()
    }

    /// True when it has to be looked first whether a folder has the name. Goes on by itself when none has.
    fn look_around(&mut self, planned: &[Aim], window: &mut Window, cx: &mut Context<Self>) -> bool {
        let to = self.target_value(cx);
        let folders = self.neighbours(planned);
        if folders.is_empty() || self.around.contains_key(&to) {
            return false;
        }
        let (api, one_file) = (self.api.clone(), self.picked.one_file().is_some());
        let call = AppState::cloud(cx).runtime.run(async move {
            let mut met = vec![];
            for (at, folder) in folders {
                let what = Listing {
                    prefix: folder.clone(),
                    deep: true,
                    ..Listing::default()
                };
                let page = api.page(&at, &what, None).await?;
                if !page.files.is_empty() {
                    met.push((folder, page.files.len(), page.next.is_some()));
                }
            }
            Ok::<_, CloudError>(met)
        });
        self.looking = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.looking = None;
                // Without an answer it goes on: no file is replaced in any case.
                let says = result.ok().and_then(|met| meeting(&met, one_file, this.kind));
                let clear = says.is_none();
                this.around.insert(to.clone(), says);
                cx.notify();
                if clear && this.target_value(cx) == to {
                    this.submit(window, cx);
                }
            })
            .ok();
        }));
        cx.notify();
        true
    }

    fn can_submit(&self, cx: &App) -> bool {
        matches!(self.says, Some(Ok(_))) && self.typed_ok(cx) && self.looking.is_none()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.typed_ok(cx) || self.looking.is_some() {
            return;
        }
        let Some(Ok(planned)) = self.plan(cx) else {
            return;
        };
        if self.look_for_bucket(window, cx) || self.look_around(&planned, window, cx) {
            return;
        }
        let mut buckets = vec![self.at.bucket.clone()];
        let work: Vec<Work> = match self.kind {
            Kind::Copy | Kind::Move | Kind::Rename => {
                let and_remove = matches!(self.kind, Kind::Move | Kind::Rename);
                let mut out = Vec::with_capacity(planned.len());
                for aim in planned {
                    if !buckets.contains(&aim.bucket) {
                        buckets.push(aim.bucket.clone());
                    }
                    out.push(Work::Copy {
                        at: self.at.clone(),
                        object: aim.object,
                        to: Target {
                            bucket: aim.bucket,
                            name: aim.name,
                            class: None,
                            over: None,
                        },
                        and_remove,
                    });
                }
                out
            }
            Kind::Delete => planned
                .into_iter()
                .map(|aim| Work::Delete {
                    at: self.at.clone(),
                    object: aim.object,
                })
                .collect(),
            Kind::Class => {
                let class = self.class.clone();
                planned
                    .into_iter()
                    .map(|aim| {
                        let generation = aim.object.generation;
                        Work::Copy {
                            at: self.at.clone(),
                            object: aim.object,
                            to: Target {
                                bucket: aim.bucket,
                                name: aim.name,
                                class: Some(class.clone()),
                                over: Some(generation),
                            },
                            and_remove: false,
                        }
                    })
                    .collect()
            }
        };
        let what = self.what.trim_end_matches('/');
        let order = Order {
            verb: self.kind.verb(),
            what: match self.kind {
                Kind::Copy | Kind::Move => format!("{what} to {}", self.target_value(cx).trim()),
                _ => what.to_string(),
            },
            buckets,
            becomes: self.renamed(cx),
            folder: None,
            prepare: Box::new(move |_| Box::pin(async move { Ok(work) })),
        };
        let transfers = self.transfers.clone();
        window.close_dialog(cx);
        window.defer(cx, move |_, cx| {
            transfers.update(cx, |t, cx| t.start(order, cx));
        });
    }

    /// The row that is there afterwards, when this gives one another name.
    fn renamed(&self, cx: &App) -> Vec<String> {
        if self.kind != Kind::Rename {
            return vec![];
        }
        let name = self.target_value(cx).trim().to_string();
        match (&self.picked.folders[..], self.picked.one_file()) {
            ([folder], _) => vec![format!("{}{name}/", parent(folder))],
            (_, Some(o)) => vec![format!("{}{name}", parent(&o.name))],
            _ => vec![],
        }
    }

    fn pick_bucket(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.input {
            let value = format!("gs://{name}/");
            input.update(cx, |s, cx| {
                s.set_value(value, window, cx);
                let end = s.value().len();
                s.set_selected_range(end..end, cx);
                s.focus(window, cx);
            });
        }
        // A value that is set sends no event.
        self.check(cx);
    }

    fn answers(&mut self, cx: &mut Context<Self>) -> Div {
        let ready = self.can_submit(cx);
        let danger = self.kind == Kind::Delete;
        dialog::buttons(
            dialog::cancel("ask-cancel").track_focus(&self.cancel_focus),
            [Button::new("ask-ok")
                .map(|b| if danger { b.danger() } else { b.primary() })
                .label(self.kind.action())
                .disabled(!ready)
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))],
        )
    }

    /// What it is about: where it is, how much, and what becomes of it.
    fn render_facts(&self) -> impl IntoElement + use<> {
        let one = self.picked.one_file().is_some();
        let place: SharedString = format!("gs://{}/{}", self.at.bucket, self.base).into();
        let from = match self.kind {
            Kind::Rename | Kind::Class => "In",
            Kind::Copy | Kind::Move | Kind::Delete => "From",
        };
        let much = if self.picked.folders.is_empty() {
            "Size"
        } else {
            "Holds"
        };
        let mut facts = Facts::default().fact(from, Fact::Place(place));
        let mut said = None;
        match &self.counting {
            Counting::Running { meter, .. } => {
                let files = meter.files.load(Relaxed) as usize;
                let text = match files {
                    0 => "Counting files…".to_string(),
                    _ => format!("{} so far…", words::amount(files, meter.bytes.load(Relaxed))),
                };
                facts = facts.fact(much, Fact::Busy(text.clone().into()));
                said = Some(text);
            }
            Counting::Ready(objects) => {
                let (files, size) = match &self.says {
                    Some(Ok(s)) => (s.files, s.size),
                    _ => (objects.len(), self.size),
                };
                let mut text = words::amount(files, size);
                facts = facts.fact(much, if one { bytes(size) } else { text.clone() });
                let there = objects.len() - files;
                if there > 0 {
                    let there = format!("{} more, in this class already", count(there as i128));
                    text = format!("{text}. {there}");
                    facts = facts.fact("Left out", there);
                }
                if self.kind == Kind::Class {
                    let mut classes = objects.iter().map(|o| &o.storage_class);
                    let first = classes.next();
                    if let Some(now) = first.filter(|now| classes.all(|c| c == *now)) {
                        facts = facts.fact("Now", words::class(now));
                    }
                }
                said = Some(text);
            }
            Counting::Failed(_) => {}
        }
        // Nothing can be said about files that could not be counted.
        let known_files = !matches!(self.counting, Counting::Failed(_));
        if self.kind == Kind::Delete
            && known_files
            && let Some(undo) = self.bucket.as_ref().and_then(words::undo)
        {
            facts = facts.fact("Undo", undo);
        }
        let known = said.is_some();
        div()
            // When counting failed, the message about it has this name.
            .id(if known { "ask-count" } else { "ask-facts" })
            .child(facts)
            .test_support()
            .when_some(said, |d, said| d.role(Role::Status).aria_label(said))
    }

    fn render_trouble(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = cx.theme();
        match &self.counting {
            Counting::Running { .. } | Counting::Ready(_) => None,
            Counting::Failed(e) => {
                let text = format!("{}. {}", e.title(), e.explanation());
                Some(
                    h_flex()
                        .id("ask-count")
                        .test_support()
                        .role(Role::Alert)
                        .aria_label(text.clone())
                        .items_start()
                        .gap(space::SM)
                        .child(div().flex_1().min_w_0().text_color(theme.danger).child(text))
                        .child(
                            Button::new("ask-retry")
                                .fitted()
                                .outline()
                                .label("Try again")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.start_count(cx);
                                    // The field comes back, with the keyboard in it.
                                    if let Some(typed) = &this.typed_input {
                                        typed.update(cx, |s, cx| s.focus(window, cx));
                                    }
                                })),
                        )
                        .into_any_element(),
                )
            }
        }
    }

    fn render_controls(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        match self.kind {
            Kind::Copy | Kind::Move => {
                let input = self.input.as_ref()?;
                let names = self.bucket_names.clone();
                let current_bucket = parse_target(&input.read(cx).value())
                    .map(|(b, _)| b)
                    .unwrap_or_else(|_| self.at.bucket.clone());
                let entity = cx.entity();
                Some(
                    v_flex()
                        .gap(space::SM)
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .child("To")
                                .when(!names.is_empty(), |row| {
                                    row.child(
                                        Button::new("ask-bucket")
                                            .xsmall()
                                            .outline()
                                            .label(current_bucket.clone())
                                            .accessibility_label(format!("Choose bucket: {current_bucket}"))
                                            .dropdown_caret(true)
                                            .dropdown_menu(move |menu, _, _| {
                                                names.iter().fold(menu, |menu, name| {
                                                    let (entity, name) = (entity.clone(), name.clone());
                                                    let checked = name == current_bucket;
                                                    menu.item(
                                                        PopupMenuItem::new(name.clone()).checked(checked).on_click(
                                                            move |_, window, cx| {
                                                                entity.update(cx, |a, cx| {
                                                                    a.pick_bucket(name.clone(), window, cx)
                                                                });
                                                            },
                                                        ),
                                                    )
                                                })
                                            }),
                                    )
                                }),
                        )
                        .child(Input::new(input).in_form().aria_label("Destination gs:// address"))
                        .into_any_element(),
                )
            }
            Kind::Rename => {
                let input = self.input.as_ref()?;
                Some(dialog::field("New name", Input::new(input).in_form().aria_label("New name")).into_any_element())
            }
            Kind::Class => {
                let entity = cx.entity();
                let chosen = self.class.clone();
                let label = words::class(&chosen);
                Some(
                    v_flex()
                        .gap(space::SM)
                        .child("Storage class")
                        .child(
                            Button::new("ask-class")
                                .outline()
                                .label(label.clone())
                                .accessibility_label(format!("Storage class: {label}"))
                                .dropdown_caret(true)
                                .dropdown_menu(move |menu, _, _| {
                                    CLASSES.iter().fold(menu, |menu, class| {
                                        let (entity, class) = (entity.clone(), (*class).to_string());
                                        let checked = class == chosen;
                                        menu.item(PopupMenuItem::new(words::class(&class)).checked(checked).on_click(
                                            move |_, _, cx| {
                                                entity.update(cx, |a, cx| {
                                                    a.class = class.clone();
                                                    a.check(cx);
                                                });
                                            },
                                        ))
                                    })
                                }),
                        )
                        .child(
                            div()
                                .id("ask-class-cost")
                                .test_support()
                                .role(Role::Note)
                                .aria_label(words::class_costs(&self.class))
                                .text_color(cx.theme().muted_foreground)
                                .child(words::class_costs(&self.class)),
                        )
                        .into_any_element(),
                )
            }
            Kind::Delete => None,
        }
    }

    /// What has to be known before anything else.
    fn render_warnings(&self, cx: &App) -> Vec<Note> {
        let mut out = vec![];
        if let Some(Some(says)) = self.around.get(&self.target_value(cx)) {
            out.push(Note::new("ask-around", Tone::Warning, says.clone()).role(Role::Alert));
        }
        // Nothing can be said about files that could not be counted.
        if self.kind == Kind::Delete && !matches!(self.counting, Counting::Failed(_)) {
            if self.bucket.as_ref().is_some_and(|b| words::is_final(Some(b))) {
                out.push(Note::new("ask-warning", Tone::Danger, words::GONE));
            }
            if let Some(text) = self.held.clone() {
                out.push(Note::new("ask-held", Tone::Warning, text));
            }
        }
        out
    }

    fn render_picture(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let look = self.still.as_ref()?.read(cx).all().first()?;
        let o = self.picked.one_file().filter(|_| !matches!(look, Look::Icon))?;
        let file = file_line(&o.name, &self.base, &o.content_type, o.size);
        Some(file_picture("ask-picture", &file, look, cx))
    }

    fn render_notes(&self, cx: &App) -> Vec<gpui_kit::AnyElement> {
        let mut out = vec![];
        let counted = !matches!(self.counting, Counting::Failed(_));
        match &self.says {
            Some(Ok(says)) => match (self.kind, &says.goes_to) {
                // The title names it, or the address says it all.
                (Kind::Delete | Kind::Class | Kind::Rename, Some(_)) => {}
                (_, Some(to)) if *to == self.target_value(cx) => {}
                (_, Some(to)) => {
                    out.push(dialog::says("ask-says", Tone::Quiet, format!("It becomes {to}"), cx).into_any_element())
                }
                (Kind::Delete | Kind::Class, None) => {
                    out.push(file_list("ask-says", &says.list, says.files, cx).into_any_element())
                }
                (_, None) => out.push(dialog::code("ask-says", says.lines.clone(), SOME_LINES).into_any_element()),
            },
            Some(Err(why)) => {
                let tone = if self.touched { Tone::Danger } else { Tone::Quiet };
                out.push(dialog::says("ask-says", tone, why.clone(), cx).into_any_element())
            }
            None => {}
        }
        if self.kind == Kind::Move {
            let text = match self.picked.one_file() {
                Some(_) => "The original is removed after the copy is complete. It is kept if it changed meanwhile.",
                None => "Each original is removed after its copy is complete. One that changed meanwhile is kept.",
            };
            out.push(dialog::says("ask-move", Tone::Quiet, text, cx).into_any_element());
        }
        if let (Some(name), Some(input), true) = (&self.typed, &self.typed_input, counted) {
            let label: SharedString = format!("Type {name} to go on").into();
            out.push(
                v_flex()
                    .id("ask-typed")
                    .test_support()
                    .gap(space::XS)
                    .child(label.clone())
                    .child(Input::new(input).in_form().aria_label(label))
                    .into_any_element(),
            );
        }
        out
    }
}

/// What to know before files go to a name that a folder has already.
fn meeting(met: &[(String, usize, bool)], one_file: bool, kind: Kind) -> Option<String> {
    let (folder, files, more) = met.first()?;
    let name = leaf(folder).trim_end_matches('/');
    if one_file {
        let hint = match kind {
            Kind::Rename => "",
            _ => " To put it into the folder, end the address with a /.",
        };
        return Some(format!(
            "There is a folder named {name}. This makes a file of that name beside it.{hint}"
        ));
    }
    if met.len() > 1 {
        let n = count(met.len() as i128);
        return Some(format!(
            "{n} of these folders exist there already. The files go in with what they hold, and no single step takes them apart again."
        ));
    }
    let files = match more {
        true => format!("more than {} files", count(*files as i128)),
        false => words::things(0, *files),
    };
    Some(format!(
        "There is already a folder {name}, with {files}. These files go into it, and no single step takes them apart again."
    ))
}

enum FocusTarget {
    Input(Entity<InputState>, bool),
    Handle(FocusHandle),
}

impl Render for Ask {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let typing = self.typed_input.as_ref().map(|i| i.focus_handle(cx));
        if matches!(self.counting, Counting::Failed(_)) && typing.is_some_and(|t| t.is_focused(window)) {
            // The field is gone, and keys must still reach the question.
            self.cancel_focus.focus(window, cx);
        }
        dialog::body()
            .children(self.render_warnings(cx))
            .children(self.render_picture(cx))
            .child(self.render_facts())
            .children(self.render_trouble(cx))
            .children(self.render_controls(cx))
            .children(self.render_notes(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(bucket: &str, name: &str, class: &str) -> Object {
        Object {
            bucket: bucket.into(),
            name: name.into(),
            storage_class: class.into(),
            size: 100,
            ..Object::default()
        }
    }

    #[test]
    fn copy_and_move_map_names_and_refuse_bad_targets() {
        let f = obj("media", "docs/a.pdf", "STANDARD");
        let picked = Picked {
            folders: vec![],
            files: vec![f.clone()],
            ..Picked::default()
        };
        assert_eq!(
            aims(
                Kind::Copy,
                std::slice::from_ref(&f),
                &picked,
                "docs/",
                "gs://media/docs/a.pdf"
            ),
            Err("That is the same place. Choose another name or folder.".into())
        );
        let renamed = aims(
            Kind::Copy,
            std::slice::from_ref(&f),
            &picked,
            "docs/",
            "gs://media/docs/b.pdf",
        )
        .unwrap();
        assert_eq!(
            (renamed[0].bucket.as_str(), renamed[0].name.as_str()),
            ("media", "docs/b.pdf")
        );
        let moved = aims(Kind::Move, std::slice::from_ref(&f), &picked, "docs/", "gs://other/in/").unwrap();
        assert_eq!(
            (moved[0].bucket.as_str(), moved[0].name.as_str()),
            ("other", "in/a.pdf")
        );
        assert!(aims(Kind::Copy, &[f], &picked, "docs/", "other/in/").is_err());
    }

    #[test]
    fn folders_keep_their_structure_and_cannot_go_into_themselves() {
        let a = obj("media", "docs/sub/a.pdf", "STANDARD");
        let b = obj("media", "docs/b.pdf", "STANDARD");
        let picked = Picked {
            folders: vec!["docs/".into()],
            files: vec![],
            ..Picked::default()
        };
        assert_eq!(
            aims(Kind::Copy, &[a.clone(), b.clone()], &picked, "", "gs://media/docs/"),
            Err("A folder cannot go into itself.".into())
        );
        assert_eq!(
            aims(
                Kind::Copy,
                &[a.clone(), b.clone()],
                &picked,
                "",
                "gs://media/docs/deep/"
            ),
            Err("A folder cannot go into itself.".into())
        );
        assert!(aims(Kind::Copy, &[a.clone(), b.clone()], &picked, "", "gs://other/backup").is_err());
        let out = aims(Kind::Copy, &[a, b], &picked, "", "gs://other/backup/").unwrap();
        assert_eq!(
            out.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            ["backup/docs/sub/a.pdf", "backup/docs/b.pdf"]
        );
    }

    #[test]
    fn rename_refuses_slashes_and_same_name_and_maps_folders() {
        let f = obj("media", "docs/a.pdf", "STANDARD");
        let one = Picked {
            folders: vec![],
            files: vec![f.clone()],
            ..Picked::default()
        };
        assert!(aims(Kind::Rename, std::slice::from_ref(&f), &one, "docs/", "x/y.pdf").is_err());
        assert!(aims(Kind::Rename, std::slice::from_ref(&f), &one, "docs/", "a.pdf").is_err());
        assert!(aims(Kind::Rename, std::slice::from_ref(&f), &one, "docs/", "  ").is_err());
        let renamed = aims(Kind::Rename, &[f], &one, "docs/", "b.pdf").unwrap();
        assert_eq!(renamed[0].name, "docs/b.pdf");

        let d1 = obj("media", "a/docs/one.pdf", "STANDARD");
        let d2 = obj("media", "a/docs/sub/two.pdf", "STANDARD");
        let folder = Picked {
            folders: vec!["a/docs/".into()],
            files: vec![],
            ..Picked::default()
        };
        let out = aims(Kind::Rename, &[d1, d2], &folder, "a/", "papers").unwrap();
        assert_eq!(
            out.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            ["a/papers/one.pdf", "a/papers/sub/two.pdf"]
        );
    }

    #[test]
    fn typed_name_and_class_rules() {
        let f = obj("media", "docs/a.pdf", "STANDARD");
        let one = Picked {
            folders: vec![],
            files: vec![f.clone()],
            ..Picked::default()
        };
        let dir = Picked {
            folders: vec!["docs/".into()],
            files: vec![],
            ..Picked::default()
        };
        assert_eq!(typed_name(false, "media", "", &one), None);
        assert_eq!(typed_name(true, "media", "", &one), Some("a.pdf".into()));
        // Each folder has its own word, and several rows take the one of the place they are in.
        assert_eq!(typed_name(true, "media", "", &dir), Some("docs".into()));
        let both = Picked {
            folders: dir.folders.clone(),
            files: one.files.clone(),
            ..Picked::default()
        };
        assert_eq!(typed_name(true, "media", "a/b/", &both), Some("b".into()));
        assert_eq!(typed_name(true, "media", "", &both), Some("media".into()));
        let word = |all: &[&str]| typed_for("media", &all.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(word(&["gs://media/a/b.txt"]), "b.txt");
        assert_eq!(word(&["gs://media/a/b.txt", "gs://media/a/c.txt"]), "a");
        assert_eq!(word(&["gs://media/b.txt", "gs://media/c.txt"]), "media");
        assert_eq!(word(&["gs://media/a/b.txt", "gs://media/b/b.txt"]), "media");
        assert!(aims(Kind::Class, std::slice::from_ref(&f), &one, "docs/", "STANDARD").is_err());
        // Only what is not in that class yet is written again.
        let cold = obj("media", "docs/b.pdf", "NEARLINE");
        let out = aims(Kind::Class, &[f, cold], &one, "docs/", "NEARLINE").unwrap();
        assert_eq!(out.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["docs/a.pdf"]);
    }
}
