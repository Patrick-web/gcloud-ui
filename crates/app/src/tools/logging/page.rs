//! The page of the Logs tool: a search, the lines newest first, and one line in the panel.

use super::actions::{IntoList, Run};
use super::panel::{Panel, PanelEvent};
use super::state::{self, Floor, HEADS, Memory, Source};
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::{Tone, search_field, segments};
use crate::ui::desk::{self, Desk, Width, frame, keep_to_list, missing, strip};
use crate::ui::export::{self, Sheet};
use crate::ui::listing::heads;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::logging::entry::Line;
use cloud_core::logging::query::Keep;
use cloud_core::logging::read::{Ask, Clock, Nothing, Phase, Reading, Span};
use gpui_kit::component::button::{Button, Toggle, ToggleVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, TestSupportExt as _, Window, div,
};
use time::OffsetDateTime;

const FIND: &str = "Search the log, like severity>=ERROR or \"timeout\"";

fn clock() -> Clock {
    (clock::now(), ui::local_offset())
}

pub struct Logs {
    pub(super) project: String,
    pub(super) reading: Reading,
    /// The request that is on its way.
    load: Load<()>,
    desk: Desk<Panel>,
    /// The line in the panel. It stays when the list loses it.
    open: Option<Line>,
    /// Every source that wrote a line since the page was opened: its field and its value.
    seen: Vec<(String, String)>,
    /// The source menu, as the lines and the search of now make it.
    sources: Vec<Source>,
    /// Narrows the source menu down.
    find_source: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl Logs {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut columns = heads(&HEADS);
        // The message is what one reads.
        columns[3].share = 5.;
        let panel = cx.new(Panel::new);
        let (read, kept) = (project.clone(), project.clone());
        let width = Width {
            id: "logs-panes",
            read: Box::new(move |cx| Memory::read(&read, cx).panel),
            keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
        };
        let (desk, mut subscriptions) = Desk::new(panel.clone(), FIND, "Lines of the log", columns, width, window, cx);
        subscriptions.push(
            cx.subscribe_in(
                &panel,
                window,
                |page: &mut Self, _, event: &PanelEvent, window, cx| match event {
                    PanelEvent::Step(by) => desk::step(page, *by, cx),
                    PanelEvent::Close => desk::close(page, window, cx),
                },
            ),
        );
        let find_source = cx.new(|cx| InputState::new(window, cx).placeholder("Search the sources"));
        subscriptions.push(cx.subscribe(&find_source, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        }));
        // An answer that is empty and not the end, and one that failed, are followed up here.
        subscriptions.push(cx.observe_self(|this, cx| this.follow(cx)));
        let ask = Ask {
            query: String::new(),
            span: Memory::read(&project, cx).span(),
        };
        let mut this = Self {
            project,
            reading: Reading::new(ask, clock::now()),
            load: Load::default(),
            desk,
            open: None,
            seen: vec![],
            sources: vec![],
            find_source,
            _subscriptions: subscriptions,
        };
        this.go(cx);
        this
    }

    /// Asks Google again, with the search as it is written now.
    pub fn run(&mut self, cx: &mut Context<Self>) {
        self.look(self.reading.ask().span, cx);
    }

    fn look(&mut self, span: Span, cx: &mut Context<Self>) {
        Memory::edit(&self.project, cx, |m| m.span = span.key().to_string());
        let ask = Ask {
            query: self.desk.query(cx),
            span,
        };
        self.reading.search(ask, clock::now());
        self.go(cx);
    }

    /// Goes on where reading ended: after a pause, a failure or a stop.
    fn on(&mut self, cx: &mut Context<Self>) {
        self.reading.older();
        self.reading.again();
        self.go(cx);
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) -> bool {
        let asking = self.reading.asking();
        self.reading.stop();
        self.load.cancel();
        self.list(cx);
        asking
    }

    /// Sends the next question, when there is one.
    fn go(&mut self, cx: &mut Context<Self>) {
        self.list(cx);
        let Some(step) = self.reading.step() else {
            return self.load.cancel();
        };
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
                this.list(cx);
            },
        );
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        if !self.reading.asking() {
            return;
        }
        if let Some(e) = self.load.value.error().cloned() {
            self.reading.place(Err(e), clock::now());
            self.list(cx);
        } else if !self.load.value.is_busy() {
            // Google found nothing yet and has not looked everywhere.
            self.go(cx);
        }
    }

    fn list(&mut self, cx: &mut Context<Self>) {
        let zone = ui::local_offset();
        let rows = self.reading.lines().iter().map(|l| state::row(l, zone)).collect();
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        state::see(&mut self.seen, self.reading.lines());
        self.sources = state::sources(&self.seen, self.reading.lines(), &self.reading.ask().query);
        keep_to_list(self, cx);
        self.fill(cx);
        cx.notify();
    }

    /// Writes the open line into the panel, and whether the list still has it.
    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some(line) = &self.open else { return };
        let listed = self.reading.lines().iter().any(|l| l.key == line.key);
        // While Google is asked, it can still come.
        let gone = !listed && !self.reading.asking();
        let zone = ui::local_offset();
        let head = (state::title(line, zone), state::sign(line.severity).0);
        let facts = state::facts(line, zone);
        self.desk.panel.update(cx, |p, cx| p.show(head, facts, gone, cx));
    }

    fn again(&self, cx: &Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| this.on(cx))
    }

    /// A button of the toolbar changed the search: the field says it, and Google is asked.
    fn write(&mut self, search: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // A search that can't be read is not changed. Asking shows what is wrong with it.
        if let Some(search) = search {
            self.desk.write(&search, window, cx);
        }
        self.run(cx);
    }

    fn render_levels(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = cx.weak_entity();
        let choose = move |floor: &Floor, window: &mut Window, cx: &mut App| {
            let floor = *floor;
            page.update(cx, |this, cx| {
                let search = floor.write(&this.desk.query(cx));
                this.write(search, window, cx);
            })
            .ok();
        };
        let ways = Floor::ALL.map(|f| (f, f.way(self.reading.lines())));
        segments("logs-severity", ways, Floor::of(&self.reading.ask().query), choose)
    }

    /// One source of the menu: its name, its lines, and the two things a search can do with it.
    fn render_source(&self, source: &Source, cx: &mut Context<Self>) -> AnyElement {
        let name = source.name().to_string();
        let way = |id: &str, label: &'static str, says: &str, way: Keep| {
            let source = source.clone();
            // Pressed in while the search says it.
            Toggle::new(ui::id(format!("{id}-{name}")))
                .small()
                .ghost()
                .tooltip(format!("{says} {name}"))
                .child(label)
                .checked(source.kept == Some(way))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let search = state::keep_source(&this.desk.query(cx), &this.sources, &source, way);
                    this.write(search, window, cx);
                }))
        };
        h_flex()
            .id(ui::id(format!("source-{name}")))
            .test_support()
            .aria_label(source.said())
            .h(height::ROW)
            .gap(space::SM)
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .child(
                div()
                    .text_color(roles(cx).quiet)
                    .font_features(ui::tabular())
                    .child(cloud_core::format::count(source.found as i128)),
            )
            .child(way("only", "Only this", "Only", Keep::Only))
            .child(way("hide", "Hide", "Hide", Keep::Hidden))
            .into_any_element()
    }

    /// The sources that wrote the lines read, to keep one alone or to leave some out.
    fn render_sources(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let find = self.find_source.clone();
        let shown = state::named(&self.sources, &find.read(cx).value());
        let none = match self.sources.is_empty() {
            true => "No lines were read yet.",
            false => "No source has this in its name.",
        };
        let quiet = roles(cx).quiet;
        let none = shown.is_empty().then(|| {
            let said = div().id("no-source").test_support().aria_label(none);
            said.py(space::SM).text_color(quiet).child(none)
        });
        let rows: Vec<_> = shown.into_iter().map(|s| self.render_source(s, cx)).collect();
        let list = v_flex()
            .id("source-rows")
            .max_h(height::PICTURE)
            .overflow_y_scroll()
            .children(rows)
            .children(none);
        let field = search_field(&find, "Search the sources", cx).id("find-source");
        let menu = v_flex()
            .w(width::TEXT)
            .gap(space::SM)
            .text_body()
            .child(field)
            .child(list);
        // The menu is drawn anew with the page, so it is built once for each drawing.
        let menu = std::cell::RefCell::new(Some(menu.into_any_element()));
        let button = Button::new("logs-source")
            .small()
            .outline()
            .label(state::source_word(&self.sources))
            .dropdown_caret(true);
        Popover::new("source-menu")
            .trigger(button)
            .track_focus(&find.focus_handle(cx))
            .content(move |_, _, _| menu.borrow_mut().take().unwrap_or_else(|| div().into_any_element()))
    }

    fn render_times(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let levels = self.render_levels(cx);
        let sources = self.render_sources(cx);
        let page = cx.weak_entity();
        let look = move |span: &Span, _: &mut Window, cx: &mut App| {
            page.update(cx, |this, cx| this.look(*span, cx)).ok();
        };
        let times = Span::ALL.map(|s| (s, s.label()));
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap(space::MD)
            .px(space::MD)
            .py(space::SM)
            .child(levels)
            .child(sources)
            .child(segments("logs-time", times, self.reading.ask().span, look))
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let text = self
            .reading
            .foot(clock())
            .filter(|_| !self.reading.lines().is_empty())?;
        let button = |id: &'static str, label: &'static str| Button::new(id).small().outline().label(label);
        let foot = match self.reading.phase() {
            Phase::Asking => strip("logs-read", Tone::Busy, text).button(button("stop-reading", "Stop").on_click(
                cx.listener(|this, _, _, cx| {
                    this.stop(cx);
                }),
            )),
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
                states::loading("Reading the log", 12, stop, window, cx).into_any_element()
            }
            Nothing::Failed => match self.reading.failure() {
                Some(e) => states::error("logs-error", e, self.again(cx), cx).into_any_element(),
                None => div().into_any_element(),
            },
            Nothing::Stopped => states::cancelled(self.again(cx), cx).into_any_element(),
            Nothing::NoMatch => {
                let text = "Only the lines that were read before were searched.";
                states::empty("No match in what was read", text, cx).into_any_element()
            }
            Nothing::Mistake => {
                let text = "Correct the search above, then press Enter.";
                states::empty("Nothing was read yet", text, cx).into_any_element()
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
        let longer = ask.span.longer().map(|span| {
            Button::new("look-longer")
                .outline()
                .label(span.offer())
                .on_click(cx.listener(move |this, _, _, cx| this.look(span, cx)))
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
        let ways = h_flex().gap(space::SM).children(longer).children(clear);
        states::empty(&self.reading.no_lines(), &text, cx)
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
        let mut all = vec![self.render_times(cx).into_any_element()];
        let mistake = self.reading.mistake().map(|m| {
            let text = format!(
                "The search can't be read: {}. The lines are from the search before it.",
                m.message
            );
            strip("query-mistake", Tone::Warning, text).into_any_element()
        });
        all.extend(mistake);
        // The window says a lost login or connection itself.
        let said = self.reading.failure().is_some_and(|e| states::told(e, cx));
        let again = self.again(cx);
        let gap = self.reading.missing(clock(), said);
        all.extend(gap.map(|text| missing("logs-missing", text, ("logs-again", &again), None).into_any_element()));
        all
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let body = match self.reading.nothing() {
            Some(nothing) => self.render_empty(nothing, window, cx),
            None => self.desk.listing.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().child(body))
            .children(self.render_foot(cx))
            .into_any_element()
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

    fn choose(&mut self, _: &str, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    fn sheet(&self, _: &App) -> Sheet {
        let lacks = state::lacks(&self.reading, clock());
        Sheet {
            name: format!("Logs of {}, {}", self.project, self.reading.ask().span.words()),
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
        self.desk.search.focus_handle(cx)
    }
}

impl Render for Logs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let find = search_field(&self.desk.search, "Search the log", cx).id("search-logs");
        let bar = Toolbar::new("logs-bar")
            .left(div().flex_1().min_w_0().child(find))
            .right(export::button(self, cx));
        frame(self, "logs", "Logs", bar, window, cx)
            .on_action(cx.listener(|this, _: &Run, _, cx| this.run(cx)))
            .on_action(cx.listener(|this, _: &IntoList, window, cx| {
                desk::step(this, 1, cx);
                let list = this.desk.listing.focus_handle(cx);
                window.defer(cx, move |window, cx| list.focus(window, cx));
            }))
    }
}
