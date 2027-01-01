//! The page of the Logs tool: a search, the lines newest first, and one line in the panel.

use super::actions::{IntoList, Run};
use super::entry::{self, Act, Leaf};
use super::offers::{self, Offer};
use super::panel::{Panel, PanelEvent};
use super::state::{self, Floor, Memory, Source, Zones};
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::actions::{CursorUp, Find, Stop};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{
    Offered, Taken, Tone, Touch, chip_search, icon_button, offer_list, open_chip, search_buttons, write_chips,
};
use crate::ui::desk::{self, Desk, Width, frame, keep_to_list, missing, strip};
use crate::ui::export::Sheet;
use crate::ui::listing::ListingEvent;
use crate::ui::prompt;
use crate::ui::time_card::{Chose, TimeCard};
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::logging::entry::Line;
use cloud_core::logging::live::Live;
use cloud_core::logging::query::{self, Keep};
use cloud_core::logging::read::DATA_ACCESS;
use cloud_core::logging::read::{Ask, Nothing, Phase, Reading, Time};
use cloud_core::logging::share::View;
use gpui_kit::assets::IconName;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::{Button, Toggle, ToggleVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, ScrollHandle, SharedString, Subscription, Task, Window,
    div,
};
use std::time::Duration;
use time::OffsetDateTime;

const FIND: &str = "Search the log, like severity>=ERROR or \"timeout\"";

/// So many times before this one are kept, to go back to.
const BACK: usize = 20;

/// After this long an answer is slow.
const SLOW: Duration = Duration::from_secs(2);

