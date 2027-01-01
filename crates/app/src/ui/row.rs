//! A line that can be chosen, in a list of any kind.

use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space};
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Pixels, Role, SharedString, Stateful, TestSupportExt as _, Window, div, px,
};

/// How every line answers to the pointer, the choice and the keyboard, so that this is the same in
/// a list, in details and in a tree.
pub trait RowStates: Styled + StatefulInteractiveElement + ParentElement + FluentBuilder {
    /// `keyboard`: the keys act on this line now. The ring lies over the line, so nothing moves.
    fn row_states(self, chosen: bool, keyboard: bool, radius: Pixels, cx: &App) -> Self {
        let theme = cx.theme();
        let (under_pointer, fill, ring) = (theme.list_hover, theme.list_active, theme.ring);
        self.relative()
            .rounded(radius)
            .hover(move |s| s.bg(if chosen { fill } else { under_pointer }))
            .when(chosen, |row| row.bg(fill))
            .when(keyboard, |row| {
                row.child(div().absolute().inset_0().rounded(radius).border_1().border_color(ring))
            })
    }
}

impl<T: Styled + StatefulInteractiveElement + ParentElement + FluentBuilder> RowStates for T {}

/// An icon, a name that gives way when there is no room, and what stands at the end.
///
/// `draw` gives back a plain element, for `.on_click(…)` and `.context_menu(…)`.
pub struct Row {
    id: SharedString,
    spoken: SharedString,
    role: Role,
    name: AnyElement,
    icon: Option<AnyElement>,
    below: Option<AnyElement>,
    end: Vec<AnyElement>,
    buttons: Vec<AnyElement>,
    /// For a line that holds others: whether they are shown.
    open: Option<bool>,
    depth: usize,
    chosen: bool,
    cursor: Option<bool>,
    keyboard: bool,
    /// The arrow of what can be folded stands at the end, not at the start.
    fold_last: bool,
    /// A line of a bordered list: as tall as a line of a table, with square corners.
    boxed: bool,
    /// Tab goes through the buttons also while they are out of sight.
    tab_through: bool,
}

/// Deeper lines stop moving to the right, or nothing of their name is left.
const DEEPEST: usize = 6;

impl Row {
    /// `spoken` has all that the line shows, in words.
    pub fn new(id: impl Into<SharedString>, name: impl IntoElement, spoken: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            spoken: spoken.into(),
            role: Role::ListItem,
            name: name.into_any_element(),
            icon: None,
            below: None,
            end: vec![],
            buttons: vec![],
            open: None,
            depth: 0,
            chosen: false,
            cursor: None,
            keyboard: false,
            fold_last: false,
            boxed: false,
            tab_through: false,
        }
    }

    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    pub fn icon(mut self, icon: impl Into<RowIcon>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    /// A second, smaller line. It makes the row taller.
    pub fn below(mut self, text: impl IntoElement) -> Self {
        self.below = Some(text.into_any_element());
        self
    }

    /// A count, a mark or a button. These keep their size when the name is long.
    pub fn end(mut self, end: impl IntoElement) -> Self {
        self.end.push(end.into_any_element());
        self
    }

    /// What can be done with this line. It shows under the pointer, and on the chosen line.
    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.buttons.push(button.into_any_element());
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// For a list where the arrow keys move on their own: whether they are at this line. A screen
    /// reader then calls that line selected, and the chosen one open.
    pub fn cursor(mut self, here: bool) -> Self {
        self.cursor = Some(here);
        self
    }

    pub fn keyboard(mut self, keyboard: bool) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// For the name of a group: the arrow stands at the end and points up while it is open.
    pub fn fold_last(mut self, open: bool) -> Self {
        (self.open, self.fold_last) = (Some(open), true);
        self
    }

    /// For a line that Tab reaches, with more to reach after it.
    pub fn tab_through(mut self) -> Self {
        self.tab_through = true;
        self
    }

    /// A line of `boxed_list`.
    pub fn boxed(mut self) -> Self {
        self.boxed = true;
        self
    }

    pub fn draw(self, cx: &App) -> ObservedElement<Stateful<Div>> {
        let quiet = roles(cx).quiet;
        let tall = self.below.is_some();
        let indent = space::SM + space::LG * self.depth.min(DEEPEST) as f32;
        let (group, hidden) = (self.id.clone(), !(self.chosen || self.keyboard));
        h_flex()
            .id(self.id)
            .group(group.clone())
            .test_support()
            .role(self.role)
            .aria_label(self.spoken)
            .aria_selected(self.cursor.unwrap_or(self.chosen))
            .when(self.chosen && self.cursor.is_some(), |row| row.aria_description("Open"))
            .when_some(self.open, |row, open| row.aria_expanded(open))
            .h(match (tall, self.boxed) {
                (true, _) => height::tall_row(),
                (false, true) => height::row(),
                (false, false) => height::side_row(),
            })
            .w_full()
            .flex_none()
            .pl(indent)
            .pr(space::SM)
            .gap(space::SM)
            .text_body()
            .row_states(
                self.chosen && !self.boxed,
                self.keyboard,
                if self.boxed { SQUARE } else { cx.theme().radius },
                cx,
            )
            .children(
                self.open
                    .filter(|_| !self.fold_last)
                    .map(|open| fold_icon(open).text_color(quiet)),
            )
            .children(self.icon.map(|i| div().flex_none().text_color(quiet).child(i)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().w_full().truncate().child(self.name))
                    .children(
                        self.below
                            .map(|b| div().w_full().truncate().text_small().text_color(quiet).child(b)),
                    ),
            )
            .children(self.end.into_iter().map(|e| {
                div()
                    .flex_none()
                    .text_small()
                    .font_features(super::tabular())
                    .text_color(quiet)
                    .child(e)
            }))
            .children(self.open.filter(|_| self.fold_last).map(|open| {
                let way = if open {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                };
                Icon::new(way).small().flex_none().text_color(quiet)
            }))
            .when(!self.buttons.is_empty(), |row| {
                row.child(Buttons {
                    id: ElementId::Name(crate::ui::id(format!("buttons-{group}"))),
                    group,
                    hidden,
                    painted: self.tab_through,
                    buttons: self.buttons,
                })
            })
    }
}

