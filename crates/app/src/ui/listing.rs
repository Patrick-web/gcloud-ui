//! A table of things that are already here, such as columns or backups: sorted, resized and copied from.

use super::actions::{CopyCell, CursorDown, CursorUp, OpenCursor};
use super::columns::{self, Mark, Under, taken};
use super::table::table_of;
use super::text::{CODE, TEXT, measure};
use crate::ui;
use crate::ui::controls::Tone;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use cloud_core::format::{ago, at_time, parse_time};
use cloud_core::iam::file::table;
use gpui_kit::assets::IconName;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem, ShowContextMenu};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableEvent, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Context, DismissEvent, Edges, Empty, Entity, EventEmitter, FocusHandle, Focusable,
    MouseButton, Pixels, Rems, Role, ScrollHandle, ScrollStrategy, SharedString, Subscription, TestSupportExt as _,
    UniformListScrollHandle, Window, canvas, div, px, rems, uniform_list,
};
use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use time::{OffsetDateTime, UtcOffset};

/// What a cell is sorted by. Nothing stays last, whichever way it goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Text(String),
    Number(f64),
    Nothing,
}

#[derive(Debug, Clone)]
pub struct Item {
    text: SharedString,
    /// The whole of what `text` says roughly.
    exact: Option<SharedString>,
    order: Order,
    code: bool,
    icon: Option<IconName>,
    pub(crate) tone: Option<Tone>,
    opens: bool,
    /// What stands after the text and is never cut, such as how much more there is.
    tail: Option<SharedString>,
    /// A second, quiet line under the text.
    below: Option<SharedString>,
    /// What a column calls its line, where the word alone says too little without the head of a table.
    named: Option<SharedString>,
}

impl Item {
    /// The words of the cell.
    pub fn words(&self) -> &str {
        &self.text
    }

    pub fn text(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            order: match text.is_empty() {
                true => Order::Nothing,
                false => Order::Text(text.to_lowercase()),
            },
            text,
            exact: None,
            code: false,
            icon: None,
            tone: None,
            opens: false,
            tail: None,
            below: None,
            named: None,
        }
    }

    /// A value that nobody knows: a dash, which sorts last either way. It is not a zero.
    pub fn unknown() -> Self {
        Self {
            order: Order::Nothing,
            tone: Some(Tone::Quiet),
            ..Self::text("—")
        }
    }

    /// A few quiet words after the text, which stay when the text is cut.
    pub fn tail(mut self, tail: impl Into<SharedString>) -> Self {
        self.tail = Some(tail.into());
        self
    }

    /// A quiet line under the text, such as what a name is for. The list needs rows of two lines.
    pub fn below(mut self, below: impl Into<SharedString>) -> Self {
        let below = below.into();
        self.below = (!below.is_empty()).then_some(below);
        self
    }

    pub fn code(text: impl Into<SharedString>) -> Self {
        Self {
            code: true,
            ..Self::text(text)
        }
    }

    /// Shown as `text`, sorted as a number.
    pub fn number(n: f64, text: impl Into<SharedString>) -> Self {
        Self {
            order: Order::Number(n),
            ..Self::text(text)
        }
    }

    /// "3 hours ago", with the exact time behind it, sorted by time.
    pub fn moment(rfc3339: &str, now: OffsetDateTime, zone: UtcOffset) -> Self {
        match parse_time(rfc3339) {
            Some(t) => Self::at(t, now, zone),
            None => Self::text(""),
        }
    }

    /// The same, of a moment that is already read.
    pub fn at(t: OffsetDateTime, now: OffsetDateTime, zone: UtcOffset) -> Self {
        Self::number(t.unix_timestamp() as f64, ago(t, now)).exact(at_time(t, zone))
    }

    /// Sorted by this number, such as the time that the words tell.
    pub fn ordered(mut self, by: f64) -> Self {
        self.order = Order::Number(by);
        self
    }

    /// One line for where there are no columns: its tail, or else `other`, follows the text.
    pub fn and_then_said(mut self, other: &str) -> Self {
        let more = self.tail.take().unwrap_or_else(|| other.to_string().into());
        if !more.is_empty() {
            self.text = format!("{}, {more}", self.text).into();
        }
        self
    }

    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.named = Some(name.into());
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shown when pointed at, and what is copied.
    pub fn exact(mut self, exact: impl Into<SharedString>) -> Self {
        self.exact = Some(exact.into());
        self
    }

    /// Adds a sentence to what is shown when pointed at.
    pub fn also(mut self, more: String) -> Self {
        self.exact = Some(match self.exact {
            Some(exact) => format!("{}. {more}", exact.trim_end_matches('.')).into(),
            None => more.into(),
        });
        self
    }

    /// Says that something went wrong.
    pub fn is_failure(&self) -> bool {
        self.tone == Some(Tone::Danger)
    }

    pub fn copied(&self) -> &SharedString {
        self.exact.as_ref().unwrap_or(&self.text)
    }

    #[cfg(test)]
    pub fn stands_out(&self) -> bool {
        self.tone == Some(Tone::Danger)
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// A click on it goes somewhere.
    pub fn opens(mut self) -> Self {
        self.opens = true;
        self
    }
}

/// Something that can be done with a row.
#[derive(Debug, Clone)]
pub struct Act {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: IconName,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub items: Vec<Item>,
    pub acts: Vec<Act>,
}

impl Row {
    /// One of its texts has the search in it.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.to_lowercase();
        self.items
            .iter()
            .any(|i| i.text.to_lowercase().contains(&query) || i.copied().to_lowercase().contains(&query))
    }
}

pub struct Head {
    /// Most are written in the code; some are chosen while the app runs.
    pub name: SharedString,
    pub number: bool,
    /// How much of a tight list it keeps, beside the others. What the list is about keeps more.
    pub share: f32,
    /// It also takes the room that the others leave over: for text that is often cut.
    pub rest: bool,
    /// What its cells hold is never saved: a copy of one, or of a whole row, is not kept in Copies.
    pub private: bool,
}

