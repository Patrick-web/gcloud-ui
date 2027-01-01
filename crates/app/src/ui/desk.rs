//! A list with a panel beside it, as a page of a tool has it: the search, the keys that work on
//! them, the bar about what is missing or old, and the words below.

use crate::clock;
use crate::load::Load;
use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::export::{self, Exports, Sheet};
use crate::ui::listing::{self, Head, Listing, ListingEvent};
use crate::ui::note::Note;
use crate::ui::split::{Span, Split};
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::error::Remedy;
use cloud_core::format::ago;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::menu::{PopupMenu, ShowContextMenu};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, DismissEvent, Div, Entity, FocusHandle, Focusable, Role, SharedString, Subscription,
    TestSupportExt as _, Window, div,
};
use time::OffsetDateTime;

/// The panel when it was never dragged, and the window that has room for it and the list. In the size
/// of the text.
const PANEL: f32 = 28.;
const BOTH: f32 = 72.;
/// A search grows to this many lines, then it scrolls.
const MOST_LINES: usize = 6;

/// What stands beside the list and shows one row of it.
pub trait Side: Render + Focusable {
    /// Forgets what it shows.
    fn restart(&mut self, cx: &mut Context<Self>);
    /// One step back inside it. False when it was at its start.
    fn back(&mut self, cx: &mut Context<Self>) -> bool;
}

/// Says how wide the panel was left.
pub type ReadWidth = Box<dyn Fn(&App) -> Option<f32>>;
/// Remembers how wide the panel is now.
pub type KeepWidth = Box<dyn Fn(f32, &mut App)>;

/// How wide the panel is. The tool remembers it.
pub struct Width {
    pub id: &'static str,
    pub read: ReadWidth,
    pub keep: KeepWidth,
}

pub struct Desk<S> {
    pub search: Entity<InputState>,
    /// The search of a page whose searches run over several lines. It takes the place of `search`.
    pub lines: Option<Entity<TextareaState>>,
    pub listing: Entity<Listing>,
    pub panel: Entity<S>,
    split: Split,
    width: ReadWidth,
    saving: Load<()>,
    /// The menu of a row, opened by a key on the panel that covers the list.
    menu: Option<(Entity<PopupMenu>, Subscription)>,
}

impl<S: Side> Desk<S> {
    pub fn new<P: Page<Side = S>>(
        panel: Entity<S>,
        find: &'static str,
        name: &'static str,
        heads: Vec<Head>,
        width: Width,
        window: &mut Window,
        cx: &mut Context<P>,
    ) -> (Self, Vec<Subscription>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(find));
        let listing = cx.new(|cx| Listing::new(name, heads, window, cx).with_details(cx));
        let split = Split::right(width.id, cx).keep(width.keep);
        let subscriptions = vec![
            cx.subscribe_in(&listing, window, on_listing::<P>),
            cx.subscribe(&search, |page: &mut P, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    page.arrange(cx);
                }
            }),
        ];
        let desk = Self {
            search,
            lines: None,
            listing,
            panel,
            split,
            width: width.read,
            saving: Load::default(),
            menu: None,
        };
        (desk, subscriptions)
    }

    /// Makes the search a field that grows over several lines. Enter still asks, and Shift+Enter
    /// starts a line.
    pub fn several_lines<P: Page<Side = S>>(
        &mut self,
        find: &'static str,
        window: &mut Window,
        cx: &mut Context<P>,
    ) -> Subscription {
        let lines = cx.new(|cx| {
            let field = TextareaState::new(window, cx).placeholder(find);
            field.auto_grow(1, MOST_LINES).submit_on_enter(true)
        });
        let changed = cx.subscribe(&lines, |page: &mut P, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                page.arrange(cx);
            }
        });
        self.lines = Some(lines);
        changed
    }

    /// Puts this into the search box, before there is a list to search.
    pub fn write<P>(&self, text: &str, window: &mut Window, cx: &mut Context<P>) {
        match &self.lines {
            Some(lines) => lines.update(cx, |s, cx| s.set_value(text, window, cx)),
            None => self.search.update(cx, |s, cx| s.set_value(text, window, cx)),
        }
    }

    pub fn query(&self, cx: &App) -> String {
        match &self.lines {
            Some(lines) => lines.read(cx).value().trim().to_string(),
            None => self.search.read(cx).value().trim().to_string(),
        }
    }

    /// Where one writes a search.
    pub fn field(&self, cx: &App) -> FocusHandle {
        match &self.lines {
            Some(lines) => lines.focus_handle(cx),
            None => self.search.focus_handle(cx),
        }
    }

    pub fn selected(&self, cx: &App) -> Option<String> {
        self.listing.read(cx).selected(cx)
    }
}

