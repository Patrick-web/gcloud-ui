//! The form for `@name` in a query: a type, a value or NULL for each.

use super::Common;
use crate::ui;
use crate::ui::controls::Fitted as _;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::spanner::request::Param;
use cloud_core::spanner::sql::params;
use cloud_core::spanner::value::Type;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, Focusable as _, Rems, Role, Subscription, TestSupportExt as _, Window, div,
    rems,
};
use serde_json::Value;
use std::ops::Range;

/// The parts of one line.
const NAME: Rems = rems(7.);
/// As wide as TIMESTAMP with its arrow.
const KIND: Rems = rems(8.5);
const VALUE: Range<Rems> = rems(9.)..rems(18.);
/// More of them scroll, so that the SQL keeps its room.
const SOME_LINES: Rems = rems(12.);

const TYPES: [&str; 13] = [
    "STRING",
    "INT64",
    "BOOL",
    "FLOAT64",
    "NUMERIC",
    "DATE",
    "TIMESTAMP",
    "JSON",
    "BYTES",
    "UUID",
    "ARRAY<STRING>",
    "ARRAY<INT64>",
    "ARRAY<DATE>",
];

struct Row {
    param: Param,
    /// From the query, or chosen.
    kind: Type,
    input: Entity<InputState>,
    problem: Option<String>,
    /// It was pointed out that there is no text, so running again means empty text.
    asked: bool,
    _events: Subscription,
}

/// A value was changed.
pub struct ParamsChanged;

pub struct ParamForm {
    common: Common,
    sql: String,
    database: String,
    rows: Vec<Row>,
    /// Values of names that are not in the text now, in case they come back.
    away: Vec<Param>,
}

impl EventEmitter<ParamsChanged> for ParamForm {}

impl ParamForm {
    pub fn new(common: Common, known: Vec<Param>) -> Self {
        Self {
            common,
            sql: String::new(),
            database: String::new(),
            rows: vec![],
            away: known,
        }
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.rows.iter().any(|r| r.input.focus_handle(cx).is_focused(window))
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Everything that was filled in, also for names that are gone from the text.
    pub fn filled(&self) -> Vec<Param> {
        let here = self.rows.iter().map(|r| r.param.clone());
        here.chain(self.away.iter().cloned())
            .filter(|p| !p.text.is_empty() || p.null || !p.kind.is_empty())
            .collect()
    }

    /// Follows the text, its database and the schema.
    pub fn follow(&mut self, sql: &str, database: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sql = sql.to_string();
        self.database = database.to_string();
        let names = params(sql);
        let same = names.len() == self.rows.len() && names.iter().zip(&self.rows).all(|(n, r)| *n == r.param.name);
        if !same {
            let mut old: Vec<Row> = std::mem::take(&mut self.rows);
            for name in names {
                let row = match old.iter().position(|r| r.param.name == name) {
                    Some(i) => old.remove(i),
                    None => self.new_row(name, window, cx),
                };
                self.rows.push(row);
            }
            self.away.extend(old.into_iter().map(|r| r.param));
            cx.notify();
        }
        self.read_types(window, cx);
    }

    fn new_row(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) -> Row {
        let param = match self.away.iter().position(|p| p.name == name) {
            Some(i) => self.away.remove(i),
            None => Param {
                name: name.clone(),
                ..Default::default()
            },
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(param.text.clone()));
        let events = cx.subscribe(&input, move |this: &mut Self, input, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change)
                && let Some(row) = this.rows.iter_mut().find(|r| r.param.name == name)
            {
                row.param.text = input.read(cx).value().to_string();
                row.problem = None;
                row.asked = false;
                cx.emit(ParamsChanged);
                cx.notify();
            }
        });
        Row {
            param,
            kind: Type::String,
            input,
            problem: None,
            asked: false,
            _events: events,
        }
    }

    fn read_types(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let schema = self.common.catalog.read(cx).ready_schema(&self.database);
        for row in &mut self.rows {
            let kind = row.param.kind(&self.sql, schema.as_deref());
            if kind != row.kind {
                let hint = hint(&kind);
                row.input.update(cx, |i, cx| i.set_placeholder(hint, window, cx));
                row.kind = kind;
                cx.notify();
            }
        }
    }

    fn edit(&mut self, name: &str, cx: &mut Context<Self>, edit: impl FnOnce(&mut Param)) {
        if let Some(row) = self.rows.iter_mut().find(|r| r.param.name == name) {
            edit(&mut row.param);
            row.problem = None;
            cx.emit(ParamsChanged);
            cx.notify();
        }
    }

    /// The typed values for these names. The first wrong one is pointed out and gets the keyboard.
    pub fn values(
        &mut self,
        names: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<(String, Type, Value)>> {
        let mut out = vec![];
        let mut wrong = None;
        for row in self.rows.iter_mut().filter(|r| names.contains(&r.param.name)) {
            let nothing = row.kind == Type::String && row.param.text.is_empty() && !row.param.null;
            if nothing && !std::mem::replace(&mut row.asked, true) {
                row.problem = Some("Type a value, choose NULL, or run again for empty text".into());
                wrong.get_or_insert(row.input.clone());
                continue;
            }
            row.problem = None;
            match row.param.value(&row.kind) {
                Ok(v) => out.push((row.param.name.clone(), row.kind.clone(), v)),
                Err(e) => {
                    row.problem = Some(e);
                    wrong.get_or_insert(row.input.clone());
                }
            }
        }
        cx.notify();
        match wrong {
            Some(input) => {
                input.update(cx, |i, cx| i.focus(window, cx));
                None
            }
            None => Some(out),
        }
    }
}

