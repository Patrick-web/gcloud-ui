//! The files as columns: every folder on the way here, side by side.

use super::catalog::api;
use super::deeds::Deed;
use super::files::{Files, FilesEvent, icon};
use super::reads;
use super::state::{Line, Rows, Spot};
use crate::load::{self, Load};
use crate::ui;
use crate::ui::columns::{Entry, Mark, column, item, taken};
use crate::ui::text::{TEXT, ends, measure};
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::storage::kind::kind;
use cloud_core::storage::place::Place;
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::table::TableDelegate as _;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Focusable as _, Modifiers, Pixels, Rems, ScrollHandle, Size, TestSupportExt as _,
    UniformListScrollHandle, Window, div, rems, uniform_list,
};
use std::collections::HashMap;

/// A folder that is not the one on screen: one on the way here, or the one under the cursor.
#[derive(Default)]
pub struct Level {
    pub rows: Rows,
    pub load: Load<()>,
    asked: bool,
    scroll: UniformListScrollHandle,
}

#[derive(Default)]
pub struct Columns {
    pub on: bool,
    pub levels: HashMap<String, Level>,
    /// The bucket the levels are of.
    pub bucket: String,
    /// The widths that were dragged.
    widths: HashMap<usize, f32>,
    pub scroll: UniformListScrollHandle,
    pub across: ScrollHandle,
    /// The room the columns had when they were last drawn.
    room: Size<Pixels>,
}

/// The folders on the way to `folder`, from the top of the bucket. `folder` itself is not one.
pub fn way(folder: &str) -> Vec<String> {
    let ends = folder.match_indices('/').map(|(i, _)| i + 1);
    let all = std::iter::once(0).chain(ends).map(|end| folder[..end].to_string());
    all.filter(|f| f != folder).collect()
}

/// What of a name a column has room for. Two names beside each other never look the same.
fn fitted(rows: &Rows, row: usize, room: f32, wide: &mut impl FnMut(&str) -> f32) -> (String, String) {
    let name_of = |row: usize| {
        rows.line(row)
            .map(|l| match rows.short(l.name()).trim_end_matches('/') {
                // A folder made by a name that starts with a slash.
                "" => "/".to_string(),
                short => short.to_string(),
            })
    };
    let name = name_of(row).unwrap_or_default();
    let near: Vec<String> = [row.checked_sub(1), Some(row + 1)]
        .into_iter()
        .flatten()
        .filter_map(name_of)
        .collect();
    let mut buffer = [0; 4];
    let mut letter = |c: char| wide(c.encode_utf8(&mut buffer));
    // The same cut for both, until it keeps a part in which they differ.
    for share in [0.5, 0.25, 0.75] {
        let shown = ends(&name, room, share, &mut letter);
        if near
            .iter()
            .all(|n| *n == name || ends(n, room, share, &mut letter) != shown)
        {
            return (name, shown);
        }
    }
    // They differ far inside: a little of the start, then from where they differ.
    let apart = |other: &String| {
        let both = name.char_indices().zip(other.chars());
        both.take_while(|((_, a), b)| a == b)
            .last()
            .map_or(0, |((i, a), _)| i + a.len_utf8())
    };
    let from = near.iter().filter(|n| **n != name).map(apart).max().unwrap_or(0);
    let start: String = name.chars().take(5).collect();
    let used: f32 = start.chars().chain(['…']).map(&mut letter).sum();
    let rest = ends(&name[from..], room - used, 1., &mut letter);
    let shown = format!("{start}…{rest}");
    (name, shown)
}

impl Files {
    /// Columns are for looking around. A search and what was deleted are lists.
    pub fn in_columns(&self) -> bool {
        self.columns.on && !self.spot.is_search() && !self.spot.deleted
    }

