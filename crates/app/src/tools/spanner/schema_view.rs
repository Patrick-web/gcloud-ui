//! What a table is made of: columns, key, indexes, foreign keys in both directions, checks and family.

use super::Common;
use super::DocEvent;
use super::state::Doc;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::controls::search_field;
use crate::ui::listing::{Head, Item, Listing, ListingEvent, Row, heads};
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::spanner::schema::{Index, KeyPart, Schema, Table, TableKind, fits};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Rems, Role, ScrollHandle, Subscription,
    TestSupportExt as _, Window, div, point, px, rems,
};
use std::sync::Arc;

/// The names of the facts, below each other.
const NAME: Rems = rems(8.5);

pub struct SchemaView {
    common: Common,
    database: String,
    name: String,
    search: Entity<InputState>,
    columns: Entity<Listing>,
    indexes: Entity<Listing>,
    keys: Entity<Listing>,
    checks: Entity<Listing>,
    scroll: ScrollHandle,
    shown: Option<Arc<Schema>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for SchemaView {}

fn row(id: impl Into<String>, items: Vec<Item>) -> Row {
    Row {
        id: id.into(),
        items,
        acts: vec![],
    }
}

fn parts(parts: &[KeyPart]) -> String {
    let all: Vec<String> = parts
        .iter()
        .map(|k| match k.descending {
            true => format!("{} DESC", k.column),
            false => k.column.clone(),
        })
        .collect();
    all.join(", ")
}

/// The state in words. Spanner's own names are for its documentation.
fn index_state(i: &Index) -> Item {
    match i.state.as_str() {
        "READ_WRITE" | "" => Item::text("Ready").icon(IconName::CircleCheck).tone(Tone::Good),
        _ => Item::text("Being built").icon(IconName::Hourglass).tone(Tone::Busy),
    }
}

fn index_kind(i: &Index) -> String {
    let mut words = vec![];
    if i.unique {
        words.push("Unique");
    }
    if i.null_filtered {
        words.push("Skips NULL");
    }
    if i.kind != "INDEX" && !i.kind.is_empty() {
        words.push(match i.kind.as_str() {
            "SEARCH" => "Search",
            "VECTOR" => "Vector",
            _ => "Special",
        });
    }
    if i.managed {
        words.push("Made by Spanner");
    }
    words.join(", ")
}

/// The columns of the list and its rows. What no column of the table has is left out.
fn column_rows(t: &Table, query: &str) -> (Vec<Head>, Vec<Row>) {
    let some = [
        t.columns.iter().any(|c| c.default.is_some()),
        t.columns.iter().any(|c| c.generated.is_some()),
        t.columns.iter().any(|c| !c.options.is_empty()),
    ];
    let mut names = vec!["Column", "Type", "NULL", "Key"];
    let extra = ["Default", "Generated as", "Options"];
    names.extend(extra.iter().zip(some).filter(|(_, on)| *on).map(|(n, _)| *n));
    let rows = t
        .columns
        .iter()
        .filter(|c| fits(&c.name, query))
        .map(|c| {
            let place = t.key.iter().position(|k| k.column == c.name);
            let key = place.map(|i| match t.key[i].descending {
                true => format!("{}, descending", i + 1),
                false => (i + 1).to_string(),
            });
            let name = Item::text(c.name.clone());
            let mut items = vec![
                if place.is_some() {
                    name.icon(IconName::KeyRound)
                } else {
                    name
                },
                Item::code(c.written.clone()),
                match c.nullable {
                    true => Item::text("Allowed").tone(Tone::Quiet),
                    false => Item::text("Never"),
                },
                match (place, key) {
                    (Some(i), Some(k)) => Item::number(i as f64, k),
                    _ => Item::text(""),
                },
            ];
            let options: Vec<String> = c
                .options
                .iter()
                .map(|(k, v)| format!("{k} = {}", v.to_lowercase()))
                .collect();
            let more = [
                c.default.clone().unwrap_or_default(),
                c.generated.clone().unwrap_or_default(),
                options.join(", "),
            ];
            items.extend(
                more.into_iter()
                    .zip(some)
                    .filter(|(_, on)| *on)
                    .map(|(t, _)| Item::code(t)),
            );
            row(c.name.clone(), items)
        })
        .collect();
    (heads(&names), rows)
}

fn index_rows(t: &Table, query: &str) -> Vec<Row> {
    t.indexes
        .iter()
        .map(|i| {
            row(
                i.name.clone(),
                vec![
                    Item::text(i.name.clone()),
                    Item::text(parts(&i.columns)),
                    Item::text(i.stored.join(", ")),
                    Item::text(index_kind(i)),
                    index_state(i),
                ],
            )
        })
        .filter(|r| r.matches(query))
        .collect()
}

fn key_rows(s: &Schema, t: &Table, query: &str) -> Vec<Row> {
    let (own, others) = s.keys_of(&t.name);
    let line = |out: bool, k: &cloud_core::spanner::schema::ForeignKey| {
        let (here, table, there) = match out {
            true => (&k.columns, &k.to, &k.to_columns),
            false => (&k.to_columns, &k.from, &k.columns),
        };
        row(
            format!("{}{}", if out { ">" } else { "<" }, k.name),
            vec![
                match out {
                    true => Item::text("Points at").icon(IconName::ArrowRight),
                    false => Item::text("Pointed at by").icon(IconName::ArrowLeft),
                },
                Item::text(here.join(", ")),
                Item::text(table.clone()).opens(),
                Item::text(there.join(", ")),
                Item::text(match k.on_delete.as_str() {
                    "CASCADE" => "Deletes the rows too",
                    _ => "Refused while rows point at it",
                }),
                Item::text(k.name.clone()),
            ],
        )
    };
    let all = own
        .iter()
        .map(|k| line(true, k))
        .chain(others.iter().map(|k| line(false, k)));
    all.filter(|r| r.matches(query)).collect()
}

fn check_rows(t: &Table, query: &str) -> Vec<Row> {
    let all = t
        .checks
        .iter()
        .map(|(name, clause)| row(name.clone(), vec![Item::code(clause.clone()), Item::text(name.clone())]));
    all.filter(|r| r.matches(query)).collect()
}

impl SchemaView {
    pub fn new(common: Common, database: String, name: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a column"));
        let mut listing = |name, columns: &[&'static str]| {
            let heads = heads(columns);
            cx.new(|cx| Listing::new(name, heads, window, cx).whole())
        };
        let columns = listing("Columns", &["Column"]);
        let indexes = listing("Indexes", &["Index", "Columns", "Also stores", "Kind", "State"]);
        let keys = listing(
            "Foreign keys",
            &[
                "Direction",
                "Column",
                "Table",
                "Its column",
                "When a row is deleted",
                "Name",
            ],
        );
        let checks = listing("Checks", &["Must be true", "Name"]);
        let mut subscriptions = vec![
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.fill(cx);
                }
            }),
            cx.observe(&common.catalog, |this, _, cx| {
                let new = this.common.catalog.read(cx).ready_schema(&this.database);
                let same = match (&new, &this.shown) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (a, b) => a.is_none() && b.is_none(),
                };
                if !same {
                    this.fill(cx);
                }
            }),
        ];
        for listing in [&columns, &indexes, &keys, &checks] {
            subscriptions.push(cx.subscribe(listing, Self::on_listing));
        }
        let mut this = Self {
            common,
            database,
            name,
            search,
            columns,
            indexes,
            keys,
            checks,
            scroll: ScrollHandle::new(),
            shown: None,
            _subscriptions: subscriptions,
        };
        this.fill(cx);
        this
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        self.shown = self.common.catalog.read(cx).ready_schema(&self.database);
        let query = self.search.read(cx).value().trim().to_string();
        if let Some(schema) = self.shown.clone()
            && let Some(t) = schema.table(&self.name)
        {
            let (heads, rows) = column_rows(t, &query);
            self.columns.update(cx, |l, cx| {
                l.set_heads(heads, cx);
                l.set_rows(rows, cx);
            });
            self.indexes.update(cx, |l, cx| l.set_rows(index_rows(t, &query), cx));
            self.keys
                .update(cx, |l, cx| l.set_rows(key_rows(&schema, t, &query), cx));
            self.checks.update(cx, |l, cx| l.set_rows(check_rows(t, &query), cx));
        }
        cx.notify();
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.focus(window, cx));
    }

    fn open(&self, table: String, cx: &mut Context<Self>) {
        cx.emit(DocEvent::Open(Doc::Table {
            database: self.database.clone(),
            table,
        }));
    }

    fn on_listing(&mut self, _: Entity<Listing>, event: &ListingEvent, cx: &mut Context<Self>) {
        match event {
            ListingEvent::Open { row } => {
                let schema = self.shown.clone();
                let found = schema.iter().flat_map(|s| &s.foreign_keys).find(|k| k.name == row[1..]);
                if let Some(k) = found {
                    self.open(
                        if row.starts_with('>') {
                            k.to.clone()
                        } else {
                            k.from.clone()
                        },
                        cx,
                    );
                }
            }
            // The page follows the keyboard through its lists.
            ListingEvent::Moved { top, bottom } => {
                let (seen, at) = (self.scroll.bounds(), self.scroll.offset());
                let by = if *top < seen.top() {
                    seen.top() - *top
                } else if *bottom > seen.bottom() {
                    seen.bottom() - *bottom
                } else {
                    return;
                };
                self.scroll.set_offset(point(at.x, (at.y + by).min(px(0.))));
                cx.notify();
            }
            ListingEvent::Act { .. }
            | ListingEvent::Seen { .. }
            | ListingEvent::Clicked { .. }
            | ListingEvent::Tick { .. } => {}
        }
    }

    // Drawing

    fn table_button(&self, table: &str, cx: &Context<Self>) -> AnyElement {
        let name = table.to_string();
        Button::new(crate::ui::id(format!("go-{table}")))
            .link()
            .fitted()
            .p_0()
            .label(name.clone())
            .accessibility_label(format!("Open {table}"))
            .on_click(cx.listener(move |this, _, _, cx| this.open(name.clone(), cx)))
            .into_any_element()
    }

    /// The things that are true of the table as a whole.
    fn render_facts(&self, s: &Schema, t: &Table, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mut facts: Vec<(&str, String, Vec<AnyElement>)> = vec![];
        if !t.key.is_empty() {
            facts.push(("Primary key", parts(&t.key), vec![]));
        }
        if let Some(parent) = &t.parent {
            let rule = match t.on_delete.as_deref() {
                Some("CASCADE") => "Its rows are deleted with their parent row (ON DELETE CASCADE)",
                _ => "A parent row can't be deleted while it has rows here (ON DELETE NO ACTION)",
            };
            facts.push(("Interleaved in", rule.into(), vec![self.table_button(parent, cx)]));
        }
        let children: Vec<AnyElement> = s.children(&t.name).map(|c| self.table_button(&c.name, cx)).collect();
        if !children.is_empty() {
            facts.push(("Contains", String::new(), children));
        }
        if let Some(rule) = &t.row_deletion {
            facts.push(("Rows are deleted", rule.clone(), vec![]));
        }
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap(space::XS)
            .children(facts.into_iter().map(|(name, text, tables)| {
                h_flex()
                    .id(crate::ui::id(format!("fact-{name}")))
                    .test_support()
                    .role(Role::Group)
                    .aria_label(format!("{name} {text}"))
                    .gap_x(space::MD)
                    .flex_wrap()
                    .text_body()
                    .child(div().w(NAME).flex_none().text_color(muted).child(name.to_string()))
                    .children(tables)
                    .when(!text.is_empty(), |r| r.child(div().min_w_0().child(text)))
            }))
    }

    fn section(&self, title: &str, all: usize, list: &Entity<Listing>, cx: &App) -> Option<impl IntoElement + use<>> {
        if all == 0 {
            return None;
        }
        let shown = list.read(cx).len(cx);
        let muted = cx.theme().muted_foreground;
        let count = match shown == all {
            true => all.to_string(),
            false => format!("{shown} of {all}"),
        };
        Some(
            v_flex()
                .gap(space::XS)
                .child(
                    h_flex()
                        .px(space::MD)
                        .gap(space::SM)
                        .child(div().text_heading().child(title.to_string()))
                        .child(
                            div()
                                .id(crate::ui::id(format!("count-{title}")))
                                .test_support()
                                .role(Role::Label)
                                .aria_label(format!("{title} {count}"))
                                .text_body()
                                .text_color(muted)
                                .child(count),
                        ),
                )
                .when(shown > 0, |s| s.child(div().px(space::XS).child(list.clone()))),
        )
    }
}