/// One page: a list with a panel beside it. The keyboard starts in its search.
pub trait Page: Render + Focusable + Sized + 'static {
    type Side: Side;
    /// The name that the keys of the tool are bound to.
    const KEYS: &'static str;
    /// Escape leaves the search: there it is more than a filter of what is on screen.
    const KEEPS_SEARCH: bool = false;
    /// The narrowest window that has room for the list beside the panel, in the size of the text.
    const BOTH: f32 = BOTH;

    /// How much the list has, said below it.
    fn counted(&self, _: &App) -> Option<(&'static str, String)> {
        None
    }

    /// The columns that stand before the list, when the page is shown in columns.
    fn before(&self, _: &App) -> Vec<Entity<Listing>> {
        vec![]
    }

    /// Said in the last column while nothing is picked.
    fn nothing_chosen(&self) -> &'static str {
        "Nothing chosen"
    }

    /// The whole of the last column while nothing is picked.
    fn resting(&mut self, cx: &mut Context<Self>) -> AnyElement {
        states::empty(
            IconName::MousePointerClick,
            self.nothing_chosen(),
            "One click shows it here.",
            cx,
        )
        .into_any_element()
    }

    fn desk(&self) -> &Desk<Self::Side>;
    fn desk_mut(&mut self) -> &mut Desk<Self::Side>;

    /// The keyboard left a search that stays. What was written and never searched for is let go.
    fn left_search(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    /// Lists again what the search and the filter ask for.
    fn arrange(&mut self, cx: &mut Context<Self>);
    /// What stands above the list. It keeps the whole width, so nothing moves when the panel opens.
    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement>;
    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement;

    /// Shows this row in the panel.
    fn open(&mut self, row: &str, cx: &mut Context<Self>);
    fn is_open(&self) -> bool;
    /// A row was opened with Return, not followed by the arrows.
    fn entered(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    /// Forgets what the panel shows.
    fn shut(&mut self);
    /// The search or the filter leaves out what the panel shows. It is not gone, that is another thing.
    fn hides_open(&self, cx: &App) -> bool;

    /// Does what was chosen from the menu of a row.
    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>);
    /// These lines are on screen.
    fn seen(&mut self, _: &[String], _: &mut Context<Self>) {}
    /// There is something to export.
    fn listed(&self, cx: &App) -> bool {
        self.desk().listing.read(cx).len(cx) > 0
    }
    /// What is on screen, for a file.
    fn sheet(&self, cx: &App) -> Sheet;

    /// What this list never has, however much was read.
    fn left_out(&self) -> (&'static str, &'static str);
    /// When the oldest was read of what is on screen. `None` when nothing was.
    fn read_at(&self, cx: &App) -> Option<OffsetDateTime>;

    /// Lets go of the filter. False when there was none.
    fn widen(&mut self, cx: &mut Context<Self>) -> bool;
    /// Stops what is still loading. False when nothing was.
    fn cancel(&mut self, cx: &mut Context<Self>) -> bool;
}

impl<P: Page> Exports for P {
    const KEYS: &'static str = <P as Page>::KEYS;

    fn saving(&self) -> &Load<()> {
        &self.desk().saving
    }

    fn saving_mut(&mut self) -> &mut Load<()> {
        &mut self.desk_mut().saving
    }

    fn ready(&self, cx: &App) -> bool {
        self.listed(cx)
    }

    fn sheet(&self, cx: &App) -> Sheet {
        Page::sheet(self, cx)
    }
}

fn on_listing<P: Page>(
    page: &mut P,
    _: &Entity<Listing>,
    event: &ListingEvent,
    window: &mut Window,
    cx: &mut Context<P>,
) {
    match event {
        ListingEvent::Act { row, act } => page.choose(row, act, window, cx),
        ListingEvent::Open { row } => {
            page.open(row, cx);
        }
        // The panel follows the keyboard and the pointer.
        ListingEvent::Moved { .. } if page.is_open() => open_selected(page, cx),
        ListingEvent::Seen { rows } => page.seen(rows, cx),
        _ => {}
    }
}

