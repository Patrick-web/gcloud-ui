//! The page with everybody who has access to the project.

use super::about::{About, tell};
use super::actions::*;
use super::catalog::Catalog;
use super::panel::{Panel, PanelEvent};
use super::state::{COPY, Clock, Eye, Group, Memory, Wanted, behind, counted, key, need, rows, total, unsure};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::{Filter, Tone, filters, icon_button, search_field, segments};
use crate::ui::listing::{Listing, ListingEvent, heads};
use crate::ui::note::Note;
use crate::ui::split::{Span, Split};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, disk, notice, states};
use cloud_core::format::{at_time, plural};
use cloud_core::iam::access::{Count, Grant, Known, Look, Roles};
use cloud_core::iam::file;
use cloud_core::iam::member::Homes;
use cloud_core::{Remote, console};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div,
};
use time::OffsetDateTime;

/// Said below the list, always: a list that looks whole but is not would mislead.
const LEFT_OUT: &str =
    "Not in this list: the members of groups, deny rules, and access to single things such as one bucket.";

/// The panel when it was never dragged, and the window that has room for it and the list. In the size
/// of the text.
const PANEL: f32 = 28.;
const BOTH: f32 = 56.;

const STILL: &str = "The folders and the organisation above are still being read.";

pub struct Access {
    pub project: String,
    pub catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    group: Group,
    /// Never remembered: a list that opens narrowed down would hide the rest.
    look: Option<Look>,
    known: Known,
    /// What each filter finds, in everything that was read.
    found: Vec<(Look, Count)>,
    /// Every role that was given, whether it is shown or not.
    grants: Vec<Grant>,
    /// How many roles have shown their title so far.
    titled: usize,
    /// What the panel shows, while it is open.
    about: Option<About>,
    panel: Entity<Panel>,
    split: Split,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl Access {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let group = Memory::read(&project, cx).group;
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find an account, a role or a level"));
        let listing = cx.new(|cx| Listing::new("Access", heads(group.heads()), window, cx));
        let panel = cx.new(Panel::new);
        let kept = project.clone();
        let split =
            Split::right("iam-panes", cx).keep(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size)));
        Self {
            _subscriptions: vec![
                cx.observe(&catalog, |this, catalog, cx| {
                    this.grants = catalog.read(cx).grants();
                    this.judge(cx);
                    this.arrange(cx);
                }),
                cx.observe_global::<AppState>(|this, cx| {
                    if this.judge(cx) {
                        this.arrange(cx);
                    }
                }),
                cx.subscribe(&listing, Self::on_listing),
                cx.subscribe_in(&panel, window, |this, _, event: &PanelEvent, window, cx| match event {
                    PanelEvent::Step(by) => this.step(*by, cx),
                    PanelEvent::Close => this.close(window, cx),
                }),
                cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        this.arrange(cx);
                    }
                }),
            ],
            project,
            catalog,
            search,
            listing,
            group,
            look: None,
            known: Known::default(),
            found: vec![],
            grants: vec![],
            titled: 0,
            about: None,
            panel,
            split,
            saving: Load::default(),
        }
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    /// Works out what is worth a look. Says whether the own domains, the projects or the roles are
    /// others than before.
    fn judge(&mut self, cx: &App) -> bool {
        let above = self.catalog.read(cx).levels_above();
        let projects = AppState::projects(cx).map(|all| Homes::new(&self.project, &above, all));
        let known = Known::new(AppState::own_domains(cx), projects, self.roles(cx));
        self.found = counted(&self.grants, &known);
        let changed = self.known != known;
        self.known = known;
        changed
    }

    fn roles<'a>(&self, cx: &'a App) -> &'a Roles {
        static NONE: Roles = Roles::new();
        self.catalog.read(cx).roles.get().unwrap_or(&NONE)
    }

    fn eye<'a>(&'a self, cx: &'a App) -> Eye<'a> {
        let now = OffsetDateTime::now_utc();
        let zone = ui::local_offset();
        Eye {
            roles: self.roles(cx),
            known: &self.known,
            clock: Clock { now, zone },
        }
    }

    fn narrowed(&self, cx: &App) -> bool {
        self.look.is_some() || !self.query(cx).is_empty()
    }

    fn look_at(&mut self, look: Option<Look>, cx: &mut Context<Self>) {
        self.look = look;
        self.arrange(cx);
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let wanted = Wanted {
            query: &self.query(cx),
            look: self.look,
        };
        let rows = rows(&self.grants, self.group, wanted, self.eye(cx));
        let roles = self.roles(cx).len();
        let titled = std::mem::replace(&mut self.titled, roles) != roles;
        self.listing.update(cx, |l, cx| {
            if titled {
                l.reworded(cx);
            }
            l.set_rows(rows, cx);
        });
        self.fill(cx);
        cx.notify();
    }

    fn gather_by(&mut self, group: Group, cx: &mut Context<Self>) {
        self.group = group;
        Memory::edit(&self.project, cx, |m| m.group = group);
        self.listing.update(cx, |l, cx| l.set_heads(heads(group.heads()), cx));
        self.arrange(cx);
    }

    fn on_listing(&mut self, _: Entity<Listing>, event: &ListingEvent, cx: &mut Context<Self>) {
        match event {
            ListingEvent::Act { row, act } => self.copy(row, *act == COPY, cx),
            ListingEvent::Open { row } => self.open(row, cx),
            // The panel follows the keyboard and the pointer.
            ListingEvent::Moved { .. } if self.about.is_some() => {
                if let Some(row) = self.listing.read(cx).selected(cx) {
                    self.open(&row, cx);
                }
            }
            _ => {}
        }
    }

    fn at(&self, row: &str) -> Option<&Grant> {
        self.grants.iter().find(|g| key(g, self.group) == row)
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let about = self.at(row).map(|g| match self.group {
            Group::Role => About::Role(g.role.clone()),
            _ => About::Account(g.member.raw.clone()),
        });
        if about.is_some() {
            self.about = about;
            self.fill(cx);
            cx.notify();
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = None;
        // Who is writing a search goes on with it.
        if !self.focus_handle(cx).is_focused(window) {
            self.listing.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// Writes into the panel what is known now.
    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some(about) = &self.about else { return };
        let catalog = self.catalog.read(cx);
        let gap = match catalog.above.value {
            Remote::Loading => Some(STILL.to_string()),
            _ => catalog.gap(),
        };
        let told = tell(about, &self.grants, gap.as_deref(), self.eye(cx));
        self.panel.update(cx, |p, cx| match told {
            Some(told) => p.show(told, cx),
            None => p.nothing(gap.as_deref(), cx),
        });
    }

    /// The address of the account in a row, or the name of its role.
    fn copy(&self, row: &str, address: bool, cx: &mut Context<Self>) {
        if let Some(g) = self.at(row) {
            ui::copy(if address { g.member.address() } else { &g.role }, cx);
        }
    }

    /// The address of the account in the selected row, or the name of the role when rows are roles.
    fn copy_selected(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.listing.read(cx).selected(cx) {
            self.copy(&row, self.group != Group::Role, cx);
        }
    }

    /// Why the list on screen can lack something. `None` only when nothing does.
    fn lacks(&self, cx: &App) -> Option<String> {
        let catalog = self.catalog.read(cx);
        let old = |what: &str, at, e| format!("{what} could not be read again and are from {at}. {}", need(e));
        let time = |at| at_time(at, ui::local_offset());
        let (own, above) = (&catalog.own, &catalog.above);
        let parts = [
            own.value
                .error()
                .map(|e| old("The roles of the project", time(own.at), e)),
            matches!(above.value, Remote::Loading).then(|| STILL.to_string()),
            above
                .value
                .error()
                .filter(|_| above.get().is_some())
                .map(|e| old("The roles from above the project", time(above.at), e)),
            catalog.gap(),
            self.look.and_then(|look| unsure(look, &self.grants, self.eye(cx))),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    fn can_export(&self, cx: &App) -> bool {
        self.catalog.read(cx).own.get().is_some()
            && self.listing.read(cx).len(cx) > 0
            && !matches!(self.saving.value, Remote::Loading)
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_export(cx) {
            return;
        }
        let lacks = self.lacks(cx);
        let shown = behind(&self.grants, self.group, self.listing.read(cx).ids(cx));
        let eye = self.eye(cx);
        let text = file::csv(&shown, eye.roles, eye.known, eye.clock.now, lacks.as_deref());
        let count = plural(shown.len() as i128, "role", "roles");
        let whole = lacks.is_none();
        let end = if whole { "" } else { ", not complete" };
        let target = disk::whole_path(&disk::downloads(cx)).join(format!("Access to {}{end}.csv", self.project));
        // A disk that fails says nothing about the connection, so its error is part of the answer.
        let work = async move { Ok(disk::save(&target, &text)) };
        let handle = window.window_handle();
        load::start_with(
            self,
            cx,
            |v| &mut v.saving,
            work,
            move |_, saved, cx| {
                let tell = move |window: &mut Window, cx: &mut App| match saved {
                    Ok(path) => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let text = format!("Exported {count} to “{name}”.");
                        let about = path.display().to_string().into();
                        let show = move |_: &mut Window, cx: &mut App| cx.reveal_path(&path);
                        if whole {
                            notice::done_with(text, "Show in Finder", show, window, cx);
                        } else {
                            let text = format!("{text} The list is not complete. The last line of the file says why.");
                            notice::offer(about, (Tone::Warning, text), ("Show in Finder", show), window, cx);
                        }
                    }
                    Err(e) => {
                        let text = format!(
                            "The list could not be exported. {} Nothing was written.",
                            e.explanation()
                        );
                        notice::failed(text, window, cx);
                    }
                };
                cx.defer(move |cx| {
                    handle.update(cx, |_, window, cx| tell(window, cx)).ok();
                });
            },
        );
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        self.listing.update(cx, |l, cx| l.step(by, cx));
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
    }

    pub fn console_url(&self) -> String {
        console::access(&self.project)
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.refresh(cx));
        let catalog = self.catalog.read(cx);
        match &catalog.own.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                return states::loading("Loading who has access", 12, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("access-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let own = &catalog.own;
        let stale = own
            .value
            .error()
            .and_then(|e| states::stale_bar("access-stale", e, own.at, retry));
        let again = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_above(cx));
        });
        let above = &catalog.above;
        let old = above.value.error().filter(|_| above.get().is_some());
        let above_stale = old.and_then(|e| states::stale_bar("above-stale", e, above.at, again.clone()));
        let gap = catalog.gap();
        let missing = gap.clone().map(|gap| {
            Note::new("above-missing", Tone::Warning, gap)
                .role(Role::Status)
                .strip()
                .button(
                    Button::new("above-again")
                        .small()
                        .outline()
                        .icon(IconName::RotateCw)
                        .label("Try again")
                        .on_click(ui::on_click(&again)),
                )
        });
        let reading = matches!(above.value, Remote::Loading).then(|| {
            let text = "Reading the folders and the organisation above this project. More roles may follow.";
            Note::new("above-reading", Tone::Busy, text).role(Role::Status).strip()
        });
        let still = reading.is_some();
        let unsure = self.look.and_then(|look| unsure(look, &self.grants, self.eye(cx)));
        let open = unsure
            .clone()
            .map(|text| Note::new("look-unsure", Tone::Warning, text).role(Role::Status).strip());
        let body = match self.listing.read(cx).len(cx) {
            0 => {
                let (title, hint) = match (self.query(cx).is_empty(), self.look) {
                    (true, None) => ("No roles are given here", "Nobody has a role on what was read."),
                    (true, Some(_)) => ("No role matches", "Press the filter again to see every role."),
                    (false, None) => ("No role matches", "Any part of an account, a role or a level finds it."),
                    (false, Some(_)) => ("No role matches", "Only what the filter finds was searched."),
                };
                let gap = match still {
                    true => Some(STILL.to_string()),
                    false => gap,
                };
                let text = [Some(hint.to_string()), gap, unsure]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                states::empty(title, &text.join(" "), cx).into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .children(stale)
            .children(above_stale)
            .children(missing)
            .children(reading)
            .child(self.render_looks(cx))
            .children(open)
            .child(div().flex_1().min_h_0().child(body))
            .child(self.render_left_out(cx))
            .into_any_element()
    }

    fn render_panes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.about.is_none() {
            return self.render_list(window, cx);
        }
        // Without room for both the panel covers the list.
        if window.viewport_size().width / window.rem_size() < BOTH {
            // Keys go nowhere from something that is not on screen.
            if self.listing.focus_handle(cx).is_focused(window) {
                let panel = self.panel.clone();
                window.defer(cx, move |window, cx| panel.focus_handle(cx).focus(window, cx));
            }
            return self.panel.clone().into_any_element();
        }
        let list = self.render_list(window, cx);
        let span = Span {
            first: Memory::read(&self.project, cx).panel.unwrap_or(PANEL),
            range: 20.0..80.,
            share: 0.5,
            rest: 7.,
        };
        self.split.show(span, self.panel.clone(), list, window, cx)
    }

    fn render_looks(&self, cx: &Context<Self>) -> AnyElement {
        // What is still missing can hold more of each.
        let part = !self.catalog.read(cx).whole();
        let all = self.found.iter().map(|(look, count)| Filter {
            value: *look,
            id: look.id(),
            name: look.label(),
            found: count.found,
            least: part || count.unsure > 0,
        });
        let this = cx.weak_entity();
        let choose = move |look, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.look_at(look, cx)).ok();
        };
        filters("looks", "Worth a look", all, self.look, choose, cx)
    }

    fn render_left_out(&self, cx: &App) -> impl IntoElement + use<> {
        div()
            .id("left-out")
            .test_support()
            .role(Role::Note)
            .aria_label(LEFT_OUT)
            .flex_none()
            .px(space::MD)
            .py(space::SM)
            .border_t_1()
            .border_color(cx.theme().border)
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(LEFT_OUT)
    }

    fn render_acts(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let copy = match self.group {
            Group::Role => "Copy the name of the role",
            _ => "Copy the address of the account",
        };
        let selected = self.listing.read(cx).selected(cx).is_some();
        h_flex()
            .gap(space::SM)
            .child(
                icon_button("copy", IconName::Copy, copy)
                    .disabled(!selected)
                    .tooltip_with_action(copy, &CopyAddress, Some("Iam"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selected(cx))),
            )
            .child(
                Button::new("export")
                    .small()
                    .outline()
                    .icon(IconName::Download)
                    .label("Export")
                    .disabled(!self.can_export(cx))
                    .tooltip_with_action("Export the list to a CSV file", &Export, Some("Iam"))
                    .on_click(cx.listener(|this, _, window, cx| this.export(window, cx))),
            )
    }

    fn render_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let catalog = self.catalog.read(cx);
        catalog.own.get()?;
        let shown = self.listing.read(cx).len(cx);
        let words = total(&self.grants, shown, self.group, self.narrowed(cx), catalog.whole());
        Some(
            div()
                .id("access-count")
                .test_support()
                .role(Role::Status)
                .aria_label(words.clone())
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words),
        )
    }
}

