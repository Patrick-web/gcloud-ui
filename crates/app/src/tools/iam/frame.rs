//! What every page of this tool has around its own list: the search, the list with a panel beside
//! it, the keys that work on them, and the words below.

use super::actions::*;
use super::catalog::Catalog;
use super::export::{self, Exports, Sheet};
use super::panel::{Panel, PanelEvent};
use super::state::{Memory, OPEN, ROLE};
use crate::clock;
use crate::load::Load;
use crate::ui::controls::{Tone, views};
use crate::ui::listing::{Head, Listing, ListingEvent};
use crate::ui::note::Note;
use crate::ui::split::{Span, Split};
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::error::Remedy;
use cloud_core::format::ago;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{PopupMenu, ShowContextMenu};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, DismissEvent, Entity, Focusable, Role, SharedString, Subscription, TestSupportExt as _,
    Window, div,
};
use serde::{Deserialize, Serialize};
use std::rc::Rc;
use time::OffsetDateTime;

/// The panel when it was never dragged, and the window that has room for it and the list. In the size
/// of the text.
const PANEL: f32 = 28.;
const BOTH: f32 = 72.;

/// The pages of the tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Place {
    #[default]
    Access,
    Accounts,
    Changes,
    /// One account, opened from another page.
    One,
}

impl Place {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Access, "Access"),
        (Self::Accounts, "Service accounts"),
        (Self::Changes, "Changes"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(p, _)| *p == self)
            .map_or("Account", |(_, name)| name)
    }
}

/// Shows another page, and searches it for this text when there is one.
pub type Go = Rc<dyn Fn(Place, Option<String>, &mut Window, &mut App)>;

pub fn places(shown: Place, go: &Go) -> impl IntoElement + use<> {
    let go = go.clone();
    views("iam-pages", Place::ALL, shown, move |place, window, cx| {
        go(*place, None, window, cx)
    })
}

pub struct Desk {
    project: String,
    pub search: Entity<InputState>,
    pub listing: Entity<Listing>,
    pub panel: Entity<Panel>,
    split: Split,
    saving: Load<()>,
    /// The menu of a row, opened by a key on the panel that covers the list.
    menu: Option<(Entity<PopupMenu>, Subscription)>,
}

impl Desk {
    pub fn new<P: Page>(
        (project, catalog): (&str, &Entity<Catalog>),
        find: &'static str,
        name: &'static str,
        heads: Vec<Head>,
        window: &mut Window,
        cx: &mut Context<P>,
    ) -> (Self, Vec<Subscription>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(find));
        let listing = cx.new(|cx| Listing::new(name, heads, window, cx).with_details(cx));
        let panel = cx.new(|cx| Panel::new(project.into(), catalog.clone(), cx));
        let kept = project.to_string();
        let split =
            Split::right("iam-panes", cx).keep(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size)));
        let subscriptions = vec![
            cx.subscribe_in(&listing, window, on_listing::<P>),
            cx.subscribe_in(
                &panel,
                window,
                |page: &mut P, _, event: &PanelEvent, window, cx| match event {
                    PanelEvent::Step(by) => step(page, *by, cx),
                    PanelEvent::Follow(target) => page.follow(target, window, cx),
                    PanelEvent::Visit(raw) => visit(page, raw.clone(), window, cx),
                    PanelEvent::Close => close(page, window, cx),
                },
            ),
            cx.subscribe(&search, |page: &mut P, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    page.arrange(cx);
                }
            }),
        ];
        let desk = Self {
            project: project.into(),
            search,
            listing,
            panel,
            split,
            saving: Load::default(),
            menu: None,
        };
        (desk, subscriptions)
    }

    /// Puts this into the search box, before there is a list to search.
    pub fn write<P>(&self, text: &str, window: &mut Window, cx: &mut Context<P>) {
        self.search.update(cx, |s, cx| s.set_value(text, window, cx));
    }

    pub fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    pub fn selected(&self, cx: &App) -> Option<String> {
        self.listing.read(cx).selected(cx)
    }
}

/// One page: a list with a panel beside it. The keyboard starts in its search.
pub trait Page: Render + Focusable {
    fn desk(&self) -> &Desk;
    fn desk_mut(&mut self) -> &mut Desk;

    fn go(&self) -> &Go;
    /// The account of this row, as Google writes it, when that has a page of its own.
    fn whose(&self, _: &str, _: &App) -> Option<String> {
        None
    }
    /// The role that this row is about.
    fn role_of(&self, _: &str, _: &App) -> Option<String> {
        None
    }
    /// The account whose address stands in the search and that is in no row.
    fn typed(&self, _: &App) -> Option<String> {
        None
    }

    /// Lists again what the search and the filter ask for.
    fn arrange(&mut self, cx: &mut Context<Self>);
    /// What stands above the list. It keeps the whole width, so nothing moves when the panel opens.
    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement>;
    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement;

    /// Shows this row in the panel.
    fn open(&mut self, row: &str, cx: &mut Context<Self>);
    fn is_open(&self) -> bool;
    /// Forgets what the panel shows.
    fn shut(&mut self);
    /// The search or the filter leaves out what the panel shows. It is not gone, that is another thing.
    fn hides_open(&self, cx: &App) -> bool;