pub struct Logs {
    pub(super) project: String,
    pub(super) reading: Reading,
    /// The request that is on its way.
    load: Load<()>,
    /// The answer takes long: the foot says so and offers to stop.
    slow: bool,
    /// Waits for that, or until Google's limit on reads lets go. Dropping it ends the wait.
    later: Option<Task<()>>,
    /// The Data Access lines are not for this account.
    pub(super) hidden_logs: bool,
    looking: Load<bool>,
    pub(super) desk: Desk<Panel>,
    /// New lines are added as they come.
    pub(super) live: Option<Live>,
    /// Listens for them. Dropping it ends the listening.
    pub(super) listening: Option<Task<()>>,
    /// The time from before Live, and the one that stopping it gave: reading again takes the first.
    pub(super) before_live: Option<(Time, Time)>,
    /// The line in the panel. It stays when the list loses it.
    open: Option<Line>,
    /// The line of a link: it is opened once it was read.
    pub(super) wanted_line: Option<String>,
    /// The level that stood before E showed errors alone.
    /// The boxes of severity as they were before "errors only".
    floor_before: Option<Vec<bool>>,
    /// Counts over the lines read, made when they are first drawn.
    pub(super) tally: state::Tally,
    /// The filters are wanted and an open line has their place.
    pub(super) crowded: std::cell::Cell<bool>,
    /// The search as it was last written, before chips tidied it.
    as_written: String,
    /// The question about a file, and the export after it.
    pub(super) export: Option<Entity<super::export::Question>>,
    /// Every source that wrote a line since the page was opened: its field and its value.
    seen: Vec<(String, String)>,
    /// And every value of a field that has tick boxes.
    pub(super) values: Vec<(state::Facet, String)>,
    /// The groups of the filters that were folded or opened.
    pub(super) turned: Vec<&'static str>,
    /// The source menu, as the lines and the search of now make it.
    pub(super) sources: Vec<Source>,
    /// Narrows the source menu down.
    pub(super) find_source: Entity<InputState>,
    /// The times that were looked at before this one, the last at the end.
    pub(super) back: Vec<Time>,
    /// The stretches of the chart that the pointer is dragged over: where it began and where it is.
    pub(super) drag: Option<(usize, usize)>,
    /// Where another time is chosen, and whether it is open.
    time_card: Entity<TimeCard>,
    pub(super) typing_time: bool,
    /// The user wants the search as text, not as chips.
    as_text: bool,
    /// What the search field offers to write now. Empty while it offers nothing.
    offers: Vec<Offer>,
    /// The offer that the arrow keys are on.
    offer: Option<usize>,
    /// Something was asked: the search of a new page is not needed after that.
    started: bool,
    offers_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl Logs {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let columns = state::columns(&Memory::read(&project, cx).columns);
        let panel = cx.new(|cx| Panel::new(project.clone(), window, cx));
        let (read, kept) = (project.clone(), project.clone());
        let width = Width {
            id: "logs-panes",
            read: Box::new(move |cx| Memory::read(&read, cx).panel),
            keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
        };
        let (mut desk, mut subscriptions) =
            Desk::new(panel.clone(), FIND, "Lines of the log", columns, width, window, cx);
        subscriptions.push(
            cx.subscribe_in(
                &panel,
                window,
                |page: &mut Self, _, event: &PanelEvent, window, cx| match event {
                    PanelEvent::Step(by) => desk::step(page, *by, cx),
                    PanelEvent::Close => desk::close(page, window, cx),
                    PanelEvent::Act(act, leaf) => page.act(*act, leaf, window, cx),
                },
            ),
        );
        subscriptions.push(desk.several_lines(FIND, window, cx));
        // A click anywhere on a line opens it: there is no name to click on.
        subscriptions.push(cx.subscribe(&desk.listing, |page: &mut Self, _, event, cx| {
            if let ListingEvent::Clicked { row } = event {
                desk::Page::open(page, row, cx);
            }
        }));
        if let Some(field) = desk.lines.clone() {
            subscriptions.push(cx.subscribe(&field, |this, _, event: &InputEvent, cx| match event {
                // What is offered follows what is written.
                InputEvent::Change => this.offer(cx),
                InputEvent::Blur => this.offer_nothing(cx),
                _ => {}
            }));
        }
        let find_source = cx.new(|cx| InputState::new(window, cx).placeholder("Search the sources"));
        subscriptions.push(cx.subscribe(&find_source, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        }));
        let time_card = cx.new(|cx| TimeCard::new(window, cx));
        subscriptions.push(
            cx.subscribe_in(&time_card, window, |this, _, chose: &Chose, window, cx| {
                this.typing_time = false;
                this.to_list(window, cx);
                match chose {
                    Chose::Time(time) => this.look(*time, cx),
                    Chose::Nothing => cx.notify(),
                }
            }),
        );
        // An answer that is empty and not the end, and one that failed, are followed up here.
        subscriptions.push(cx.observe_self(|this, cx| this.follow(cx)));
        subscriptions.push(AppState::on_clock_change(cx, |this, cx| {
            this.list(cx);
            this.fill(cx);
            cx.notify();
        }));
        let ask = Ask {
            query: String::new(),
            time: Memory::read(&project, cx).time(),
        };
        let mut this = Self {
            project,
            reading: Reading::new(ask, clock::now()),
            load: Load::default(),
            desk,
            live: None,
            listening: None,
            before_live: None,
            open: None,
            wanted_line: None,
            slow: false,
            later: None,
            hidden_logs: false,
            looking: Load::default(),
            floor_before: None,
            tally: Default::default(),
            crowded: Default::default(),
            as_written: String::new(),
            export: None,
            seen: vec![],
            values: vec![],
            turned: vec![],
            sources: vec![],
            find_source,
            back: vec![],
            drag: None,
            time_card,
            typing_time: false,
            as_text: false,
            offers: vec![],
            offer: None,
            offers_scroll: ScrollHandle::new(),
            started: false,
            _subscriptions: subscriptions,
        };
        // Who opens the page with a search of its own asks at once: then the usual one is not sent.
        this.list(cx);
        cx.defer_in(window, |this, _, cx| {
            if !this.started {
                this.go(cx);
            }
        });
        this.look_for_hidden(cx);
        this
    }

    /// Asks Google again, with the search as it is written now.
    pub fn run(&mut self, cx: &mut Context<Self>) {
        self.look_for_hidden(cx);
        let shown = self.reading.ask().time;
        let time = match self.before_live {
            Some((before, fixed)) if fixed == shown => before,
            _ => shown,
        };
        self.search(time, cx);
    }

    /// Looks at another time. The one before is kept, to go back to.
    pub(super) fn look(&mut self, time: Time, cx: &mut Context<Self>) {
        let before = self.reading.ask().time;
        if before != time {
            self.back.push(before);
            let over = self.back.len().saturating_sub(BACK);
            self.back.drain(..over);
        }
        self.search(time, cx);
    }

    /// One step back: the time that was looked at before this one.
    pub(super) fn look_back(&mut self, cx: &mut Context<Self>) {
        if let Some(time) = self.back.pop() {
            self.search(time, cx);
        }
    }

    pub(super) fn search(&mut self, time: Time, cx: &mut Context<Self>) {
        Memory::edit(&self.project, cx, |m| m.span = time.key());
        let ask = Ask {
            query: self.desk.query(cx),
            time,
        };
        self.reading.search(ask, clock::now());
        self.go(cx);
        self.live_on(cx);
    }

    /// Now, the zone the times are shown in, and the one of the reader.
    pub(super) fn zones(&self, cx: &App) -> Zones {
        let local = ui::local_offset();
        let shown = match Memory::read(&self.project, cx).utc {
            true => time::UtcOffset::UTC,
            false => local,
        };
        Zones {
            now: clock::now(),
            shown,
            local,
        }
    }

    /// Goes on where reading ended: after a pause, a failure or a stop.
    pub(super) fn on(&mut self, cx: &mut Context<Self>) {
        self.reading.older();
        self.reading.again();
        self.go(cx);
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) -> bool {
        let asking = self.reading.asking();
        self.reading.stop();
        self.load.cancel();
        (self.slow, self.later) = (false, None);
        self.list(cx);
        asking
    }

    /// Sends the next question, when there is one.
    fn go(&mut self, cx: &mut Context<Self>) {
        self.started = true;
        (self.slow, self.later) = (false, None);
        self.list(cx);
        let Some(step) = self.reading.step() else {
            return self.load.cancel();
        };
        self.wait(SLOW, cx, |this, cx| {
            this.slow = true;
            cx.notify();
        });
        let api = AppState::cloud(cx).logging.clone();
        let project = self.project.clone();
        let work = async move { api.lines(&project, step).await };
        load::start_with(
            self,
            cx,
            load::place(|v: &mut Self| &mut v.load),
            work,
            |this, page, cx| {
                this.reading.place(Ok(page), clock::now());
                (this.slow, this.later) = (false, None);
                this.list(cx);
            },
        );
    }

    fn wait(&mut self, time: Duration, cx: &mut Context<Self>, then: fn(&mut Self, &mut Context<Self>)) {
        self.later = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, then);
        }));
    }

    /// Asks whether Google leaves lines out for this account. Without an answer nothing is said.
    fn look_for_hidden(&mut self, cx: &mut Context<Self>) {
        let api = AppState::cloud(cx).logging.clone();
        let project = self.project.clone();
        let work = async move { api.sees_data_access(&project).await };
        load::start_quietly(
            self,
            cx,
            load::place(|v: &mut Self| &mut v.looking),
            work,
            |this, sees, cx| {
                this.hidden_logs = !sees;
                cx.notify();
                sees
            },
        );
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        if !self.reading.asking() {
            return;
        }
        if let Some(e) = self.load.value.error().cloned() {
            let now = clock::now();
            self.reading.place(Err(e), now);
            (self.slow, self.later) = (false, None);
            if let Some(when) = self.reading.goes_on() {
                let wait = (when - now).try_into().unwrap_or_default();
                self.wait(wait, cx, |this, cx| this.on(cx));
            }
            self.list(cx);
        } else if !self.load.value.is_busy() {
            // Google found nothing yet and has not looked everywhere.
            self.go(cx);
        }
    }

    pub(super) fn list(&mut self, cx: &mut Context<Self>) {
        let zones = self.zones(cx);
        self.tally = Default::default();
        let memory = Memory::read(&self.project, cx);
        let added = state::telling(&memory.columns, self.reading.lines());
        let rows = self
            .reading
            .listed()
            .into_iter()
            .map(|l| state::row(l, &zones, &added, memory.wrap))
            .collect();
        let marks = self.marks();
        self.desk.listing.update(cx, |l, cx| {
            l.set_heads(state::columns(&added), cx);
            l.set_lines(memory.line(), memory.wrap, cx);
            l.set_marks(marks.clone(), cx);
            l.set_rows(rows, cx)
        });
        self.desk.panel.update(cx, |p, cx| p.mark(marks, cx));
        state::see(&mut self.seen, self.reading.lines());
        state::see_values(&mut self.values, self.reading.lines());
        self.sources = state::sources(&self.seen, self.reading.lines(), &self.reading.ask().query);
        keep_to_list(self, cx);
        let wanted = self
            .wanted_line
            .take_if(|key| self.reading.lines().iter().any(|l| &l.key == key));
        if let Some(key) = wanted {
            desk::Page::open(self, &key, cx);
        }
        self.fill(cx);
        cx.notify();
    }

    /// The words of the search that was asked, to mark them in what it found.
    fn marks(&self) -> Vec<SharedString> {
        let words = state::marks(&self.reading.ask().query);
        words.into_iter().map(SharedString::from).collect()
    }

    /// E: errors and worse alone, and with a second press what stood before.
    fn only_errors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = self.desk.query(cx);
        let to = match Floor::of(&search) {
            Floor::Errors => {
                let before = self.floor_before.take().unwrap_or_else(|| vec![false; 4]);
                state::with_severity_boxes(&search, &before)
            }
            _ => {
                self.floor_before = Some(state::severity_boxes(&search));
                Floor::Errors.write(&search)
            }
        };
        self.write(to, window, cx);
    }

    /// Something from the menu of a line of the list.
    fn row_act(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = self.reading.lines().iter().find(|l| l.key == row).cloned() else {
            return;
        };
        let source = |way: Keep, page: &Self, cx: &App| {
            let at = page.sources.iter().find(|s| s.name() == line.source)?;
            state::keep_source(&page.desk.query(cx), &page.sources, at, way)
        };
        match act {
            "copy-message" => {
                ui::copy("Message", line.whole(), cx);
                ui::notice::done("Copied the message", window, cx);
            }
            "copy-json" => {
                ui::copy(
                    "Line as JSON",
                    serde_json::to_string_pretty(&line.raw).unwrap_or_default(),
                    cx,
                );
                ui::notice::done("Copied the line as JSON", window, cx);
            }
            "copy-link" => {
                if let Some(view) = View::of_line(&self.project, &line) {
                    ui::copy("Link", view.link(), cx);
                    ui::notice::done("Copied a link to this line", window, cx);
                }
            }
            "only-source" | "hide-source" => {
                let way = if act == "only-source" { Keep::Only } else { Keep::Hidden };
                let search = source(way, self, cx);
                self.write(search, window, cx);
            }
            "around" => {
                desk::Page::open(self, row, cx);
                self.desk.panel.update(cx, |p, cx| p.around(window, cx));
            }
            _ => {}
        }
    }

    /// Writes the open line into the panel, and whether the list still has it.
    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some(line) = &self.open else { return };
        let listed = self.reading.lines().iter().any(|l| l.key == line.key);
        // While Google is asked, it can still come.
        let gone = !listed && !self.reading.asking();
        let (zone, line) = (self.zones(cx).shown, line.clone());
        self.desk.panel.update(cx, |p, cx| p.show(&line, zone, gone, cx));
    }

    /// Makes a field a column of the list, or takes its column away.
    fn column(&mut self, path: &str, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let had = Memory::read(&self.project, cx).columns.iter().any(|c| c == path);
        Memory::edit(&self.project, cx, |m| match on {
            true if !had => m.columns.push(path.to_string()),
            true => {}
            false => m.columns.retain(|c| c != path),
        });
        self.list(cx);
        let said = match (on, had) {
            (true, true) => format!("{path} is a column already"),
            (true, false) => format!("Added the column {path}"),
            (false, _) => format!("Removed the column {path}"),
        };
        ui::notice::done(said, window, cx);
    }

    /// Something from the menu of a field of the open line, or of a value in its JSON.
    fn act(&mut self, act: Act, leaf: &Leaf, window: &mut Window, cx: &mut Context<Self>) {
        let keep = |way: Keep, search: &str| {
            let tree = query::parse(search).ok()?;
            Some(state::one_line(&query::keep(tree, &leaf.path, &leaf.value, Some(way))))
        };
        match act {
            // The line stays open, also when the new search leaves it out.
            Act::Only | Act::Hide => {
                let way = if act == Act::Only { Keep::Only } else { Keep::Hidden };
                let search = keep(way, &self.desk.query(cx));
                self.write(search, window, cx);
            }
            Act::Column => {
                let path = leaf.path.clone();
                self.column(&path, true, window, cx);
            }
            Act::Copy => {
                ui::copy_field("Value", &leaf.path, leaf.value.clone(), cx);
                ui::notice::done(format!("Copied: {}", leaf.path), window, cx);
            }
            Act::Path => {
                ui::copy("Field path", leaf.path.clone(), cx);
                ui::notice::done(format!("Copied the path {}", leaf.path), window, cx);
            }
        }
    }

    fn again(&self, cx: &Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| {
            this.look_for_hidden(cx);
            this.on(cx)
        })
    }

    /// A button of the toolbar changed the search: the field says it, and Google is asked.
    pub(super) fn write(&mut self, search: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // A search that can't be read is not changed. Asking shows what is wrong with it.
        if let Some(search) = search {
            self.desk.write(&search, window, cx);
        }
        self.ask(window, cx);
    }

    /// Asks Google, and shows what was asked as chips where that leaves nothing out.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Enter in the search of the sources keeps the only source that is left. With several,
        // nobody can say which.
        if self.find_source.focus_handle(cx).is_focused(window) {
            if let [only] = state::named(&self.sources, &self.find_source.read(cx).value())[..] {
                let only = only.clone();
                self.keep_source(&only, Keep::Only, window, cx);
            }
            return;
        }
        // Enter in the time card is the card's.
        if self.time_card.update(cx, |card, cx| card.entered(window, cx)) {
            return;
        }
        let search = self.desk.query(cx);
        // A link that was pasted is followed, not searched for.
        if let Some(view) = View::read(&search) {
            return self.follow_link(view, window, cx);
        }
        self.wanted_line = None;
        self.as_written.clone_from(&search);
        if cloud_core::logging::query::parse(&search).is_ok() {
            Memory::edit(&self.project, cx, |m| m.ran(&search));
        }
        self.offer_nothing(cx);
        self.run(cx);
        self.show(window, cx);
        self.mark(window, cx);
    }

    /// Puts the whole search in quotes: a pasted message is then looked for as it stands.
    fn search_as_text(&self, cx: &mut Context<Self>) -> Button {
        Button::new("search-words")
            .outline()
            .label("Search for this text")
            .on_click(cx.listener(|this, _, window, cx| {
                let text = cloud_core::logging::query::quote(this.as_written.trim());
                this.to_list(window, cx);
                this.write(Some(text), window, cx);
            }))
    }

    /// Gives the list the keys again, after a button of the bar took them.
    pub(super) fn to_list(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.desk.listing.focus_handle(cx).focus(window, cx);
    }

    /// The conditions of the search, when they are shown as chips.
    fn chips(&self, cx: &App) -> Option<state::Spans> {
        let search = self.desk.query(cx);
        (!self.as_text && !search.is_empty())
            .then(|| state::spans(&search))
            .flatten()
    }

    /// Writes the search as chips, or as the text it is.
    pub(super) fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.desk.lines.clone() else { return };
        match self.chips(cx) {
            Some((text, chips)) => {
                let parts = chips.into_iter().map(|(at, chip)| (at, chip.label)).collect();
                // The space is where writing goes on, as one more condition.
                write_chips(&field, &format!("{text} "), parts, window, cx);
            }
            None if !field.read(cx).tokens().is_empty() => {
                write_chips(&field, &self.desk.query(cx), vec![], window, cx)
            }
            None => {}
        }
    }

    /// Selects the place where the search can't be read, so that it is seen and written over.
    pub(super) fn mark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(at), Some(field)) = (self.reading.mistake().map(|m| m.at), self.desk.lines.clone()) else {
            return;
        };
        let text = self.written(cx);
        // The search was asked without the space in front of it.
        let start = (text.len() - text.trim_start().len() + at).min(text.len());
        let word = text.get(start..).unwrap_or_default();
        let end = start + word.find(char::is_whitespace).unwrap_or(word.len());
        field.update(cx, |field, cx| field.set_selected_range(start..end, cx));
        self.desk.field(cx).focus(window, cx);
    }

    /// The text of the search field as it stands, with the space behind its last word.
    fn written(&self, cx: &App) -> String {
        let field = self.desk.lines.as_ref();
        field.map(|f| f.read(cx).value().to_string()).unwrap_or_default()
    }

    /// Lists what can be written at this place of the search.
    fn offer(&mut self, cx: &mut Context<Self>) {
        let memory = Memory::read(&self.project, cx);
        self.offers = offers::offers(&memory, self.reading.lines(), &self.sources, &self.written(cx));
        self.offer = None;
        cx.notify();
    }

    pub(super) fn offer_nothing(&mut self, cx: &mut Context<Self>) {
        self.offers.clear();
        self.offer = None;
        cx.notify();
    }

    /// Moves through the offers with the arrow keys. Above the first one is the field again.
    fn offer_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.offers.len() as isize - 1;
        let at = self.offer.map_or(-1, |at| at as isize) + by;
        self.offer = (at >= 0).then_some(at.min(last) as usize);
        cx.notify();
    }

    fn take(&mut self, taken: Taken, window: &mut Window, cx: &mut Context<Self>) {
        let (Taken::Take(at) | Taken::Remove(at)) = taken;
        let Some(offer) = self.offers.get(at).cloned() else {
            return;
        };
        if let (Taken::Remove(_), Some(name)) = (taken, &offer.saved) {
            Memory::edit(&self.project, cx, |m| m.forget(name));
            return self.offer(cx);
        }
        self.desk.write(&offer.write, window, cx);
        match offer.runs {
            true => self.ask(window, cx),
            // A field waits for its value: writing goes on behind it, and its values are offered next.
            false => {
                let end = offer.write.len();
                if let Some(field) = &self.desk.lines {
                    field.update(cx, |field, cx| field.set_selected_range(end..end, cx));
                }
                self.offer(cx)
            }
        }
    }

    /// Changes how the screen looks, and writes the list again: its times and rows may differ.
    /// Shows or hides the panel of filters. Where an open line has its place, the line is closed.
    pub(super) fn toggle_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.crowded.get() {
            true => desk::close(self, window, cx),
            false => self.setting(|m| m.hide_filters = !m.hide_filters, cx),
        }
    }

    pub(super) fn setting(&mut self, change: fn(&mut Memory), cx: &mut Context<Self>) {
        Memory::edit(&self.project, cx, change);
        self.list(cx);
        cx.notify();
    }

    /// Saves the search under a name, or forgets it when it is saved.
    pub(super) fn star(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = self.desk.query(cx);
        let memory = Memory::read(&self.project, cx);
        if let Some(name) = memory.saved_as(&search) {
            Memory::edit(&self.project, cx, |m| m.forget(name));
            return cx.notify();
        }
        let chips = state::chips(&search).unwrap_or_default();
        let labels: Vec<_> = chips.into_iter().map(|c| c.label).collect();
        // A search that is only text is named after its first line, until the user names it.
        let name = match labels.is_empty() {
            true => search.lines().next().unwrap_or_default().to_string(),
            false => labels.join(", "),
        };
        let (page, project) = (cx.weak_entity(), self.project.clone());
        let save = move |name: String, _: &mut Window, cx: &mut App| {
            Memory::edit(&project, cx, |m| m.save(&name, &search));
            page.update(cx, |_, cx| cx.notify()).ok();
        };
        prompt::name("Save this search", "Name", name, "Save", save, window, cx);
    }

    fn render_offers(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let focused = self.desk.field(cx).is_focused(window);
        if self.offers.is_empty() || !focused {
            return None;
        }
        let row = |offer: &Offer| Offered {
            group: offer.group,
            name: offer.name.clone().into(),
            code: offer.code,
            end: offer.end.clone().map(Into::into),
            said: offer.said.clone().into(),
            remove: offer
                .saved
                .as_ref()
                .map(|name| format!("Remove the saved search {name}").into()),
        };
        let rows = self.offers.iter().map(row).collect();
        let page = cx.weak_entity();
        let taken = move |taken, window: &mut Window, cx: &mut App| {
            page.update(cx, |this, cx| this.take(taken, window, cx)).ok();
        };
        let scroll = &self.offers_scroll;
        Some(offer_list("search-offers", rows, self.offer, scroll, taken, window, cx))
    }

    fn touch(&mut self, touch: Touch, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.desk.lines.clone() else { return };
        match touch {
            Touch::Change(at) => open_chip(&field, at, window, cx),
            Touch::Remove(at) => {
                let search = state::without(&field.read(cx).value(), at);
                self.write(Some(search), window, cx);
            }
        }
    }

    fn render_search(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let Some(field) = &self.desk.lines else {
            return div();
        };
        let offers = self.render_offers(window, cx);
        let page = cx.weak_entity();
        let touched = move |touch, window: &mut Window, cx: &mut App| {
            page.update(cx, |this, cx| this.touch(touch, window, cx)).ok();
        };
        // A search that chips would leave something out of stays text.
        let search_text = self.desk.query(cx);
        let only_text = !search_text.is_empty() && state::spans(&search_text).is_none();
        let says = match only_text {
            true => "This search can only be shown as text",
            false => "Show the search as text",
        };
        let as_text = Toggle::new("search-as-text")
            .xsmall()
            .ghost()
            .tooltip(says)
            .child(div().text_code(cx).child("</>"))
            .checked(self.as_text || only_text)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.as_text = !this.as_text && !only_text;
                this.show(window, cx);
                cx.notify();
            }));
        let saved = Memory::read(&self.project, cx)
            .saved_as(&search_text)
            .map(str::to_string);
        let says = match &saved {
            Some(name) => format!("Saved as {name}. Remove it"),
            None => "Save this search".to_string(),
        };
        // The star of a saved search is pressed in.
        let star = icon_button("save-search", IconName::Star, says)
            .xsmall()
            .selected(saved.is_some())
            .disabled(search_text.is_empty())
            .on_click(cx.listener(|this, _, window, cx| this.star(window, cx)));
        let buttons = search_buttons([star.into_any_element(), as_text.into_any_element()]);
        let search = chip_search("search-logs", field, "Search the log", touched, cx).addon(buttons);
        // The first line keeps its place when the search grows.
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .self_start()
            .pt(space::XS + space::XXS)
            // A click into the empty field shows what can be written.
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                if this.offers.is_empty() && this.desk.query(cx).is_empty() {
                    this.offer(cx);
                }
            }))
            // The keys of the field go to the offers while there are some.
            .on_action(cx.listener(|this, _: &IntoList, _, cx| match this.offers.is_empty() {
                true => cx.propagate(),
                false => this.offer_step(1, cx),
            }))
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| match this.offer {
                Some(_) => this.offer_step(-1, cx),
                None => cx.propagate(),
            }))
            .on_action(cx.listener(|this, _: &Run, window, cx| match this.offer {
                Some(at) => this.take(Taken::Take(at), window, cx),
                None => cx.propagate(),
            }))
            .on_action(cx.listener(|this, _: &Stop, _, cx| match this.offers.is_empty() {
                true => cx.propagate(),
                false => this.offer_nothing(cx),
            }))
            .child(search)
            .children(offers)
    }

    /// Writes the choice into the search and goes to the lines.
    pub(super) fn keep_source(&mut self, source: &Source, way: Keep, window: &mut Window, cx: &mut Context<Self>) {
        let search = state::keep_source(&self.desk.query(cx), &self.sources, source, way);
        let list = self.desk.listing.focus_handle(cx);
        // Before asking: an Enter that came from the menu would else be answered once more.
        list.focus(window, cx);
        self.write(search, window, cx);
    }

    /// The time card. Its button names the time when it is none of the six.
    pub(super) fn render_other_time(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let time = self.reading.ask().time;
        let label = time.label(self.zones(cx).clock());
        let card = self.time_card.clone();
        let focus = card.focus_handle(cx);
        let button = Button::new("logs-other-time")
            .fitted()
            .outline()
            .w_full()
            .icon(IconName::Clock)
            .label(label);
        let page = cx.weak_entity();
        let owner = cx.weak_entity();
        Popover::new("other-time-menu")
            .open(self.typing_time)
            .on_open_change(move |open, window, cx| {
                page.update(cx, |this, cx| {
                    this.typing_time = *open;
                    if !*open {
                        // After the popover has given the keyboard back to where it was.
                        cx.defer_in(window, |this, window, cx| this.to_list(window, cx));
                    }
                    if *open {
                        this.choose_time(window, cx);
                    }
                    cx.notify();
                })
                .ok();
            })
            .trigger(button)
            .track_focus(&focus)
            .content(move |_, _, cx| {
                // Tab goes round inside the card, as in a dialog: Escape and Cancel leave it.
                let held = card.read(cx).held.clone();
                let spans = owner.update(cx, |this, cx| this.render_spans(cx)).ok();
                v_flex()
                    .gap(space::MD)
                    .children(spans)
                    .child(card.clone())
                    .focus_trap("other-time-card", &held)
            })
    }

    /// Opens the card of another time.
    pub(super) fn choose_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typing_time = true;
        let (time, clock) = (self.reading.ask().time, self.zones(cx).clock());
        self.time_card
            .update(cx, |card, cx| card.begin(time, clock, window, cx));
        cx.notify();
    }

    /// What the page shows beside the lines.
    fn render_view(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = cx.weak_entity();
        Button::new("logs-view")
            .fitted()
            .outline()
            .label("View")
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                // The menu is built when it opens, so it reads what holds then.
                let memory = page.read_with(cx, |this, cx| Memory::read(&this.project, cx));
                let memory = memory.unwrap_or_default();
                let (page, zone) = (page.clone(), page.clone());
                let hidden = page.read_with(cx, |this, _| this.crowded.get()).unwrap_or_default();
                let filters = PopupMenuItem::new("Filters").checked(!memory.hide_filters && !hidden);
                let utc = PopupMenuItem::new("UTC").checked(memory.utc);
                // How the rows stand, then which columns there are.
                let rows = [
                    ("Wrap long lines", memory.wrap, true),
                    ("Closer lines", memory.close, false),
                ];
                let menu = rows.into_iter().fold(menu, |menu, (name, on, wrap)| {
                    let page = page.clone();
                    menu.item(PopupMenuItem::new(name).checked(on).on_click(move |_, _, cx| {
                        page.update(cx, |this, cx| {
                            let change: fn(&mut Memory) = match wrap {
                                true => |m| m.wrap = !m.wrap,
                                false => |m| m.close = !m.close,
                            };
                            this.setting(change, cx);
                        })
                        .ok();
                    }))
                });
                let fields = page.read_with(cx, |this, _| {
                    state::column_choices(&memory.columns, this.reading.lines())
                });
                let columns = fields.unwrap_or_default().into_iter().fold(
                    menu.separator().label("Columns"),
                    |menu, (path, on)| {
                        let page = page.clone();
                        menu.item(PopupMenuItem::new(entry::column_name(&path)).checked(on).on_click(
                            move |_, window, cx| {
                                page.update(cx, |this, cx| this.column(&path, !on, window, cx)).ok();
                            },
                        ))
                    },
                );
                let menu = columns.separator();
                menu.item(filters.on_click(move |_, window, cx| {
                    page.update(cx, |this, cx| this.toggle_filters(window, cx)).ok();
                }))
                .item(utc.on_click(move |_, _, cx| {
                    zone.update(cx, |this, cx| {
                        this.setting(|m| m.utc = !m.utc, cx);
                    })
                    .ok();
                }))
            })
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let text = self
            .reading
            .foot(self.zones(cx).clock(), self.slow)
            .filter(|_| !self.reading.lines().is_empty())?;
        let button = |id: &'static str, label: &'static str| Button::new(id).fitted().outline().label(label);
        let foot = match self.reading.phase() {
            Phase::Asking => {
                let stop = button("stop-reading", "Stop").on_click(cx.listener(|this, _, _, cx| {
                    this.stop(cx);
                }));
                let strip = strip("logs-read", Tone::Busy, text);
                match self.slow {
                    true => strip.button(stop),
                    false => strip,
                }
            }
            Phase::More => strip("logs-read", Tone::Quiet, text)
                .button(button("read-older", "Read older lines").on_click(cx.listener(|this, _, _, cx| this.on(cx)))),
            _ => strip("logs-read", Tone::Quiet, text),
        };
        Some(foot.into_any_element())
    }

    fn render_empty(&self, nothing: Nothing, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match nothing {
            Nothing::Asking => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.stop(cx);
                });
                states::loading("Reading the log", stop, window, cx).into_any_element()
            }
            Nothing::Failed => match self.reading.failure() {
                Some(e) => states::error("logs-error", e, self.again(cx), cx).into_any_element(),
                None => div().into_any_element(),
            },
            Nothing::Stopped => states::cancelled(self.again(cx), cx).into_any_element(),
            Nothing::NoMatch => {
                let text = "Only the lines that were read before were searched.";
                states::empty(IconName::SearchX, "No match in what was read", text, cx).into_any_element()
            }
            Nothing::Mistake => {
                let text = "Correct the search above, then press Enter.";
                states::empty(IconName::SearchX, "This search can't be read", text, cx).into_any_element()
            }
            Nothing::NoLines => self.render_no_lines(cx),
        }
    }

    /// Only after Google looked everywhere: the time, the filters, and two ways on.
    fn render_no_lines(&self, cx: &mut Context<Self>) -> AnyElement {
        let ask = self.reading.ask();
        let filtered = !ask.query.trim().is_empty();
        let text = match filtered {
            true => "Every line of this time was looked at, and none matches the search.".to_string(),
            false => format!("Google has no lines of {} from this time.", self.project),
        };
        let longer = ask.time.longer().map(|span| {
            Button::new("look-longer")
                .outline()
                .label(span.offer())
                .on_click(cx.listener(move |this, _, _, cx| this.look(Time::Span(span), cx)))
        });
        let clear = filtered.then(|| {
            Button::new("clear-search")
                .outline()
                .label("Remove the filters")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.desk.write("", window, cx);
                    this.run(cx);
                }))
        });
        // Words with spaces between them may be a message that was pasted and read as fields.
        let words = ask.query.trim();
        let as_text = (words.contains(' ') && !words.starts_with('"')).then(|| self.search_as_text(cx));
        let ways = h_flex()
            .gap(space::SM)
            .children(as_text)
            .children(longer)
            .children(clear);
        states::empty(IconName::ScrollText, &self.reading.no_lines(), &text, cx)
            .child(ways)
            .into_any_element()
    }
}