/// Searches the page for this text.
pub fn search<P: Page>(page: &mut P, text: &str, window: &mut Window, cx: &mut Context<P>) {
    page.desk().write(text, window, cx);
    page.arrange(cx);
}

/// Shows the selected row in the panel.
pub fn open_selected<P: Page>(page: &mut P, cx: &mut Context<P>) {
    // Enter right after typing opens the first that was found.
    let found = || {
        let desk = page.desk();
        let first = desk.listing.read(cx).ids(cx).next().map(str::to_string);
        first.filter(|_| !desk.query(cx).is_empty())
    };
    if let Some(row) = page.desk().selected(cx).or_else(found) {
        page.open(&row, cx);
    }
}

/// The row above or below.
pub fn step<P: Page>(page: &mut P, by: isize, cx: &mut Context<P>) {
    page.desk().listing.update(cx, |l, cx| l.step(by, cx));
}

/// Closes the panel when the list was narrowed to something else. A command that is copied from it
/// would else be about another account than the one that was searched for.
pub fn keep_to_list<P: Page>(page: &mut P, cx: &mut Context<P>) {
    if page.is_open() && page.hides_open(cx) {
        page.shut();
        page.desk().panel.update(cx, |p, cx| p.restart(cx));
    }
}

/// Without room for both, an open panel covers the list.
fn covers<P: Page>(page: &P, window: &Window) -> bool {
    page.is_open() && window.viewport_size().width / window.rem_size() < P::BOTH
}

/// The menu of the selected row, for a keyboard that is not in the list.
fn menu<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
    let list = page.desk().listing.focus_handle(cx);
    if page.desk().selected(cx).is_none() {
        return cx.propagate();
    }
    if covers(page, window) {
        return menu_on_panel(page, window, cx);
    }
    list.focus(window, cx);
    window.defer(cx, move |window, cx| list.dispatch_action(&ShowContextMenu, window, cx));
}

fn menu_on_panel<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
    let back = window.focused(cx).unwrap_or_else(|| page.desk().panel.focus_handle(cx));
    let listing = page.desk().listing.clone();
    let Some(menu) = listing.update(cx, |l, cx| l.menu(&back, window, cx)) else {
        return;
    };
    let closed = cx.subscribe(&menu, |page, _, _: &DismissEvent, cx| {
        page.desk_mut().menu = None;
        cx.notify();
    });
    menu.focus_handle(cx).focus(window, cx);
    page.desk_mut().menu = Some((menu, closed));
    cx.notify();
}

/// Closes the panel. The keyboard goes back to the list.
pub fn close<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
    page.shut();
    page.desk().panel.update(cx, |p, cx| p.restart(cx));
    // Who is writing a search goes on with it.
    if !page.focus_handle(cx).is_focused(window) {
        page.desk().listing.focus_handle(cx).focus(window, cx);
    }
    cx.notify();
}

/// First what was opened in the panel, then the panel, then the search, then the filter, then what is running.
fn stop<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
    if page.is_open() {
        if !page.desk().panel.update(cx, |p, cx| p.back(cx)) {
            close(page, window, cx);
        }
    } else if !P::KEEPS_SEARCH && !page.desk().query(cx).is_empty() {
        search(page, "", window, cx);
        page.focus_handle(cx).focus(window, cx);
    } else if !page.widen(cx) && !page.cancel(cx) {
        // A search that stays is left instead: the keys of the list work again.
        if P::KEEPS_SEARCH && page.desk().field(cx).is_focused(window) {
            page.desk().listing.focus_handle(cx).focus(window, cx);
            page.left_search(window, cx);
        } else {
            cx.propagate();
        }
    }
}

