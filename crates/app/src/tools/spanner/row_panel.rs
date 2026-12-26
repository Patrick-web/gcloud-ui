//! Every value of one row, with nested values as a tree.

use super::actions::{CopyValue, CursorDown, CursorUp, FoldCursor, NextRow, PreviousRow, Stop, UnfoldCursor};
use crate::ui;
use crate::ui::roles::roles;
use cloud_core::spanner::cell::{Field, Line, lines};
use cloud_core::spanner::filter::{Filter, Op, json_path, ops_for};
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::value::{Shown, Type, Zone, literal, plain};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem, ShowContextMenu};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, ListAlignment, ListOffset,
    ListState, Pixels, Point, Role, SharedString, Subscription, TestSupportExt as _, Window, anchored, deferred, div,
    list, px, relative, rems,
};
use serde_json::Value;
use std::collections::HashSet;

pub enum PanelEvent {
    Close,
    Step(isize),
    Filter(Filter),
    /// The row that this foreign key column points at.
    Open(String),
}

/// The row to show.
pub struct Content {
    pub row: usize,
    pub fields: Vec<Field>,
    pub values: Vec<Value>,
    pub types: Types,
    pub zone: Zone,
    /// The table each column points at.
    pub links: Vec<Option<String>>,
    pub filters: bool,
}