/// Lines in one frame, with a thin line between them.
pub fn boxed_list(lines: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    let between = cx.theme().border;
    v_flex()
        .w_full()
        .flex_none()
        .border_1()
        .border_color(between)
        .rounded(cx.theme().radius)
        .overflow_hidden()
        .children(lines.into_iter().enumerate().map(move |(at, line)| {
            div()
                .w_full()
                .when(at > 0, |d| d.border_t_1().border_color(between))
                .child(line)
        }))
}

/// A box to tick, drawn only: the line it stands on is what is pressed.
pub fn tick_box(on: bool, cx: &App) -> Div {
    let (filled, edge) = (cx.theme().foreground, cx.theme().input);
    let tick = on.then(|| Icon::new(IconName::Check).xsmall().text_color(cx.theme().background));
    h_flex()
        .flex_none()
        .size(height::MARK)
        .justify_center()
        .rounded(space::XS)
        .border_1()
        .border_color(if on { filled } else { edge })
        .when(on, |b| b.bg(filled))
        .children(tick)
}

/// The buttons of a row. Where Tab goes through them they are still painted when out of sight: one
/// that is not painted loses its place in the order of Tab, and Tab then starts again at the top.
#[derive(IntoElement)]
struct Buttons {
    id: ElementId,
    group: SharedString,
    hidden: bool,
    painted: bool,
    buttons: Vec<AnyElement>,
}

impl RenderOnce for Buttons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let held = window.use_keyed_state(self.id, cx, |_, cx| cx.focus_handle().tab_stop(false));
        let held = held.read(cx).clone();
        let hidden = self.hidden && !held.contains_focused(window, cx);
        h_flex()
            .flex_none()
            .gap(space::XXS)
            .track_focus(&held)
            .when(hidden, |b| match self.painted {
                true => b.opacity(0.).group_hover(self.group, |s| s.opacity(1.)),
                false => b.invisible().group_hover(self.group, |s| s.visible()),
            })
            .children(self.buttons)
    }
}

/// Points at what it holds, or down to it.
pub fn fold_icon(open: bool) -> Icon {
    Icon::new(if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    })
    .small()
}

/// Either the name of an icon, or one that was coloured already.
pub struct RowIcon(AnyElement);

impl From<IconName> for RowIcon {
    fn from(name: IconName) -> Self {
        Icon::new(name).small().into()
    }
}

/// A mark that is drawn, such as `tick_box`.
impl From<Div> for RowIcon {
    fn from(mark: Div) -> Self {
        Self(mark.into_any_element())
    }
}

impl From<Icon> for RowIcon {
    fn from(icon: Icon) -> Self {
        Self(icon.into_any_element())
    }
}

/// The name of a group of rows. In capitals, which names from the user's data never are.
pub fn group_heading(name: &'static str, cx: &App) -> ObservedElement<Stateful<Div>> {
    h_flex()
        .id(name)
        .test_support()
        .role(Role::Heading)
        .aria_label(name)
        .h(height::side_row())
        .flex_none()
        .px(space::SM)
        .gap(space::SM)
        .child(group_name(name, cx).flex_1().min_w_0().truncate())
}

/// How the name of a group of ours is written. A name from somebody's data never is.
pub fn group_name(name: &str, cx: &App) -> Div {
    div()
        .text_small()
        .text_color(roles(cx).quiet)
        .child(name.to_uppercase())
}

/// Corners of a line that goes from edge to edge.
pub const SQUARE: Pixels = px(0.);
