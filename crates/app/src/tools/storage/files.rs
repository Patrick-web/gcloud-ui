//! The table of folders and files. It loads further pages while one scrolls.

use super::actions::*;
use super::catalog::{Catalog, api};
use super::columns::Columns;
use super::deeds::{DEEDS, Deed, Picked};
use super::reads::{self, Read};
use super::state::{By, Line, Memory, Rows, Spot, loading_all, picked};
use crate::load::{self, Load};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tick;
use crate::ui::table::table;
use crate::ui::text::{TEXT, ends, measure, middle};
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::format::{bytes, date_time, parse_time, relative};
use cloud_core::iam::file::table as csv_table;
use cloud_core::storage::kind::{Kind, kind};
use cloud_core::storage::place::{leaf, parent};
use cloud_core::storage::words;
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectionKey;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableEvent, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Div, Edges, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Role, SharedString,
    Stateful, Subscription, TestSupportExt as _, Window, canvas, div, px,
};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use time::OffsetDateTime;

pub enum FilesEvent {
    /// Another row is selected, or none.
    Picked,
    Do(Deed),
    /// The folder is loaded, or could not be.
    Loaded,
    ClearSearch,
    /// The file of an address is not there.
    Missing(String),
    /// The same search in the folders below as well.
    SearchDeeper,
    /// A column leads somewhere. True also selects the first entry there.
    Go(Spot, bool),
    /// A file was clicked in a column: it is shown on the right.
    Look,
}

enum Ask {
    Do(Deed, usize),
    /// Into the selection, or out of it.
    Tick(usize),
    More,
    Sort(By),
}

type Out = Rc<dyn Fn(Ask, &mut App)>;

struct Head {
    by: By,
    name: &'static str,
    /// In rems. The name takes what is left.
    width: f32,
}

const HEADS: [Head; 5] = [
    Head {
        by: By::Name,
        name: "Name",
        width: 16.,
    },
    Head {
        by: By::Size,
        name: "Size",
        width: 6.,
    },
    Head {
        by: By::Changed,
        name: "Changed",
        width: 11.,
    },
    Head {
        by: By::Type,
        name: "Type",
        width: 11.,
    },
    Head {
        by: By::Class,
        name: "Class",
        width: 7.,
    },
];

pub fn icon(k: Kind) -> IconName {
    match k {
        Kind::Image => IconName::Image,
        Kind::Json => IconName::FileBraces,
        Kind::Csv => IconName::FileSpreadsheet,
        Kind::Text | Kind::Pdf => IconName::FileText,
        Kind::Audio => IconName::FileMusic,
        Kind::Video => IconName::Film,
        Kind::Other => IconName::File,
    }
}

pub(super) struct Table {
    rows: Rows,
    deleted: bool,
    /// The bucket prevents public access.
    private: bool,
    chosen: HashMap<usize, f32>,
    /// The width of the table, in rems.
    room: f32,
    rem: Pixels,
    letters: HashMap<char, f32>,
    /// The next page is on its way, or failed: then it is not asked for by scrolling.
    waiting: bool,
    /// Kept in step with the table, which cannot be asked while it draws.
    selected: Vec<usize>,
    /// They were selected with the tick boxes, which then stay in sight, also for a single one.
    ticked: bool,
    out: Out,
}

/// The pointer is on a row: its tick box takes the place of the icon.
const ROW: &str = "file";

impl Table {
    /// The rows are selected to do something with them, and not only the place of the keyboard.
    fn is_several(&self) -> bool {
        self.selected.len() > 1 || (self.ticked && !self.selected.is_empty())
    }