impl Focusable for Access {
    /// One types a name first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Render for Access {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.render_panes(window, cx);
        let this = cx.weak_entity();
        let ways = segments("access-group", Group::WAYS, self.group, move |group, _, cx| {
            this.update(cx, |this, cx| this.gather_by(*group, cx)).ok();
        });
        v_flex()
            .id("access")
            .key_context("Iam")
            .test_support()
            .role(Role::Region)
            .aria_label("Who has access")
            .size_full()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &RowAbove, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &RowBelow, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| {
                if let Some(row) = this.listing.read(cx).selected(cx) {
                    this.open(&row, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowPanel, window, cx| {
                if this.about.is_some() {
                    this.close(window, cx);
                } else if let Some(row) = this.listing.read(cx).selected(cx) {
                    this.open(&row, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.focus_handle(cx).focus(window, cx)))
            .on_action(cx.listener(|this, _: &CopyAddress, _, cx| this.copy_selected(cx)))
            .on_action(cx.listener(|this, _: &Export, window, cx| this.export(window, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                // First the panel, then the search, then the filter, then what is running.
                if this.about.is_some() {
                    this.close(window, cx);
                } else if !this.query(cx).is_empty() {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    this.arrange(cx);
                    this.focus_handle(cx).focus(window, cx);
                } else if this.look.is_some() {
                    this.look_at(None, cx);
                } else if !this.catalog.update(cx, |c, cx| c.cancel(cx)) {
                    cx.propagate();
                }
            }))
            .child(
                Toolbar::new("access-bar")
                    .left(div().w(width::TEXT).max_w_full().child(
                        search_field(&self.search, "Find an account, a role or a level", cx).id("search-access"),
                    ))
                    .right(h_flex().gap(space::MD).children(self.render_count(cx)).child(ways))
                    .right(self.render_acts(cx)),
            )
            .child(div().flex_1().min_h_0().child(list))
    }
}
