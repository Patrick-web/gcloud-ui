//! The page with the changes to access, service accounts, keys and roles.

use super::catalog::Catalog;
use super::entry::{self, ACCOUNT, ADDRESS, COPY};
use super::frame::{Desk, Go, Page, Place, frame, new_desk, places};
use super::older;
use super::one::Parts;
use super::sheets;
use super::state::{Memory, Narrow};
use super::timeline::Timeline;
use crate::state::AppState;
use crate::ui::access::mark;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, icon_button, search_field, segments};
use crate::ui::desk::{self, Page as _, keep_to_list, missing, no_match, search, strip, tally};
use crate::ui::export::{self, Sheet};
use crate::ui::listing::heads;
use crate::ui::note::Note;
use crate::ui::tokens::{space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::format::{at_time, plural};
use cloud_core::iam::log::{About, Ask, Back, Change};
use cloud_core::iam::reach::Who;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find an account, an address or a role";

/// Said when words found nothing and no role that is known has them in its title.
const BY_NAME: &str =
    "A log knows a role by its exact name, such as roles/run.developer: write that to find a role that nobody has now.";

/// Said in an empty list, when the bar above it has the reasons.
const SAID_ABOVE: &str = "Not everything could be read: the bar above says what is missing.";

/// Said below the list, always.
const LEFT_OUT: &str =
    "Not in this list: who only read something, and who joined or left a group. Google keeps this log for 400 days.";

/// The same on the page of one account.
const LEFT_OUT_ONE: &str = "Only the logs of the open project and of what is above it are searched, not those of other projects. Not in this list: who only read something, and who joined or left a group.";

pub struct Changes {
    project: String,
    catalog: Entity<Catalog>,
    pub timeline: Entity<Timeline>,
    go: Go,
    /// On the page of one account.
    parts: Option<Parts>,
    desk: Desk,
    /// The change that the panel shows, while it is open, and what was asked for when it was opened.
    about: Option<(String, Ask)>,
    _subscriptions: Vec<Subscription>,
}

impl Changes {
    /// `of` is for the page of one account: only what names it, with the other parts of that page.
    pub fn new(
        project: String,
        catalog: Entity<Catalog>,
        (go, of): (Go, Option<(Who, Parts)>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut columns = heads(&["When", "Who", "What", "On what", "From"]);
        // Who did it, and what: the panel has the rest.
        (columns[1].share, columns[2].share) = (1.5, 2.);
        let (desk, mut subscriptions) = new_desk((&project, &catalog), FIND, "Changes", columns, window, cx);
        // The page of one account starts with everything about it.
        let ask = match &of {
            Some((who, _)) => Ask {
                of: Some(who.address().to_string()),
                ..Ask::default()
            },
            None => {
                let Memory { changes, back, .. } = Memory::read(&project, cx);
                Ask {
                    back,
                    about: changes.look,
                    text: changes.find,
                    roles: vec![],
                    of: None,
                }
            }
        };
        desk.write(&ask.text, window, cx);
        let timeline = cx.new(|cx| Timeline::new(project.clone(), ask, catalog.clone(), cx));
        // It hears of the catalog itself, and tells of it.
        subscriptions.push(cx.observe(&timeline, |this: &mut Self, _, cx| this.list(cx)));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| this.list(cx)));
        Self {
            project,
            catalog,
            timeline,
            go,
            parts: of.map(|(_, parts)| parts),
            desk,
            about: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.timeline.update(cx, |t, cx| t.refresh(cx));
    }

    fn list(&mut self, cx: &mut Context<Self>) {
        if self.parts.is_none() {
            let ask = self.timeline.read(cx).ask.clone();
            Memory::edit(&self.project, cx, |m| {
                m.back = ask.back;
                m.changes = Narrow {
                    find: ask.text,
                    look: ask.about,
                };
            });
        }
        let eye = self.catalog.read(cx).eye();
        let timeline = self.timeline.read(cx);
        let levels = timeline.levels();
        let rows = timeline
            .changes()
            .into_iter()
            .flat_map(|c| entry::rows(c, &levels, &eye));
        let rows = rows.collect();
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        keep_to_list(self, cx);
        self.fill(cx);
        cx.notify();
    }

    /// Writes into the panel what is known now.
    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some((id, _)) = &self.about else { return };
        let catalog = self.catalog.read(cx);
        let timeline = self.timeline.read(cx);
        let change = timeline.change(id);
        let told = change.map(|c| entry::tell(c, &self.project, &timeline.levels(), &catalog.eye()));
        // It can still come with the next answer.
        if told.is_none() && timeline.busy() {
            return;
        }
        self.desk.panel.update(cx, |p, cx| match told {
            Some(told) => p.show(told, cx),
            None => p.nothing(
                "Not in the list any more",
                "The change was not in what was read last.".into(),
                cx,
            ),
        });
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let timeline = self.timeline.read(cx);
        let ask = &timeline.ask;
        let older = older::say(&timeline.older());
        let whole = timeline.whole(cx) && older.is_none();
        let title = match ask.narrow() {
            true => no_match("No change matches", !whole).to_string(),
            false if whole => "No changes".to_string(),
            false => "No changes in what was read".to_string(),
        };
        let title = match whole {
            true => format!("{title} in the last {}", ask.back.label()),
            false => title,
        };
        let named = !ask.exact() && ask.roles.is_empty();
        // The bar above the list says the same in full. Said twice, it reads like two problems.
        let barred = self.render_gap(&self.again(cx), cx).is_some();
        let why: Vec<String> = older.into_iter().chain(timeline.gap(cx)).collect();
        let text = match (!why.is_empty()).then(|| why.join(" ")) {
            Some(_) if barred => SAID_ABOVE.into(),
            Some(why) => why,
            // A title finds only the roles that this app has read.
            None if whole && named => format!("Searched: the logs of {}. {BY_NAME}", timeline.searched()),
            None if whole => format!("Searched: the logs of {}.", timeline.searched()),
            None => "The search was stopped before the end.".into(),
        };
        let longer = ask.back.longer().map(|back| {
            Button::new("look-longer")
                .outline()
                .label(format!("Look back {}", back.label()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.timeline.update(cx, |t, cx| t.look_back(back, cx));
                }))
        });
        states::empty(IconName::ShieldQuestionMark, &title, &text, cx)
            .children(longer)
            .into_any_element()
    }

    fn again(&self, cx: &Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| {
            this.timeline.update(cx, |t, cx| t.again(cx));
        })
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let timeline = self.timeline.read(cx);
        let empty = self.desk.listing.read(cx).len(cx) == 0;
        if let Some(e) = timeline.error().filter(|_| empty) {
            return states::error("changes-error", e, self.again(cx), cx).into_any_element();
        }
        let busy = timeline.busy() || !timeline.unread(cx).is_empty();
        let reached = timeline.reached().filter(|_| timeline.can_go_on() && !empty);
        let more = reached.map(|t| {
            let text = format!("Searched back to {}.", at_time(t, ui::local_offset()));
            strip("searched-back", Tone::Quiet, text).button(self.render_more(cx))
        });
        let body = match (empty, busy) {
            (false, _) => self.desk.listing.clone().into_any_element(),
            (true, true) => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                states::loading("Searching the log of changes", stop, window, cx).into_any_element()
            }
            (true, false) => self.render_empty(cx),
        };
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().child(body))
            .children(more)
            .into_any_element()
    }

    /// What is missing or from an earlier time, in one bar with one button.
    fn render_gap(&self, again: &ui::Handler, cx: &Context<Self>) -> Option<Note> {
        let timeline = self.timeline.read(cx);
        let (older, gap) = (timeline.older(), timeline.gap(cx));
        let id = if gap.is_none() { "changes-stale" } else { "logs-missing" };
        let text: Vec<String> = older::news(&older, gap.is_none(), cx).into_iter().chain(gap).collect();
        let report = timeline.report();
        let details = (!report.places.is_empty()).then(|| report.details_button("logs-details"));
        (!text.is_empty()).then(|| missing(id, text.join(" "), ("changes-again", again), details))
    }

    fn render_more(&self, cx: &mut Context<Self>) -> Button {
        Button::new("load-more-changes")
            .fitted()
            .outline()
            .label("Load more")
            .on_click(cx.listener(|this, _, _, cx| this.timeline.update(cx, |t, cx| t.more(cx))))
    }

    fn render_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let timeline = self.timeline.read(cx);
        // A search that no log answered still looked at what was read before.
        let ended = || !timeline.busy() && timeline.error().is_none() && timeline.gap(cx).is_some();
        let words = (timeline.begun() || ended()).then(|| timeline.total(ui::local_offset(), cx))?;
        let lock = (!timeline.report().places.is_empty()).then(|| mark("changes-unknown", "Some changes unknown", cx));
        Some(
            h_flex()
                .gap(space::SM)
                .children(lock)
                .child(tally("changes-count", words, cx)),
        )
    }

    fn render_ask(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ask = &self.timeline.read(cx).ask;
        let timeline = self.timeline.downgrade();
        let look_at = move |about: &Option<About>, _: &mut Window, cx: &mut App| {
            timeline.update(cx, |t, cx| t.look_at(*about, cx)).ok();
        };
        let kinds = About::ALL.map(|a| (Some(a), a.label()));
        let kinds = std::iter::once((None, "Everything")).chain(kinds);
        let timeline = self.timeline.downgrade();
        let look_back = move |back: &Back, _: &mut Window, cx: &mut App| {
            timeline.update(cx, |t, cx| t.look_back(*back, cx)).ok();
        };
        let times = Back::ALL.map(|b| (b, b.label()));
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap(space::MD)
            .px(space::MD)
            .py(space::SM)
            .child(segments("changes-time", times, ask.back, look_back))
            .child(segments("changes-about", kinds, ask.about, look_at))
    }

    fn change_of(&self, row: &str, cx: &App) -> Option<Change> {
        self.timeline.read(cx).change(entry::id_of(row)).cloned()
    }
}