    /// The icon, or the box to select the row with the mouse alone. All around it works too.
    fn render_tick(&self, row: usize, name: &str, icon: Icon) -> impl IntoElement + use<> {
        let selected = self.selected.contains(&row);
        let (around, out) = (self.out.clone(), self.out.clone());
        h_flex()
            .id(ui::id(format!("mark-{row}")))
            .test_support()
            .h_full()
            .flex_none()
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                around(Ask::Tick(row), cx)
            })
            .child(
                Tick::new(row, format!("Select {name}"), icon.small())
                    .group(ROW)
                    .selected(selected, self.is_several())
                    .on_click(move |_, cx| out(Ask::Tick(row), cx)),
            )
    }

    fn width(&self, col: usize) -> f32 {
        if let Some(w) = self.chosen.get(&col) {
            return *w;
        }
        // Files of many folders need the room to be told apart.
        let below = self.rows.shared().is_some();
        if col > 0 {
            return match (below, HEADS[col].by) {
                (true, By::Type) => 6.,
                (true, By::Class) => 5.,
                _ => HEADS[col].width,
            };
        }
        let others: f32 = (1..HEADS.len()).map(|c| self.width(c)).sum();
        (self.room - others - 0.8).max(if below { 24. } else { HEADS[0].width })
    }

    /// The name, cut in the middle where it does not fit: its end says the most. A file of a folder
    /// below is told apart by its folder, which gets a good part of the room. Of that, what all rows
    /// share goes first; where the folders part and where they end stays.
    fn fitted(&mut self, path: &str, cx: &App) -> (String, String) {
        let room = self.width(0) - 2.4;
        let mut one = measure(&cx.theme().font_family, TEXT, cx);
        let mut buffer = [0; 4];
        let letters = &mut self.letters;
        let mut wide = |c: char| *letters.entry(c).or_insert_with(|| one(c.encode_utf8(&mut buffer)));
        let folder = parent(path);
        if folder.is_empty() {
            return (middle(path, room, wide), String::new());
        }
        let mut width = |s: &str| s.chars().map(&mut wide).sum::<f32>();
        let (name, room) = (leaf(path), room - 0.6);
        let for_folder = (room - width(name)).max(room * 0.6);
        let for_name = room - width(folder).min(for_folder);
        let folder = match self.rows.shared().filter(|n| *n > 0 && width(folder) > for_folder) {
            Some(shared) => format!("…/{}", &folder[shared..]),
            None => folder.to_string(),
        };
        (
            middle(name, for_name, &mut wide),
            ends(&folder, for_folder, 0.33, &mut wide),
        )
    }

    fn cell(&self, row: usize, col: usize) -> (String, Option<String>) {
        let zone = ui::local_offset();
        let Some(line) = self.rows.line(row) else {
            return Default::default();
        };
        let name = self.rows.short(line.name()).to_string();
        match (line, HEADS[col].by) {
            (_, By::Name) => (name, None),
            (Line::Folder(_), _) => Default::default(),
            (Line::File(f), By::Size) => (
                bytes(f.object.size),
                Some(cloud_core::format::plural(f.object.size, "byte", "bytes")),
            ),
            (Line::File(f), By::Changed) => (date_time(f.when(), zone), exact(f.when())),
            (Line::File(f), By::Type) => (f.object.content_type.clone(), None),
            (Line::File(f), By::Class) => (words::class(&f.object.storage_class), None),
        }
    }

    fn picked(&self) -> Picked {
        let mut out = Picked {
            deleted: self.deleted,
            private: self.private,
            ..Picked::default()
        };
        for row in &self.selected {
            match self.rows.line(*row) {
                Some(Line::Folder(name)) => out.folders.push(name.to_string()),
                Some(Line::File(f)) => out.files.push(f.object.clone()),
                None => {}
            }
        }
        out
    }
}

/// To the second, and how long ago.
pub fn exact(when: &str) -> Option<String> {
    let t = parse_time(when)?.to_offset(ui::local_offset());
    let ago = relative(when, OffsetDateTime::now_utc());
    Some(format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}, {ago}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    ))
}