pub fn heads(names: &[&'static str]) -> Vec<Head> {
    let head = |name: &&'static str| Head {
        name: (*name).into(),
        number: false,
        share: 1.,
        rest: false,
        private: false,
    };
    names.iter().map(head).collect()
}

/// The heads of a list that is about its first column.
pub fn heads_led(names: &[&'static str]) -> Vec<Head> {
    let mut all = heads(names);
    if let Some(first) = all.first_mut() {
        first.share = MAIN;
    }
    all
}

pub enum ListingEvent {
    /// The row was followed to where it leads.
    Open {
        row: String,
    },
    /// The pointer was pressed on the row, anywhere in it.
    Clicked {
        row: String,
    },
    Act {
        row: String,
        act: &'static str,
    },
    /// The box of a line was clicked, in a list whose lines can be ticked.
    Tick {
        row: String,
    },
    /// These lines are looked at: they are on screen, or the order depends on all of them.
    Seen {
        rows: Vec<String>,
    },
    /// The keyboard is on this line, between these heights on the screen.
    Moved {
        top: Pixels,
        bottom: Pixels,
    },
}

type Out = Rc<dyn Fn(ListingEvent, &mut App)>;

/// So many lines of a long text show in a row that wraps.
const WRAPPED: usize = 3;

struct Things {
    name: &'static str,
    heads: Vec<Head>,
    rows: Vec<Row>,
    /// The order they came in, to go back to.
    came: Vec<String>,
    sort: Option<(usize, bool)>,
    /// As wide as their text needs.
    fitting: Vec<f32>,
    /// The same, made to fit in the room there is.
    shown: Vec<f32>,
    room: f32,
    chosen: HashMap<usize, f32>,
    rem: Pixels,
    /// How high a row is.
    line: Rems,
    /// A long text goes on in its row, for up to `WRAPPED` lines.
    wrap: bool,
    /// Words that are marked wherever they stand.
    marks: Vec<SharedString>,
    /// The ticked lines, where lines have boxes.
    ticks: Option<HashSet<String>>,
    /// The column under the last right click.
    pointed: Option<usize>,
    out: Out,
    /// Where most lines say nothing: such a column gives way first.
    bare: Vec<bool>,
    /// Following a row shows more about it beside the list.
    details: bool,
}

fn compare(a: &Order, b: &Order, descending: bool) -> Ordering {
    let order = match (a, b) {
        (Order::Nothing, Order::Nothing) => return Ordering::Equal,
        (Order::Nothing, _) => return Ordering::Greater,
        (_, Order::Nothing) => return Ordering::Less,
        (Order::Number(a), Order::Number(b)) => a.total_cmp(b),
        (Order::Text(a), Order::Text(b)) => a.cmp(b),
        (Order::Number(_), Order::Text(_)) => Ordering::Less,
        (Order::Text(_), Order::Number(_)) => Ordering::Greater,
    };
    if descending { order.reverse() } else { order }
}

/// A column that gives room to the others keeps at least this much.
const LEAST: f32 = 10.;

/// The same beside a main column, which needs the room more.
const LEAST_BESIDE: f32 = 8.;

/// Numbers are drawn with digits of one width, and measuring does not know that: "1" would count
/// as narrow. So each digit is measured as a wide one.
fn evened(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

/// The width of a cut text in a list that scrolls sideways.
const READABLE: f32 = 20.;

/// The main column keeps so much more than the others.
const MAIN: f32 = 2.2;

/// The widest that a column gets by itself.
const MOST: f32 = 30.;

/// A single column fills the list. Otherwise takes room from the widest columns until all of them
/// are in sight. Below their least width the table scrolls sideways instead.
fn squeeze(widths: &[f32], shares: &[f32], room: f32) -> Vec<f32> {
    // One alone has nobody to share with, and a line beside it would divide nothing.
    if let [one] = widths {
        return vec![room.max(LEAST.min(*one))];
    }
    let narrower = |most: f32| widths.iter().zip(shares).map(move |(w, share)| w.min(most * share));
    let least = if shares.iter().any(|s| *s > 1.) {
        LEAST_BESIDE
    } else {
        LEAST
    };
    let (mut low, mut high) = (least, widths.iter().copied().fold(LEAST, f32::max));
    if widths.iter().sum::<f32>() <= room {
        return widths.to_vec();
    }
    for _ in 0..16 {
        let middle = (low + high) / 2.;
        match narrower(middle).sum::<f32>() > room {
            true => high = middle,
            false => low = middle,
        }
    }
    narrower(low).collect()
}

impl Things {
    /// What following a row does, in words.
    fn follow(&self, text: &str, details: String) -> String {
        match self.details {
            true => details,
            false => format!("Open {text}"),
        }
    }

    fn arrange(&mut self) {
        let place: HashMap<&String, usize> = self.came.iter().enumerate().map(|(i, id)| (id, i)).collect();
        self.rows.sort_by(|a, b| {
            let first = place.get(&a.id).cmp(&place.get(&b.id));
            match self.sort {
                Some((c, descending)) => compare(&a.items[c].order, &b.items[c].order, descending).then(first),
                None => first,
            }
        });
    }

    fn seen(&self, rows: Range<usize>, cx: &mut App) {
        let rows: Vec<String> = self
            .rows
            .get(rows)
            .unwrap_or_default()
            .iter()
            .map(|r| r.id.clone())
            .collect();
        if !rows.is_empty() {
            (self.out)(ListingEvent::Seen { rows }, cx);
        }
    }

    fn fit(&mut self, cx: &App) {
        let theme = cx.theme();
        let mut plain = measure(&theme.font_family, TEXT, cx);
        let mut code = measure(&theme.mono_font_family, CODE, cx);
        self.fitting = (0..self.heads.len())
            .map(|c| {
                let name = plain(&self.heads[c].name) + 2.75;
                // Never narrower than before: a search would else move the columns while one types.
                let least = name.max(self.fitting.get(c).copied().unwrap_or_default());
                let number = self.heads[c].number;
                let widest = self.telling(c).map(|i| {
                    let text = if i.code {
                        code(&i.text)
                    } else if number {
                        plain(&evened(&i.text))
                    } else {
                        plain(&i.text)
                    };
                    // What stands after the text needs its room too, and the gap before it.
                    let tail = i.tail.as_ref().map_or(0., |t| plain(t) + 0.5);
                    let under = i.below.as_ref().map_or(0., |t| plain(t));
                    f32::max(text + tail, under) + 1.4 + if i.icon.is_some() { 1.25 } else { 0. }
                });
                let most = MOST * self.heads[c].share;
                widest.fold(least, f32::max).clamp(4., most)
            })
            .collect();
        let bare = |c: usize| {
            let said = self.rows.iter().filter(|r| !r.items[c].text.is_empty()).count();
            said * 5 < self.rows.len()
        };
        // Only a main column asks for it.
        self.bare = match self.heads.iter().any(|h| h.share > 1.) {
            true => (0..self.heads.len()).map(bare).collect(),
            false => vec![],
        };
        self.share();
    }

    /// The cells that say how wide a column has to be: the first ones, and wherever they are, those
    /// with about the most letters. Measuring all of a long list would take too long.
    fn telling(&self, col: usize) -> impl Iterator<Item = &Item> {
        let cells = || self.rows.iter().map(move |r| &r.items[col]);
        let most = cells().map(|i| i.text.len()).max().unwrap_or_default();
        let long = cells().skip(200).filter(move |i| i.text.len() * 5 >= most * 4);
        cells().take(200).chain(long.take(100))
    }

    fn share(&mut self) {
        let shares: Vec<f32> = self.heads.iter().map(|h| h.share).collect();
        let mut widths = self.fitting.clone();
        if !self.bare.is_empty() && widths.iter().sum::<f32>() > self.room {
            let bare = widths.iter_mut().zip(&self.bare).filter(|(_, bare)| **bare);
            bare.for_each(|(width, _)| *width = width.min(LEAST_BESIDE));
        }
        self.shown = squeeze(&widths, &shares, self.room);
        // The text that is cut most often takes what is left, and is cut before the others go out of sight.
        if let Some(rest) = self.heads.iter().position(|h| h.rest) {
            let left = self.room - (self.shown.iter().sum::<f32>() - self.shown[rest]);
            // With too little left the list scrolls sideways anyway, so the text stays readable.
            self.shown[rest] = if left >= LEAST_BESIDE {
                left
            } else {
                self.shown[rest].min(READABLE)
            };
        }
    }

    /// What a cell says when it is pointed at: what is exact, and its text when that is cut.
    fn told(&self, row: usize, col: usize, cx: &App) -> Option<SharedString> {
        let item = self.rows.get(row)?.items.get(col)?;
        let width = self.chosen.get(&col).or(self.shown.get(col)).copied()?;
        let theme = cx.theme();
        let (family, size) = match item.code {
            true => (&theme.mono_font_family, CODE),
            false => (&theme.font_family, TEXT),
        };
        let mut wide = measure(family, size, cx);
        let mut buffer = [0; 4];
        let text: f32 = item.text.chars().map(|c| wide(c.encode_utf8(&mut buffer))).sum();
        // The space on both sides, and the icon.
        let tail = item
            .tail
            .as_ref()
            .map(|t| measure(&theme.font_family, TEXT, cx)(t) + 0.5);
        let room = width - 1. - if item.icon.is_some() { 1.25 } else { 0. };
        let under = item
            .below
            .as_ref()
            .is_some_and(|t| measure(&theme.font_family, TEXT, cx)(t) > room);
        if under {
            let below = item.below.as_deref().unwrap_or_default();
            let first = item.exact.as_ref().unwrap_or(&item.text);
            return Some(format!("{first}. {below}").into());
        }
        match (&item.exact, text > room - tail.unwrap_or_default()) {
            (Some(exact), true) if !exact.contains(item.text.as_ref()) => {
                Some(format!("{}, {exact}", item.text).into())
            }
            (Some(exact), _) => Some(exact.clone()),
            (None, true) => Some(item.text.clone()),
            (None, false) => None,
        }
    }

    /// A column whose values are not to be kept, if there is one.
    fn secret_head(&self) -> String {
        let secret = |h: &&Head| cloud_core::copies::is_secret_name(&h.name);
        self.heads
            .iter()
            .find(secret)
            .map(|h| h.name.to_string())
            .unwrap_or_default()
    }

    fn private_head(&self) -> bool {
        self.heads.iter().any(|h| h.private)
    }

    fn line(&self, row: usize) -> String {
        // One column is one value, which is pasted as it is.
        if let [only] = &self.rows[row].items[..] {
            return only.copied().to_string();
        }
        let names: Vec<&str> = self.heads.iter().map(|h| h.name.as_ref()).collect();
        let texts: Vec<String> = (self.rows[row].items.iter()).map(|i| i.copied().to_string()).collect();
        table(&names, [texts], None)
    }
}

/// Copies a cell or a row: kept in Copies unless its column is private or its name says that it is secret.
fn copy_cell(what: impl Into<String>, field: &str, text: String, private: bool, cx: &mut App) {
    match private {
        true => ui::copy_private(text, cx),
        false => ui::copy_field(what, field, text, cx),
    }
}

/// The second line of a cell.
fn under(row: usize, col: usize, text: SharedString, marks: &[SharedString], cx: &App) -> AnyElement {
    div()
        .id(ui::id(format!("below-{row}-{col}")))
        .test_support()
        .role(Role::Label)
        .aria_label(text.clone())
        .min_w_0()
        .truncate()
        .text_color(roles(cx).quiet)
        .child(ui::text::marked(format!("mark-below-{row}-{col}"), text, marks, cx))
        .into_any_element()
}

impl TableDelegate for Things {
    fn columns_count(&self, _: &App) -> usize {
        self.heads.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        let head = &self.heads[col];
        let width = self.chosen.get(&col).or(self.shown.get(col)).copied().unwrap_or(8.);
        Column::new(head.name.clone(), head.name.clone())
            .width(self.rem * width)
            .min_width(self.rem * 4.)
            .paddings(Edges::all(px(0.)))
            .movable(false)
            .when(head.number, Column::text_right)
            .sort(match self.sort {
                Some((c, true)) if c == col => ColumnSort::Descending,
                Some((c, false)) if c == col => ColumnSort::Ascending,
                _ => ColumnSort::Default,
            })
    }

    fn perform_sort(&mut self, col: usize, _: ColumnSort, _: &mut Window, cx: &mut Context<TableState<Self>>) {
        self.sort = match self.sort {
            Some((c, false)) if c == col => Some((col, true)),
            Some((c, true)) if c == col => None,
            _ => Some((col, false)),
        };
        self.arrange();
        if self.sort.is_some() {
            self.seen(0..self.rows.len(), cx);
        }
        // The selection is a place, which now holds another row.
        cx.spawn(async move |this, cx| {
            this.update(cx, |t, cx| {
                t.clear_selection(cx);
                t.refresh(cx);
            })
        })
        .detach();
    }

    fn render_th(&mut self, col: usize, _: &mut Window, cx: &mut Context<TableState<Self>>) -> impl IntoElement {
        let head = &self.heads[col];
        h_flex()
            .id(ui::id(format!("sort-{}-{}", self.name, head.name)))
            .test_support()
            .size_full()
            .min_w_0()
            .px(space::SM)
            .when(head.number, |h| h.justify_end())
            .cursor_pointer()
            .child(div().min_w_0().truncate().child(head.name.clone()))
            .on_click(cx.listener(move |t, _, window, cx| {
                t.delegate_mut().perform_sort(col, ColumnSort::Default, window, cx);
                cx.notify();
            }))
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (id, i) = (self.rows[row].id.clone(), self.rows[row].items[col].clone());
        let theme = cx.theme();
        let number = self.heads[col].number;
        let colour = i.tone.map_or(theme.foreground, |t| t.text(cx));
        h_flex()
            .id("cell")
            .tooltip({
                let table = cx.entity().downgrade();
                move |window, cx| {
                    let told = table.upgrade().and_then(|t| t.read(cx).delegate().told(row, col, cx));
                    match told {
                        Some(told) => ui::tip(told)(window, cx),
                        None => cx.new(|_| Empty).into(),
                    }
                }
            })
            .size_full()
            .min_w_0()
            .px(space::SM)
            .gap(space::SM)
            .when(number, |c| c.justify_end().font_features(ui::tabular()))
            // Every cell starts at the first line of the text beside it.
            .when(self.wrap, |c| c.items_start().pt(space::XS))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |t, _, _, _| t.delegate_mut().pointed = Some(col)),
            )
            .on_mouse_down(MouseButton::Left, {
                let (out, row) = (self.out.clone(), id.clone());
                move |_, _, cx| out(ListingEvent::Clicked { row: row.clone() }, cx)
            })
            // The box stands where the icon of the line is, so that nothing else moves.
            .children(self.ticks.as_ref().filter(|_| col == 0).map(|ticked| {
                let (out, row_id) = (self.out.clone(), id.clone());
                let tick = Checkbox::new(ui::id(format!("pick-{row}")))
                    .small()
                    .checked(ticked.contains(&row_id))
                    .accessibility_label(format!("Tick {}", i.text))
                    .tab_stop(false)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        out(ListingEvent::Tick { row: row_id.clone() }, cx)
                    });
                div().flex_none().child(tick)
            }))
            .children(i.icon.filter(|_| col > 0 || self.ticks.is_none()).map(|icon| {
                let icon = Icon::new(icon).xsmall().flex_none().text_color(colour);
                match self.wrap {
                    // In the middle of the first line, not at the top of the row.
                    true => h_flex().flex_none().h(height::LINE).child(icon).into_any_element(),
                    false => icon.into_any_element(),
                }
            }))
            .child({
                let words = match i.opens && !i.text.is_empty() {
                    true => {
                        let out = self.out.clone();
                        div()
                            .id(ui::id(format!("open-{}-{id}-{col}", self.name)))
                            .test_support()
                            .role(Role::Link)
                            .aria_label(self.follow(&i.text, format!("Show details of {}", i.text)))
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            // The first one is the name of the line itself, the others lead elsewhere.
                            .when(col > 0, |link| link.text_color(theme.link))
                            .hover(|link| link.underline())
                            .child(i.text)
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                out(ListingEvent::Open { row: id.clone() }, cx)
                            })
                            .into_any_element()
                    }
                    false => {
                        let words = div()
                            .min_w_0()
                            .text_color(match i.tone {
                                Some(Tone::Quiet | Tone::Danger) => colour,
                                _ => theme.foreground,
                            })
                            .when(i.code, |c| c.text_code(cx))
                            .map(|c| match self.wrap {
                                true => c.whitespace_normal().line_height(height::LINE).line_clamp(WRAPPED),
                                false => c.truncate(),
                            })
                            .map(|c| match self.marks.is_empty() {
                                true => c.child(i.text),
                                false => {
                                    let id = format!("mark-{row}-{col}");
                                    c.child(ui::text::marked(id, i.text, &self.marks, cx))
                                }
                            });
                        words.into_any_element()
                    }
                };
                // After a name as after any other words.
                let above = match i.tail {
                    Some(tail) => h_flex()
                        .min_w_0()
                        .gap(space::SM)
                        .when(self.wrap, |c| c.items_start())
                        .child(words)
                        .child(
                            div()
                                .id(ui::id(format!("tail-{row}-{col}")))
                                .test_support()
                                .role(Role::Label)
                                .aria_label(tail.clone())
                                .flex_none()
                                .text_color(roles(cx).quiet)
                                .child(tail),
                        )
                        .into_any_element(),
                    None => words,
                };
                match i.below {
                    Some(below) => v_flex()
                        .min_w_0()
                        .child(above)
                        .child(under(row, col, below, &self.marks, cx))
                        .into_any_element(),
                    None => above,
                }
            })
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        let i = self.rows.get(row)?.items.get(col)?;
        let said: SharedString = match &i.exact {
            Some(exact) => format!("{}, {exact}", i.text).into(),
            None => i.text.clone(),
        };
        Some(match &i.below {
            Some(below) => format!("{said}, {below}").into(),
            None => said,
        })
    }

    fn row_label(&self, row: usize, _: &App) -> Option<SharedString> {
        self.rows.get(row)?.items.first().map(|i| i.text.clone())
    }

    fn cell_text(&self, row: usize, col: usize, _: &App) -> String {
        self.rows[row].items[col].copied().to_string()
    }

    fn context_menu(
        &mut self,
        row: usize,
        menu: PopupMenu,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let Some(line) = self.rows.get(row) else { return menu };
        let out = self.out.clone();
        let follow = line.items.iter().find(|i| i.opens && !i.text.is_empty());
        let menu = menu.when_some(follow, |menu, i| {
            let (out, row) = (out.clone(), line.id.clone());
            menu.item(
                PopupMenuItem::new(self.follow(&i.text, "Show details".into()))
                    .icon(IconName::ArrowRight)
                    .on_click(move |_, _, cx| out(ListingEvent::Open { row: row.clone() }, cx)),
            )
            .separator()
        });
        let cell = self.pointed.take().and_then(|c| {
            let head = self.heads.get(c)?;
            Some((head.name.clone(), line.items[c].copied().to_string(), head.private))
        });
        let whole = self.line(row);
        let secret = self.secret_head();
        let private = self.private_head();
        let menu = menu
            .when_some(cell.filter(|c| !c.1.is_empty()), |menu, (name, text, private)| {
                menu.item(
                    PopupMenuItem::new(format!("Copy {}", name.to_lowercase()))
                        .icon(IconName::Copy)
                        .on_click(move |_, window, cx| {
                            copy_cell(name.clone(), &name, text.clone(), private, cx);
                            ui::notice::done(format!("Copied the {}", name.to_lowercase()), window, cx);
                        }),
                )
            })
            .item(
                PopupMenuItem::new("Copy the row")
                    .icon(IconName::Copy)
                    .on_click(move |_, window, cx| {
                        copy_cell("Row", &secret, whole.clone(), private, cx);
                        ui::notice::done("Copied the row", window, cx);
                    }),
            )
            .when(!line.acts.is_empty(), |menu| menu.separator());
        line.acts.iter().fold(menu, |menu, act| {
            let (out, row, id) = (out.clone(), line.id.clone(), act.id);
            menu.item(PopupMenuItem::new(act.label).icon(act.icon).on_click(move |_, _, cx| {
                out(
                    ListingEvent::Act {
                        row: row.clone(),
                        act: id,
                    },
                    cx,
                )
            }))
        })
    }

    fn visible_rows_changed(&mut self, rows: Range<usize>, _: &mut Window, cx: &mut Context<TableState<Self>>) {
        self.seen(rows, cx);
    }

    fn render_empty(&mut self, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        // The screen around it says why there is nothing.
        div()
    }
}

