//! The line in which a filter is filled in, and the picker of columns.

use super::actions::{CursorDown, CursorUp, Stop};
use super::grid::Grid;
use crate::ui;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::search_field;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::spanner::filter::{Bound, Filter, Op, condition, json_path, ops_for, parse_path};
use cloud_core::spanner::proto::{Inside, Types};
use cloud_core::spanner::schema::{Table, fits};
use cloud_core::spanner::value::Type;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IndexPath, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Rems, Role, SharedString, Subscription,
    TestSupportExt as _, Window, div, rems,
};
use std::ops::Range;
use std::sync::Arc;

/// The parts of one line of a filter.
const COLUMN: Rems = rems(13.);
const PATH: Rems = rems(11.);
const OPERATOR: Rems = rems(9.);
const VALUE: Range<Rems> = rems(12.)..rems(26.);
/// A list with the names of all columns.
const COLUMNS: Rems = rems(20.);

/// So many fields are offered at once.
const MOST: usize = 12;

/// `Status is LATE`
pub fn label(f: &Filter) -> String {
    let path = &json_path(&f.path)[1..];
    let value = match (f.op.needs_value(), f.value.is_empty()) {
        (false, _) => String::new(),
        (true, true) => " \"\"".into(),
        (true, false) => format!(" {}", f.value),
    };
    format!("{}{path} {}{value}", f.column, f.op.label())
}

pub enum FilterEvent {
    Apply(Filter),
    Cancel,
}

type Choices = SelectState<SearchableVec<SharedString>>;

pub struct FilterEditor {
    table: Arc<Table>,
    types: Types,
    column: Entity<Choices>,
    /// The closed box itself, not the search in its list.
    column_box: FocusHandle,
    op_box: FocusHandle,
    /// The offered field that the arrow keys chose.
    at: Option<usize>,
    /// It was pointed out that there is no value, so going on means empty text.
    asked: bool,
    path: Entity<InputState>,
    op: Entity<Choices>,
    ops: Vec<Op>,
    value: Entity<InputState>,
    /// A filter that was switched off stays off while it is changed.
    on: bool,
    wrong: Option<String>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<FilterEvent> for FilterEditor {}

fn names(items: impl IntoIterator<Item = String>) -> SearchableVec<SharedString> {
    SearchableVec::new(items.into_iter().map(SharedString::from).collect::<Vec<_>>())
}

impl FilterEditor {
    pub fn new(
        table: Arc<Table>,
        types: Types,
        start: Option<Filter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let columns: Vec<String> = table.columns.iter().map(|c| c.name.clone()).collect();
        let at = start.as_ref().and_then(|f| columns.iter().position(|c| *c == f.column));
        let column = cx.new(|cx| {
            SelectState::new(
                names(columns),
                Some(IndexPath::default().row(at.unwrap_or(0))),
                window,
                cx,
            )
            .searchable(true)
        });
        let op = cx.new(|cx| SelectState::new(names([]), None, window, cx));
        let text = |s: String, hint: &str, window: &mut Window, cx: &mut Context<Self>| {
            let hint = hint.to_string();
            cx.new(|cx| InputState::new(window, cx).default_value(s).placeholder(hint))
        };
        let path = start
            .as_ref()
            .map(|f| json_path(&f.path)[1..].trim_start_matches('.').to_string());
        let path = text(path.unwrap_or_default(), "Field, such as a.b", window, cx);
        let value = text(
            start.as_ref().map(|f| f.value.clone()).unwrap_or_default(),
            "Value",
            window,
            cx,
        );
        let enter =
            |this: &mut Self, _: &Entity<InputState>, e: &InputEvent, window: &mut Window, cx: &mut Context<Self>| {
                match e {
                    InputEvent::PressEnter { .. } => this.apply(window, cx),
                    InputEvent::Change => {
                        this.wrong = None;
                        this.asked = false;
                        cx.notify();
                    }
                    _ => {}
                }
            };
        let subscriptions = vec![
            cx.subscribe_in(&column, window, |this, _, _: &SelectEvent<_>, window, cx| {
                this.set_ops(None, window, cx);
                this.next_field(window, cx);
            }),
            cx.subscribe_in(&op, window, |this, _, _: &SelectEvent<_>, window, cx| {
                this.wrong = None;
                this.next_field(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&path, window, move |this, state, e: &InputEvent, window, cx| {
                if matches!(e, InputEvent::PressEnter { .. })
                    && let Some(field) = this.marked(cx)
                {
                    this.take_field(&field, window, cx);
                    return;
                }
                enter(this, state, e, window, cx);
                if matches!(e, InputEvent::Change) {
                    this.at = None;
                    // A whole JSON value can only be NULL or not; a field in it can be compared.
                    let op = this.op(cx);
                    this.set_ops(op, window, cx);
                }
            }),
            cx.subscribe_in(&value, window, enter),
        ];
        let mut this = Self {
            table,
            types,
            column_box: column.focus_handle(cx),
            op_box: op.focus_handle(cx),
            at: None,
            asked: start.is_some(),
            column,
            path,
            op,
            ops: vec![],
            value,
            on: start.as_ref().is_none_or(|f| f.on),
            wrong: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.set_ops(start.map(|f| f.op), window, cx);
        this
    }

    fn chosen(&self, cx: &App) -> Option<(String, Type)> {
        let name = self.column.read(cx).selected_value()?.to_string();
        let kind = self.table.column(&name)?.kind.clone();
        Some((name, kind))
    }

    fn has_fields(&self, cx: &App) -> bool {
        matches!(self.chosen(cx), Some((_, Type::Json | Type::Proto(_))))
    }

    fn op(&self, cx: &App) -> Option<Op> {
        let label = self.op.read(cx).selected_value()?.clone();
        self.ops.iter().copied().find(|o| label == o.label())
    }

    /// The operators that fit the column, keeping the chosen one when it still does.
    fn set_ops(&mut self, wanted: Option<Op>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, kind)) = self.chosen(cx) else { return };
        // A message is filtered on one of its fields, so those operators are there from the start.
        let inside = self.has_fields(cx) && wanted.is_none_or(|w| w.needs_value());
        let inside = inside || !self.path.read(cx).value().trim().is_empty();
        self.ops = ops_for(&kind, inside);
        let at = wanted.and_then(|w| self.ops.iter().position(|o| *o == w)).unwrap_or(0);
        let labels = names(self.ops.iter().map(|o| o.label().to_string()));
        self.op.update(cx, |s, cx| {
            s.set_items(labels, window, cx);
            s.set_selected_index(Some(IndexPath::default().row(at)), window, cx);
        });
        self.wrong = None;
        cx.notify();
    }

    /// Where typing goes on after a choice.
    fn next_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.has_fields(cx) && self.path.read(cx).value().is_empty();
        let value = self.op(cx).is_some_and(Op::needs_value);
        let target = match (path, value) {
            (true, _) => self.path.focus_handle(cx),
            (_, true) => self.value.focus_handle(cx),
            _ => self.focus.clone(),
        };
        // After the list has closed and given the keyboard back.
        window.defer(cx, move |window, cx| target.focus(window, cx));
    }