impl TableDelegate for Table {
    fn columns_count(&self, _: &App) -> usize {
        HEADS.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn row_key(&self, row: usize, _: &App) -> Option<SelectionKey> {
        self.rows.line(row).map(|l| l.key().into())
    }

    fn column(&self, col: usize, _: &App) -> Column {
        let head = &HEADS[col];
        Column::new(head.name, head.name)
            .width(self.rem * self.width(col))
            .min_width(self.rem * 4.)
            .paddings(Edges::all(px(0.)))
            .movable(false)
            .when(head.by == By::Size, Column::text_right)
            .sort(match self.rows.sort {
                Some((by, true)) if by == head.by => ColumnSort::Descending,
                Some((by, false)) if by == head.by => ColumnSort::Ascending,
                _ => ColumnSort::Default,
            })
    }

    fn perform_sort(&mut self, col: usize, _: ColumnSort, _: &mut Window, cx: &mut Context<TableState<Self>>) {
        (self.out)(Ask::Sort(HEADS[col].by), cx);
    }

    fn has_more(&self, _: &App) -> bool {
        !self.waiting && !self.rows.complete()
    }

    fn load_more_threshold(&self) -> usize {
        // Asked for early, so that one rarely sees the end.
        200
    }

    fn load_more(&mut self, _: &mut Window, cx: &mut Context<TableState<Self>>) {
        (self.out)(Ask::More, cx);
    }

    fn render_th(&mut self, col: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        let head = &HEADS[col];
        let (out, by) = (self.out.clone(), head.by);
        let name = match (self.deleted, by) {
            (true, By::Changed) => "Deleted",
            _ => head.name,
        };
        h_flex()
            .id(ui::id(format!("sort-{}", head.name)))
            .test_support()
            .aria_label(format!("Sort by {}", name.to_lowercase()))
            .size_full()
            .min_w_0()
            .px(space::SM)
            .when(by == By::Size, |h| h.justify_end())
            .cursor_pointer()
            .child(div().min_w_0().truncate().child(name))
            .on_click(move |_, _, cx| out(Ask::Sort(by), cx))
    }

    fn render_tr(&mut self, row: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> Stateful<Div> {
        div().id(("row", row)).group(ROW)
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (text, exact) = self.cell(row, col);
        let folder = matches!(self.rows.line(row), Some(Line::Folder(_)));
        let base = h_flex().id("cell").size_full().min_w_0().pr(space::SM);
        if col == 0 {
            let k = match self.rows.line(row) {
                Some(Line::File(f)) => icon(kind(&f.object.content_type, &f.object.name)),
                _ => IconName::Folder,
            };
            let muted = cx.theme().muted_foreground;
            let (name, below) = match folder {
                // Folders are always in this one.
                true => (self.fitted(text.trim_end_matches('/'), cx).0 + "/", String::new()),
                false => self.fitted(&text, cx),
            };
            let whole = format!("{below}{name}") == text;
            return base
                .child(self.render_tick(row, &text, Icon::new(k).text_color(muted)))
                .when(!whole, |c| c.tooltip(ui::tip(text)))
                .child(div().min_w_0().truncate().child(name))
                .when(!below.is_empty(), |c| {
                    c.child(div().flex_none().pl(space::SM).text_color(muted).child(below))
                })
                .into_any_element();
        }
        base.pl(space::SM)
            .when_some(exact, |c, exact| c.tooltip(ui::tip(exact)))
            .when(HEADS[col].by == By::Size, |c| c.justify_end())
            .when(col < 3, |c| c.font_features(ui::tabular()))
            .text_color(match col {
                1 => cx.theme().foreground,
                _ => cx.theme().muted_foreground,
            })
            .child(div().min_w_0().truncate().child(text))
            .into_any_element()
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        let (text, exact) = self.cell(row, col);
        Some(match exact {
            Some(exact) => format!("{text}, {exact}").into(),
            None => text.into(),
        })
    }

    fn row_label(&self, row: usize, _: &App) -> Option<SharedString> {
        let line = self.rows.line(row)?;
        Some(self.rows.short(line.name()).to_string().into())
    }

    fn cell_text(&self, row: usize, col: usize, _: &App) -> String {
        let (text, exact) = self.cell(row, col);
        exact.unwrap_or(text)
    }

    fn context_menu(
        &mut self,
        row: usize,
        menu: PopupMenu,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        // On a row outside the selection, the menu is about that row alone.
        if !self.selected.contains(&row) {
            self.selected = vec![row];
        }
        let picked = self.picked();
        let menu = match picked.len() {
            0 | 1 => menu,
            _ => menu
                .label(super::state::picked(
                    picked.folders.len(),
                    &picked.files.iter().collect::<Vec<_>>(),
                ))
                .separator(),
        };
        let mut first = true;
        DEEDS.iter().filter(|d| (d.fits)(&picked)).fold(menu, |menu, d| {
            let (out, deed) = (self.out.clone(), d.deed);
            let menu = if d.part && !first { menu.separator() } else { menu };
            first = false;
            menu.item(
                PopupMenuItem::new(d.label)
                    .icon(d.icon)
                    .when_some(deed.action(), PopupMenuItem::action)
                    .on_click(move |_, _, cx| out(Ask::Do(deed, row), cx)),
            )
        })
    }

    fn render_empty(&mut self, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        // The screen around it says why there is nothing.
        div()
    }
}

/// A folder that was left, to be shown at once when one comes back.
struct Left {
    spot: Spot,
    rows: Rows,
    at: OffsetDateTime,
    top: usize,
}

pub struct Files {
    pub(super) catalog: Entity<Catalog>,
    pub spot: Spot,
    load: Load<()>,
    more: Load<()>,
    /// The rows on screen belong to the search before this one.
    behind: bool,
    left: Vec<Left>,
    /// To be selected when they arrive.
    want: Vec<String>,
    /// The wanted file may be far down: then its name is searched.
    hunt: bool,
    /// The file of an address. It is told when it is not there.
    sought: Option<String>,
    /// The row to scroll back to.
    top: usize,
    /// Where the selected rows were before they were deleted or renamed.
    near: Option<usize>,
    sort_stopped: bool,
    pub(super) table: Entity<TableState<Table>>,
    pub(super) columns: Columns,
    /// To select the first row that arrives.
    first: bool,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<FilesEvent> for Files {}

impl Files {
    pub fn new(catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = cx.weak_entity();
        // Asked from inside the table, which is busy then.
        let out: Out = Rc::new(move |ask, cx: &mut App| {
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |this, cx| this.asked(ask, cx)).ok();
            });
        });
        let table = Table {
            rows: Rows::default(),
            deleted: false,
            private: false,
            chosen: HashMap::new(),
            room: 60.,
            rem: window.rem_size(),
            letters: HashMap::new(),
            waiting: false,
            selected: vec![],
            ticked: false,
            out,
        };
        let table = cx.new(|cx| {
            TableState::new(table, window, cx)
                .multiple(true)
                .col_selectable(false)
                .col_movable(false)
                .loop_selection(false)
        });
        Self {
            catalog,
            spot: Spot::default(),
            load: Load::default(),
            more: Load::default(),
            behind: false,
            left: vec![],
            want: vec![],
            hunt: false,
            sought: None,
            top: 0,
            near: None,
            sort_stopped: false,
            columns: Columns::default(),
            first: false,
            bounds: Rc::default(),
            _subscriptions: vec![
                cx.subscribe(&table, Self::on_table),
                cx.observe(&table, Self::on_selection),
            ],
            table,
        }
    }

