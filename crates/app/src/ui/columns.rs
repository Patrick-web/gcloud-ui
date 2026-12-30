//! Columns side by side, as in the Finder: each one is a list, with a line to drag between them.

use crate::ui;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, DragMoveEvent, Empty, Rems, Role, SharedString, Stateful, TestSupportExt as _, Window, div};

/// How narrow and how wide a column can be dragged, in the size of the text.
pub const RANGE: std::ops::Range<f32> = 10.0..36.;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// Selected, or where the keyboard is.
    Chosen,
    /// The way to the column after this one.
    Way,
}

/// One entry of a column, for the caller to `test_support`. `shown` is the name as it fits, `name` the whole of it.
pub fn item(
    id: impl Into<SharedString>,
    icon: IconName,
    name: impl Into<SharedString>,
    shown: String,
    opens: bool,
    mark: Mark,
    cx: &App,
) -> Stateful<Div> {
    let (name, theme) = (name.into(), cx.theme());
    let muted = theme.muted_foreground;
    let cut = shown != name.as_ref();
    let back = match mark {
        Mark::None => None,
        Mark::Chosen => Some(roles(cx).accent_soft),
        Mark::Way => Some(theme.muted),
    };
    let hover = theme.muted;
    h_flex()
        .id(id.into())
        .role(Role::ListItem)
        .aria_label(name.clone())
        .aria_selected(mark == Mark::Chosen)
        .w_full()
        .h(height::side_row())
        .px(space::SM)
        .gap(space::SM)
        .rounded(theme.radius)
        .text_body()
        .whitespace_nowrap()
        .map(|row| match back {
            Some(colour) => row.bg(colour),
            None => row.hover(move |row| row.bg(hover)),
        })
        .when(cut, |row| row.tooltip(ui::tip(name)))
        .child(Icon::new(icon).small().flex_none().text_color(muted))
        .child({
            let room = div().flex_1().min_w_0().truncate();
            // A cut name is told apart from the whole one, which is read out.
            if cut {
                room.child(
                    div()
                        .id("cut")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(shown.clone())
                        .child(shown),
                )
                .into_any_element()
            } else {
                room.child(shown).into_any_element()
            }
        })
        .when(opens, |row| {
            row.child(Icon::new(IconName::ChevronRight).xsmall().flex_none().text_color(muted))
        })
}

/// How wide `column`s of these widths are side by side, each with its line.
pub fn taken(widths: impl IntoIterator<Item = Rems>) -> Rems {
    widths
        .into_iter()
        .fold(Rems(0.), |all, w| Rems(all.0 + w.0 + space::XS.0))
}

/// The columns at their own width, and after them what was picked, which takes all that is left.
/// Columns that don't fit are scrolled, so that the last one is never narrow.
pub fn then_last(columns: Rems, work: impl IntoElement, last: impl IntoElement) -> Div {
    h_flex()
        .size_full()
        .items_stretch()
        .child(div().w(columns).min_w_0().h_full().child(work))
        .child(div().flex_1().min_w(width::DETAIL).h_full().child(last))
}

#[derive(Clone)]
struct Grip(usize);

/// The column of this level with the line at its right, which `resize` is told the new width of.
pub fn column(
    level: usize,
    width: Rems,
    content: impl IntoElement,
    resize: impl Fn(f32, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let line = theme.border;
    let hover = theme.primary;
    h_flex()
        .flex_none()
        .h_full()
        .on_drag_move(move |e: &DragMoveEvent<Grip>, window, cx| {
            if e.drag(cx).0 == level {
                let wide = (e.event.position.x - e.bounds.left()) / window.rem_size();
                resize(wide.clamp(RANGE.start, RANGE.end), window, cx);
            }
        })
        .child(
            div()
                .id(ui::id(format!("column-{level}")))
                .test_support()
                .w(width)
                .h_full()
                .min_w_0()
                .p(space::XS)
                .child(content),
        )
        .child(
            div()
                .id(ui::id(format!("column-grip-{level}")))
                .test_support()
                .flex_none()
                .w(space::XS)
                .h_full()
                .border_r_1()
                .border_color(line)
                .cursor_col_resize()
                .hover(move |grip| grip.border_color(hover))
                .on_drag(Grip(level), |_, _, _, cx| cx.new(|_| Empty)),
        )
}