impl desk::Page for Changes {
    type Side = super::panel::Panel;
    const KEYS: &'static str = super::frame::KEYS;

    fn desk(&self) -> &Desk {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let text = self.desk.query(cx);
        self.timeline.update(cx, |t, cx| t.write(text, cx));
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut all = vec![self.render_ask(cx).into_any_element()];
        let timeline = self.timeline.read(cx);
        let empty = self.desk.listing.read(cx).len(cx) == 0;
        if timeline.error().is_some() && empty {
            return all;
        }
        let unread = timeline.unread(cx);
        let reading = (timeline.busy() || !unread.is_empty()).then(|| {
            let text = match unread.is_empty() {
                true => "Searching the log.".to_string(),
                false => format!("Still being read: {}.", unread.join(", ")),
            };
            let text = std::iter::once(text)
                .chain(timeline.meanwhile())
                .collect::<Vec<_>>()
                .join(" ");
            strip("changes-searching", Tone::Busy, text)
        });
        let again = self.again(cx);
        let notes = self.render_gap(&again, cx).into_iter().chain(reading);
        all.extend(notes.map(IntoElement::into_any_element));
        all
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.render_body(window, cx)
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let id = entry::id_of(row).to_string();
        if self.about.as_ref().is_none_or(|(open, _)| *open != id) {
            self.desk.panel.update(cx, |p, cx| p.restart(cx));
        }
        self.about = Some((id, self.timeline.read(cx).ask.clone()));
        self.fill(cx);
        cx.notify();
    }

