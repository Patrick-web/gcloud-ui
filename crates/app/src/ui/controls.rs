//! Small controls that look the same everywhere. Each gives back the toolkit's own element, so a
//! caller goes on with it as usual: `icon_button(…).tooltip(…).on_click(…)`.

use crate::ui::cards;
use crate::ui::roles::roles;
use crate::ui::row::{Row, group_heading};
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::ui::{Handler, tabular};
use cloud_core::explain::{self, Card};
use cloud_core::format::count;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, Toggle, ToggleVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{
    InlineToken, InlineTokenContext, Input, InputContent, InputGroup, InputGroupAddon, InputGroupAddonAlignment,
    InputState, Textarea, TextareaState,
};
use gpui_kit::component::select::{Select, SelectDelegate};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable, Size, ThemeStyled as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, Entity, Hsla, Rems, Role, ScrollHandle, SharedString, TestSupportExt as _, Window, deferred,
    div,
};
use std::ops::Range;
use std::rc::Rc;

/// How serious something is. It never stands alone: a word or an icon always says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Quiet,
    Good,
    /// Still going on.
    Busy,
    Warning,
    /// Production, and what cannot be undone.
    Danger,
}

impl Tone {
    pub fn text(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Tone::Quiet => theme.muted_foreground,
            Tone::Good => theme.success,
            Tone::Busy => theme.info,
            Tone::Warning => theme.warning,
            Tone::Danger => theme.danger,
        }
    }

    /// Behind a text of this tone.
    pub fn soft(self, cx: &App) -> Hsla {
        match self {
            Tone::Quiet | Tone::Good | Tone::Busy => cx.theme().muted,
            Tone::Warning => roles(cx).warning_soft,
            Tone::Danger => roles(cx).danger_soft,
        }
    }

    /// Around it.
    pub fn line(self, cx: &App) -> Hsla {
        match self {
            Tone::Quiet | Tone::Good | Tone::Busy => cx.theme().border,
            Tone::Warning => roles(cx).warning_line,
            Tone::Danger => roles(cx).danger_line,
        }
    }

    /// Nothing special has no icon.
    pub fn icon(self) -> Option<IconName> {
        match self {
            Tone::Quiet => None,
            Tone::Good => Some(IconName::CircleCheck),
            Tone::Busy => Some(IconName::Hourglass),
            Tone::Warning | Tone::Danger => Some(IconName::TriangleAlert),
        }
    }
}

/// One or two words about a thing, beside its name.
pub fn badge(tone: Tone, text: impl Into<SharedString>, cx: &App) -> Tag {
    let (fill, ink, line) = match tone {
        // Production has to be seen from the corner of the eye, so it alone is filled.
        Tone::Danger => (roles(cx).danger_fill, roles(cx).on_danger_fill, roles(cx).danger_fill),
        _ => (tone.soft(cx), tone.text(cx), tone.line(cx)),
    };
    Tag::custom(fill, ink, line).small().child(text.into())
}

/// The mark of a production project, the same wherever its name stands.
pub fn production(cx: &App) -> Tag {
    badge(Tone::Danger, "PRODUCTION", cx)
}

/// The size of a control in a bar, as high as the chosen density asks. Never `small` by itself.
pub trait Fitted: Sizable + Styled + Sized {
    fn fitted(self) -> Self {
        self.small().h(height::field())
    }

    /// The same for a field of a dialog or a form, which is larger to begin with.
    fn in_form(self) -> Self {
        self.h(height::form_field())
    }
}

impl Fitted for Button {}
impl Fitted for Input {}
impl<D: SelectDelegate + 'static> Fitted for Select<D> {}

/// A button without a word on it. `name` is spoken, and shown when the pointer rests on it.
pub fn icon_button(id: impl Into<gpui_kit::ElementId>, icon: IconName, name: impl Into<SharedString>) -> Button {
    let name: SharedString = name.into();
    Button::new(id)
        .ghost()
        .small()
        .size(height::field())
        .flex_none()
        .icon(icon)
        .accessibility_label(name.clone())
        .tooltip(name)
}

/// An icon beside the first line of a text that can have several.
pub fn line_icon(icon: impl Into<Icon>) -> Div {
    h_flex().flex_none().h(height::LINE).child(icon.into().small())
}

/// Narrows down what is below it. `name` says what it looks through.
pub fn search_field(state: &Entity<InputState>, name: impl Into<SharedString>, cx: &App) -> Input {
    let icon = Icon::new(IconName::Search).small().text_color(roles(cx).quiet);
    Input::new(state).fitted().cleanable(true).aria_label(name).prefix(icon)
}

