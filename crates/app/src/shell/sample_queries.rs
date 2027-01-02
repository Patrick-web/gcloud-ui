//! Invented queries for the Components screen: the history of a tool, and a line of a saved one.

use crate::ui::queries::{self, History, Listed, Place, QueryEvent, Shelf};
use cloud_core::settings::SavedQuery;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Role, SharedString, TestSupportExt as _, Window, div};

fn shelf() -> Shelf {
    Shelf {
        tool: "sample",
        project: "northwind-sample".into(),
        place: "database",
    }
}

pub struct Sample {
    history: Entity<History>,
    opened: SharedString,
}

impl Sample {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            history: cx.new(|cx| History::new(shelf(), window, cx)),
            opened: "Nothing opened".into(),
        }
    }
}

impl Listed for Sample {
    fn asked(&mut self, event: QueryEvent, cx: &mut Context<Self>) {
        if let QueryEvent::Open { sql, .. } = event {
            self.opened = format!("Opened: {sql}").into();
            cx.notify();
        }
    }

    fn set_cursor(&mut self, _index: usize) {}
}

impl Render for Sample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saved = SavedQuery {
            name: "Invented report".into(),
            sql: "select * from invented".into(),
            database: "invented".into(),
        };
        let at = Place {
            index: 0,
            chosen: false,
            at_cursor: false,
            keyboard: false,
        };
        h_flex()
            .size_full()
            .items_start()
            .child(div().flex_1().h_full().child(self.history.clone()))
            .child(
                div().flex_1().child(queries::line(&shelf(), saved, at, cx)).child(
                    div()
                        .id("piece-opened")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(self.opened.clone())
                        .child(self.opened.clone()),
                ),
            )
    }
}