    fn is_open(&self) -> bool {
        self.about.is_some()
    }

    fn shut(&mut self) {
        self.about = None;
    }

    fn hides_open(&self, cx: &App) -> bool {
        let Some((open, ask)) = &self.about else { return false };
        let timeline = self.timeline.read(cx);
        let mut shown = self.desk.listing.read(cx).ids(cx).map(entry::id_of);
        !timeline.busy() && timeline.ask != *ask && !shown.any(|id| id == open)
    }

    fn seen(&mut self, rows: &[String], cx: &mut Context<Self>) {
        let all: Vec<&str> = self.desk.listing.read(cx).ids(cx).collect();
        // Sorting looks at every line, and that is no wish for more.
        let end = rows.len() < all.len() && rows.last().is_some_and(|r| all.last() == Some(&r.as_str()));
        let timeline = self.timeline.read(cx);
        if end && timeline.can_go_on() && !timeline.halted() {
            self.timeline.update(cx, |t, cx| t.more(cx));
        }
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let timeline = self.timeline.read(cx);
        let shown: Vec<(&Change, usize)> = self
            .desk
            .listing
            .read(cx)
            .ids(cx)
            .filter_map(|r| timeline.line(r))
            .collect();
        let lacks = export::lacks(timeline.open(cx));
        let whose = match &timeline.ask.of {
            Some(of) => format!("of {of}"),
            None => format!("in {}", self.project),
        };
        let eye = self.catalog.read(cx).eye();
        Sheet {
            name: format!("Changes {whose}, last {}", timeline.ask.back.label()),
            count: plural(shown.len() as i128, "change", "changes"),
            text: sheets::changes(&shown, &timeline.levels(), &eye, lacks.as_deref()),
            whole: lacks.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        match self.parts {
            Some(_) => ("changes-left-out", LEFT_OUT_ONE),
            None => ("changes-left-out", LEFT_OUT),
        }
    }

    fn read_at(&self, cx: &App) -> Option<OffsetDateTime> {
        self.timeline.read(cx).read_at()
    }

    fn widen(&mut self, cx: &mut Context<Self>) -> bool {
        let narrowed = self.timeline.read(cx).ask.about.is_some();
        if narrowed {
            self.timeline.update(cx, |t, cx| t.look_at(None, cx));
        }
        narrowed
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let own = self.timeline.update(cx, |t, cx| t.cancel(cx));
        self.catalog.update(cx, |c, cx| c.cancel(cx)) || own
    }

    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        super::frame::choose(self, row, act, window, cx)
    }
}