    fn asked(&mut self, ask: Ask, cx: &mut Context<Self>) {
        match ask {
            Ask::More => self.load_more(cx),
            Ask::Tick(row) => self.tick(row, cx),
            Ask::Sort(by) => self.sort_by(by, cx),
            Ask::Do(deed, row) => {
                if !self.table.read(cx).is_row_selected(row, cx) {
                    self.table.update(cx, |t, cx| t.set_selected_rows([row], cx));
                    self.on_selection(self.table.clone(), cx);
                }
                cx.emit(FilesEvent::Do(deed));
            }
        }
    }

    fn on_table(&mut self, table: Entity<TableState<Table>>, event: &TableEvent, cx: &mut Context<Self>) {
        match event {
            TableEvent::DoubleClickedRow(_) => cx.emit(FilesEvent::Do(Deed::Open)),
            TableEvent::ColumnWidthsChanged(widths) => table.update(cx, |t, _| {
                let d = t.delegate_mut();
                for (i, w) in widths.iter().enumerate() {
                    let w = *w / d.rem;
                    if (w - d.width(i)).abs() > 0.05 {
                        d.chosen.insert(i, w);
                    }
                }
            }),
            _ => {}
        }
    }

    fn on_selection(&mut self, table: Entity<TableState<Table>>, cx: &mut Context<Self>) {
        let now = table.read(cx).selected_rows(cx);
        if table.read(cx).delegate().selected == now {
            return;
        }
        table.update(cx, |t, _| {
            let d = t.delegate_mut();
            (d.selected, d.ticked) = (now, false);
        });
        cx.emit(FilesEvent::Picked);
        self.load_levels(cx);
        cx.notify();
    }

    // What is shown

