//! The saved queries, as lines of the side column.

use super::Common;
use super::explorer::{Explorer, ExplorerEvent};
use super::history::QueryEvent;
use crate::state::AppState;
use crate::ui::controls::icon_button;
use crate::ui::row::Row;
use crate::ui::{self, notice, prompt};
use cloud_core::format::short_name;
use cloud_core::settings::SavedQuery;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Role, Window};

/// Those of this project, by name.
pub fn of(common: &Common, cx: &App) -> Vec<SavedQuery> {
    let all = AppState::settings(cx).saved_queries.get(&*common.project);
    let mut all = all.cloned().unwrap_or_default();
    all.sort_by_key(|q| q.name.to_lowercase());
    all
}

fn edit(common: &Common, cx: &mut App, change: impl FnOnce(&mut Vec<SavedQuery>)) {
    let project = common.project.to_string();
    AppState::edit_settings(cx, |s| change(s.saved_queries.entry(project).or_default()));
}

pub fn open(query: &SavedQuery) -> QueryEvent {
    QueryEvent::Open {
        database: query.database.clone(),
        sql: query.sql.clone(),
        saved_as: Some(query.name.clone()),
    }
}

fn delete(common: Common, query: SavedQuery, window: &mut Window, cx: &mut Context<Explorer>) {
    edit(&common, cx, |all| all.retain(|q| q.name != query.name));
    cx.emit(ExplorerEvent::Query(QueryEvent::Renamed {
        from: query.name.clone(),
        to: None,
    }));
    let text = format!("Deleted “{}”", query.name);
    let back = move |_: &mut Window, cx: &mut App| {
        let query = query.clone();
        edit(&common, cx, |all| {
            if !all.iter().any(|q| q.name == query.name) {
                all.push(query);
            }
        });
    };
    notice::done_with(text, "Undo", back, window, cx);
}

fn rename(common: Common, old: String, window: &mut Window, cx: &mut Context<Explorer>) {
    let (view, name) = (cx.entity(), old.clone());
    let done = move |new: String, window: &mut Window, cx: &mut App| {
        if new != old && of(&common, cx).iter().any(|q| q.name == new) {
            notice::warn(format!("There is already a saved query “{new}”"), window, cx);
            return;
        }
        edit(&common, cx, |all| {
            if let Some(q) = all.iter_mut().find(|q| q.name == old) {
                q.name = new.clone();
            }
        });
        let renamed = QueryEvent::Renamed {
            from: old.clone(),
            to: Some(new),
        };
        view.update(cx, |_, cx| cx.emit(ExplorerEvent::Query(renamed)));
    };
    prompt::name("Rename the saved query", "Name", name, "Rename", done, window, cx);
}

/// How the line stands in the list.
pub struct Place {
    pub index: usize,
    pub chosen: bool,
    pub at_cursor: bool,
    pub keyboard: bool,
}

pub fn line(common: &Common, query: SavedQuery, at: Place, cx: &mut Context<Explorer>) -> gpui_kit::AnyElement {
    let sql = query.sql.split_whitespace().collect::<Vec<_>>().join(" ");
    let database = short_name(&query.database);
    let (index, name) = (at.index, query.name.clone());
    let to_rename = (common.clone(), name.clone());
    let to_delete = (common.clone(), query.clone());
    let (opens, copies) = (open(&query), query.sql.clone());
    let from_menu = opens.clone();
    let view = cx.entity();
    Row::new(
        format!("saved-{name}"),
        name.clone(),
        format!("{name}, {sql}, {database}"),
    )
    .role(Role::TreeItem)
    .icon(IconName::Bookmark)
    .chosen(at.chosen)
    .keyboard(at.keyboard)
    .button(
        icon_button(("rename-query", index), IconName::Pencil, format!("Rename {name}"))
            .xsmall()
            .tooltip("Rename")
            .on_click(cx.listener(move |_, _, window, cx| {
                cx.stop_propagation();
                let (common, name) = to_rename.clone();
                rename(common, name, window, cx)
            })),
    )
    .button(
        icon_button(("delete-query", index), IconName::Trash, format!("Delete {name}"))
            .xsmall()
            .tooltip("Delete")
            .on_click(cx.listener(move |_, _, window, cx| {
                cx.stop_propagation();
                let (common, query) = to_delete.clone();
                delete(common, query, window, cx)
            })),
    )
    .cursor(at.at_cursor)
    .draw(cx)
    .tooltip(ui::tip(format!("{database}: {sql}")))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.set_cursor(index);
        cx.emit(ExplorerEvent::Query(opens.clone()));
    }))
    .context_menu(move |menu, _, _| {
        let (view, opens, sql) = (view.clone(), from_menu.clone(), copies.clone());
        menu.item(
            PopupMenuItem::new("Open in a new tab")
                .icon(IconName::SquareTerminal)
                .on_click(move |_, _, cx| view.update(cx, |_, cx| cx.emit(ExplorerEvent::Query(opens.clone())))),
        )
        .item(
            PopupMenuItem::new("Copy the SQL")
                .icon(IconName::Copy)
                .on_click(move |_, _, cx| ui::copy("Query", sql.clone(), cx)),
        )
    })
    .into_any_element()
}
