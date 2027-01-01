//! Shows what is in a file.

pub mod picture;
pub mod player;
pub mod state;
pub mod still;
mod table;

use super::actions::{EarlierPart, LaterPart, NextPage, PlayOrPause, PreviousPage};
use super::catalog::{Catalog, api};
use crate::load::{self, Load};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::segments;
use crate::ui::files::Still;
use crate::ui::table::table;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::format::{bytes, count, plural};
use cloud_core::storage::Object;
use cloud_core::storage::kind::{self, Kind};
use cloud_gcp::StorageApi;
use cloud_gcp::storage::At;
use cloud_gcp::storage::jobs::beginning;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::table::TableState;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, ObjectFit, Rems, Role, Subscription,
    SvgRenderer, Task, TestSupportExt as _, Window, div, img, relative,
};
use picture::{Moves, Picture, Trouble};
use player::{Playing, Ready};
use state::{MOST_ROWS, MOST_TEXT, PART, Plan, Why, clock, language, plan};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use still::Source;
use table::Csv;

/// Stands for the picture that a sound doesn't have.
const COVER: Rems = gpui_kit::rems(4.);

/// The files that macOS plays from. The folder is private, and removed when the app closes.
struct Shelf(Option<tempfile::TempDir>);

impl gpui_kit::Global for Shelf {}