fn hint(kind: &Type) -> &'static str {
    match kind {
        Type::String => "text",
        Type::Int64 => "such as 123",
        Type::Bool => "true or false",
        Type::Float64 | Type::Float32 | Type::Numeric => "such as 12.5",
        Type::Date => "such as 2024-05-31",
        Type::Timestamp => "such as 2024-05-31T08:00:00Z",
        Type::Json => "such as {\"name\": 1}",
        Type::Bytes => "base64",
        Type::Array(_) => "such as [\"one\", \"two\"]",
        _ => "value",
    }
}

impl Render for ParamForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let rows = self.rows.iter().map(|row| {
            let name = row.param.name.clone();
            let kind = row.kind.name();
            let (chosen, null) = (!row.param.kind.is_empty(), row.param.null);
            let (menu_view, null_view, null_name) = (view.clone(), view.clone(), name.clone());
            let menu_name = name.clone();
            let shown = kind.clone();
            h_flex()
                .gap(space::SM)
                .flex_wrap()
                .child(div().w(NAME).truncate().text_code(cx).child(format!("@{name}")))
                .child(
                    // All of one width, so that the fields begin below each other.
                    div().w(KIND).flex_none().child(
                        Button::new(ui::id(format!("param-type-{name}")))
                            .fitted()
                            .outline()
                            .label(kind.clone())
                            .accessibility_label(format!("Type of @{name}, {kind}"))
                            .dropdown_caret(true)
                            .dropdown_menu(move |menu, _, _| {
                                let item = |label: String, value: String, on: bool| {
                                    let (view, name) = (menu_view.clone(), menu_name.clone());
                                    PopupMenuItem::new(label).checked(on).on_click(move |_, window, cx| {
                                        view.update(cx, |this, cx| {
                                            this.edit(&name, cx, |p| p.kind = value.clone());
                                            this.read_types(window, cx);
                                        })
                                    })
                                };
                                let menu = menu
                                    .item(item("As the query needs".into(), String::new(), !chosen))
                                    .separator();
                                TYPES.iter().fold(menu, |menu, t| {
                                    menu.item(item(t.to_string(), t.to_string(), chosen && *t == shown))
                                })
                            }),
                    ),
                )
                .child(
                    div().flex_1().min_w(VALUE.start).max_w(VALUE.end).child(
                        Input::new(&row.input)
                            .id(ui::id(format!("param-{name}")))
                            .fitted()
                            .disabled(null)
                            .aria_label(format!("Value of @{name}")),
                    ),
                )
                .child(
                    Checkbox::new(ui::id(format!("param-null-{name}")))
                        .label("NULL")
                        .accessibility_label(format!("@{name} is NULL"))
                        .checked(null)
                        .on_click(move |on, _, cx| {
                            let on = *on;
                            null_view.update(cx, |this, cx| this.edit(&null_name, cx, |p| p.null = on))
                        }),
                )
                .children(row.problem.clone().map(|p| {
                    div()
                        .id(ui::id(format!("param-problem-{name}")))
                        .test_support()
                        .role(Role::Status)
                        .aria_label(p.clone())
                        .max_w_full()
                        .text_body()
                        .text_color(cx.theme().danger)
                        .child(p)
                }))
        });
        v_flex()
            .id("params")
            .test_support()
            .role(Role::Group)
            .aria_label("Parameters")
            .px(space::MD)
            .py(space::SM)
            .gap(space::XS)
            .flex_none()
            .border_b_1()
            .border_color(cx.theme().border)
            .max_h(SOME_LINES)
            .overflow_y_scroll()
            .children(rows.collect::<Vec<_>>())
    }
}