pub struct RowPanel {
    content: Option<Content>,
    lines: Vec<Line>,
    search: Entity<InputState>,
    folded: HashSet<String>,
    /// A search starts with everything open, and forgets this at the next letter.
    folded_in_search: HashSet<String>,
    cursor: Option<usize>,
    scroll: ListState,
    focus: FocusHandle,
    /// Opened from the keyboard, at this place.
    open_menu: Option<(Entity<PopupMenu>, Point<Pixels>, Subscription)>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PanelEvent> for RowPanel {}

impl RowPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a column or a value"));
        let subscriptions = vec![cx.subscribe(&search, |this: &mut Self, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.folded_in_search.clear();
                this.cursor = None;
                this.arrange(cx);
                this.scroll.scroll_to_reveal_item(0);
            }
        })];
        Self {
            content: None,
            lines: vec![],
            search,
            folded: HashSet::new(),
            folded_in_search: HashSet::new(),
            cursor: None,
            scroll: ListState::new(0, ListAlignment::Top, px(300.)),
            focus: cx.focus_handle(),
            open_menu: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn show(&mut self, content: Option<Content>, cx: &mut Context<Self>) {
        self.content = content;
        self.arrange(cx);
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let search = self.search.read(cx).value().to_string();
        let folded = match search.trim().is_empty() {
            true => &self.folded,
            false => &self.folded_in_search,
        };
        let top = self.scroll.logical_scroll_top();
        self.lines = match &self.content {
            Some(c) => lines(&c.fields, &c.values, &c.types, c.zone, &search, folded),
            None => vec![],
        };
        self.cursor = self.cursor.filter(|i| *i < self.lines.len());
        self.scroll.reset(self.lines.len());
        // The next row opens at the same place.
        self.scroll.scroll_to(top);
        cx.notify();
    }

    /// Starts at the line of this column.
    pub fn reveal(&mut self, column: usize, cx: &mut Context<Self>) {
        let at = self.lines.iter().position(|l| l.column == column && l.path.is_empty());
        self.cursor = at;
        // The first columns are in view anyway, with what is around them.
        let top = at.filter(|i| *i > 6).unwrap_or(0);
        self.scroll.scroll_to(ListOffset {
            item_ix: top,
            offset_in_item: px(0.),
        });
        cx.notify();
    }

    /// The menu of the line at the cursor, from the keyboard.
    fn keyboard_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.cursor else { return };
        let Some(b) = self.scroll.bounds_for_item(index) else {
            return;
        };
        let (view, back) = (cx.entity(), self.focus.clone());
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            self.menu(index, menu.action_context(back.clone()), &view)
        });
        let closed = cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, window, cx| {
            this.open_menu = None;
            back.focus(window, cx);
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.open_menu = Some((menu, Point::new(b.left() + px(24.), b.bottom()), closed));
        cx.notify();
    }

    fn fold(&mut self, index: usize, shut: Option<bool>, cx: &mut Context<Self>) {
        let Some(line) = self.lines.get(index).filter(|l| l.parts.is_some()) else {
            return;
        };
        let (key, open) = (line.key(), line.open);
        let folded = match self.search.read(cx).value().trim().is_empty() {
            true => &mut self.folded,
            false => &mut self.folded_in_search,
        };
        if shut.unwrap_or(open) {
            folded.insert(key);
        } else {
            folded.remove(&key);
        }
        self.arrange(cx);
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.lines.is_empty() {
            return;
        }
        let last = self.lines.len() - 1;
        let to = self.cursor.map_or(0, |c| c.saturating_add_signed(by).min(last));
        self.cursor = Some(to);
        self.scroll.scroll_to_reveal_item(to);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The whole value of a line, not the one line that is shown.
    fn text_of(&self, line: &Line) -> Option<String> {
        let c = self.content.as_ref()?;
        let (field, value) = (c.fields.get(line.column)?, c.values.get(line.column)?);
        if line.path.is_empty() {
            return Some(match value {
                Value::Null => String::new(),
                v => field.plain(v, &c.types),
            });
        }
        let opened = field.open(value, &c.types)?;
        let part = line.path.iter().try_fold(&opened, |at, p| match at {
            Value::Array(items) => items.get(p.parse::<usize>().ok()?),
            at => at.get(p),
        })?;
        Some(match part {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            v => serde_json::to_string_pretty(v).unwrap_or_default(),
        })
    }

    /// The filter for rows with the same value here, when this place can be filtered on.
    fn filter_of(&self, line: &Line) -> Option<Filter> {
        let c = self.content.as_ref().filter(|c| c.filters)?;
        let (field, value) = (c.fields.get(line.column)?, c.values.get(line.column)?);
        let filter = |op, value| Filter {
            column: field.name.clone(),
            path: line.path.clone(),
            op,
            value,
            on: true,
        };
        if line.path.is_empty() {
            return match value {
                Value::Null => Some(filter(Op::Null, String::new())),
                v => ops_for(&field.kind, false)
                    .contains(&Op::Is)
                    .then(|| filter(Op::Is, plain(&field.kind, v))),
            };
        }
        // The place in a list inside a message has no name in SQL.
        let listed = line.path.iter().any(|p| p.parse::<usize>().is_ok());
        let reachable = match field.kind {
            Type::Json => true,
            Type::Proto(_) => !listed,
            _ => false,
        };
        match &line.shown {
            _ if !reachable || line.parts.is_some() => None,
            Shown::Null => Some(filter(Op::Null, String::new())),
            _ => Some(filter(Op::Is, self.text_of(line)?)),
        }
    }

    fn menu(&self, index: usize, menu: PopupMenu, view: &Entity<Self>) -> PopupMenu {
        let (Some(line), Some(c)) = (self.lines.get(index), self.content.as_ref()) else {
            return menu;
        };
        let copy = |label: &str, text: String| {
            PopupMenuItem::new(label.to_string())
                .icon(IconName::Copy)
                .on_click(move |_, _, cx| ui::copy(text.clone(), cx))
        };
        let mut menu =
            menu.item(copy("Copy the value", self.text_of(line).unwrap_or_default()).action(Box::new(CopyValue)));
        let (Some(field), Some(value)) = (c.fields.get(line.column), c.values.get(line.column)) else {
            return menu;
        };
        if line.path.is_empty() {
            menu = menu
                .item(copy("Copy the value as SQL", literal(&field.kind, value)))
                .item(copy("Copy the name", field.name.clone()));
        } else {
            let path = format!("{}{}", field.name, &json_path(&line.path)[1..]);
            menu = menu.item(copy("Copy the path", path));
        }
        if let Some(filter) = self.filter_of(line) {
            let (emit, label) = (
                view.clone(),
                match filter.op {
                    Op::Null => "Only rows with NULL here",
                    _ => "Only rows with this value",
                },
            );
            menu = menu
                .separator()
                .item(
                    PopupMenuItem::new(label)
                        .icon(IconName::ListFilter)
                        .on_click(move |_, _, cx| {
                            let f = filter.clone();
                            emit.update(cx, |_, cx| cx.emit(PanelEvent::Filter(f)))
                        }),
                );
        }
        menu
    }

    fn render_line(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = cx.theme();
        let (Some(line), Some(c)) = (self.lines.get(index), self.content.as_ref()) else {
            return div().into_any_element();
        };
        let link = c
            .links
            .get(line.column)
            .cloned()
            .flatten()
            .filter(|_| line.path.is_empty());
        let at_cursor = self.cursor == Some(index);
        let has_keyboard = self.focus.is_focused(window);
        let shown = match &line.shown {
            Shown::Null => "NULL".to_string(),
            Shown::Empty => "empty text".to_string(),
            Shown::Text(t) => t.clone(),
        };
        let quiet = matches!(line.shown, Shown::Null | Shown::Empty);
        // A part inside a tree is code; the values of plain columns are text.
        let code = line.parts.is_some() || !line.path.is_empty();
        let place = line.path.iter().map(String::as_str).collect::<Vec<_>>().join(".");
        let name = c.fields[line.column].name.clone();
        let id = match place.is_empty() {
            true => format!("value-{name}"),
            false => format!("value-{name}.{place}"),
        };
        let label = match line.parts {
            Some(n) => format!(
                "{}, {}",
                line.name,
                cloud_core::format::plural(n as i128, "part", "parts")
            ),
            None => format!("{}: {shown}", line.name),
        };
        let view = cx.entity();
        let column = name.clone();
        h_flex()
            .id(ui::id(id))
            .test_support()
            .role(Role::TreeItem)
            .aria_label(label)
            .aria_selected(at_cursor)
            .when(line.parts.is_some(), |r| r.aria_expanded(line.open))
            .items_start()
            .w_full()
            .px_3()
            .py_1()
            .gap_2()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .hover(|s| s.bg(theme.list_hover))
            .when(at_cursor, |r| r.bg(theme.list_active))
            .when(at_cursor && has_keyboard, |r| r.border_color(theme.ring))
            .child(
                h_flex()
                    .w(relative(0.4))
                    .flex_none()
                    .items_start()
                    .gap_1()
                    .pl(rems(0.9 * line.path.len().min(8) as f32))
                    .child(match line.parts {
                        Some(_) => Icon::new(if line.open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .xsmall()
                        .mt_1()
                        .text_color(theme.muted_foreground)
                        .into_any_element(),
                        None => div().w_3().flex_none().into_any_element(),
                    })
                    .child(
                        v_flex()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .text_sm()
                                    .when(line.path.is_empty(), |n| n.font_weight(gpui_kit::FontWeight::MEDIUM))
                                    .when(!line.path.is_empty(), |n| n.text_color(theme.muted_foreground))
                                    .child(line.name.clone()),
                            )
                            .children(line.kind.as_ref().map(|k| {
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(k.clone())
                            })),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .child(
                        div()
                            .w_full()
                            .when(quiet, |v| v.italic().text_color(roles(cx).quiet))
                            .when(code && !quiet, |v| {
                                v.font_family(theme.mono_font_family.clone()).text_xs()
                            })
                            .map(|v| match (line.parts, line.open) {
                                (Some(n), true) => v
                                    .text_color(theme.muted_foreground)
                                    .child(cloud_core::format::plural(n as i128, "part", "parts")),
                                (Some(_), false) => v.truncate().child(shown.clone()),
                                _ => v.child(shown.clone()),
                            }),
                    )
                    .children(line.note.clone().map(|n| {
                        div()
                            .id(ui::id(format!("note-{name}")))
                            .test_support()
                            .aria_label(n.clone())
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(n)
                    }))
                    .children(link.map(|table| {
                        h_flex().pt_0p5().child(
                            Button::new(ui::id(format!("open-{name}")))
                                .xsmall()
                                .outline()
                                .icon(IconName::Link)
                                .label(format!("Open in {table}"))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(PanelEvent::Open(column.clone()))
                                })),
                        )
                    })),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.cursor = Some(index);
                this.focus.focus(window, cx);
                this.fold(index, None, cx);
                cx.notify();
            }))
            .context_menu(move |menu, _, cx| view.read(cx).menu(index, menu, &view))
            .into_any_element()
    }
}