impl Focusable for SchemaView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.columns.focus_handle(cx)
    }
}

impl Render for SchemaView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(schema) = self.shown.clone() else {
            return div().into_any_element();
        };
        let Some(t) = schema.table(&self.name) else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let keys = schema.keys_of(&t.name);
        let keys = keys.0.len() + keys.1.len();
        let none: Vec<&str> = [
            (t.indexes.is_empty(), "indexes"),
            (keys == 0, "foreign keys"),
            (t.checks.is_empty(), "checks"),
        ]
        .into_iter()
        .filter_map(|(none, name)| none.then_some(name))
        .collect();
        // A view has none of these, and nobody expects them there.
        let none = (!none.is_empty() && t.kind == TableKind::Table).then(|| match &none[..] {
            [a] => format!("No {a}."),
            [a, b] => format!("No {a} or {b}."),
            _ => format!("No {}.", none.join(", ").replacen(", checks", " or checks", 1)),
        });
        div()
            .relative()
            .size_full()
            .child(
                v_flex()
                    .id("schema")
                    .test_support()
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .py(space::SM)
                    .gap(space::LG)
                    .child(
                        h_flex()
                            .px(space::MD)
                            .gap(space::LG)
                            .items_start()
                            .child(div().flex_1().min_w_0().child(self.render_facts(&schema, t, cx)))
                            .child(div().w(width::FIELD).flex_none().child(search_field(
                                &self.search,
                                "Find a column",
                                cx,
                            ))),
                    )
                    .children(self.section("Columns", t.columns.len(), &self.columns, cx))
                    .children(self.section("Indexes", t.indexes.len(), &self.indexes, cx))
                    .children(self.section("Foreign keys", keys, &self.keys, cx))
                    .children(self.section("Checks", t.checks.len(), &self.checks, cx))
                    .children(none.map(|text| {
                        div()
                            .id("schema-none")
                            .test_support()
                            .role(Role::Label)
                            .aria_label(text.clone())
                            .px(space::MD)
                            .text_body()
                            .text_color(muted)
                            .child(text)
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .w(space::LG)
                    .child(Scrollbar::vertical(&self.scroll)),
            )
            .into_any_element()
    }
}