/// What was done to a chip of a `chip_search`, with the part of the text that the chip stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum Touch {
    /// It was clicked, to change what it says.
    Change(Range<usize>),
    /// Its cross was clicked.
    Remove(Range<usize>),
}

/// A search over several lines, whose conditions can stand in it as chips: `write_chips` puts them
/// there. A chip is one thing to the keyboard, so Backspace takes a whole one away. Buttons that
/// belong to the search go behind it, with `search_buttons`.
pub fn chip_search(
    id: &'static str,
    state: &Entity<TextareaState>,
    name: impl Into<SharedString>,
    touched: impl Fn(Touch, &mut Window, &mut App) + 'static,
    cx: &App,
) -> InputGroup {
    let field = Textarea::new(state)
        .aria_label(name)
        .min_h(height::LINE)
        .token(chip)
        .on_token_click(move |event, window, cx| {
            let cross = event.bounds().right() - CROSS.to_pixels(window.rem_size());
            let touch = match event.click().position().x >= cross {
                true => Touch::Remove(event.range()),
                false => Touch::Change(event.range()),
            };
            touched(touch, window, cx);
        });
    let icon = Icon::new(IconName::Search).small().text_color(roles(cx).quiet);
    // Beside the first line, also when the search has several.
    let front = InputGroupAddon::new("search-sign")
        .self_start()
        .h(height::side_row())
        .child(icon);
    InputGroup::new(id).small().input(field).addon(front)
}

/// The buttons at the end of a `chip_search`, beside its first line.
pub fn search_buttons(buttons: impl IntoIterator<Item = impl IntoElement>) -> InputGroupAddon {
    InputGroupAddon::new("search-buttons")
        .align(InputGroupAddonAlignment::InlineEnd)
        .self_start()
        .h(height::side_row())
        .gap(space::XXS)
        .children(buttons)
}

/// One row of an `offer_list`.
pub struct Offered {
    /// Rows of one group follow each other, under its name.
    pub group: &'static str,
    pub name: SharedString,
    /// The name is something to write, and stands in code letters.
    pub code: bool,
    pub end: Option<SharedString>,
    /// All that the row shows, in words.
    pub said: SharedString,
    /// What a button at its end says that takes the row away for good. Without it there is none.
    pub remove: Option<SharedString>,
}

/// What was done to a row of an `offer_list`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Take(usize),
    Remove(usize),
}

/// What a field offers to write, in a list below it. It goes into an element that is `relative()`
/// and holds the field. The keyboard stays in the field: `cursor` is the row its arrows are on, and
/// `scroll` is kept by the caller, so that this row is always in sight.
pub fn offer_list<F: Fn(Taken, &mut Window, &mut App) + 'static>(
    id: &'static str,
    rows: Vec<Offered>,
    cursor: Option<usize>,
    scroll: &ScrollHandle,
    taken: F,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<F> {
    let taken = Rc::new(taken);
    let mut list = v_flex()
        .id(id)
        .test_support()
        .role(Role::List)
        .aria_label("Suggestions")
        .occlude()
        .popover_style(cx)
        .p(space::XS)
        .max_h(crate::ui::list_height(MOST_OFFERS, false, window))
        .overflow_y_scroll()
        .track_scroll(scroll)
        // The keyboard stays in the field while a row is clicked.
        .capture_any_mouse_down(|_, window, _| window.prevent_default());
    let (mut group, mut drawn) = ("", 0);
    for (i, row) in rows.into_iter().enumerate() {
        if row.group != group {
            group = row.group;
            list = list.child(group_heading(group, cx));
            drawn += 1;
        }
        let here = cursor == Some(i);
        if here {
            scroll.scroll_to_item(drawn);
        }
        let name = div().when(row.code, |d| d.text_code(cx)).child(row.name);
        let remove = row.remove.map(|says| {
            let taken = taken.clone();
            icon_button(crate::ui::id(format!("{id}-remove-{i}")), IconName::X, says)
                .xsmall()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    taken(Taken::Remove(i), window, cx);
                })
        });
        let line = Row::new(crate::ui::id(format!("{id}-{i}")), name, row.said)
            .cursor(here)
            .keyboard(here);
        let line = row.end.into_iter().fold(line, |line, end| line.end(end));
        let line = remove.into_iter().fold(line, |line, button| line.button(button));
        let taken = taken.clone();
        list = list.child(
            line.draw(cx)
                .cursor_pointer()
                .on_click(move |_, window, cx| taken(Taken::Take(i), window, cx)),
        );
        drawn += 1;
    }
    deferred(div().absolute().top_full().left_0().right_0().pt(space::XS).child(list)).with_priority(1)
}