    /// The folder whose content stands after the one on screen: the one under the cursor.
    fn peeked(&self, cx: &Context<Self>) -> Option<String> {
        let selected = self.selected(cx);
        match selected[..] {
            [row] => match self.rows(cx).line(row) {
                Some(Line::Folder(name)) => Some(name.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Shows the last column, which is where one is.
    pub fn across_to_the_end(&self) {
        self.columns.across.scroll_to_item(way(&self.spot.place.folder).len());
    }

    /// With other room for the columns, the place one is at is scrolled back into view.
    fn made_room(&mut self, room: Size<Pixels>, cx: &mut Context<Self>) {
        if self.columns.room == room {
            return;
        }
        self.columns.room = room;
        self.across_to_the_end();
        if let Some(row) = self.selected(cx).first() {
            let nearest = gpui_kit::ScrollStrategy::Nearest;
            self.columns.scroll.scroll_to_item(*row, nearest);
        }
        cx.notify();
    }

    /// Loads the folders that are shown beside this one and are not there yet.
    pub fn load_levels(&mut self, cx: &mut Context<Self>) {
        if self.columns.bucket != self.spot.place.bucket {
            self.columns.levels.clear();
            self.columns.bucket = self.spot.place.bucket.clone();
        }
        if !self.in_columns() || self.spot.place.bucket.is_empty() {
            return;
        }
        let mut wanted = way(&self.spot.place.folder);
        wanted.extend(self.peeked(cx));
        for folder in wanted {
            let level = self.columns.levels.entry(folder.clone()).or_default();
            if level.asked {
                continue;
            }
            level.asked = true;
            let (api, at) = (api(cx), self.catalog.read(cx).at(&self.spot.place.bucket));
            let spot = Spot::at(Place::new(&self.spot.place.bucket, &folder));
            let key = folder.clone();
            load::start_with(
                self,
                cx,
                move |v: &mut Files| &mut v.columns.levels.entry(key.clone()).or_default().load,
                reads::pages(api, at, spot.listing(), None, 1),
                move |this, read, cx| {
                    let level = this.columns.levels.entry(folder.clone()).or_default();
                    let mut rows = Rows::new(&folder, None);
                    rows.add(read.page, read.pages);
                    level.rows = rows;
                    cx.notify();
                },
            );
        }
    }

    /// Keeps the rows of the folder on screen for its column, when one goes further in.
    pub fn keep_column(&mut self, to: &Spot, cx: &mut Context<Self>) {
        let here = &self.spot.place;
        if !self.in_columns() || to.place.bucket != here.bucket || !way(&to.place.folder).contains(&here.folder) {
            return;
        }
        let folder = here.folder.clone();
        let rows = self.rows(cx).clone();
        let level = self.columns.levels.entry(folder).or_default();
        (level.rows, level.asked) = (rows, true);
    }

    /// A click on an entry of the folder on screen.
    fn pick(&mut self, row: usize, held: Modifiers, cx: &mut Context<Self>) {
        let mut selected = self.selected(cx);
        if held.shift && !selected.is_empty() {
            let from = selected[0];
            selected = vec![from];
            selected.extend((from.min(row)..=from.max(row)).filter(|r| *r != from));
            return self.select(selected, cx);
        }
        if held.secondary(cx) {
            match selected.iter().position(|r| *r == row) {
                Some(i) => drop(selected.remove(i)),
                None => selected.push(row),
            }
            return self.select(selected, cx);
        }
        match self.rows(cx).line(row) {
            Some(Line::Folder(name)) => {
                let spot = Spot::at(Place::new(&self.spot.place.bucket, name.as_ref()));
                cx.emit(FilesEvent::Go(spot, false));
            }
            Some(Line::File(_)) => {
                self.select(vec![row], cx);
                cx.emit(FilesEvent::Look);
            }
            None => {}
        }
    }

    /// Up or down in the column of this folder.
    pub fn walk(&mut self, by: isize, extend: bool, cx: &mut Context<Self>) {
        let len = self.rows(cx).len() as isize;
        if len == 0 {
            return;
        }
        let mut selected = self.selected(cx);
        let to = match selected.last() {
            Some(at) => (*at as isize + by).clamp(0, len - 1) as usize,
            None => 0,
        };
        match extend {
            true => {
                selected.retain(|r| *r != to);
                selected.push(to);
            }
            false => selected = vec![to],
        }
        self.columns
            .scroll
            .scroll_to_item(to, gpui_kit::ScrollStrategy::Nearest);
        self.select(selected, cx);
    }

    /// Right: into the folder under the cursor, onto its first entry.
    pub fn step_in(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.peeked(cx) {
            let spot = Spot::at(Place::new(&self.spot.place.bucket, &folder));
            cx.emit(FilesEvent::Go(spot, true));
        }
    }

    /// The folders that stand side by side, from the top of the bucket.
    fn shown_folders(&self, cx: &Context<Self>) -> Vec<String> {
        let folder = self.spot.place.folder.clone();
        let mut folders = way(&folder);
        folders.push(folder);
        folders.extend(self.peeked(cx));
        folders
    }

    fn column_width(&self, level: usize) -> Rems {
        self.columns.widths.get(&level).map_or(width::FIELD, |w| rems(*w))
    }

    /// How wide all the columns are together.
    pub fn columns_width(&self, cx: &Context<Self>) -> Rems {
        taken((0..self.shown_folders(cx).len()).map(|level| self.column_width(level)))
    }

    pub fn render_columns(&mut self, nothing: Option<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let here = way(&self.spot.place.folder).len();
        let folders = self.shown_folders(cx);
        let mut across = h_flex()
            .id("columns")
            .size_full()
            .items_start()
            .overflow_x_scroll()
            .track_scroll(&self.columns.across);
        let mut nothing = nothing;
        for (level, name) in folders.iter().enumerate() {
            let wide = self.column_width(level);
            let content = match nothing.take_if(|_| level == here) {
                Some(n) => div().size_full().child(n).into_any_element(),
                None => {
                    let next = folders.get(level + 1).cloned();
                    let shown = Column {
                        level,
                        folder: name.clone(),
                        here: level == here,
                        next,
                        wide,
                    };
                    self.render_level(shown, cx)
                }
            };
            let view = cx.weak_entity();
            let resize = move |w: f32, _: &mut Window, cx: &mut gpui_kit::App| {
                view.update(cx, |this, cx| {
                    this.columns.widths.insert(level, w);
                    cx.notify();
                })
                .ok();
            };
            across = across.child(column(level, wide, content, resize, cx));
        }
        let view = cx.weak_entity();
        let measured = gpui_kit::canvas(
            move |bounds, window, cx| {
                window.defer(cx, move |_, cx| {
                    view.update(cx, |this, cx| this.made_room(bounds.size, cx)).ok();
                })
            },
            |_, _, _, _| {},
        );
        div()
            .relative()
            .size_full()
            .child(across.test_support())
            .child(measured.absolute().top_0().left_0().size_full())
            .into_any_element()
    }

    fn render_level(&mut self, column: Column, cx: &mut Context<Self>) -> AnyElement {
        let note = |text: &'static str| {
            let muted = cx.theme().muted_foreground;
            div().px(space::SM).text_body().text_color(muted).child(text)
        };
        let (count, scroll) = match column.here {
            true => (self.rows(cx).len(), self.columns.scroll.clone()),
            false => {
                let Some(level) = self.columns.levels.get(&column.folder) else {
                    return note("Loading").into_any_element();
                };
                let count = level.rows.len() + usize::from(!level.rows.complete());
                if count == 0 {
                    return match (level.load.value.error(), level.load.get()) {
                        (Some(_), _) => note("Could not be loaded"),
                        (None, Some(_)) => note("Nothing here"),
                        (None, None) => note("Loading"),
                    }
                    .into_any_element();
                }
                (count, level.scroll.clone())
            }
        };
        let count = count + usize::from(column.here && !self.rows(cx).complete());
        let id = ui::id(format!("column-list-{}", column.level));
        uniform_list(
            id,
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                range
                    .map(|row| this.render_entry(&column, row, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&scroll)
        .size_full()
        .into_any_element()
    }

    fn render_entry(&mut self, at: &Column, row: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected(cx);
        let rows = match at.here {
            true => self.rows(cx),
            false => match self.columns.levels.get(&at.folder) {
                Some(level) => &level.rows,
                None => return div().into_any_element(),
            },
        };
        let level = at.level;
        let id = |name: &str| ui::id(format!("col-{level}-{name}"));
        let Some(line) = rows.line(row) else {
            // The last row of a folder with more than one page.
            let folder = at.folder.clone();
            let here = at.here;
            let more = Entry {
                icon: IconName::Ellipsis,
                name: "Load more".into(),
                shown: "Load more".into(),
                opens: false,
                under: None,
            };
            return item(id("more"), more, Mark::None, cx)
                .test_support()
                .on_click(cx.listener(move |this, _, _, cx| match here {
                    true => this.load_more(cx),
                    false => {
                        let spot = Spot::at(Place::new(&this.spot.place.bucket, &folder));
                        cx.emit(FilesEvent::Go(spot, false));
                    }
                }))
                .into_any_element();
        };
        let (key, full) = (line.key().to_string(), line.name().to_string());
        let (opens, glyph) = match &line {
            Line::Folder(_) => (true, IconName::Folder),
            Line::File(f) => (false, icon(kind(&f.object.content_type, &f.object.name))),
        };
        let way = at.next.as_deref() == Some(full.as_str());
        let mark = match (at.here && selected.contains(&row), way) {
            (true, _) => Mark::Chosen,
            (false, true) => Mark::Way,
            _ => Mark::None,
        };
        // The icon, the chevron and the room around them take the rest.
        let room = at.wide.0 - 4.5;
        let mut wide = measure(&cx.theme().font_family, TEXT, cx);
        let (name, shown) = fitted(rows, row, room, &mut wide);
        drop(wide);
        let said = id(&name);
        let entry = Entry {
            icon: glyph,
            name: name.into(),
            shown,
            opens,
            under: None,
        };
        let entry = item(said, entry, mark, cx).test_support();
        if !at.here {
            let folder = at.folder.clone();
            return entry
                .on_click(cx.listener(move |this, _, _, cx| {
                    let bucket = this.spot.place.bucket.clone();
                    match opens {
                        true => cx.emit(FilesEvent::Go(Spot::at(Place::new(&bucket, &full)), false)),
                        false => {
                            let spot = Spot {
                                selected: vec![key.clone()],
                                ..Spot::at(Place::new(&bucket, &folder))
                            };
                            cx.emit(FilesEvent::Go(spot, false));
                            cx.emit(FilesEvent::Look);
                        }
                    }
                }))
                .into_any_element();
        }
        let table = self.table.clone();
        entry
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.focus_handle(cx).focus(window, cx);
                match e.click_count() {
                    2 if !opens => cx.emit(FilesEvent::Do(Deed::Open)),
                    _ => this.pick(row, e.modifiers(), cx),
                }
            }))
            .context_menu(move |menu, window, cx| {
                table.update(cx, |t, cx| t.delegate_mut().context_menu(row, menu, window, cx))
            })
            .into_any_element()
    }
}

/// Which column is drawn.
#[derive(Clone)]
struct Column {
    level: usize,
    folder: String,
    /// The folder on screen: its rows are those of the list.
    here: bool,
    /// The folder of the column after this one, when it is in this one.
    next: Option<String>,
    wide: Rems,
}