    pub fn start(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.column.update(cx, |s, cx| s.focus(window, cx));
    }

    pub fn focus_value(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.next_field(window, cx);
    }

    /// Letters typed on the closed box search in its list. The kit drops them.
    fn type_ahead(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mods = e.keystroke.modifiers;
        let letter = e.keystroke.key_char.as_ref();
        let is_letter = letter.is_some_and(|c| c.chars().all(|c| c.is_alphanumeric() || c == '_'));
        if !self.column_box.is_focused(window) || !is_letter || mods.platform || mods.control {
            return;
        }
        cx.stop_propagation();
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
        let key = e.keystroke.clone();
        // Its search box exists only once the list is drawn.
        window.on_next_frame(move |window, cx| {
            window.dispatch_keystroke(key, cx);
        });
        window.refresh();
    }

    /// What can follow the names that are typed so far.
    fn fields(&self, cx: &App) -> Vec<Inside> {
        let Some((_, Type::Proto(message))) = self.chosen(cx) else {
            return vec![];
        };
        let text = self.path.read(cx).value();
        let (before, word) = text.rsplit_once('.').unwrap_or(("", &text));
        let mut all = self.types.fields(&message, &parse_path(before)).unwrap_or_default();
        all.retain(|f| fits(&f.name, word));
        // A finished name needs no offer.
        all.retain(|f| f.opens || f.name != word);
        all
    }

    /// The offered field that Enter takes: the one chosen with the arrows, or the first that fits
    /// what is typed.
    fn marked(&self, cx: &App) -> Option<Inside> {
        let mut all = self.fields(cx);
        all.truncate(MOST);
        let text = self.path.read(cx).value();
        let typed = text.rsplit('.').next().is_some_and(|w| !w.is_empty());
        let at = self.at.or(typed.then_some(0))?;
        (!all.is_empty()).then(|| all.swap_remove(at.min(all.len() - 1)))
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.fields(cx).len().min(MOST) as isize - 1;
        if last < 0 || !self.path.focus_handle(cx).is_focused(window) {
            cx.propagate();
            return;
        }
        let typed = self.marked(cx).is_some();
        let now = self.at.map_or(if typed { 0 } else { -1 }, |a| a as isize);
        self.at = Some((now + by).clamp(0, last) as usize);
        cx.notify();
    }