/// What an entry of a column says under its name.
pub type Note = fn(&Row) -> Item;

/// For the first column, which says the names and nothing under them.
pub fn names(_: &Row) -> Item {
    Item::text("")
}

impl Row {
    pub fn item(&self, column: usize) -> &Item {
        &self.items[column]
    }
}

pub struct Listing {
    table: Entity<TableState<Things>>,
    /// Drawn as one column among columns, instead of as a table.
    column: Option<Note>,
    /// Another column stands after this one, which has the keyboard.
    behind: bool,
    /// As wide as it was dragged, if it was.
    wide: Option<Rems>,
    /// How far the columns that this list begins are scrolled, and for what they last were.
    across: ScrollHandle,
    at_end: Cell<(usize, Pixels)>,
    scroll: UniformListScrollHandle,
    /// How high the column was, to bring the way back into sight when that changes.
    high: Cell<Pixels>,
    menu: Option<(Entity<PopupMenu>, Subscription)>,
    rem: Pixels,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// As high as its rows, inside a page that scrolls.
    whole: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ListingEvent> for Listing {}

impl Listing {
    pub fn new(name: &'static str, heads: Vec<Head>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = cx.weak_entity();
        // Asked from inside the table, which is busy then.
        let out: Out = Rc::new(move |event, cx: &mut App| {
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |_, cx| cx.emit(event)).ok();
            });
        });
        let things = Things {
            name,
            heads,
            rows: vec![],
            came: vec![],
            sort: None,
            fitting: vec![],
            shown: vec![],
            room: f32::MAX,
            chosen: HashMap::new(),
            rem: window.rem_size(),
            line: height::ROW,
            wrap: false,
            marks: vec![],
            ticks: None,
            pointed: None,
            out,
            bare: vec![],
            details: false,
        };
        let table = cx.new(|cx| {
            TableState::new(things, window, cx)
                .col_selectable(false)
                .col_movable(false)
                .loop_selection(false)
        });
        Self {
            rem: window.rem_size(),
            bounds: Rc::default(),
            whole: false,
            _subscriptions: vec![
                cx.subscribe(&table, Self::on_table),
                // What can be done depends on the selected row.
                cx.observe(&table, |_, _, cx| cx.notify()),
            ],
            table,
            column: None,
            behind: false,
            wide: None,
            across: ScrollHandle::new(),
            at_end: Cell::default(),
            scroll: UniformListScrollHandle::new(),
            high: Cell::default(),
            menu: None,
        }
    }

    /// As a column that says `note` under each name, or as a table again.
    pub fn show_as(&mut self, column: Option<Note>, cx: &mut Context<Self>) {
        if self.column.is_some() != column.is_some() {
            self.column = column;
            self.menu = None;
            cx.notify();
        }
    }

    pub fn is_column(&self) -> bool {
        self.column.is_some()
    }

    /// Whether what is selected here is only the way to what has the keyboard.
    pub fn behind(&mut self, behind: bool) {
        self.behind = behind;
    }

    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }

    fn make_room(&mut self, width: Pixels, cx: &mut Context<Self>) {
        // Without the lines at its sides.
        let room = (width - px(2.)) / self.rem;
        self.table.update(cx, |t, cx| {
            let d = t.delegate_mut();
            d.room = room;
            d.share();
            t.refresh(cx);
        });
        cx.notify();
    }

    pub fn len(&self, cx: &App) -> usize {
        self.table.read(cx).delegate().rows.len()
    }

    /// Other columns, for example because nothing has a default value.
    /// Following a row shows more about it beside the list, instead of leaving the list.
    pub fn with_details(self, cx: &mut Context<Self>) -> Self {
        self.table.update(cx, |t, _| t.delegate_mut().details = true);
        self
    }

    pub fn set_heads(&mut self, heads: Vec<Head>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, _| {
            let d = t.delegate_mut();
            if d.heads.iter().map(|h| &h.name).ne(heads.iter().map(|h| &h.name)) {
                (d.sort, d.chosen) = (None, HashMap::new());
                // Rows of the old columns do not fit the new ones.
                d.rows.clear();
                // Nor do the widths.
                d.fitting.clear();
                d.heads = heads;
            }
        });
    }

    /// The next rows say the same in other words, such as a title in the place of a long name, so
    /// the columns are measured anew.
    pub fn reworded(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, |t, _| t.delegate_mut().fitting.clear());
    }

    /// Shows these rows, with the same one selected.
    pub fn set_rows(&mut self, rows: Vec<Row>, cx: &mut Context<Self>) {
        let old = self.selected(cx);
        self.table.update(cx, |t, cx| {
            let d = t.delegate_mut();
            d.came = rows.iter().map(|r| r.id.clone()).collect();
            d.rows = rows;
            d.arrange();
            d.fit(cx);
            let place = old.and_then(|id| d.rows.iter().position(|r| r.id == id));
            t.refresh(cx);
            match place {
                Some(i) if t.selected_row() != Some(i) => t.set_selected_row(i, cx),
                Some(_) => {}
                None => t.clear_selection(cx),
            }
            // The table only tells when other places are on screen, not when others stand in them.
            let places = t.visible_range().rows().clone();
            t.delegate().seen(places, cx);
        });
        cx.notify();
    }

    /// Whether the first row is at the top of the list: nothing was scrolled away.
    pub fn at_top(&self, cx: &App) -> bool {
        let scroll = &self.table.read(cx).vertical_scroll_handle;
        scroll.0.borrow().base_handle.offset().y >= Pixels::ZERO
    }

    /// Back to the first row.
    pub fn to_top(&mut self, cx: &mut Context<Self>) {
        if self.len(cx) > 0 {
            self.table.update(cx, |t, cx| t.scroll_to_row(0, cx));
        }
    }

    /// One line, or none.
    pub fn select(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        let row = row.filter(|r| *r < self.len(cx));
        self.table.update(cx, |t, cx| match row {
            Some(row) => {
                t.set_selected_row(row, cx);
                t.scroll_to_row(row, cx);
            }
            None => t.clear_selection(cx),
        });
        if let Some(row) = row {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    /// Marks the line with this id, as the way that leads to what stands after the list.
    pub fn select_id(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.selected(cx).as_deref() != Some(id) {
            let at = self.ids(cx).position(|line| line == id);
            self.select(at, cx);
        }
    }

    /// Up or down from the selected line, while the keyboard is in a search field.
    pub fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.len(cx).saturating_sub(1);
        let next = match self.table.read(cx).selected_row() {
            Some(row) => row.saturating_add_signed(by).min(last),
            None if by > 0 => 0,
            None => last,
        };
        self.select(Some(next), cx);
    }

    /// Whether a column orders the rows, instead of the order they came in.
    pub fn is_sorted(&self, cx: &App) -> bool {
        self.table.read(cx).delegate().sort.is_some()
    }

    /// The rows as they are sorted now.
    pub fn ids<'a>(&self, cx: &'a App) -> impl Iterator<Item = &'a str> {
        self.table.read(cx).delegate().rows.iter().map(|r| r.id.as_str())
    }

    pub fn selected(&self, cx: &App) -> Option<String> {
        let t = self.table.read(cx);
        Some(t.delegate().rows.get(t.selected_row()?)?.id.clone())
    }

    /// The menu of the selected row, to open it elsewhere while the list is not on screen.
    pub fn menu(&self, back: &FocusHandle, window: &mut Window, cx: &mut App) -> Option<Entity<PopupMenu>> {
        let table = self.table.clone();
        let row = table.read(cx).selected_row()?;
        Some(PopupMenu::build(window, cx, |menu, window, cx| {
            let menu = menu.action_context(back.clone());
            table.update(cx, |t, cx| t.delegate_mut().context_menu(row, menu, window, cx))
        }))
    }

    /// The selected row, with what can be done with it.
    pub fn selected_acts(&self, cx: &App) -> Option<(String, Vec<Act>)> {
        let t = self.table.read(cx);
        let row = t.delegate().rows.get(t.selected_row()?)?;
        Some((row.id.clone(), row.acts.clone()))
    }

    fn on_table(&mut self, table: Entity<TableState<Things>>, event: &TableEvent, cx: &mut Context<Self>) {
        match event {
            TableEvent::DoubleClickedRow(row) => self.follow(*row, cx),
            TableEvent::SelectRow(row) => {
                let b = self.bounds.get();
                let line = self.line(cx);
                // The head is as high as a row of one line.
                let top = b.top() + height::row().to_pixels(self.rem) + line * *row as f32;
                cx.emit(ListingEvent::Moved {
                    top,
                    bottom: top + line,
                });
            }
            TableEvent::ColumnWidthsChanged(widths) => table.update(cx, |t, _| {
                let d = t.delegate_mut();
                for (i, w) in widths.iter().enumerate() {
                    d.chosen.insert(i, *w / d.rem);
                }
            }),
            _ => {}
        }
    }

    fn line(&self, cx: &App) -> Pixels {
        let line = self.table.read(cx).delegate().line;
        height::roomier(line).to_pixels(self.rem)
    }

    /// How high a row is at the standard density, and whether a long text goes on for up to three lines in it.
    pub fn set_lines(&mut self, line: Rems, wrap: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            let d = t.delegate_mut();
            if (d.line, d.wrap) != (line, wrap) {
                (d.line, d.wrap) = (line, wrap);
                t.refresh(cx);
            }
        });
        cx.notify();
    }

    /// The words to mark wherever they stand in a row, such as those of a search.
    /// Gives every line a box, ticked where its id is in `ticked`, or takes the boxes away.
    pub fn set_ticks(&mut self, ticked: Option<HashSet<String>>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            if t.delegate().ticks != ticked {
                t.delegate_mut().ticks = ticked;
                t.refresh(cx);
            }
        });
        cx.notify();
    }

    pub fn set_marks(&mut self, words: Vec<SharedString>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            if t.delegate().marks != words {
                t.delegate_mut().marks = words;
                t.refresh(cx);
            }
        });
    }

    /// Goes where the row leads.
    fn follow(&mut self, row: usize, cx: &mut Context<Self>) {
        let d = self.table.read(cx).delegate();
        let Some(r) = d.rows.get(row) else { return };
        if r.items.iter().any(|i| i.opens && !i.text.is_empty()) {
            let row = r.id.clone();
            cx.emit(ListingEvent::Open { row });
        }
    }
}

