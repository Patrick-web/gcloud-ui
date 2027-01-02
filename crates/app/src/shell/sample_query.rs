//! An invented query for the Components screen: what a tool has to say about its own.

use crate::ui::actions::{FormatSql, Save};
use crate::ui::queries::Shelf;
use crate::ui::query::{self, Script, Writes};
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};

pub struct Sample {
    script: Script,
}

impl Sample {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sql = "select * from invented where id = 1".to_string();
        Self {
            script: Script::new(sql, None, |_| {}, window, cx),
        }
    }
}

impl Writes for Sample {
    fn script(&self) -> &Script {
        &self.script
    }

    fn script_mut(&mut self) -> &mut Script {
        &mut self.script
    }

    fn shelf(&self) -> Shelf {
        Shelf {
            tool: "sample",
            project: "northwind-sample".into(),
            place: "database",
        }
    }

    fn place(&self) -> String {
        "invented".into()
    }

    /// Enough to see that the text is replaced.
    fn formatted(sql: &str) -> String {
        sql.replace("select", "SELECT")
    }

    fn saved(&mut self, _name: String, _cx: &mut Context<Self>) {}
}

impl Render for Sample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let run = Button::new("piece-run").label("Run").into_any_element();
        let place = Button::new("piece-place").label("invented").into_any_element();
        v_flex()
            .key_context("Query")
            .size_full()
            .on_action(cx.listener(|this, _: &FormatSql, window, cx| query::format(this, window, cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| query::save(this, window, cx)))
            .child(query::toolbar(run, place, window, cx))
            .child(self.script.area(None, window, cx))
    }
}
