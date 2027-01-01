//! Finding a table in the picture, by its name or by one of its columns.

use crate::ui::search_list::SearchList;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, dialog, states};
use cloud_core::spanner::schema::{Schema, TableKind, fits};
use gpui_kit::assets::IconName;
use gpui_kit::component::command::CommandItem;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, SharedString, Window, div};
use std::rc::Rc;
use std::sync::Arc;

/// Shorter, almost every table has a column that fits.
const COLUMNS_FROM: usize = 2;

type Done = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct TableFinder {
    schema: Arc<Schema>,
    list: SearchList<String>,
    query: String,
    done: Done,
}

/// The tables that fit, those with a fitting name first, and the column that made another one fit.
fn found(schema: &Schema, query: &str) -> Vec<(String, Option<String>)> {
    let query = query.trim();
    let tables = || schema.tables.iter().filter(|t| t.kind == TableKind::Table);
    let named = tables()
        .filter(|t| fits(&t.name, query))
        .map(|t| (t.name.clone(), None));
    let low = query.to_lowercase();
    let with = tables().filter(|t| query.len() >= COLUMNS_FROM && !fits(&t.name, query));
    let with = with.filter_map(|t| {
        let column = t.columns.iter().find(|c| c.name.to_lowercase().contains(&low))?;
        Some((t.name.clone(), Some(column.name.clone())))
    });
    named.chain(with).collect()
}

impl TableFinder {
    pub fn open(
        schema: Arc<Schema>,
        done: impl Fn(String, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let finder = cx.new(|cx| Self {
            schema,
            list: SearchList::new(window, cx),
            query: String::new(),
            done: Rc::new(done),
        });
        let first = finder.clone();
        dialog::layer(
            finder,
            move |window, cx| first.update(cx, |f, cx| f.list.focus(window, cx)),
            window,
            cx,
        );
    }

    fn choose(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(table) = self.list.at(index) else { return };
        let done = self.done.clone();
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| done(table, window, cx));
    }
}

impl Render for TableFinder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tables = found(&self.schema, &self.query);
        let lines = tables.iter().map(|(t, _)| (SharedString::from(t.clone()), t.clone()));
        self.list.set(&self.query, vec![lines.collect()], window, cx);
        let (typing, choosing) = (cx.entity().downgrade(), cx.entity().downgrade());
        let mut command = self
            .list
            .command("Find a table or a column", "Find a table in the schema", false, cx)
            .max_h(ui::list_height(26., false, window))
            .empty(|_, _, cx| states::empty(IconName::SearchX, "No table matches", "Try fewer letters.", cx))
            .on_query(move |query, _, cx| {
                let change = |this: &mut Self, cx: &mut Context<Self>| {
                    this.query = query.to_string();
                    cx.notify();
                };
                typing.update(cx, change).ok();
            })
            .on_confirm(move |index, window, cx| {
                choosing.update(cx, |this, cx| this.choose(index, window, cx)).ok();
            });
        for (table, column) in tables {
            let why = column.map(|c| format!("has {c}"));
            let label = why.iter().fold(table.clone(), |l, w| format!("{l}, {w}"));
            command = command.item(CommandItem::new().label(label).child(move |_, cx| {
                let quiet = cx.theme().muted_foreground;
                h_flex()
                    .w_full()
                    .gap(space::MD)
                    .child(Icon::new(IconName::Table2).small().text_color(quiet))
                    .child(div().flex_1().min_w_0().truncate().child(table.clone()))
                    .children(
                        why.clone()
                            .map(|w| div().flex_none().text_body().text_color(quiet).child(w)),
                    )
            }));
        }
        self.list.frame(command)
    }
}
