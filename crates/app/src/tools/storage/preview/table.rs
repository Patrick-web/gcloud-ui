//! A CSV file as a table.

use crate::ui;
use crate::ui::tokens::space;
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Pixels, SharedString, Window, div};

#[derive(Default)]
pub struct Csv {
    pub head: Vec<SharedString>,
    pub rows: Vec<Vec<String>>,
    /// Columns that hold nothing but numbers.
    numbers: Vec<bool>,
    widths: Vec<f32>,
    pub rem: Pixels,
}

impl Csv {
    pub fn new(mut rows: Vec<Vec<String>>, rem: Pixels) -> Self {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let head = if rows.is_empty() { vec![] } else { rows.remove(0) };
        let cells = |c: usize| rows.iter().filter_map(move |r| r.get(c)).filter(|t| !t.is_empty());
        let numbers = (0..columns)
            .map(|c| cells(c).next().is_some() && cells(c).all(|t| t.parse::<f64>().is_ok()))
            .collect();
        let widths = (0..columns)
            .map(|c| {
                let longest = cells(c).take(200).map(|t| t.chars().count()).max().unwrap_or(0);
                let name = head.get(c).map_or(0, |t| t.chars().count());
                (longest.max(name) as f32 * 0.55 + 1.5).clamp(5., 24.)
            })
            .collect();
        Self {
            head: (0..columns)
                .map(|c| match head.get(c).filter(|n| !n.is_empty()) {
                    Some(name) => ui::id(name.clone()),
                    None => ui::id(format!("Column {}", c + 1)),
                })
                .collect(),
            rows,
            numbers,
            widths,
            rem,
        }
    }
}

impl TableDelegate for Csv {
    fn columns_count(&self, _: &App) -> usize {
        self.head.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        Column::new(ui::id(format!("csv-{col}")), self.head[col].clone())
            .width(self.rem * self.widths[col])
            .when(self.numbers[col], Column::text_right)
            .movable(false)
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let text = self.cell_text(row, col, cx);
        h_flex()
            .size_full()
            .min_w_0()
            .when(self.numbers[col], |c| c.justify_end().font_features(ui::tabular()))
            .child(div().min_w_0().truncate().child(text))
    }

    fn cell_label(&self, row: usize, col: usize, cx: &App) -> Option<SharedString> {
        Some(self.cell_text(row, col, cx).into())
    }

    fn cell_text(&self, row: usize, col: usize, _: &App) -> String {
        self.rows.get(row).and_then(|r| r.get(col)).cloned().unwrap_or_default()
    }

    fn render_empty(&mut self, _: &mut Window, cx: &mut Context<TableState<Self>>) -> impl IntoElement {
        div()
            .p(space::MD)
            .text_color(cx.theme().muted_foreground)
            .child("Only a header, no rows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn rows_of_different_length_and_nameless_columns_are_kept() {
        let rows = [vec!["id", ""], vec!["1", "a", "extra"], vec!["2"]];
        let csv = Csv::new(
            rows.iter()
                .map(|r| r.iter().map(ToString::to_string).collect())
                .collect(),
            px(16.),
        );
        assert_eq!(csv.head, ["id", "Column 2", "Column 3"]);
        assert_eq!(csv.numbers, [true, false, false]);
        assert_eq!(csv.rows.len(), 2);
    }
}