impl Page for Changes {
    fn go(&self) -> &Go {
        &self.go
    }

    fn whose(&self, row: &str, cx: &App) -> Option<String> {
        Some(Who::typed(&self.change_of(row, cx)?.who)?.member.raw)
    }

    fn act(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(change) = self.change_of(row, cx) else { return };
        match act {
            COPY => ui::copy("Account", change.who, cx),
            ACCOUNT => search(self, &change.who, window, cx),
            ADDRESS => search(self, &change.address, window, cx),
            _ => {}
        }
    }

    /// The panel leads to a key, by its number.
    fn follow(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (go, key) = (self.go.clone(), key.to_string());
        window.defer(cx, move |window, cx| go(Place::Accounts, Some(key), window, cx));
    }

    fn copy_selected(&self, cx: &mut Context<Self>) {
        let row = self.desk.selected(cx);
        if let Some(change) = row.and_then(|row| self.change_of(&row, cx)) {
            ui::copy("Account", change.who, cx);
        }
    }
}

impl Focusable for Changes {
    /// One types an account or an address first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.search.focus_handle(cx)
    }
}

impl Render for Changes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let copy = "Copy the address of the account";
        let selected = self.desk.selected(cx).is_some();
        let find = search_field(&self.desk.search, FIND, cx).id("search-changes");
        let bar = Toolbar::new("changes-bar")
            .left(match &self.parts {
                Some(parts) => parts.draw().into_any_element(),
                None => places(Place::Changes, &self.go).into_any_element(),
            })
            .left(div().w(width::TEXT).max_w_full().child(find))
            .right(h_flex().children(self.render_count(cx)))
            .right(
                icon_button("copy", IconName::Copy, copy)
                    .disabled(!selected)
                    .tooltip_with_action(copy, &super::actions::CopyAddress, Some("Iam"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selected(cx))),
            )
            .right(export::button(self, cx));
        frame(self, "changes", "Changes", bar, window, cx)
    }
}