impl Focusable for RowPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RowPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title: SharedString = match &self.content {
            Some(c) => format!("Row {}", cloud_core::format::count(c.row as i128 + 1)).into(),
            None => "No row selected".into(),
        };
        let button = |id: &'static str, icon, label: &'static str| {
            Button::new(id).ghost().small().icon(icon).accessibility_label(label)
        };
        let nothing = self.lines.is_empty() && self.content.is_some();
        v_flex()
            .id("row-panel")
            .test_support()
            .key_context("RowPanel")
            .track_focus(&self.focus)
            .size_full()
            .border_l_1()
            .border_color(cx.theme().border)
            .on_action(cx.listener(|this, _: &CursorUp, window, cx| this.step(-1, window, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &FoldCursor, _, cx| {
                if let Some(i) = this.cursor {
                    this.fold(i, Some(true), cx)
                }
            }))
            .on_action(cx.listener(|this, _: &UnfoldCursor, _, cx| {
                if let Some(i) = this.cursor {
                    this.fold(i, Some(false), cx)
                }
            }))
            .on_action(cx.listener(|_, _: &NextRow, _, cx| cx.emit(PanelEvent::Step(1))))
            .on_action(cx.listener(|_, _: &PreviousRow, _, cx| cx.emit(PanelEvent::Step(-1))))
            .on_action(cx.listener(|this, _: &ShowContextMenu, window, cx| this.keyboard_menu(window, cx)))
            .on_action(cx.listener(|_, _: &Stop, _, cx| cx.emit(PanelEvent::Close)))
            .on_action(cx.listener(|this, _: &CopyValue, _, cx| {
                let text = this.cursor.and_then(|i| this.text_of(this.lines.get(i)?));
                if let Some(t) = text {
                    ui::copy(t, cx);
                }
            }))
            .child(
                h_flex()
                    .px_3()
                    .pt_2()
                    .gap_1()
                    .child(
                        div()
                            .id("row-title")
                            .test_support()
                            .role(Role::Heading)
                            .aria_label(title.clone())
                            .flex_1()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        button("previous-row", IconName::ChevronUp, "The row before")
                            .tooltip("The row before (⌥↑)")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(-1)))),
                    )
                    .child(
                        button("next-row", IconName::ChevronDown, "The next row")
                            .tooltip("The next row (⌥↓)")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(1)))),
                    )
                    .child(
                        button("close-row", IconName::X, "Close the row panel")
                            .tooltip("Close (Esc)")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close))),
                    ),
            )
            .child(
                div().px_3().py_2().child(
                    Input::new(&self.search)
                        .id("row-search")
                        .small()
                        .cleanable(true)
                        .aria_label("Find a column or a value")
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(div().relative().flex_1().min_h_0().map(|area| {
                if nothing {
                    return area.child(crate::ui::states::empty(
                        "Nothing found in this row",
                        "The search looks at names and at values.",
                        cx,
                    ));
                }
                area.child(
                    list(
                        self.scroll.clone(),
                        cx.processor(|this, index, window, cx| this.render_line(index, window, cx)),
                    )
                    .size_full(),
                )
                .child(Scrollbar::vertical(&self.scroll))
            }))
            .children(self.open_menu.as_ref().map(|(menu, at, _)| {
                deferred(
                    anchored()
                        .position(*at)
                        .snap_to_window_with_margin(px(8.))
                        .child(menu.clone()),
                )
                .with_priority(1)
            }))
    }
}