impl Listing {
    fn entry(&self, row: usize, note: Note, cx: &mut Context<Self>) -> AnyElement {
        let t = self.table.read(cx);
        let Some(line) = t.delegate().rows.get(row) else {
            return Empty.into_any_element();
        };
        let main = &line.items[0];
        let under = note(line);
        let said = !under.words().is_empty();
        let under = said.then_some(Under {
            text: under.text,
            tone: under.tone,
            icon: under.icon,
        });
        let mark = match (t.selected_row() == Some(row), self.behind) {
            (false, _) => Mark::None,
            (true, false) => Mark::Chosen,
            (true, true) => Mark::Way,
        };
        let id = ui::id(format!("entry-{}", line.id));
        let entry = columns::Entry {
            icon: main.icon.unwrap_or(IconName::FileText),
            name: main.named.clone().unwrap_or_else(|| main.text.clone()),
            shown: main.named.as_ref().unwrap_or(&main.text).to_string(),
            opens: main.opens,
            under,
        };
        columns::item(id, entry, mark, cx)
            .role(Role::Row)
            .test_support()
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus_handle(cx), cx);
                this.select(Some(row), cx);
                this.follow(row, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    this.select(Some(row), cx);
                    this.show_menu(window, cx);
                }),
            )
            .into_any_element()
    }

    fn show_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let back = self.focus_handle(cx);
        let Some(menu) = self.menu(&back, window, cx) else {
            return;
        };
        let closed = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.menu = Some((menu, closed));
        cx.notify();
    }

    fn render_column(&mut self, note: Note, cx: &mut Context<Self>) -> AnyElement {
        let name = self.table.read(cx).delegate().name;
        let focus = self.focus_handle(cx);
        let ring = cx.theme().ring;
        let high = self.scroll.0.borrow().base_handle.bounds().size.height;
        if self.high.replace(high) != high
            && self.behind
            && let Some(row) = self.table.read(cx).selected_row()
        {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        let entries = uniform_list(
            "entries",
            self.len(cx),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                let seen = range.clone();
                this.table.update(cx, |t, cx| t.delegate().seen(seen, cx));
                range.map(|row| this.entry(row, note, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id(name)
            .test_support()
            .key_context("Listing Column")
            .track_focus(&focus)
            .size_full()
            // A column holds the keyboard as a whole, so it says so as a whole.
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible(|s| s.border_color(ring))
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &ShowContextMenu, window, cx| this.show_menu(window, cx)))
            .on_action(cx.listener(Self::copy_row))
            .on_action(cx.listener(Self::open_cursor))
            .child(entries)
            .children(self.menu.as_ref().map(|(menu, _)| ui::popup_here(menu.clone())))
            .into_any_element()
    }

    fn copy_row(&mut self, _: &CopyCell, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.table.read(cx);
        if let Some(row) = t.selected_row() {
            let d = t.delegate();
            let (secret, line, private) = (d.secret_head(), d.line(row), d.private_head());
            copy_cell("Row", &secret, line, private, cx);
            ui::notice::done("Copied the row", window, cx);
        }
    }

    fn open_cursor(&mut self, _: &OpenCursor, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.table.read(cx).selected_row() {
            self.follow(row, cx);
        }
    }
}

/// These lists as columns side by side, each dragged at its line, and `last` filling what is left.
pub fn side_by_side(lists: &[Entity<Listing>], last: impl IntoElement, cx: &App) -> AnyElement {
    // A list that only leads on holds short lines. The one being read has reasons of failures.
    let widths: Vec<Rems> = lists
        .iter()
        .map(|l| l.read(cx))
        .map(|l| l.wide.unwrap_or(if l.behind { width::FIELD } else { width::PANEL }))
        .collect();
    // Columns that don't fit are scrolled to the one being read, each time that changes or the
    // room does.
    let held = lists.first().map(|l| l.read(cx));
    let scroll = held.map(|l| l.across.clone()).unwrap_or_default();
    let now = (lists.len(), scroll.bounds().size.width);
    if held.is_some_and(|l| l.at_end.replace(now) != now) {
        scroll.scroll_to_item(lists.len().saturating_sub(1));
    }
    let mut across = h_flex()
        .id("columns")
        .size_full()
        .items_start()
        .overflow_x_scroll()
        .track_scroll(&scroll);
    for (level, list) in lists.iter().enumerate() {
        let held = list.downgrade();
        let resize = move |wide: f32, _: &mut Window, cx: &mut App| {
            held.update(cx, |list, cx| {
                list.wide = Some(rems(wide));
                cx.notify();
            })
            .ok();
        };
        across = across.child(columns::column(level, widths[level], list.clone(), resize, cx));
    }
    columns::then_last(taken(widths.iter().copied()), across, last).into_any_element()
}

impl Focusable for Listing {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for Listing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rem = window.rem_size();
        if rem != self.rem {
            self.rem = rem;
            self.table.update(cx, |t, cx| {
                t.delegate_mut().rem = rem;
                t.refresh(cx);
            });
            let width = self.bounds.get().size.width;
            self.make_room(width, cx);
        }
        if let Some(note) = self.column {
            return self.render_column(note, cx);
        }
        let view = cx.weak_entity();
        let (bounds, name) = (self.bounds.clone(), self.table.read(cx).delegate().name);
        let line = self.line(cx);
        let height = line * self.len(cx) as f32 + height::row().to_pixels(rem) + px(2.);
        div()
            .id(name)
            .test_support()
            .key_context("Listing")
            .relative()
            .w_full()
            .text_body()
            .map(|d| {
                if self.whole {
                    d.h(height).flex_none()
                } else {
                    d.h_full()
                }
            })
            .on_action(cx.listener(Self::copy_row))
            .on_action(cx.listener(Self::open_cursor))
            .child(
                canvas(
                    move |b, _, cx| {
                        let old = bounds.replace(b);
                        if old.size.width != b.size.width {
                            cx.defer(move |cx| {
                                view.update(cx, |this, cx| this.make_room(b.size.width, cx)).ok();
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(table_of(&self.table, name, line, window, cx))
            .into_any_element()
    }
}

/// Shows a list as a column, or as the table it is.
pub fn in_columns(listing: &Entity<Listing>, note: Note, list: bool, cx: &mut App) {
    let note = (!list).then_some(note);
    listing.update(cx, |l, cx| l.show_as(note, cx));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widest_columns_give_room_to_the_others() {
        assert_eq!(squeeze(&[30., 14., 26.], &[1.; 3], 80.), [30., 14., 26.]);
        assert_eq!(squeeze(&[12.], &[1.], 80.), [80.], "one alone fills the list");
        let tight = squeeze(&[30., 14., 26.], &[1.; 3], 60.);
        assert_eq!(tight[1], 14.);
        assert!(
            tight.iter().sum::<f32>() <= 60. && (tight[0] - 23.).abs() < 0.1,
            "{tight:?}"
        );
        // Not so narrow that nothing can be read.
        assert_eq!(squeeze(&[30., 6., 26.], &[1.; 3], 12.), [10., 6., 10.]);
        // The main one keeps more.
        let tight = squeeze(&[30., 30., 30.], &[1., 2.2, 1.], 42.);
        assert!(
            (tight[0] - 10.).abs() < 0.1 && (tight[1] - 22.).abs() < 0.1,
            "{tight:?}"
        );
    }

    #[test]
    fn nothing_is_last_in_both_directions() {
        let n = Order::Number;
        assert_eq!(compare(&n(9.), &n(10.), false), Ordering::Less);
        assert_eq!(compare(&n(9.), &n(10.), true), Ordering::Greater);
        assert_eq!(compare(&Order::Nothing, &n(1.), false), Ordering::Greater);
        assert_eq!(compare(&Order::Nothing, &n(1.), true), Ordering::Greater);
    }

    fn things(rows: Vec<Row>) -> Things {
        Things {
            name: "list",
            heads: heads(&["Account", "Used"]),
            came: rows.iter().map(|r| r.id.clone()).collect(),
            rows,
            sort: None,
            fitting: vec![],
            shown: vec![],
            room: 100.,
            chosen: HashMap::new(),
            rem: px(16.),
            line: height::ROW,
            wrap: false,
            marks: vec![],
            ticks: None,
            pointed: None,
            out: Rc::new(|_, _| {}),
            bare: vec![],
            details: false,
        }
    }

    #[gpui_kit::test]
    fn a_column_fits_a_long_name_that_is_far_down(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::component::init(cx);
            let row = |i: usize| Row {
                id: format!("{i}"),
                items: vec![
                    Item::text("ada"),
                    Item::text(if i == 900 { "Service Usage Consumer" } else { "Viewer" }),
                ],
                acts: vec![],
            };
            let mut things = things((0..1000).map(row).collect());
            things.fit(cx);
            assert_eq!(things.told(900, 1, cx), None, "there is room for it");
        });
    }

    #[gpui_kit::test]
    fn a_cell_that_is_cut_says_all_of_its_text_when_pointed_at(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::component::init(cx);
            let long = "service-100000@gcp-sa-spanner.iam.gserviceaccount.com";
            let mut things = things(vec![Row {
                id: "a".into(),
                items: vec![Item::text(long), Item::text("3 days ago").exact("25 Dec 2026")],
                acts: vec![],
            }]);
            things.fit(cx);
            assert_eq!(things.told(0, 0, cx), None, "it is in sight");
            assert_eq!(things.told(0, 1, cx).unwrap(), "25 Dec 2026");
            // By a narrow window, and by hand.
            things.room = 20.;
            things.share();
            assert_eq!(things.told(0, 0, cx).unwrap(), long);
            things.chosen.insert(1, 4.);
            assert_eq!(things.told(0, 1, cx).unwrap(), "3 days ago, 25 Dec 2026");
        });
    }
}
