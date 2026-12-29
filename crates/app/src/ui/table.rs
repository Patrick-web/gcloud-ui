//! How every table with rows and columns is drawn.

use crate::ui::tokens::height;
use gpui_kit::component::table::{DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, FocusableExt as _, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, Focusable as _, Pixels, TestSupportExt as _, Window, div};

/// Fills its place from edge to edge.
pub fn table<D: TableDelegate>(
    state: &Entity<TableState<D>>,
    label: &'static str,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<D> {
    table_of(state, label, height::row().to_pixels(window.rem_size()), window, cx)
}

/// The same with rows of another height, for closer rows or rows of several lines.
pub fn table_of<D: TableDelegate>(
    state: &Entity<TableState<D>>,
    label: &'static str,
    row: Pixels,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<D> {
    let by_keyboard = state.focus_handle(cx).is_focused(window) && window.last_input_was_keyboard();
    div()
        .relative()
        .size_full()
        .child(
            DataTable::new(state)
                .accessibility_label(label)
                .bordered(false)
                // The toolkit draws its ring outside, where the panes cut it off.
                .focus_ring(false)
                // The head stays as high as a row of one line.
                .header_row_height(height::row().to_pixels(window.rem_size()))
                .with_size(Size::Size(row)),
        )
        .when(by_keyboard, |place| {
            place.child(
                div()
                    .id("table-focus")
                    .test_support()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(cx.theme().ring),
            )
        })
}
