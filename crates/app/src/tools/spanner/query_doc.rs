//! A query tab: its own database, the editor, and what came back.

use super::picker::{Picked, Picker};
use super::{Common, DocEvent};
use crate::ui;
use cloud_core::format::short_name;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div, relative};

pub struct QueryDoc {
    common: Common,
    database: String,
    editor: Entity<EditorState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for QueryDoc {}

impl Focusable for QueryDoc {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl QueryDoc {
    pub fn new(common: Common, database: String, sql: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("sql")
                .line_number(true)
                .placeholder("SELECT …")
                .default_value(sql)
        });
        let subscriptions = vec![cx.subscribe(&editor, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.emit(DocEvent::Changed);
            }
        })];
        Self {
            common,
            database,
            editor,
            _subscriptions: subscriptions,
        }
    }

    pub fn database(&self) -> &str {
        &self.database
    }

    pub fn sql(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    fn set_database(&mut self, name: String, cx: &mut Context<Self>) {
        self.common.catalog.update(cx, |c, cx| c.need_schema(&name, cx));
        self.database = name;
        cx.emit(DocEvent::Changed);
        cx.notify();
    }

    fn pick_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (project, catalog) = (self.common.project.to_string(), self.common.catalog.clone());
        let current = Some(self.database.clone());
        let view = cx.weak_entity();
        let done = move |picked, _: &mut Window, cx: &mut App| {
            if let Picked::Database(name) = picked {
                view.update(cx, |this, cx| this.set_database(name, cx)).ok();
            }
        };
        let picker = cx.new(|cx| Picker::new(project, catalog, current, true, done, window, cx));
        Picker::open(picker, window, cx);
    }
}

impl Render for QueryDoc {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = short_name(&self.database).to_string();
        v_flex()
            .key_context("Query")
            .size_full()
            .child(
                h_flex().px_3().py_2().gap_2().child(
                    Button::new("query-database")
                        .small()
                        .ghost()
                        .icon(IconName::Database)
                        .label(name.clone())
                        .accessibility_label(format!("Runs in {name}"))
                        .on_click(cx.listener(|this, _, window, cx| this.pick_database(window, cx))),
                ),
            )
            .child(
                div().id(ui::id("editor")).flex_1().min_h_0().child(
                    Editor::new(&self.editor)
                        .appearance(false)
                        .aria_label("SQL")
                        .h(relative(1.)),
                ),
            )
    }
}