    pub fn rows<'a>(&self, cx: &'a App) -> &'a Rows {
        &self.table.read(cx).delegate().rows
    }

    /// The selected rows, in the order they were selected.
    pub(super) fn selected(&self, cx: &App) -> Vec<usize> {
        self.table.read(cx).delegate().selected.clone()
    }

    pub(super) fn select(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| t.set_selected_rows(rows, cx));
        self.on_selection(self.table.clone(), cx);
    }

    /// Columns or a list.
    pub fn set_columns(&mut self, on: bool, cx: &mut Context<Self>) {
        self.columns.on = on;
        // Columns are by name: a sort belongs to the list.
        if on && self.rows(cx).sort.is_some() {
            self.table.update(cx, |t, cx| {
                t.delegate_mut().rows.sort = None;
                t.delegate_mut().rows.arrange();
                t.refresh(cx);
            });
            self.on_selection(self.table.clone(), cx);
        }
        self.load_levels(cx);
        cx.notify();
    }

    pub fn first_next(&mut self) {
        self.first = true;
    }

    pub fn picked(&self, cx: &App) -> Picked {
        self.table.read(cx).delegate().picked()
    }

    /// What several selected rows are together, or a ticked one.
    pub fn several(&self, cx: &App) -> Option<String> {
        let d = self.table.read(cx).delegate();
        let p = d.is_several().then(|| d.picked())?;
        Some(format!(
            "{} selected",
            picked(p.folders.len(), &p.files.iter().collect::<Vec<_>>())
        ))
    }

    fn tick(&mut self, row: usize, cx: &mut Context<Self>) {
        let mut rows = self.table.read(cx).delegate().selected.clone();
        match rows.iter().position(|r| *r == row) {
            Some(at) => _ = rows.remove(at),
            None => rows.push(row),
        }
        self.table.update(cx, |t, cx| t.set_selected_rows(rows, cx));
        self.on_selection(self.table.clone(), cx);
        self.table.update(cx, |t, _| t.delegate_mut().ticked = true);
    }

    /// The keyboard comes from the search box: it starts at the first row, unless one is selected.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.table.read(cx).delegate().selected.is_empty() {
            self.table.update(cx, |t, cx| t.set_selected_rows([0], cx));
            self.on_selection(self.table.clone(), cx);
        }
        self.focus_handle(cx).focus(window, cx);
    }

    /// Nothing is selected any more. Says whether something was, to do something with.
    pub fn let_go(&mut self, cx: &mut Context<Self>) -> bool {
        let several = self.table.read(cx).delegate().is_several();
        if several {
            self.table.update(cx, |t, cx| t.clear_selection(cx));
            self.on_selection(self.table.clone(), cx);
        }
        several
    }

    pub fn has_data(&self, cx: &App) -> bool {
        !self.rows(cx).is_empty()
    }

    pub fn select_none(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| t.clear_selection(cx));
        self.on_selection(self.table.clone(), cx);
    }

    pub fn is_busy(&self) -> bool {
        self.load.value.is_busy() || self.more.value.is_busy()
    }

    /// The spot with what is selected now, to come back to.
    pub fn here(&self, cx: &App) -> Spot {
        let d = self.table.read(cx).delegate();
        let keys = d.selected.iter().filter_map(|r| d.rows.line(*r));
        Spot {
            selected: keys.map(|l| l.key().to_string()).take(100).collect(),
            ..self.spot.clone()
        }
    }

    /// Goes there. `hunt` looks for the wanted file by its name when it is not on the first page.
    pub fn show(&mut self, spot: Spot, hunt: bool, cx: &mut Context<Self>) {
        let same_place = spot.place == self.spot.place && spot.deleted == self.spot.deleted;
        self.keep_column(&spot, cx);
        self.keep_for_later(same_place, cx);
        self.more.cancel();
        self.more.value = Default::default();
        self.load.cancel();
        self.load.value = Default::default();
        self.sort_stopped = false;
        self.near = None;
        (self.want, self.hunt, self.top) = (spot.selected.clone(), hunt, 0);
        self.sought = spot.selected.first().cloned().filter(|_| hunt);
        self.spot = Spot {
            selected: vec![],
            ..spot
        };
        let sort = self.rows(cx).sort;
        let known = self.left.iter().position(|l| l.spot == self.spot);
        let deleted = self.spot.deleted;
        if let Some(i) = known {
            let left = self.left.remove(i);
            (self.top, self.behind) = (left.top, false);
            self.table.update(cx, |t, cx| {
                let d = t.delegate_mut();
                (d.rows, d.deleted) = (left.rows, deleted);
                if d.rows.sort != sort {
                    d.rows.sort = sort;
                    d.rows.arrange();
                }
                t.refresh(cx);
            });
            self.load.value.finish(Ok(()));
            self.load.at = left.at;
            self.select_wanted(false, cx);
        } else if same_place && self.has_data(cx) {
            // The rows before stay until the search has an answer.
            self.behind = true;
            self.load.value.finish(Ok(()));
        } else {
            self.behind = false;
            let base = self.spot.place.folder.clone();
            self.table.update(cx, |t, cx| {
                let d = t.delegate_mut();
                (d.rows, d.deleted, d.selected) = (Rows::new(&base, sort), deleted, vec![]);
                t.clear_selection(cx);
                t.refresh(cx);
            });
        }
        self.load_levels(cx);
        self.across_to_the_end();
        self.reload(cx);
    }

    /// `stays`: the rows are shown until others come.
    fn keep_for_later(&mut self, stays: bool, cx: &mut Context<Self>) {
        const PLACES: usize = 12;
        const ROWS: usize = 20_000;
        if self.behind || self.load.get().is_none() || self.rows(cx).len() > ROWS {
            return;
        }
        let left = self.table.update(cx, |t, _| Left {
            spot: self.spot.clone(),
            top: t.visible_range().rows().start,
            at: self.load.at,
            rows: match stays {
                true => t.delegate().rows.clone(),
                false => std::mem::take(&mut t.delegate_mut().rows),
            },
        });
        // The order stays when the rows go.
        let (sort, base) = (left.rows.sort, self.spot.place.folder.clone());
        if !stays {
            let table = &self.table;
            table.update(cx, |t, _| t.delegate_mut().rows = Rows::new(&base, sort));
        }
        self.left.retain(|l| l.spot != left.spot);
        self.left.push(left);
        if self.left.len() > PLACES {
            self.left.remove(0);
        }
    }

    /// Something changed in these folders: they are read again when one comes there.
    pub fn forget_others(&mut self) {
        self.left.clear();
        self.columns.levels.clear();
    }

    // Loading

    /// After files went or got other names: selects these, or else what is now where the old ones were.
    pub fn reload_near(&mut self, becomes: Vec<String>, cx: &mut Context<Self>) {
        (self.want, self.hunt) = (becomes, false);
        self.near = self.table.read(cx).delegate().selected.first().copied();
        self.reload(cx);
    }

    /// Reads again what is on screen, the columns beside it too.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.columns.levels.clear();
        self.reload(cx);
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.spot.place.bucket.is_empty() {
            return;
        }
        let catalog = self.catalog.read(cx);
        let (api, at) = (api(cx), catalog.at(&self.spot.place.bucket));
        let (spot, bucket) = (self.spot.clone(), catalog.bucket(&self.spot.place.bucket).cloned());
        let most = if self.behind { 1 } else { self.rows(cx).pages.max(1) };
        self.more.cancel();
        self.more.value = Default::default();
        self.set_waiting(true, cx);
        load::start_with(
            self,
            cx,
            |v| &mut v.load,
            async move {
                match spot.deleted {
                    true => reads::deleted(api, at, spot.listing(), bucket).await,
                    false => reads::pages(api, at, spot.listing(), None, most).await,
                }
            },
            |this, read, cx| this.arrived(read, cx),
        );
    }

    fn set_waiting(&mut self, waiting: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |t, _| t.delegate_mut().waiting = waiting);
    }

    fn note_payer(&self, read: &Read, cx: &mut Context<Self>) {
        if read.pays {
            let bucket = self.spot.place.bucket.clone();
            self.catalog.update(cx, |c, cx| {
                c.it_pays(&bucket);
                cx.notify();
            });
        }
    }

    fn arrived(&mut self, read: Read, cx: &mut Context<Self>) {
        self.note_payer(&read, cx);
        let (base, deleted) = (self.spot.place.folder.clone(), self.spot.deleted);
        self.behind = false;
        self.table.update(cx, |t, cx| {
            let d = t.delegate_mut();
            let mut rows = Rows::new(&base, d.rows.sort);
            rows.add(read.page, read.pages);
            rows.unsure = read.unsure;
            (d.rows, d.deleted, d.waiting) = (rows, deleted, false);
            t.refresh(cx);
        });
        self.on_selection(self.table.clone(), cx);
        self.select_wanted(true, cx);
        if std::mem::take(&mut self.first) && !self.rows(cx).is_empty() {
            self.select(vec![0], cx);
        }
        self.load_levels(cx);
        let near = self
            .near
            .take()
            .filter(|_| self.table.read(cx).delegate().selected.is_empty());
        if let (Some(near), Some(last)) = (near, self.rows(cx).len().checked_sub(1)) {
            self.table.update(cx, |t, cx| t.set_selected_rows([near.min(last)], cx));
            self.on_selection(self.table.clone(), cx);
        }
        self.load_for_sort(cx);
        cx.emit(FilesEvent::Loaded);
    }

    /// `newest`: these rows come from the server, not from the last visit.
    fn select_wanted(&mut self, newest: bool, cx: &mut Context<Self>) {
        let want = std::mem::take(&mut self.want);
        if want.is_empty() {
            if self.top > 0 {
                let top = std::mem::take(&mut self.top);
                self.table.update(cx, |t, cx| t.scroll_to_row(top, cx));
            }
            return;
        }
        let rows = self.rows(cx);
        // A folder is also meant without its last /.
        let find = |k: &String| rows.find(k).or_else(|| rows.find(&format!("{k}/")));
        let found: Vec<usize> = want.iter().filter_map(find).collect();
        match found.first() {
            Some(first) => {
                let first = *first;
                self.table.update(cx, |t, cx| {
                    t.set_selected_rows(found, cx);
                    t.scroll_to_row(first, cx);
                });
                self.on_selection(self.table.clone(), cx);
                (self.hunt, self.sought) = (false, None);
            }
            None if !newest => self.want = want,
            None if self.hunt && !self.spot.is_search() && !rows.complete() => {
                let name = rows.short(&want[0]).to_string();
                let spot = Spot {
                    search: name,
                    selected: want,
                    ..self.spot.clone()
                };
                let view = cx.weak_entity();
                cx.defer(move |cx| {
                    view.update(cx, |this, cx| {
                        let sought = this.sought.take();
                        this.show(spot, false, cx);
                        this.sought = sought;
                    })
                    .ok();
                });
            }
            None => {
                if let Some(name) = self.sought.take() {
                    cx.emit(FilesEvent::Missing(name));
                }
            }
        }
    }

    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        self.more_pages(1, cx);
    }

    fn more_pages(&mut self, most: usize, cx: &mut Context<Self>) {
        let Some(token) = self.rows(cx).next.clone() else {
            return;
        };
        if self.is_busy() || self.behind {
            return;
        }
        let (api, at) = (api(cx), self.catalog.read(cx).at(&self.spot.place.bucket));
        let listing = self.spot.listing();
        self.set_waiting(true, cx);
        load::start_with(
            self,
            cx,
            |v| &mut v.more,
            reads::pages(api, at, listing, Some(token), most),
            |this, read, cx| {
                this.table.update(cx, |t, cx| {
                    let d = t.delegate_mut();
                    d.rows.add(read.page, read.pages);
                    d.waiting = false;
                    t.refresh(cx);
                });
                this.on_selection(this.table.clone(), cx);
                if this.rows(cx).sort.is_some() && this.rows(cx).complete() {
                    this.show_selected(cx);
                }
                let view = cx.weak_entity();
                cx.defer(move |cx| {
                    view.update(cx, Self::load_for_sort).ok();
                });
            },
        );
    }

    /// Goes on until every name is here, as long as the order needs it.
    fn load_for_sort(&mut self, cx: &mut Context<Self>) {
        if self.rows(cx).wants_all() && !self.sort_stopped && self.more.value.error().is_none() {
            // In small steps, so that the count on screen moves.
            self.more_pages(5, cx);
        }
    }

    pub fn sort_by(&mut self, by: By, cx: &mut Context<Self>) {
        self.sort_stopped = false;
        self.table.update(cx, |t, cx| {
            let rows = &mut t.delegate_mut().rows;
            rows.sort = match rows.sort {
                Some((b, false)) if b == by => Some((by, true)),
                Some((b, true)) if b == by => None,
                _ => Some((by, false)),
            };
            rows.arrange();
            t.refresh(cx);
        });
        self.on_selection(self.table.clone(), cx);
        self.show_selected(cx);
        self.load_for_sort(cx);
        cx.notify();
    }

    /// After a new order, the old place in the list means nothing.
    fn show_selected(&mut self, cx: &mut Context<Self>) {
        let row = self.table.read(cx).delegate().selected.first().copied();
        self.table.update(cx, |t, cx| t.scroll_to_row(row.unwrap_or(0), cx));
    }

    fn sorting(&self, cx: &App) -> bool {
        self.rows(cx).wants_all() && self.more.value.is_busy()
    }

    /// Stops loading and keeps what is there. True when there was something to stop.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.is_busy() {
            return false;
        }
        if self.rows(cx).wants_all() {
            // Without the rest there is no order to show.
            self.sort_stopped = true;
            self.table.update(cx, |t, cx| {
                t.delegate_mut().rows.sort = None;
                t.delegate_mut().rows.arrange();
                t.refresh(cx);
            });
        }
        self.load.cancel();
        self.more.cancel();
        if self.behind {
            // These rows are not what the search box says.
            self.behind = false;
            self.load.value = Default::default();
            let base = self.spot.place.folder.clone();
            self.table.update(cx, |t, cx| {
                t.delegate_mut().rows = Rows::new(&base, None);
                t.refresh(cx);
            });
        }
        self.set_waiting(false, cx);
        cx.notify();
        true
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let all = 0..self.rows(cx).len();
        self.table.update(cx, |t, cx| t.set_selected_rows(all, cx));
        self.on_selection(self.table.clone(), cx);
    }

    /// Selects the file after this one, or before it, and leaves folders out.
    pub fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let d = self.table.read(cx).delegate();
        let (len, at) = (d.rows.len() as isize, d.selected.first().map_or(-1, |r| *r as isize));
        let mut to = at + by;
        while to >= 0 && to < len {
            if matches!(d.rows.line(to as usize), Some(Line::File(_))) {
                let to = to as usize;
                self.table.update(cx, |t, cx| {
                    t.set_selected_rows([to], cx);
                    t.scroll_to_row(to, cx);
                });
                self.on_selection(self.table.clone(), cx);
                return;
            }
            to += by;
        }
    }

    fn copy_rows(&self, cx: &mut Context<Self>) {
        let d = self.table.read(cx).delegate();
        let lines = d.selected.iter().map(|r| {
            (0..HEADS.len())
                .map(|c| match (c, d.rows.line(*r)) {
                    (0, Some(l)) => l.name().to_string(),
                    _ => d.cell_text(*r, c, cx),
                })
                .collect::<Vec<String>>()
        });
        let lines: Vec<Vec<String>> = lines.collect();
        if !lines.is_empty() {
            ui::copy("Rows", csv_table(&HEADS.map(|h| h.name), lines, None), cx);
        }
    }

    // Drawing

    fn failure(&self) -> Option<&CloudError> {
        self.load.value.error()
    }

    /// A search is on its way. One that failed is not, though the rows are still the ones from before.
    fn searching(&self) -> bool {
        self.behind && self.failure().is_none()
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let rows = self.rows(cx);
        let failed = self.more.value.error().cloned();
        let text = if self.sorting(cx) {
            loading_all(rows.len())
        } else if self.searching() {
            "Searching".to_string()
        } else if self.behind {
            "Not searched: these are the files from before".to_string()
        } else if let Some(e) = &failed {
            format!("The next files could not be loaded: {}", e.title())
        } else {
            rows.summary(&self.spot)
        };
        let stop = self.sorting(cx) || self.searching();
        h_flex()
            .h(height::row())
            .flex_none()
            .px(space::MD)
            .gap(space::MD)
            .border_t_1()
            .border_color(theme.border)
            .text_body()
            .text_color(if failed.is_some() {
                theme.danger
            } else {
                theme.muted_foreground
            })
            .child(
                div()
                    .id("files-loaded")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .min_w_0()
                    .truncate()
                    .child(text),
            )
            .when(self.more.value.is_busy() && !stop, |row| {
                row.child(gpui_kit::component::spinner::Spinner::new().xsmall())
            })
            .when(stop, |row| {
                row.child(gpui_kit::component::spinner::Spinner::new().xsmall()).child(
                    Button::new("stop-loading")
                        .xsmall()
                        .ghost()
                        .label("Stop")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cancel(cx);
                        })),
                )
            })
            .when(failed.is_some(), |row| {
                row.child(
                    Button::new("more-again")
                        .xsmall()
                        .outline()
                        .label("Try again")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.more.value = Default::default();
                            this.load_more(cx);
                        })),
                )
            })
    }

    /// In place of the table, when there are no rows.
    fn render_nothing(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.rows(cx).is_empty() {
            return None;
        }
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        if let Some(e) = self.failure() {
            return Some(states::error("files-error", e, retry, cx).into_any_element());
        }
        if self.load.value.is_busy() {
            let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                this.cancel(cx);
            });
            return Some(states::loading("Loading files", stop, window, cx).into_any_element());
        }
        if self.load.value.is_idle() {
            return Some(states::cancelled(retry, cx).into_any_element());
        }
        Some(match (self.spot.deleted, self.spot.is_search()) {
            (true, _) => states::empty(IconName::FolderOpen,
                "Nothing deleted here",
                "Files that were deleted and can still come back are listed here. A file that was replaced is not: select the new one and open its Versions.",
                cx,
            )
            .into_any_element(),
            (_, true) => {
                let text = match self.spot.deep {
                    true => "No name below this folder has this text in it. Upper and lower case count.",
                    false => "No name in this folder starts with this text. Upper and lower case count.",
                };
                let deep = self.spot.deep;
                states::empty(IconName::SearchX, "Nothing found", text, cx)
                    .child(
                        h_flex()
                            .gap(space::SM)
                            .when(!deep, |row| {
                                row.child(
                                    Button::new("search-deeper")
                                        .fitted()
                                        .outline()
                                        .label("Look in subfolders too")
                                        .on_click(cx.listener(|_, _, _, cx| cx.emit(FilesEvent::SearchDeeper))),
                                )
                            })
                            .child(
                                Button::new("clear-search")
                                    .fitted()
                                    .outline()
                                    .label("Clear the search")
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FilesEvent::ClearSearch))),
                            ),
                    )
                    .into_any_element()
            }
            _ => states::empty(IconName::FolderOpen,
                "This folder is empty",
                cloud_core::platform::on_mac("Drop files here to upload them, or press Cmd+U.", "Drop files here to upload them, or press Ctrl+U."),
                cx,
            )
            .into_any_element(),
        })
    }
}