/// A private folder that is removed when the app quits.
pub(super) fn shelf(cx: &mut App) -> std::io::Result<PathBuf> {
    if !cx.has_global::<Shelf>() {
        cx.set_global(Shelf(Some(tempfile::Builder::new().prefix("gcloud-ui-").tempdir()?)));
        cx.on_app_quit(|cx| {
            cx.global_mut::<Shelf>().0 = None;
            async {}
        })
        .detach();
    }
    let dir = cx.global::<Shelf>().0.as_ref().map(|d| d.path().to_path_buf());
    dir.ok_or_else(|| std::io::Error::other("the app is closing"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Indented, or as a table.
    Nice,
    AsItIs,
}

struct Words {
    kind: Kind,
    plain: String,
    nice: Option<String>,
    rows: bool,
    /// How much of the file this is.
    read: u64,
    whole: bool,
}

/// What came, ready to be shown.
enum Got {
    Picture(Picture),
    Words(Words, Vec<Vec<String>>),
    Pdf(Arc<Vec<u8>>, Picture, usize),
    Film(PathBuf, Kind),
    Nothing(Why),
}

struct Book {
    bytes: Arc<Vec<u8>>,
    page: usize,
    pages: usize,
    picture: Picture,
    turning: Option<Task<()>>,
}

struct Film {
    path: PathBuf,
    kind: Kind,
    player: Box<dyn Playing>,
}

impl Drop for Film {
    fn drop(&mut self) {
        self.player.pause();
        std::fs::remove_file(&self.path).ok();
    }
}

enum Shown {
    Picture(Picture),
    Words(Words),
    Book(Book),
    Film(Film),
    Nothing(Why),
}

pub enum PreviewEvent {
    Download,
    OpenElsewhere,
}

pub struct Preview {
    catalog: Entity<Catalog>,
    object: Option<Object>,
    load: Load<Shown>,
    /// Waits a moment while one goes through the files quickly.
    soon: Option<Task<()>>,
    asked: Option<Instant>,
    seen: Arc<AtomicU64>,
    most: u64,
    look: Look,
    text: Entity<EditorState>,
    table: Entity<TableState<Csv>>,
    slider: Entity<SliderState>,
    /// Moves the position while something plays, and the count while something loads.
    clock: Option<Task<()>>,
    focus: FocusHandle,
    _slider: Subscription,
}

impl EventEmitter<PreviewEvent> for Preview {}

fn damaged(kind: Kind) -> impl Fn(Trouble) -> Got {
    move |t| {
        Got::Nothing(match t {
            Trouble::Damaged => Why::Damaged(kind),
            Trouble::TooManyPixels => Why::TooManyPixels,
            Trouble::Password => Why::Password,
        })
    }
}

fn words(raw: &[u8], whole: bool, kind: Kind, size: u64, most: u64) -> Option<(Words, Vec<Vec<String>>)> {
    let plain = kind::read_text(raw, whole)?;
    let nice = (kind == Kind::Json).then(|| kind::indent(&plain, whole)).flatten();
    let mut rows = match kind {
        Kind::Csv => kind::table(&plain, MOST_ROWS + 1),
        _ => vec![],
    };
    if !whole && rows.len() > 1 && rows.len() <= MOST_ROWS {
        // The last one is cut somewhere.
        rows.pop();
    }
    let words = Words {
        kind,
        nice,
        rows: !rows.is_empty(),
        plain,
        read: most.min(size),
        whole,
    };
    Some((words, rows))
}

struct Order {
    api: Arc<dyn StorageApi>,
    at: At,
    object: Object,
    kind: Kind,
    most: u64,
    svg: SvgRenderer,
    seen: Arc<AtomicU64>,
    shelf: Option<PathBuf>,
}

impl Order {
    async fn run(self) -> Result<Got, CloudError> {
        let Self { object: o, kind, .. } = &self;
        let most = match kind {
            Kind::Image | Kind::Pdf | Kind::Audio | Kind::Video => o.size,
            _ => self.most,
        };
        let (raw, whole) = beginning(&*self.api, &self.at, o, most, &self.seen).await?;
        Ok(match kind {
            Kind::Image => picture::decode(raw, &self.svg, Moves::All).map_or_else(damaged(*kind), Got::Picture),
            Kind::Pdf => match picture::page(&raw, 1) {
                Ok((first, pages)) => Got::Pdf(Arc::new(raw), first, pages),
                Err(t) => damaged(*kind)(t),
            },
            Kind::Audio | Kind::Video => {
                let Some(dir) = &self.shelf else {
                    return Err(CloudError::unexpected(cloud_core::platform::on_mac(
                        "There is no room for a temporary file on this Mac.",
                        "There is no room for a temporary file on this computer.",
                    )));
                };
                // macOS looks at the end of the name.
                let end = match kind::content_type(&o.name) {
                    t if t.starts_with("audio/") || t.starts_with("video/") => {
                        o.name.rsplit('.').next().unwrap_or("mp4").to_lowercase()
                    }
                    _ if *kind == Kind::Audio => "m4a".into(),
                    _ => "mp4".into(),
                };
                static NEXT: AtomicU64 = AtomicU64::new(0);
                let path = dir.join(format!("{}.{end}", NEXT.fetch_add(1, Relaxed)));
                std::fs::write(&path, &raw)
                    .map_err(|e| CloudError::unexpected(format!("The file could not be kept for playing: {e}")))?;
                Got::Film(path, *kind)
            }
            _ => match words(&raw, whole, *kind, o.size, most) {
                Some((words, rows)) => Got::Words(words, rows),
                None if *kind == Kind::Other => Got::Nothing(Why::Unknown),
                None => Got::Nothing(Why::Damaged(*kind)),
            },
        })
    }
}

impl Preview {
    /// What is shown of this file, for a question about it. Nothing when it would have to be loaded.
    pub fn seen(&self, o: &Object) -> Option<Source> {
        let here = self.object.as_ref()?;
        if (&here.bucket, &here.name, here.generation) != (&o.bucket, &o.name, o.generation) {
            return None;
        }
        let ready = |p: &Picture| {
            Source::Ready(Still {
                image: p.image.clone(),
                length: None,
            })
        };
        match self.load.value.value()? {
            Shown::Picture(p) => Some(ready(p)),
            Shown::Book(b) => Some(ready(&b.picture)),
            Shown::Film(f) => (f.kind == Kind::Video).then(|| Source::File(f.path.clone(), f.kind)),
            Shown::Words(_) | Shown::Nothing(_) => None,
        }
    }

    pub fn new(catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| EditorState::new(window, cx).line_number(true).soft_wrap(true));
        let rem = window.rem_size();
        let table = cx.new(|cx| TableState::new(Csv::new(vec![], rem), window, cx).col_movable(false));
        let slider = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.001));
        let subscription = cx.subscribe(&slider, |this: &mut Self, _, e: &SliderEvent, cx| {
            if let (SliderEvent::Change(to) | SliderEvent::Release(to), Some(f)) = (e, this.film()) {
                f.player.go_to(f64::from(to.end()) * f.player.length());
                this.run_clock(cx);
            }
        });
        Self {
            catalog,
            object: None,
            load: Load::default(),
            soon: None,
            asked: None,
            seen: Arc::default(),
            most: PART,
            look: Look::Nice,
            text,
            table,
            slider,
            clock: None,
            focus: cx.focus_handle(),
            _slider: subscription,
        }
    }

    /// Shows another file, or none. A preview that is not wanted any more is dropped.
    pub fn show(&mut self, object: Option<Object>, window: &mut Window, cx: &mut Context<Self>) {
        let same = |a: &Object, b: &Object| (&a.bucket, &a.name, a.generation) == (&b.bucket, &b.name, b.generation);
        if let (Some(a), Some(b)) = (&self.object, &object)
            && same(a, b)
        {
            self.object = object;
            return;
        }
        if self.object.is_none() && object.is_none() {
            return;
        }
        self.clear(cx);
        self.object = object;
        self.most = PART;
        self.look = Look::Nice;
        if self.object.is_none() {
            cx.notify();
            return;
        }
        // The first file shows at once. Going through many loads only the one where one stops.
        let quick = self.asked.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        self.asked = Some(Instant::now());
        if quick {
            self.load.value.begin();
            self.soon = Some(cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                this.update_in(cx, |this, window, cx| this.start(window, cx)).ok();
            }));
        } else {
            self.start(window, cx);
        }
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.soon = None;
        self.clock = None;
        self.load.cancel();
        match std::mem::take(&mut self.load.value) {
            cloud_core::Remote::Ready(Shown::Picture(p)) => cx.drop_image(p.image, None),
            cloud_core::Remote::Ready(Shown::Book(b)) => cx.drop_image(b.picture.image, None),
            _ => {}
        }
    }

    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.soon = None;
        let Some(object) = self.object.clone() else { return };
        let kind = match plan(&object) {
            Plan::Show(kind) => kind,
            Plan::Look => Kind::Other,
            Plan::Not(why) => {
                self.load.cancel();
                self.load.value.finish(Ok(Shown::Nothing(why)));
                cx.notify();
                return;
            }
        };
        self.seen = Arc::default();
        let plays = matches!(kind, Kind::Audio | Kind::Video);
        let order = Order {
            api: api(cx),
            at: self.catalog.read(cx).at(&object.bucket),
            kind,
            most: self.most,
            svg: cx.svg_renderer(),
            seen: self.seen.clone(),
            shelf: plays.then(|| shelf(cx).ok()).flatten(),
            object,
        };
        let window = window.window_handle();
        load::start_with(
            self,
            cx,
            |v| &mut v.load,
            order.run(),
            move |this, got, cx| this.keep(got, window, cx),
        );
        self.run_clock(cx);
    }

    fn keep(&mut self, got: Got, window: gpui_kit::AnyWindowHandle, cx: &mut Context<Self>) -> Shown {
        let view = cx.weak_entity();
        match got {
            Got::Picture(p) => Shown::Picture(p),
            Got::Pdf(bytes, picture, pages) => Shown::Book(Book {
                bytes,
                page: 1,
                pages,
                picture,
                turning: None,
            }),
            Got::Film(path, kind) => match player::open(&path, cx) {
                Some(player) => {
                    let film = Film { path, kind, player };
                    cx.defer(move |cx| {
                        view.update(cx, Self::run_clock).ok();
                    });
                    Shown::Film(film)
                }
                None => {
                    std::fs::remove_file(path).ok();
                    Shown::Nothing(Why::Damaged(kind))
                }
            },
            Got::Words(words, rows) => {
                // The text goes into its views after this one is free again.
                cx.defer(move |cx| {
                    window
                        .update(cx, |_, window, cx| {
                            view.update(cx, |this, cx| this.fill(rows, window, cx)).ok();
                        })
                        .ok();
                });
                Shown::Words(words)
            }
            Got::Nothing(why) => Shown::Nothing(why),
        }
    }

    fn words(&self) -> Option<&Words> {
        match self.load.get() {
            Some(Shown::Words(w)) => Some(w),
            _ => None,
        }
    }

    fn film(&self) -> Option<&Film> {
        match self.load.get() {
            Some(Shown::Film(f)) => Some(f),
            _ => None,
        }
    }

    fn fill(&mut self, rows: Vec<Vec<String>>, window: &mut Window, cx: &mut Context<Self>) {
        if !rows.is_empty() {
            let rem = window.rem_size();
            self.table.update(cx, |t, cx| {
                *t.delegate_mut() = Csv::new(rows, rem);
                t.refresh(cx);
            });
        }
        self.fill_text(window, cx);
    }

    fn fill_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(w), Some(o)) = (self.words(), &self.object) else {
            return;
        };
        let nice = w.nice.as_ref().filter(|_| self.look == Look::Nice);
        let language = language(w.kind, &o.name);
        let text = nice.unwrap_or(&w.plain).clone();
        self.text.update(cx, |e, cx| {
            // Reading on keeps the place.
            if text.starts_with(e.value().as_ref()) && !e.value().is_empty() {
                let at = e.scroll_offset();
                e.set_value(text, window, cx);
                e.set_scroll_offset(at, cx);
            } else {
                e.set_highlighter(language, cx);
                e.set_value(text, window, cx);
            }
        });
        cx.notify();
    }

    fn set_look(&mut self, look: Look, window: &mut Window, cx: &mut Context<Self>) {
        self.look = look;
        self.fill_text(window, cx);
    }

    fn read_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.most = (self.most * 4).min(MOST_TEXT);
        self.start(window, cx);
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.words().is_none() {
            return false;
        }
        if self.is_table() {
            self.set_look(Look::AsItIs, window, cx);
        }
        self.text.focus_handle(cx).focus(window, cx);
        self.text.update(cx, |e, cx| e.open_search(false, cx));
        true
    }

    fn is_table(&self) -> bool {
        self.look == Look::Nice && self.words().is_some_and(|w| w.rows)
    }

    /// Something changes by itself: the position, or how much has arrived.
    fn run_clock(&mut self, cx: &mut Context<Self>) {
        self.clock = Some(cx.spawn(async move |this, cx| {
            loop {
                let wait = this.update(cx, |this, cx| {
                    cx.notify();
                    match this.film() {
                        Some(f) if f.player.is_playing() && f.kind == Kind::Video => Some(33),
                        Some(f) if f.player.is_playing() || f.player.ready() == Ready::NotYet => Some(100),
                        _ if this.load.value.is_busy() => Some(200),
                        _ => None,
                    }
                });
                let Ok(Some(wait)) = wait else { break };
                cx.background_executor().timer(Duration::from_millis(wait)).await;
            }
            // One more look at where a jump ended while nothing plays.
            cx.background_executor().timer(Duration::from_millis(150)).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
    }

    fn play_or_pause(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.film() else { return };
        if f.player.is_playing() {
            f.player.pause();
        } else {
            if f.player.length() - f.player.position() < 0.1 {
                f.player.go_to(0.);
            }
            f.player.play();
        }
        self.run_clock(cx);
    }

    fn jump(&mut self, by: f64, cx: &mut Context<Self>) {
        if let Some(f) = self.film() {
            let to = (f.player.position() + by).clamp(0., f.player.length());
            f.player.go_to(to);
            self.run_clock(cx);
        }
    }

    fn turn(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(Shown::Book(book)) = self.load.value.value_mut() else {
            return;
        };
        let to = book.page.saturating_add_signed(by).clamp(1, book.pages.max(1));
        if to == book.page {
            return;
        }
        // The number moves at once, the picture follows. A newer turn drops this one.
        book.page = to;
        let bytes = book.bytes.clone();
        let drawn = cx.background_spawn(async move { picture::page(&bytes, to) });
        book.turning = Some(cx.spawn(async move |this, cx| {
            let drawn = drawn.await;
            this.update(cx, |this, cx| {
                if let (Some(Shown::Book(book)), Ok((picture, _))) = (this.load.value.value_mut(), drawn) {
                    let old = std::mem::replace(&mut book.picture, picture);
                    book.turning = None;
                    cx.drop_image(old.image, None);
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn is_busy(&self) -> bool {
        self.load.value.is_busy()
    }

    /// Stops playing and loading, because the panel closes.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.clear(cx);
        self.object = None;
    }

    // Drawing

    fn render_waiting(&self, cx: &mut Context<Self>) -> AnyElement {
        let size = self.object.as_ref().map_or(0, |o| o.size);
        let seen = self.seen.load(Relaxed);
        let words = match seen > 1024 * 1024 {
            true => format!("Loading, {} of {}", bytes(seen), bytes(size)),
            false => "Loading the preview".to_string(),
        };
        v_flex()
            .id("preview-loading")
            .test_support()
            .role(Role::Status)
            .aria_label(words.clone())
            .size_full()
            .items_center()
            .justify_center()
            .gap(space::MD)
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(Spinner::new())
            .child(words)
            .child(
                Button::new("stop-preview")
                    .fitted()
                    .outline()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.soon = None;
                        this.load.cancel();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn render_nothing(&self, why: Why, cx: &mut Context<Self>) -> AnyElement {
        let (title, text) = why.words();
        let useful = !matches!(why, Why::Empty | Why::Deleted);
        states::empty(IconName::FileQuestionMark, &title, &text, cx)
            .when(useful, |col| {
                col.child(
                    h_flex()
                        .gap(space::SM)
                        .child(
                            Button::new("preview-download")
                                .fitted()
                                .icon(IconName::Download)
                                .label("Download")
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(PreviewEvent::Download))),
                        )
                        .child(
                            Button::new("preview-open")
                                .fitted()
                                .outline()
                                .label("Open with another app")
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(PreviewEvent::OpenElsewhere))),
                        ),
                )
            })
            .into_any_element()
    }

    /// Fitted into the space, but never larger than it is.
    fn render_picture(&self, id: &'static str, label: String, p: &Picture, grow: bool, cx: &App) -> impl IntoElement {
        div()
            .id(id)
            .test_support()
            .role(Role::Image)
            .aria_label(label)
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(cx.theme().muted)
            .relative()
            .overflow_hidden()
            // Out of the flow: otherwise a tall picture makes its place as high as itself.
            .child(
                div().absolute().inset_3().child(
                    img(p.image.clone())
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .object_fit(match grow {
                            true => ObjectFit::Contain,
                            false => ObjectFit::ScaleDown,
                        }),
                ),
            )
    }

    fn bar(&self) -> gpui_kit::Div {
        h_flex()
            .flex_none()
            .px(space::MD)
            .py(space::SM)
            .gap(space::SM)
            .text_body()
    }

    fn render_words(&self, w: &Words, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let names = match w.kind {
            Kind::Json if w.nice.is_some() => Some("Indented"),
            Kind::Csv if w.rows => Some("Table"),
            _ => None,
        };
        let bad = w.kind == Kind::Json && w.nice.is_none();
        let part = (!w.whole).then(|| {
            format!(
                "The first {} of {}",
                bytes(w.read),
                bytes(self.object.as_ref().map_or(0, |o| o.size))
            )
        });
        let rows = self.table.read(cx).delegate().rows.len();
        let note = match (self.is_table(), &part) {
            (true, _) if rows >= MOST_ROWS => Some(format!("The first {} rows", count(rows as u64))),
            (true, None) => Some(plural(rows as u64, "row", "rows")),
            (true, Some(part)) => Some(format!("{}. {part}", plural(rows as u64, "row", "rows"))),
            (false, _) if bad => Some(format!(
                "{}This is not valid JSON",
                part.as_ref().map(|p| format!("{p}. ")).unwrap_or_default()
            )),
            (false, part) => part.clone(),
        };
        let more = !w.whole && self.most < MOST_TEXT;
        let busy = self.load.value.is_busy();
        let search = self.text.read(cx).search_session();
        let finds = (search.open && !search.query.is_empty()).then(|| match search.matcher.current() {
            Some(at) => format!("Find {} of {}", at + 1, search.matcher.len()),
            None => "Not found".to_string(),
        });
        v_flex()
            .size_full()
            .child(
                self.bar()
                    .children(names.map(|name| {
                        let looks = [(Look::Nice, name), (Look::AsItIs, "As it is")];
                        segments(
                            "preview-looks",
                            looks,
                            self.look,
                            cx.listener(|this, look: &Look, window, cx| this.set_look(*look, window, cx)),
                        )
                    }))
                    .child(
                        div()
                            .id("preview-note")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(note.clone().unwrap_or_default())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(muted)
                            .children(note),
                    )
                    .when(more, |row| {
                        row.child(
                            Button::new("read-on")
                                .xsmall()
                                .outline()
                                .label("Load more")
                                .loading(busy)
                                .on_click(cx.listener(|this, _, window, cx| this.read_on(window, cx))),
                        )
                    })
                    .child(
                        Button::new("preview-find")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Search)
                            .accessibility_label("Find in the text")
                            .tooltip("Find in the text")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.find(window, cx);
                            })),
                    )
                    .child(
                        Button::new("preview-copy")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Copy)
                            .accessibility_label("Copy this text")
                            .tooltip("Copy this text")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let text = this.text.read(cx).value().to_string();
                                ui::copy("File text", text, cx);
                                ui::notice::done("Copied", window, cx);
                            })),
                    )
                    .children(finds.map(|f| {
                        div()
                            .id("preview-finds")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(f)
                    })),
            )
            .child(div().flex_1().min_h_0().map(|area| {
                match self.is_table() {
                    true => area.child(table(&self.table, "The rows of the file", window, cx)),
                    false => area.child(
                        Editor::new(&self.text)
                            .appearance(false)
                            .readonly(true)
                            .aria_label("The text of the file")
                            .h(relative(1.)),
                    ),
                }
            }))
            .into_any_element()
    }

    fn render_book(&self, b: &Book, cx: &mut Context<Self>) -> AnyElement {
        let label = format!("Page {} of {}", b.page, b.pages);
        let arrow = |id: &'static str, icon, label: &'static str, on: bool| {
            Button::new(id)
                .xsmall()
                .ghost()
                .icon(icon)
                .accessibility_label(label)
                .tooltip(label)
                .disabled(!on)
        };
        v_flex()
            .size_full()
            .child(self.render_picture("pdf-page", label.clone(), &b.picture, true, cx))
            .child(
                self.bar()
                    .justify_center()
                    .child(
                        arrow("page-before", IconName::ChevronLeft, "The page before", b.page > 1)
                            .on_click(cx.listener(|this, _, _, cx| this.turn(-1, cx))),
                    )
                    .child(
                        div()
                            .id("page-number")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(label.clone())
                            .child(label),
                    )
                    .child(
                        arrow("page-after", IconName::ChevronRight, "The next page", b.page < b.pages)
                            .on_click(cx.listener(|this, _, _, cx| this.turn(1, cx))),
                    ),
            )
            .into_any_element()
    }

    fn render_film(&self, f: &Film, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        if f.player.ready() == Ready::Never {
            return self.render_nothing(Why::Damaged(f.kind), cx);
        }
        let (at, length) = (f.player.position(), f.player.length());
        let part = if length > 0. { (at / length) as f32 } else { 0. };
        let slider = self.slider.clone();
        if (slider.read(cx).value().end() - part).abs() > 0.0005 {
            slider.update(cx, |s, cx| s.set_value(part, window, cx));
        }
        let playing = f.player.is_playing();
        let times = format!("{} of {}", clock(at), clock(length));
        let label = if playing { "Pause" } else { "Play" };
        let mut scene = div()
            .id("film")
            .test_support()
            .role(Role::Image)
            .aria_label(if f.kind == Kind::Video { "Film" } else { "Sound" })
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().muted);
        #[cfg(target_os = "macos")]
        if let Some(frame) = f.player.frame() {
            scene = scene.bg(gpui_kit::black()).child(gpui_kit::surface(frame).size_full());
        }
        if f.kind == Kind::Audio {
            scene = scene.child(Icon::new(IconName::FileMusic).size(COVER).text_color(muted));
        }
        v_flex()
            .size_full()
            .child(scene)
            .child(
                self.bar()
                    .gap(space::MD)
                    .child(
                        Button::new("play")
                            .fitted()
                            .icon(if playing { IconName::Pause } else { IconName::Play })
                            .accessibility_label(label)
                            .tooltip(label)
                            .disabled(f.player.ready() == Ready::NotYet)
                            .on_click(cx.listener(|this, _, _, cx| this.play_or_pause(cx))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Slider::new(&self.slider).accessibility_label("Position")),
                    )
                    .child(
                        div()
                            .id("film-time")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(times.clone())
                            .flex_none()
                            .font_features(ui::tabular())
                            .text_color(muted)
                            .child(times),
                    ),
            )
            .into_any_element()
    }
}