fn panes<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) -> AnyElement {
    let in_columns = page.desk().listing.read(cx).is_column();
    if !page.is_open() && !in_columns {
        // It was closed by the list, with the keyboard still in it.
        if page.desk().panel.focus_handle(cx).is_focused(window) {
            let search = page.focus_handle(cx);
            window.defer(cx, move |window, cx| search.focus(window, cx));
        }
        let list = page.render_list(window, cx);
        return under_head(page, list, cx);
    }
    let panel = page.desk().panel.clone();
    if page.desk().listing.read(cx).is_column() {
        return beside(page, window, cx);
    }
    if covers(page, window) {
        // Keys go nowhere from something that is not on screen.
        if page.desk().listing.focus_handle(cx).is_focused(window) {
            let panel = panel.clone();
            window.defer(cx, move |window, cx| panel.focus_handle(cx).focus(window, cx));
        }
        let menu = page.desk().menu.as_ref();
        let menu = menu.map(|(menu, _)| ui::popup_here(menu.clone()));
        return div()
            .relative()
            .size_full()
            .child(panel)
            .children(menu)
            .into_any_element();
    }
    let list = page.render_list(window, cx);
    let span = Span {
        first: (page.desk().width)(cx).unwrap_or(PANEL),
        range: 20.0..80.,
        share: 0.5,
        rest: 7.,
    };
    let both = page.desk_mut().split.show(span, panel, list, window, cx);
    under_head(page, both, cx)
}

/// In columns: the list, and what was picked in it beside it, filling the rest.
fn beside<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) -> AnyElement {
    if !page.is_open() && page.desk().panel.focus_handle(cx).is_focused(window) {
        let search = page.focus_handle(cx);
        window.defer(cx, move |window, cx| search.focus(window, cx));
    }
    let mut lists = page.before(cx);
    // Loading, failure and nothing to show speak in the column they are about.
    let own = page.desk().listing.clone();
    let shown = own.read(cx).len(cx) > 0;
    let other = page.render_list(window, cx);
    if !shown && lists.is_empty() {
        return under_head(page, other, cx);
    }
    let last = match page.is_open() {
        true => page.desk().panel.clone().into_any_element(),
        false if !shown => other,
        false => page.resting(cx),
    };
    if shown {
        lists.push(own);
    }
    let body = listing::side_by_side(&lists, last, cx);
    under_head(page, body, cx)
}

fn under_head<P: Page>(page: &mut P, body: AnyElement, cx: &mut Context<P>) -> AnyElement {
    v_flex()
        .size_full()
        .children(page.render_head(cx))
        .child(div().flex_1().min_h_0().child(body))
        .into_any_element()
}

/// The whole page, with the keys that work in it. The tool adds its own.
pub fn frame<P: Page, B: IntoElement>(
    page: &mut P,
    id: &'static str,
    name: &'static str,
    bar: B,
    window: &mut Window,
    cx: &mut Context<P>,
) -> impl IntoElement + InteractiveElement + use<P, B> {
    let list = panes(page, window, cx);
    // A click only selects, so the line says how to go on.
    let columns = page.desk().listing.read(cx).is_column();
    let hint = (!columns && !page.is_open() && page.desk().selected(cx).is_some()).then_some(OPENS);
    let below = page
        .read_at(cx)
        .map(|at| below(page.left_out(), at, hint, page.counted(cx), cx));
    v_flex()
        .id(id)
        .key_context(P::KEYS)
        .test_support()
        .role(Role::Region)
        .aria_label(name)
        .size_full()
        .on_action(cx.listener(|page, _: &CursorUp, _, cx| step(page, -1, cx)))
        .on_action(cx.listener(|page, _: &CursorDown, _, cx| step(page, 1, cx)))
        .on_action(cx.listener(|page, _: &RowAbove, _, cx| step(page, -1, cx)))
        .on_action(cx.listener(|page, _: &RowBelow, _, cx| step(page, 1, cx)))
        .on_action(cx.listener(|page, _: &OpenCursor, window, cx| {
            open_selected(page, cx);
            page.entered(window, cx);
        }))
        .on_action(cx.listener(|page, _: &ShowPanel, window, cx| match page.is_open() {
            true => close(page, window, cx),
            false => open_selected(page, cx),
        }))
        .on_action(cx.listener(|page, _: &Find, window, cx| page.focus_handle(cx).focus(window, cx)))
        .on_action(cx.listener(|page, _: &Export, window, cx| export::save(page, window, cx)))
        .on_action(cx.listener(|page, _: &ShowContextMenu, window, cx| menu(page, window, cx)))
        .on_action(cx.listener(|page, _: &Stop, window, cx| stop(page, window, cx)))
        .child(bar)
        .child(div().flex_1().min_h_0().child(list))
        .children(below)
}

/// Said below a list while a row is selected and its details are not shown.
pub const OPENS: &str = "Enter or a double click shows the details";