impl Focusable for Files {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for Files {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rem = window.rem_size();
        let room = self.bounds.get().size.width / rem;
        let d = self.table.read(cx).delegate();
        let bucket = self.catalog.read(cx).bucket(&self.spot.place.bucket);
        let private = bucket.is_some_and(|b| b.iam_configuration.public_access_prevention == "enforced");
        if d.private != private || d.rem != rem || (room > 0. && (d.room - room).abs() > 0.05) {
            self.table.update(cx, |t, cx| {
                let d = t.delegate_mut();
                (d.rem, d.private) = (rem, private);
                if room > 0. {
                    d.room = room;
                }
                t.refresh(cx);
            });
        }
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        let stale = self
            .failure()
            .filter(|_| self.has_data(cx))
            .and_then(|e| states::stale_bar("files-stale", e, self.load.at, retry, cx));
        let nothing = self.render_nothing(window, cx);
        let (bounds, view) = (self.bounds.clone(), cx.entity_id());
        let whole = self.has_data(cx) || self.load.get().is_some();
        let focus = self.table.focus_handle(cx);
        v_flex()
            .id("files")
            .key_context(match self.in_columns() {
                true => "Files Columns",
                false => "Files",
            })
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.walk(1, false, cx)))
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.walk(-1, false, cx)))
            .on_action(cx.listener(|this, _: &ExtendDown, _, cx| this.walk(1, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendUp, _, cx| this.walk(-1, true, cx)))
            .on_action(cx.listener(|this, _: &StepIn, _, cx| this.step_in(cx)))
            .size_full()
            .min_w_0()
            .text_body()
            .on_action(cx.listener(|_, _: &OpenCursor, _, cx| cx.emit(FilesEvent::Do(Deed::Open))))
            .on_action(cx.listener(|this, _: &CopyCell, _, cx| this.copy_rows(cx)))
            .on_action(cx.listener(|this, _: &SelectLoaded, _, cx| this.select_all(cx)))
            .children(stale)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        canvas(
                            move |b, _, cx| {
                                if bounds.replace(b).size.width != b.size.width {
                                    cx.defer(move |cx| cx.notify(view));
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(match (self.in_columns(), nothing) {
                        (true, nothing) => div()
                            .size_full()
                            .track_focus(&focus)
                            .map(|place| states::dimmed(place, self.behind))
                            .child(self.render_columns(nothing, cx))
                            .into_any_element(),
                        (false, Some(n)) => div().size_full().track_focus(&focus).child(n).into_any_element(),
                        (false, None) => div()
                            .size_full()
                            .map(|place| states::dimmed(place, self.behind))
                            .child(table(&self.table, "Files", window, cx))
                            .into_any_element(),
                    }),
            )
            .when(whole, |col| col.child(self.render_foot(cx)))
    }
}

impl Memory {
    /// Where the app starts: the place it was closed at.
    pub fn start(&self) -> Option<Spot> {
        self.spot.clone().filter(|s| !s.place.bucket.is_empty())
    }
}