/// So many rems of suggestions are shown at once. The rest is reached by scrolling.
const MOST_OFFERS: f32 = 26.;

/// The room of the cross at the end of a chip.
const CROSS: Rems = height::LINE;

/// One condition of a search, in plain words, with the cross that takes it away.
fn chip(token: &InlineTokenContext, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let (id, label) = (token.token().id().clone(), token.token().label().clone());
    let (fill, line) = match token.is_selected() {
        true => (cx.theme().selection, cx.theme().selection.alpha(1.)),
        false => (cx.theme().muted, cx.theme().border),
    };
    let cross = h_flex()
        .id(crate::ui::id(format!("remove-{id}")))
        .test_support()
        .aria_label(format!("Remove {label}"))
        .flex_none()
        .w(CROSS)
        .justify_center()
        .text_color(roles(cx).quiet)
        .child(Icon::new(IconName::X).xsmall());
    h_flex()
        .id(id)
        .test_support()
        .aria_label(label.clone())
        .h(token.line_height())
        // A chip as wide as the line would push the cursor to a second one.
        .max_w(token.available_width() - space::MD.to_pixels(window.rem_size()))
        .pl(space::SM)
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(line)
        .bg(fill)
        .child(div().min_w_0().text_ellipsis().child(label))
        .child(cross)
}

/// Writes this into a `chip_search`, with a chip over each of these parts of it. The chips are
/// named `chip-0`, `chip-1` and so on. Writing goes on behind them.
pub fn write_chips(
    field: &Entity<TextareaState>,
    text: &str,
    parts: Vec<(Range<usize>, String)>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut content = Some(InputContent::new(text.to_string()));
    for (i, (at, label)) in parts.into_iter().enumerate() {
        let token = text
            .get(at.clone())
            .map(|part| InlineToken::new(format!("chip-{i}"), part.to_string()));
        content = content
            .zip(token)
            .and_then(|(all, token)| all.with_token(at, token.with_label(label)).ok());
    }
    // What can't stand as chips stands as text: nothing of a search is ever left out.
    let content = content.unwrap_or_else(|| InputContent::new(text.to_string()));
    field.update(cx, |field, cx| {
        field.set_value(content, window, cx);
        let end = field.value().len();
        field.set_selected_range(end..end, cx);
    });
}

/// Makes the chip at this place text again, selected, so that it can be changed.
pub fn open_chip(field: &Entity<TextareaState>, at: Range<usize>, window: &mut Window, cx: &mut App) {
    field.update(cx, |field, cx| {
        let mut content = Some(InputContent::new(field.value()));
        for span in field.tokens().iter().filter(|span| span.range() != at) {
            content = content.and_then(|all| all.with_token(span.range(), span.token().clone()).ok());
        }
        if content.is_some_and(|content| field.set_tokens(content, cx).is_ok()) {
            field.set_selected_range(at, cx);
            field.focus(window, cx);
        }
    });
}

/// One of several `filters`, with how much it finds.
pub struct Filter<T> {
    pub value: T,
    pub id: &'static str,
    pub name: &'static str,
    pub found: usize,
    /// There can be more, because something is not known.
    pub least: bool,
}

impl<T> Filter<T> {
    fn shown(&self) -> String {
        format!("{}{}", count(self.found as i128), if self.least { "+" } else { "" })
    }

    fn said(&self) -> String {
        let least = if self.least { "at least " } else { "" };
        format!("{}: {least}{}", self.name, count(self.found as i128))
    }
}

/// Each narrows down what is below, one at a time. Pressing the chosen one gives everything back,
/// which is `None`. One that finds nothing stays, so that you see it was looked at.
pub fn filters<T: Copy + PartialEq + 'static>(
    id: &'static str,
    name: &'static str,
    all: impl IntoIterator<Item = Filter<T>>,
    chosen: Option<T>,
    choose: impl Fn(Option<T>, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let choose = Rc::new(choose);
    let quiet = roles(cx).quiet;
    let buttons = all.into_iter().map(move |f| {
        let choose = choose.clone();
        Toggle::new(f.id)
            .small()
            .outline()
            .px(space::SM)
            .gap(space::XS)
            .tooltip(f.said())
            .checked(chosen == Some(f.value))
            .child(f.name)
            .child(div().text_color(quiet).font_features(tabular()).child(f.shown()))
            .on_click(move |on, window, cx| choose(on.then_some(f.value), window, cx))
    });
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Group)
        .aria_label(name)
        .flex_wrap()
        .gap(space::SM)
        .px(space::MD)
        .py(space::SM)
        .border_b_1()
        .border_color(cx.theme().border)
        .text_body()
        .child(div().text_color(quiet).child(name))
        .children(buttons)
        .into_any_element()
}