impl desk::Page for Logs {
    type Side = Panel;
    const KEYS: &'static str = super::actions::KEYS;

    fn desk(&self) -> &Desk<Panel> {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk<Panel> {
        &mut self.desk
    }

    /// A search is a question to Google, so writing asks nothing. Emptying the field does:
    /// it is how a search is taken away.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        if self.desk.query(cx).is_empty() && !self.reading.ask().query.is_empty() {
            self.run(cx);
        }
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut all = vec![self.render_chart(cx)];
        let mistake = self.reading.mistake().map(|m| {
            let shown = !self.reading.lines().is_empty();
            let text = state::mistake_said(&self.reading.ask().query, &m.message, m.at, shown);
            strip("query-mistake", Tone::Warning, text)
                .button(self.search_as_text(cx).fitted())
                .into_any_element()
        });
        all.extend(mistake);
        all.extend(self.render_live_said());
        // The window says a lost login or connection itself.
        let said = self.reading.failure().is_some_and(|e| states::told(e, cx));
        let again = self.again(cx);
        let gap = self.reading.missing(self.zones(cx).clock(), said);
        let hidden = self
            .hidden_logs
            .then(|| format!("Data Access lines are not shown. You need {DATA_ACCESS}."));
        // One bar for all that is missing.
        let gap = match (gap, hidden) {
            (Some(gap), Some(hidden)) => Some(format!("{gap} {hidden}")),
            (gap, hidden) => gap.or(hidden),
        };
        // The warning of the window has a button that reads this again, so the bar needs none.
        let again_above = said && self.reading.knows();
        all.extend(gap.map(|text| match again_above {
            // The warning of the window is enough of one: this only says from when the lines are.
            true => strip("logs-missing", Tone::Quiet, text).into_any_element(),
            false => missing("logs-missing", text, ("logs-again", &again), None).into_any_element(),
        }));
        all
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let body = match self.reading.nothing() {
            // It holds the keyboard of the list, so that its keys work when nothing was found.
            Some(nothing) => div()
                .size_full()
                .key_context("Listing")
                .track_focus(&self.desk.listing.focus_handle(cx))
                .child(self.render_empty(nothing, window, cx))
                .into_any_element(),
            None => self.desk.listing.clone().into_any_element(),
        };
        let lines = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .children(self.render_new_lines(cx)),
            )
            .children(self.render_foot(cx));
        lines.into_any_element()
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(line) = self.reading.lines().iter().find(|l| l.key == row) else {
            return;
        };
        if self.open.as_ref().is_none_or(|open| open.key != line.key) {
            self.desk.panel.update(cx, desk::Side::restart);
        }
        self.open = Some(line.clone());
        self.fill(cx);
        cx.notify();
    }

    fn is_open(&self) -> bool {
        self.open.is_some()
    }

    fn shut(&mut self) {
        self.open = None;
    }

    /// The line one reads stays, also when a search leaves it out.
    fn hides_open(&self, _: &App) -> bool {
        false
    }

    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.row_act(row, act, window, cx);
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let lacks = state::lacks(&self.reading, self.zones(cx).clock());
        Sheet {
            name: format!("Logs of {}, {}", self.project, self.reading.ask().time.words()),
            count: self.reading.tally().unwrap_or_default(),
            text: state::csv(self.reading.lines(), lacks.as_deref()),
            whole: lacks.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("logs-left-out", "")
    }

    /// The line below the list says how far back was read, and the bar from when old lines are.
    fn read_at(&self, _: &App) -> Option<OffsetDateTime> {
        None
    }

    /// A search is composed, and asking again takes time: Escape never takes it away.
    const KEEPS_SEARCH: bool = true;
    /// Its four columns still say enough beside the panel in a window of 1000.
    const BOTH: f32 = 56.;

    fn left_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let searched = self.reading.ask().query.trim().to_string();
        if self.desk.query(cx) != searched {
            self.desk.write(&searched, window, cx);
            self.offer_nothing(cx);
            self.show(window, cx);
        }
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        self.stop(cx)
    }
}

