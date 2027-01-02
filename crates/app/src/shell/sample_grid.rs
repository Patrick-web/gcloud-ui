//! Invented rows for the grid on the Components screen: what a tool has to say about its rows.

use crate::ui::grid::{Arrangement, Data, Entry, Grid, Head, Identity};
use cloud_core::cells::{Format, Line, Shown};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Subscription};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;

const NAMES: [&str; 5] = ["Order", "Customer", "Token", "Note", "Delivery"];
const NOTE: usize = 3;
const ORDER: usize = 0;
const CUSTOMER: usize = 1;

/// The menu entries say what was chosen, so that it can be seen.
#[derive(Clone)]
pub struct Sample;

#[derive(Clone, Default, PartialEq)]
pub struct Chosen {
    order: Vec<String>,
    hidden: Vec<String>,
    widths: BTreeMap<String, f32>,
}

impl Arrangement for Chosen {
    fn shown(&self, all: &[String]) -> Vec<String> {
        let known = self.order.iter().filter(|c| all.contains(c));
        let new = all.iter().filter(|c| !self.order.contains(c));
        known.chain(new).filter(|c| !self.hidden.contains(c)).cloned().collect()
    }

    fn widths(&self) -> &BTreeMap<String, f32> {
        &self.widths
    }

    fn hide(&mut self, name: String) {
        self.hidden.push(name);
    }

    fn set_order(&mut self, names: Vec<String>) {
        self.order = names;
    }

    fn widen(&mut self, widths: Vec<(String, f32)>) {
        self.widths.extend(widths);
    }
}

pub fn rows() -> Vec<Vec<Value>> {
    let delivery = |city: &str| json!({"password": format!("{city}-door"), "city": city, "boxes": [1, 2]});
    vec![
        vec![
            json!(1042),
            json!("C-7"),
            json!("blue-heron"),
            json!("Leave at the door"),
            delivery("Porto"),
        ],
        vec![
            json!(1043),
            json!("C-2"),
            json!("red-kite"),
            json!(""),
            delivery("Bergen"),
        ],
        vec![json!(1044), json!("C-9"), Value::Null, Value::Null, Value::Null],
        vec![
            json!(1045),
            json!("C-2"),
            json!("grey-owl"),
            json!("NULL"),
            delivery("Gdansk"),
        ],
    ]
}

fn word(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn cell(value: &Value) -> Shown {
    match value {
        Value::Null => Shown::Null,
        Value::String(s) if s.is_empty() => Shown::Empty,
        v => Shown::Text(word(v)),
    }
}

impl Data for Sample {
    type Ask = String;
    type Heads = ();
    type Columns = Chosen;

    fn set_columns(&mut self, (): ()) -> bool {
        true
    }

    fn columns(&self) -> usize {
        NAMES.len()
    }

    fn column(&self, place: usize) -> Option<Head<'_>> {
        Some(Head {
            name: NAMES.get(place)?,
            number: place == ORDER,
            code: false,
            orderable: place < NAMES.len() - 1,
            key: place == ORDER,
            private: place == NOTE,
        })
    }

    fn identity(&self) -> Identity {
        Identity::Key(vec![ORDER])
    }

    fn show(&self, _: usize, value: &Value) -> Shown {
        cell(value)
    }

    fn text(&self, _: usize, value: &Value) -> String {
        word(value)
    }

    fn compare(&self, _: usize, a: &Value, b: &Value) -> Ordering {
        match (a.as_i64(), b.as_i64()) {
            (Some(a), Some(b)) => a.cmp(&b),
            _ => a.is_null().cmp(&b.is_null()).then_with(|| word(a).cmp(&word(b))),
        }
    }

    fn written(&self, rows: &[&[Value]], shown: &[usize], _: Format) -> String {
        let line = |row: &&[Value]| {
            let cells: Vec<String> = shown.iter().map(|p| word(&row[*p])).collect();
            cells.join("\t")
        };
        rows.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    fn column_entries(&self, place: usize) -> Vec<Entry<String>> {
        let ask = format!("Counted {}", NAMES[place]);
        vec![Entry::new("Count the values", IconName::ChartColumn, ask)]
    }

    fn cell_entries(&self, place: usize, row: &[Value]) -> Vec<Entry<String>> {
        let ask = format!("Filtered on {}", word(&row[place]));
        vec![Entry::new("Only rows with this value", IconName::ListFilter, ask)]
    }

    fn copies(&self, _: usize, value: &Value) -> Vec<(&'static str, String)> {
        vec![("Copy the value as JSON", value.to_string())]
    }

    fn row_entries(&self, _: Option<usize>, row: &[Value]) -> Vec<Entry<String>> {
        let ask = format!("Noted order {}", row[ORDER]);
        vec![Entry::new("Write a note about this row", IconName::Pencil, ask)]
    }

    fn line(&self, place: usize, value: &Value) -> (Line, Option<Value>) {
        let opened = value.is_object().then(|| value.clone());
        let line = Line {
            column: place,
            path: vec![],
            name: NAMES[place].into(),
            kind: None,
            shown: cell(value),
            note: None,
            parts: None,
            open: false,
        };
        (line, opened)
    }

    fn line_copies(&self, line: &Line, _: &[Value]) -> Vec<(&'static str, String)> {
        let copies = vec![("Copy the name", line.name.clone())];
        let value = line.path.is_empty().then(|| json!(line.name).to_string());
        copies
            .into_iter()
            .chain(value.map(|v| ("Copy the column as JSON", v)))
            .collect()
    }

    fn line_entries(&self, _: &Line, _: &[Value]) -> Vec<Entry<String>> {
        vec![]
    }

    fn link(&self, row: &[Value], place: usize) -> Option<(String, String)> {
        let opened = format!("Opened customer {}", word(&row[place]));
        (place == CUSTOMER).then(|| ("Customers".into(), opened))
    }

    fn kept(&self, _: &App) -> Option<Chosen> {
        None
    }

    fn keep(&self, _: &Chosen, _: &mut App) {}

    fn arrange(&mut self, _: &Chosen) {}

    fn refresh(&mut self, _: &App) -> bool {
        false
    }

    fn watch(&self, _: &mut Context<Grid<Self>>) -> Option<Subscription> {
        None
    }
}