    /// A letter on the closed operator box goes to the next operator that starts with it.
    fn type_operator(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mods = e.keystroke.modifiers;
        let Some(letter) = e
            .keystroke
            .key_char
            .as_ref()
            .filter(|_| !mods.platform && !mods.control)
        else {
            return;
        };
        if !self.op_box.is_focused(window) {
            return;
        }
        let now = self.ops.iter().position(|o| Some(*o) == self.op(cx)).unwrap_or(0);
        let fits = |i: &usize| self.ops[*i].label().to_lowercase().starts_with(&letter.to_lowercase());
        let next = (now + 1..self.ops.len())
            .chain(0..=now)
            .find(|i| *i < self.ops.len() && fits(i));
        if let Some(next) = next {
            cx.stop_propagation();
            self.op.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::default().row(next)), window, cx);
            });
            self.wrong = None;
            cx.notify();
        }
    }

    fn take_field(&mut self, field: &Inside, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.path.read(cx).value();
        let before = text.rfind('.').map_or("", |i| &text[..=i]);
        let end = if field.opens { "." } else { "" };
        let text = format!("{before}{}{end}", field.name);
        self.path.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.focus(window, cx);
        });
        if !field.opens {
            self.next_field(window, cx);
        }
        self.at = None;
        self.wrong = None;
        cx.notify();
    }

    fn render_fields(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let marked = self.marked(cx);
        let all = self.fields(cx);
        let more = all.len().saturating_sub(MOST);
        (!all.is_empty()).then(|| {
            h_flex()
                .id("filter-fields")
                .test_support()
                .role(Role::Group)
                .aria_label("Fields")
                .w_full()
                .flex_wrap()
                .gap(space::XS)
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child("Fields")
                .children(all.into_iter().take(MOST).map(|f| {
                    let label = if f.opens {
                        format!("{}…", f.name)
                    } else {
                        f.name.clone()
                    };
                    let is_marked = marked.as_ref() == Some(&f);
                    Button::new(ui::id(format!("field-{}", f.name)))
                        .xsmall()
                        .outline()
                        .selected(is_marked)
                        .label(label)
                        .tooltip(f.kind.clone())
                        .on_click(cx.listener(move |this, _, window, cx| this.take_field(&f, window, cx)))
                }))
                .children((more > 0).then(|| format!("and {more} more")))
        })
    }

    /// Enum values can be typed by name.
    fn numbers(&self, kind: &Type, text: &str) -> String {
        let Type::Enum(name) = kind else {
            return text.to_string();
        };
        let parts = text.split(',').map(|p| {
            let p = p.trim();
            self.types.enum_number(name, p).map_or(p.to_string(), |n| n.to_string())
        });
        parts.collect::<Vec<_>>().join(", ")
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((column, kind)), Some(op)) = (self.chosen(cx), self.op(cx)) else {
            return;
        };
        let path = match self.has_fields(cx) {
            true => parse_path(&self.path.read(cx).value()),
            false => vec![],
        };
        if path.is_empty() && op.needs_value() && self.has_fields(cx) {
            self.wrong = Some("Type which field to look at".into());
            cx.notify();
            return;
        }
        if let Type::Proto(message) = &kind
            && let Err(why) = self.types.check_path(message, &path)
        {
            self.wrong = Some(why);
            cx.notify();
            return;
        }
        let value = match op.needs_value() {
            true => self.numbers(&kind, &self.value.read(cx).value()),
            false => String::new(),
        };
        let filter = Filter {
            column,
            path,
            op,
            value,
            on: self.on,
        };
        match condition(&self.table, &filter, &mut Bound::default()) {
            Ok(_) if op.needs_value() && filter.value.is_empty() && !std::mem::replace(&mut self.asked, true) => {
                self.wrong = Some("Type a value, or press Enter again for empty text".into());
                self.value.update(cx, |s, cx| s.focus(window, cx));
                cx.notify();
            }
            Ok(_) => cx.emit(FilterEvent::Apply(filter)),
            Err(why) => {
                self.wrong = Some(why);
                cx.notify();
            }
        }
    }
}