impl Focusable for Logs {
    /// One writes a search first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.field(cx)
    }
}

impl Render for Logs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Before the button, which says whether an open line has the place of the filters.
        let filters = self.render_filters(window, cx);
        let left = h_flex()
            .w_full()
            .items_start()
            .gap(space::SM)
            .child(div().pt(space::XS + space::XXS).child(self.render_filters_button(cx)))
            .child(self.render_search(window, cx));
        let bar = Toolbar::new("logs-bar").left(left).right(
            h_flex()
                .gap(space::SM)
                .child(self.render_live(cx))
                .child(self.render_view(cx))
                .child(self.render_share(cx))
                .child(self.render_export(cx)),
        );
        let page = frame(self, "logs", "Logs", bar, window, cx);
        // The filters stand beside the page, and their keys are the page's.
        h_flex()
            .size_full()
            .items_start()
            .key_context(super::actions::KEYS)
            // From the filters: what the list and the search hear is beside them, not above.
            .on_action(cx.listener(|this, _: &Find, window, cx| this.desk.field(cx).focus(window, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| this.to_list(window, cx)))
            .on_action(cx.listener(|this, _: &Run, window, cx| {
                // Enter in the search goes on to what was found. A search that can't be read stays.
                let searching = this.desk.field(cx).is_focused(window);
                this.ask(window, cx);
                if searching && this.reading.mistake().is_none() {
                    let list = this.desk.listing.focus_handle(cx);
                    window.defer(cx, move |window, cx| list.focus(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &super::actions::Live, _, cx| this.live(cx)))
            .on_action(cx.listener(|this, _: &super::actions::OnlyErrors, window, cx| this.only_errors(window, cx)))
            .on_action(cx.listener(|this, _: &super::actions::ExportAs, window, cx| this.export(window, cx)))
            .on_action(cx.listener(|this, _: &IntoList, window, cx| {
                // In a search of several lines the arrow moves through the lines.
                if this.desk.query(cx).contains('\n') {
                    return cx.propagate();
                }
                desk::step(this, 1, cx);
                let list = this.desk.listing.focus_handle(cx);
                window.defer(cx, move |window, cx| list.focus(window, cx));
            }))
            .children(filters)
            .child(div().flex_1().min_w_0().h_full().child(page))
    }
}