/// What a choice shows, and what a screen reader says when that is more.
pub struct Way {
    shown: SharedString,
    spoken: SharedString,
    mark: Option<Hsla>,
    icon: Option<IconName>,
}

impl Way {
    /// A picture in place of the word. The name is on hover and is what is read out.
    pub fn pictured(name: &'static str, icon: IconName) -> Self {
        Self {
            icon: Some(icon),
            ..name.into()
        }
    }

    /// With a dot in this colour before the word.
    pub fn marked(name: &'static str, colour: Hsla) -> Self {
        Self {
            mark: Some(colour),
            ..name.into()
        }
    }
}

impl From<&'static str> for Way {
    fn from(name: &'static str) -> Self {
        Self {
            shown: name.into(),
            spoken: name.into(),
            mark: None,
            icon: None,
        }
    }
}

/// Shown, then spoken.
impl From<(String, String)> for Way {
    fn from((shown, spoken): (String, String)) -> Self {
        Self {
            shown: shown.into(),
            spoken: spoken.into(),
            mark: None,
            icon: None,
        }
    }
}

/// A choice between two to five values, such as how to look at a result.
pub fn segments<T: Copy + PartialEq + 'static>(
    id: &'static str,
    values: impl IntoIterator<Item = (T, impl Into<Way>)>,
    chosen: T,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    // The toolkit has its own heights for tabs. Its small one leaves no room above and below a
    // word, so this starts one up, and goes one further when the density asks for room.
    let size = match height::roomier(Rems(0.)).0 > 0. {
        true => Size::Large,
        false => Size::Medium,
    };
    let bar = TabBar::new("ways").segmented().with_size(size);
    ways(bar, id, space::line_pad(space::SM), false, values, chosen, choose)
}

/// `segments` that take all the width, each as wide as the others.
pub fn full_segments<T: Copy + PartialEq + 'static>(
    id: &'static str,
    values: impl IntoIterator<Item = (T, impl Into<Way>)>,
    chosen: T,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    let size = match height::roomier(Rems(0.)).0 > 0. {
        true => Size::Large,
        false => Size::Medium,
    };
    let bar = TabBar::new("ways").segmented().with_size(size).w_full();
    ways(bar, id, space::XS, true, values, chosen, choose)
}

/// The parts of a tool, drawn as the tabs of documents are, at the left of a `header::Header`.
pub fn folder_tabs<T: Copy + PartialEq + 'static>(
    id: &'static str,
    parts: impl IntoIterator<Item = (T, impl Into<Way>)>,
    shown: T,
    show: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    // The toolkit paints the bar grey, which shows as a box around the tabs in a header.
    let bar = TabBar::new("ways").folder().bg(gpui_kit::transparent_black());
    carded(bar, id, space::SM, parts, shown, show)
}

/// The parts of one thing, such as its data and its schema. A line marks the one that is shown.
pub fn views<T: Copy + PartialEq + 'static>(
    id: &'static str,
    parts: impl IntoIterator<Item = (T, impl Into<Way>)>,
    shown: T,
    show: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    carded(underlined(), id, space::SM, parts, shown, show)
}

/// The same with less room around the words, for many parts in a small window with large text.
pub fn tight_views<T: Copy + PartialEq + 'static>(
    id: &'static str,
    parts: impl IntoIterator<Item = (T, impl Into<Way>)>,
    shown: T,
    show: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    carded(underlined(), id, space::XS, parts, shown, show)
}

/// The parts of one thing with the "?" that explains the one that is shown. While "What is this?"
/// is on, a part is explained instead of shown.
fn underlined() -> TabBar {
    TabBar::new("ways").underline().small()
}

fn carded<T: Copy + PartialEq + 'static>(
    bar: TabBar,
    id: &'static str,
    room: Rems,
    parts: impl IntoIterator<Item = (T, impl Into<Way>)>,
    shown: T,
    show: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    let parts: Vec<(T, Way)> = parts.into_iter().map(|(v, name)| (v, name.into())).collect();
    let cards: Vec<(T, &'static Card)> = parts
        .iter()
        .filter_map(|(v, way)| Some((*v, explain::card(id, &way.spoken)?)))
        .collect();
    let now = parts
        .iter()
        .find(|(v, _)| *v == shown)
        .map(|(_, way)| way.spoken.clone());
    let show = Rc::new(show);
    let chosen = cards.clone();
    let press = show.clone();
    let choose = move |value: &T, window: &mut Window, cx: &mut App| {
        let card = chosen.iter().find(|(v, _)| v == value);
        match card {
            Some((_, card)) if cards::asking(cx) => cards::open(card, window, cx),
            _ => press(value, window, cx),
        }
    };
    let mark = cards::Mark::new(
        id,
        now,
        cards.into_iter().map(|(v, card)| {
            let show = show.clone();
            let go: Handler = Rc::new(move |window: &mut Window, cx: &mut App| show(&v, window, cx));
            (card, go)
        }),
    );
    ways(bar, id, room, false, parts, shown, choose)
        .items_center()
        // In a narrow place the "?" goes below the tabs, and is not cut off.
        .flex_shrink(1.)
        .min_w_0()
        .flex_wrap()
        .child(mark)
}