/// The line below a list.
pub fn foot(cx: &App) -> Div {
    h_flex()
        .flex_none()
        .items_start()
        .gap(space::LG)
        .px(space::MD)
        .py(space::SM)
        .border_t_1()
        .border_color(cx.theme().border)
        .text_body()
        .text_color(cx.theme().muted_foreground)
}

/// Said below a list, always: what is not in it, and how old it is. One that looks whole or new but
/// is not would mislead.
pub fn below(
    (id, text): (&'static str, &'static str),
    read: OffsetDateTime,
    hint: Option<&'static str>,
    counted: Option<(&'static str, String)>,
    cx: &App,
) -> impl IntoElement + use<> {
    let age = format!("Read {}", ago(read, clock::now()));
    foot(cx)
        .children(counted.map(|(id, words)| tally(id, words, cx)))
        .child(
            div()
                .id(id)
                .test_support()
                .role(Role::Note)
                .aria_label(text)
                .flex_1()
                .min_w_0()
                .child(text),
        )
        .children(hint.map(|hint| {
            div()
                .id("open-hint")
                .test_support()
                .role(Role::Note)
                .aria_label(hint)
                .flex_none()
                .child(hint)
        }))
        .child(
            div()
                .id("read-at")
                .test_support()
                .role(Role::Status)
                .aria_label(age.clone())
                .flex_none()
                .child(age),
        )
}

/// The title of a list with nothing in it. What was not read could match, or be all there is.
pub fn no_match(title: &'static str, open: bool) -> &'static str {
    match open {
        true => "No match in what was read",
        false => title,
    }
}

/// How much the list has.
pub fn tally(id: &'static str, words: String, cx: &App) -> impl IntoElement + use<> {
    div()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(words.clone())
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(words)
}

/// A bar for something that could not be read, with a button that asks again. `more` helps as well.
pub fn missing(
    id: &'static str,
    text: impl Into<SharedString>,
    (button, again): (&'static str, &ui::Handler),
    more: impl IntoIterator<Item = Button>,
) -> Note {
    missing_from(id, text, (button, "Try again", again), more)
}

/// The name of a bar, its words when it has any, and its button with what that does.
pub type Gap<'a> = (&'static str, Option<String>, &'static str, &'a ui::Handler);

/// All that is missing or older in one bar, because several would push the list away and say the
/// same twice. One gap keeps its own button. Two or more get `all`, which reads everything again.
pub fn one_bar<'a>(
    gaps: impl IntoIterator<Item = Gap<'a>>,
    (id, button, all): (&'static str, &'static str, &'a ui::Handler),
    more: impl IntoIterator<Item = Button>,
) -> Option<Note> {
    let said = gaps
        .into_iter()
        .filter_map(|(id, text, button, again)| Some((id, text?, button, again)));
    let mut said: Vec<_> = said.collect();
    if said.len() < 2 {
        let (id, text, button, again) = said.pop()?;
        return Some(missing(id, text, (button, again), more));
    }
    let text: Vec<String> = said.into_iter().map(|(_, text, ..)| text).collect();
    Some(missing(id, text.join(" "), (button, all), more))
}

/// The button that helps against the first of these errors that asking again doesn't solve.
pub fn helps<const N: usize>(
    id: &'static str,
    errors: [Option<&CloudError>; N],
    again: &ui::Handler,
) -> Option<Button> {
    let mut errors = errors.into_iter().flatten();
    let error = errors.find(|e| !matches!(e.remedy(), Remedy::Retry | Remedy::None))?;
    states::remedy_button(id, error, again)
}

/// The same, for a button that says what it tries again.
pub fn missing_from(
    id: &'static str,
    text: impl Into<SharedString>,
    (button, label, again): (&'static str, &'static str, &ui::Handler),
    more: impl IntoIterator<Item = Button>,
) -> Note {
    let again = Button::new(button)
        .fitted()
        .outline()
        .icon(IconName::RotateCw)
        .label(label)
        .on_click(ui::on_click(again));
    Note::new(id, Tone::Warning, text)
        .role(Role::Status)
        .strip()
        .button(h_flex().gap(space::SM).children(more).child(again))
}

/// Something to know about the list that is no problem of its own.
pub fn strip(id: &'static str, tone: Tone, text: impl Into<SharedString>) -> Note {
    Note::new(id, tone, text).role(Role::Status).strip()
}