impl Focusable for FilterEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for FilterEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let needs_value = self.op(cx).is_some_and(Op::needs_value);
        let kind = self.chosen(cx).map(|(_, k)| k.name()).unwrap_or_default();
        h_flex()
            .id("filter-line")
            .test_support()
            .role(Role::Group)
            .aria_label("Filter")
            .key_context("FilterLine")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Stop, _, cx| cx.emit(FilterEvent::Cancel)))
            .on_action(cx.listener(|this, _: &CursorUp, window, cx| this.step(-1, window, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, window, cx| this.step(1, window, cx)))
            .w_full()
            .items_start()
            .flex_wrap()
            .gap(space::SM)
            .child(
                div().w(COLUMN).on_key_down(cx.listener(Self::type_ahead)).child(
                    Select::new(&self.column)
                        .id("filter-column")
                        .fitted()
                        .accessibility_label("Column")
                        .search_placeholder("Find a column")
                        .menu_width(COLUMNS),
                ),
            )
            .when(self.has_fields(cx), |row| {
                row.child(
                    div().w(PATH).child(
                        Input::new(&self.path)
                            .id("filter-path")
                            .fitted()
                            .aria_label("Field inside the column"),
                    ),
                )
            })
            .child(
                div().on_key_down(cx.listener(Self::type_operator)).w(OPERATOR).child(
                    Select::new(&self.op)
                        .id("filter-op")
                        .fitted()
                        .accessibility_label("Operator"),
                ),
            )
            .when(needs_value, |row| {
                row.child(
                    v_flex()
                        .min_w(VALUE.start)
                        .flex_1()
                        .max_w(VALUE.end)
                        .gap(space::XS)
                        .child(
                            Input::new(&self.value)
                                .id("filter-value")
                                .fitted()
                                .aria_label(format!("Value, {kind}")),
                        ),
                )
            })
            .child(
                Button::new("filter-apply")
                    .fitted()
                    .primary()
                    .label("Filter")
                    .on_click(cx.listener(|this, _, window, cx| this.apply(window, cx))),
            )
            .child(
                Button::new("filter-cancel")
                    .fitted()
                    .ghost()
                    .label("Cancel")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FilterEvent::Cancel))),
            )
            .children(self.wrong.clone().map(|w| div().w_full().child(wrong(w, cx))))
            .children(self.render_fields(cx))
    }
}

fn wrong(text: String, cx: &App) -> impl IntoElement + use<> {
    div()
        .id("filter-wrong")
        .test_support()
        .role(Role::Alert)
        .aria_label(text.clone())
        .text_body()
        .text_color(cx.theme().danger)
        .child(text)
}

/// Which columns are shown.
pub struct ColumnPicker {
    grid: Entity<Grid>,
    search: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl ColumnPicker {
    pub fn new(grid: Entity<Grid>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a column"));
        let subscriptions = vec![
            cx.observe(&grid, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            grid,
            search,
            _subscriptions: subscriptions,
        }
    }

    pub fn opened(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
    }
}

impl Focusable for ColumnPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Render for ColumnPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.search.read(cx).value().to_lowercase();
        let all = self.grid.read(cx).choices(cx);
        let last = all.iter().filter(|c| c.1).count() < 2;
        let found: Vec<(String, bool)> = all
            .into_iter()
            .filter(|(n, _)| n.to_lowercase().contains(search.trim()))
            .collect();
        let none = found.is_empty();
        v_flex()
            .w(COLUMNS)
            .gap(space::SM)
            .child(search_field(&self.search, "Find a column", cx).id("column-search"))
            .child(
                v_flex()
                    .id("column-choices")
                    .max_h(ui::list_height(20., false, window))
                    .overflow_y_scroll()
                    .gap(space::XXS)
                    .when(none, |l| {
                        l.child(
                            div()
                                .p(space::SM)
                                .text_body()
                                .text_color(cx.theme().muted_foreground)
                                .child("No column has this in its name."),
                        )
                    })
                    .children(found.into_iter().map(|(name, shown)| {
                        let grid = self.grid.clone();
                        div().px(space::XS).py(space::XXS).child(
                            Checkbox::new(ui::id(format!("column-{name}")))
                                .label(name.clone())
                                .accessibility_label(format!("Show {name}"))
                                .checked(shown)
                                // One column always stays.
                                .disabled(shown && last)
                                .on_click(move |on, _, cx| {
                                    let (on, name) = (*on, name.clone());
                                    grid.update(cx, |g, cx| {
                                        g.edit_columns(
                                            |c| {
                                                c.hidden.retain(|h| *h != name);
                                                if !on {
                                                    c.hidden.push(name);
                                                }
                                            },
                                            cx,
                                        )
                                    })
                                }),
                        )
                    })),
            )
            .child(
                h_flex()
                    .gap(space::SM)
                    .child(
                        Button::new("all-columns")
                            .fitted()
                            .label("Show all")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.grid.update(cx, |g, cx| g.edit_columns(|c| c.hidden.clear(), cx));
                            })),
                    )
                    .child(
                        Button::new("reset-columns")
                            .fitted()
                            .ghost()
                            .label("Reset order and widths")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.grid.update(cx, |g, cx| {
                                    g.edit_columns(
                                        |c| {
                                            c.order.clear();
                                            c.widths.clear();
                                        },
                                        cx,
                                    )
                                });
                            })),
                    ),
            )
    }
}