fn ways<T: Copy + PartialEq + 'static>(
    bar: TabBar,
    id: &'static str,
    room: Rems,
    fill: bool,
    ways: impl IntoIterator<Item = (T, impl Into<Way>)>,
    chosen: T,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    let (values, names): (Vec<T>, Vec<Way>) = ways.into_iter().map(|(v, name)| (v, name.into())).unzip();
    // What is chosen can be none of them: then none is pressed in.
    let at = values.iter().position(|v| *v == chosen);
    // In a row, so that it is only as wide as its words also when it stands in a column.
    let bar = bar
        .when_some(at, |bar, at| bar.selected_index(at))
        .children(names.into_iter().map(|way| {
            let dot = |colour| div().size(space::SM).mr(space::SM).rounded_full().bg(colour);
            // Said here, because a taller tab of the toolkit has larger words too.
            let tab = Tab::new().px(room).aria_label(way.spoken);
            let tab = match way.icon {
                Some(icon) => tab.child(
                    div()
                        .id(way.shown.clone())
                        .child(Icon::new(icon))
                        .tooltip(crate::ui::tip(way.shown)),
                ),
                None => tab.child(div().text_label().child(way.shown)),
            };
            let tab = tab.when(fill, |tab| tab.flex_1());
            tab.when_some(way.mark, |tab, colour| tab.prefix(dot(colour)))
        }))
        .on_click(move |i, window, cx| {
            if let Some(value) = values.get(*i) {
                choose(value, window, cx)
            }
        });
    h_flex()
        .flex_none()
        .when(fill, |row| row.w_full())
        .child(div().id(id).test_support().when(fill, |of| of.flex_1()).child(bar))
}

/// The mark of a row, such as its icon or its number. A tick box takes its place while the pointer is
/// on the row, and for as long as several rows are selected.
#[derive(IntoElement)]
pub struct Tick {
    row: usize,
    name: SharedString,
    mark: AnyElement,
    group: &'static str,
    selected: bool,
    several: bool,
    on_click: Option<Handler>,
}

impl Tick {
    pub fn new(row: usize, name: impl Into<SharedString>, mark: impl IntoElement) -> Self {
        Self {
            row,
            name: name.into(),
            mark: mark.into_any_element(),
            group: "",
            selected: false,
            several: false,
            on_click: None,
        }
    }

    /// The name of the group that the whole row is.
    pub fn group(mut self, group: &'static str) -> Self {
        self.group = group;
        self
    }

    pub fn selected(mut self, selected: bool, several: bool) -> Self {
        self.selected = selected;
        self.several = several;
        self
    }

    pub fn on_click(mut self, on_click: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }
}

impl RenderOnce for Tick {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let stays = self.selected && self.several;
        let on_click = self.on_click;
        h_flex()
            .relative()
            .size_full()
            .justify_center()
            .px(space::SM)
            .child(
                div()
                    .when(stays, |d| d.invisible())
                    .group_hover(self.group, |s| s.invisible())
                    .child(self.mark),
            )
            .child(
                h_flex()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .when(!stays, |d| d.invisible())
                    .group_hover(self.group, |s| s.visible())
                    .child(
                        Checkbox::new(crate::ui::id(format!("tick-{}", self.row)))
                            .small()
                            .checked(self.selected)
                            .accessibility_label(self.name)
                            .tab_stop(false)
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                if let Some(on_click) = &on_click {
                                    on_click(window, cx)
                                }
                            }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_never_shows_an_uncertain_number_as_a_certain_one() {
        let filter = |found, least| Filter {
            value: (),
            id: "f",
            name: "Public",
            found,
            least,
        };
        for (found, least, shown, said) in [
            (0, false, "0", "Public: 0"),
            (0, true, "0+", "Public: at least 0"),
            (1204, true, "1,204+", "Public: at least 1,204"),
        ] {
            assert_eq!(filter(found, least).shown(), shown);
            assert_eq!(filter(found, least).said(), said);
        }
    }
}