    /// Does what was chosen from the menu of a row.
    fn act(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>);
    /// Goes where a line of the panel leads.
    fn follow(&mut self, _: &str, _: &mut Window, _: &mut Context<Self>) {}
    /// These lines are on screen.
    fn seen(&mut self, _: &[String], _: &mut Context<Self>) {}
    fn copy_selected(&self, cx: &mut Context<Self>);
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
        ListingEvent::Act { row, act } if *act == OPEN => {
            if let Some(raw) = page.whose(row, cx) {
                visit(page, raw, window, cx);
            }
        }
        ListingEvent::Act { row, act } if *act == ROLE => {
            if let Some(role) = page.role_of(row, cx) {
                page.open(row, cx);
                page.desk().panel.update(cx, |p, cx| p.show_role(role, cx));
            }
        }
        ListingEvent::Act { row, act } => page.act(row, act, window, cx),
        ListingEvent::Open { row } => page.open(row, cx),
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

fn open_selected<P: Page>(page: &mut P, cx: &mut Context<P>) {
    if let Some(row) = page.desk().selected(cx) {
        page.open(&row, cx);
    }
}

/// Opens the page of this account.
pub fn visit<P: Page>(page: &mut P, raw: String, window: &mut Window, cx: &mut Context<P>) {
    let go = page.go().clone();
    window.defer(cx, move |window, cx| go(Place::One, Some(raw), window, cx));
}

fn visit_selected<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
    let selected = || page.whose(&page.desk().selected(cx)?, cx);
    match page.typed(cx).or_else(selected) {
        Some(raw) => visit(page, raw, window, cx),
        None => cx.propagate(),
    }
}

fn step<P: Page>(page: &mut P, by: isize, cx: &mut Context<P>) {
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
    page.is_open() && window.viewport_size().width / window.rem_size() < BOTH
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

fn close<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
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
    } else if !page.desk().query(cx).is_empty() {
        search(page, "", window, cx);
        page.focus_handle(cx).focus(window, cx);
    } else if !page.widen(cx) && !page.cancel(cx) {
        cx.propagate();
    }
}

fn panes<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) -> AnyElement {
    if !page.is_open() {
        // It was closed by the list, with the keyboard still in it.
        if page.desk().panel.focus_handle(cx).is_focused(window) {
            let search = page.focus_handle(cx);
            window.defer(cx, move |window, cx| search.focus(window, cx));
        }
        let list = page.render_list(window, cx);
        return under_head(page, list, cx);
    }
    let panel = page.desk().panel.clone();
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
        first: Memory::read(&page.desk().project, cx).panel.unwrap_or(PANEL),
        range: 20.0..80.,
        share: 0.5,
        rest: 7.,
    };
    let both = page.desk_mut().split.show(span, panel, list, window, cx);
    under_head(page, both, cx)
}

fn under_head<P: Page>(page: &mut P, body: AnyElement, cx: &mut Context<P>) -> AnyElement {
    v_flex()
        .size_full()
        .children(page.render_head(cx))
        .child(div().flex_1().min_h_0().child(body))
        .into_any_element()
}

/// The whole page, with the keys that work in it.
pub fn frame<P: Page>(
    page: &mut P,
    id: &'static str,
    name: &'static str,
    bar: Toolbar,
    window: &mut Window,
    cx: &mut Context<P>,
) -> impl IntoElement + use<P> {
    let list = panes(page, window, cx);
    // A click only selects, so the line says how to go on.
    let hint = (!page.is_open() && page.desk().selected(cx).is_some()).then_some(OPENS);
    let below = page.read_at(cx).map(|at| below(page.left_out(), at, hint, cx));
    v_flex()
        .id(id)
        .key_context("Iam")
        .test_support()
        .role(Role::Region)
        .aria_label(name)
        .size_full()
        .on_action(cx.listener(|page, _: &CursorUp, _, cx| step(page, -1, cx)))
        .on_action(cx.listener(|page, _: &CursorDown, _, cx| step(page, 1, cx)))
        .on_action(cx.listener(|page, _: &RowAbove, _, cx| step(page, -1, cx)))
        .on_action(cx.listener(|page, _: &RowBelow, _, cx| step(page, 1, cx)))
        .on_action(cx.listener(|page, _: &OpenCursor, _, cx| open_selected(page, cx)))
        .on_action(cx.listener(|page, _: &ShowPanel, window, cx| match page.is_open() {
            true => close(page, window, cx),
            false => open_selected(page, cx),
        }))
        .on_action(cx.listener(|page, _: &Find, window, cx| page.focus_handle(cx).focus(window, cx)))
        .on_action(cx.listener(|page, _: &CopyAddress, _, cx| page.copy_selected(cx)))
        .on_action(cx.listener(|page, _: &OpenPage, window, cx| visit_selected(page, window, cx)))
        .on_action(cx.listener(|page, _: &Export, window, cx| export::save(page, window, cx)))
        .on_action(cx.listener(|page, _: &ShowContextMenu, window, cx| menu(page, window, cx)))
        .on_action(cx.listener(|page, _: &Stop, window, cx| stop(page, window, cx)))
        .child(bar)
        .child(div().flex_1().min_h_0().child(list))
        .children(below)
}

/// Said below a list while a row is selected and its details are not shown.
const OPENS: &str = "Enter or a double click shows the details";

/// Said below a list, always: what is not in it, and how old it is. One that looks whole or new but
/// is not would mislead.
pub fn below(
    (id, text): (&'static str, &'static str),
    read: OffsetDateTime,
    hint: Option<&'static str>,
    cx: &App,
) -> impl IntoElement + use<> {
    let age = format!("Read {}", ago(read, clock::now()));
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
    more: Option<Button>,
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
    more: Option<Button>,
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
    more: Option<Button>,
) -> Note {
    let again = Button::new(button)
        .small()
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