impl Focusable for Preview {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let again = ui::handler(cx, |this: &mut Self, window, cx| this.start(window, cx));
        let content = match (&self.load.value, self.load.get()) {
            (v, Some(shown)) if v.error().is_none() => match shown {
                Shown::Picture(p) => {
                    let text = format!("{} × {} pixels", p.width, p.height);
                    v_flex()
                        .size_full()
                        .child(self.render_picture("picture", format!("Picture, {text}"), p, false, cx))
                        .child(self.bar().text_color(cx.theme().muted_foreground).child(text))
                        .into_any_element()
                }
                Shown::Words(w) => self.render_words(w, window, cx),
                Shown::Book(b) => self.render_book(b, cx),
                Shown::Film(f) => self.render_film(f, window, cx),
                Shown::Nothing(why) => self.render_nothing(*why, cx),
            },
            (v, _) => match v.error() {
                Some(e) => states::error("preview-error", e, again, cx).into_any_element(),
                None if v.is_busy() => self.render_waiting(cx),
                None if self.object.is_some() => states::cancelled(again, cx).into_any_element(),
                None => div().into_any_element(),
            },
        };
        div()
            .id("preview")
            .test_support()
            // Named here, because the keyboard is on this and not on a part of it.
            .key_context(match self.load.get() {
                Some(Shown::Book(_)) => "Preview Pages",
                Some(Shown::Film(_)) => "Preview Playing",
                _ => "Preview",
            })
            .track_focus(&self.focus)
            .size_full()
            .overflow_hidden()
            .on_action(cx.listener(|this, _: &PlayOrPause, _, cx| this.play_or_pause(cx)))
            .on_action(cx.listener(|this, _: &EarlierPart, _, cx| this.jump(-5., cx)))
            .on_action(cx.listener(|this, _: &LaterPart, _, cx| this.jump(5., cx)))
            .on_action(cx.listener(|this, _: &PreviousPage, _, cx| this.turn(-1, cx)))
            .on_action(cx.listener(|this, _: &NextPage, _, cx| this.turn(1, cx)))
            .child(content)
    }
}
