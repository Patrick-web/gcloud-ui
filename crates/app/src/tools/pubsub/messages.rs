//! What waits in a subscription: at most ten messages, received and handed back. Their contents
//! come from anyone who can publish, so they are only shown: never saved or logged unasked.

use super::actions::{Peek as Receive, Tick};
use super::catalog::Catalog;
use super::message::{Asked, MessagePanel};
use super::parts;
use super::replay;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone, search_field};
use crate::ui::desk::{self, Desk, Width};
use crate::ui::export::Sheet;
use crate::ui::header::Header;
use crate::ui::listing::{Item, ListingEvent, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::prompt::Confirm;
use crate::ui::roles::roles;
use crate::ui::tokens::TextStyle as _;
use crate::ui::toolbar::Selection;
use crate::ui::{self, states};
use cloud_core::format::{bytes, count, plural};
use cloud_core::iam::file::table;
use cloud_core::pubsub::{Ask, Body, Message, PeekPlan, Pick, Subscription as Sub, cut};
use cloud_core::{CloudError, Remote};
use cloud_gcp::pubsub::{Peek, Replay};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Global, Role, Subscription, TestSupportExt as _, Window,
    div,
};
use std::collections::HashSet;
use time::OffsetDateTime;

const FIND: &str = "Find a message";
const HEADS: [&str; 5] = ["Published", "Ordering key", "Size", "Deliveries", "Start of the text"];
const MOST: u32 = 10;
/// Letters of a message that its line shows.
const START: usize = 120;

/// The warnings that were agreed to since the app was opened.
#[derive(Default)]
struct Agreed(HashSet<Vec<String>>);

impl Global for Agreed {}

type Tabs = Box<dyn Fn() -> AnyElement>;

pub struct MessagesPage {
    project: String,
    id: String,
    catalog: Entity<Catalog>,
    tabs: Tabs,
    peek: Load<Peek>,
    /// Something was received or asked for on this page.
    asked: bool,
    open: Option<String>,
    /// The messages that are picked to be sent again, by id.
    ticked: HashSet<String>,
    replaying: bool,
    /// How the last "Send again" ended, or why it did not start.
    said: Option<(Tone, String)>,
    desk: Desk<MessagePanel>,
    _subscriptions: Vec<Subscription>,
}

impl MessagesPage {
    pub fn new(
        project: String,
        id: String,
        catalog: Entity<Catalog>,
        tabs: Tabs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[2].number = true;
        heads[3].number = true;
        heads[4].rest = true;
        heads[4].share = 3.;
        // The ordering key and the text are what the message holds.
        heads[1].private = true;
        heads[4].private = true;
        let panel = cx.new(MessagePanel::new);
        let width = Width {
            id: "pubsub-messages-panes",
            read: Box::new(|_| None),
            keep: Box::new(|_, _| {}),
        };
        let (desk, mut subscriptions) = Desk::new(panel.clone(), FIND, "Messages", heads, width, window, cx);
        subscriptions.push(cx.subscribe_in(
            &panel,
            window,
            |page: &mut Self, _, asked: &Asked, window, cx| match asked {
                Asked::Step(by) => desk::step(page, *by, cx),
                Asked::Close => desk::close(page, window, cx),
            },
        ));
        subscriptions.push(cx.observe(&catalog, |page: &mut Self, _, cx| {
            desk::Page::arrange(page, cx);
        }));
        subscriptions.push(cx.subscribe(&desk.listing, |page: &mut Self, _, event, cx| {
            if let ListingEvent::Tick { row } = event {
                page.tick(row.clone(), cx);
            }
        }));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| {
            desk::Page::arrange(this, cx)
        }));
        Self {
            project,
            id,
            catalog,
            tabs,
            peek: Load::default(),
            asked: false,
            open: None,
            ticked: HashSet::new(),
            replaying: false,
            said: None,
            desk,
            _subscriptions: subscriptions,
        }
    }

    pub fn busy(&self) -> bool {
        self.peek.value.is_busy() || self.replaying
    }

    fn sub<'a>(&self, cx: &'a App) -> Option<&'a Sub> {
        self.catalog.read(cx).subscription(&self.id)
    }

    /// Why nothing can be received here.
    fn off(&self, cx: &App) -> Option<String> {
        match self.sub(cx)?.peek_plan() {
            PeekPlan::Off(why) => Some(why),
            PeekPlan::Ask { .. } => None,
        }
    }

    /// Receives, after saying what that does where it has not been agreed to.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        let Some(PeekPlan::Ask { ask, warnings }) = self.sub(cx).map(Sub::peek_plan) else {
            return;
        };
        let agreed = cx.try_global::<Agreed>().is_some_and(|a| a.0.contains(&warnings));
        if ask == Ask::OncePerSession && agreed {
            return self.receive(cx);
        }
        let page = cx.entity().downgrade();
        let question = Confirm::new(format!("Receive messages from {}?", self.id), "Peek").warning(warnings.join(" "));
        let done = move |_: &mut Window, cx: &mut App| {
            cx.default_global::<Agreed>().0.insert(warnings.clone());
            page.update(cx, |p, cx| p.receive(cx)).ok();
        };
        question.ask(done, window, cx);
    }

    fn receive(&mut self, cx: &mut Context<Self>) {
        let Some(sub) = self.sub(cx).cloned() else {
            return;
        };
        self.asked = true;
        self.ticked.clear();
        self.said = None;
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.pubsub.peek(&project, &sub, MOST).await };
        let keep = |_: &mut Self, found: Peek, cx: &mut Context<Self>| {
            // When the answer is in its place: the rows are made from it.
            let page = cx.entity();
            cx.defer(move |cx| page.update(cx, desk::Page::arrange));
            found
        };
        load::start_with(self, cx, load::place(|p: &mut Self| &mut p.peek), work, keep);
        cx.notify();
    }

    fn all<'a>(&self, cx: &'a App) -> &'a [Sub] {
        self.catalog.read(cx).subscriptions.get().map_or(&[], |all| all)
    }

    fn offers_replay(&self, cx: &App) -> bool {
        self.sub(cx).is_some_and(|sub| replay::offered(sub, self.all(cx)))
    }

    fn tick(&mut self, row: String, cx: &mut Context<Self>) {
        if !self.offers_replay(cx) || self.replaying {
            return;
        }
        if !self.ticked.remove(&row) {
            self.ticked.insert(row);
        }
        desk::Page::arrange(self, cx);
    }

    fn untick(&mut self, cx: &mut Context<Self>) {
        self.ticked.clear();
        desk::Page::arrange(self, cx);
    }

    fn send_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !AppState::can_edit(cx, &self.project) || self.busy() {
            return;
        }
        let Some(sub) = self.sub(cx).cloned() else {
            return;
        };
        let picked = self.messages().filter(|m| self.ticked.contains(&m.id));
        let plan = match replay::plan(picked, &sub, self.all(cx)) {
            Ok(plan) => plan,
            Err(why) => {
                self.said = Some((Tone::Danger, why));
                cx.notify();
                return;
            }
        };
        self.said = None;
        let (page, project, picks) = (cx.entity().downgrade(), self.project.clone(), plan.picks.clone());
        let done = move |window: &mut Window, cx: &mut App| {
            page.update(cx, |p, cx| p.replay(sub.clone(), picks.clone(), window, cx))
                .ok();
        };
        replay::ask(&project, &plan, done, window, cx);
    }

    fn replay(&mut self, sub: Sub, picks: Vec<Pick>, window: &mut Window, cx: &mut Context<Self>) {
        if !AppState::can_edit(cx, &self.project) || self.busy() {
            return;
        }
        self.replaying = true;
        cx.notify();
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let call = cloud
            .runtime
            .clone()
            .run(async move { cloud.pubsub.replay(&project, &sub, &picks).await });
        // It goes on when the page is left: a message half sent helps nobody.
        cx.spawn_in(window, async move |page, cx| {
            let result = call.await;
            page.update(cx, |p, cx| p.replayed(result, cx)).ok();
        })
        .detach();
    }

    fn replayed(&mut self, result: Result<Replay, CloudError>, cx: &mut Context<Self>) {
        self.replaying = false;
        self.said = Some(replay::outcome(result));
        // What was received is old now: some of it is gone.
        self.peek = Load::default();
        (self.asked, self.open) = (false, None);
        self.ticked.clear();
        desk::Page::arrange(self, cx);
    }

    /// The bar over the list while messages are picked.
    fn selection(&self, cx: &mut Context<Self>) -> Option<Selection> {
        if self.ticked.is_empty() {
            return None;
        }
        let words = plural(self.ticked.len() as i128, "message picked", "messages picked");
        let clear = ui::handler(cx, |this: &mut Self, _, cx| this.untick(cx));
        let off = !AppState::can_edit(cx, &self.project);
        let why = "Sending again needs editing on";
        let label = if self.replaying { "Sending…" } else { "Send again…" };
        let button = Button::new("replay")
            .fitted()
            .primary()
            .icon(IconName::Send)
            .label(label)
            .disabled(off || self.replaying)
            .when(off, |b| b.tooltip(why))
            .on_click(cx.listener(|this, _, window, cx| this.send_again(window, cx)));
        let said = off.then(|| {
            div()
                .id("replay-off")
                .test_support()
                .role(Role::Label)
                .aria_label(why)
                .text_label()
                .text_color(roles(cx).quiet)
                .child(why)
                .into_any_element()
        });
        let actions = said.into_iter().chain([button.into_any_element()]);
        Some(Selection::new(words, clear).actions(actions))
    }

    fn messages(&self) -> impl Iterator<Item = &Message> {
        self.peek.get().into_iter().flat_map(|p| &p.messages)
    }

    fn wanted(&self, cx: &App) -> Vec<&Message> {
        let query = self.desk.query(cx).to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&query);
        self.messages()
            .filter(|m| has(&m.id) || has(&m.ordering_key) || has(&String::from_utf8_lossy(&m.data)))
            .collect()
    }

    fn row(message: &Message, now: OffsetDateTime) -> Row {
        let start = match Body::of(&message.data) {
            Body::Binary(_) => Item::text("Not text").tone(Tone::Quiet),
            _ => {
                let text = String::from_utf8_lossy(&message.data);
                let (start, left) = cut(&text, START);
                let mut line = start.split_whitespace().collect::<Vec<_>>().join(" ");
                if left > 0 {
                    line.push('…');
                }
                Item::code(line)
            }
        };
        let deliveries = match message.deliveries {
            Some(times) => Item::number(f64::from(times), count(i128::from(times))),
            None => Item::text("Not counted").tone(Tone::Quiet),
        };
        let size = message.data.len() as u64;
        Row {
            id: message.id.clone(),
            items: vec![
                Item::moment(&message.published, now, ui::local_offset())
                    .icon(IconName::Mail)
                    .opens(),
                Item::text(message.ordering_key.clone()),
                Item::number(size as f64, bytes(size)),
                deliveries,
                start,
            ],
            acts: vec![],
        }
    }

    /// What is still held, and for how long the reader does not get it.
    fn held(&self) -> Option<String> {
        let peek = self.peek.get()?;
        if peek.held.is_empty() {
            return None;
        }
        let many = plural(peek.held.len() as i128, "message is", "messages are");
        let why = peek.hand_back.as_ref().map(|e| e.explanation()).unwrap_or_default();
        Some(format!(
            "{many} still held. Each stays hidden from the reader for up to {} seconds: {}. {why}",
            peek.hold_secs,
            peek.held.join(", "),
        ))
    }

    fn nothing(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(why) = self.off(cx) {
            let state = states::empty(IconName::MailX, "Peek is not available here", &why, cx);
            let spoken = div().id("peek-off").test_support().role(Role::Status);
            return spoken.aria_label(why).size_full().child(state).into_any_element();
        }
        let text = "Peek receives at most 10 messages and hands them back. Nothing is acknowledged.";
        states::empty(IconName::Mail, "Nothing received yet", text, cx).into_any_element()
    }
}

impl desk::Page for MessagesPage {
    type Side = MessagePanel;
    const KEYS: &'static str = "PubSub";

    fn desk(&self) -> &Desk<MessagePanel> {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk<MessagePanel> {
        &mut self.desk
    }

    fn nothing_chosen(&self) -> &'static str {
        "No message chosen"
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let rows = self.wanted(cx).into_iter().map(|m| Self::row(m, now)).collect();
        let ticked = self.offers_replay(cx).then(|| self.ticked.clone());
        self.desk.listing.update(cx, |l, cx| {
            l.set_rows(rows, cx);
            l.set_ticks(ticked, cx);
        });
        desk::keep_to_list(self, cx);
        if let Some(open) = self.open.clone() {
            self.open(&open, cx);
        }
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut notes = vec![];
        if self.replaying {
            let note = Note::new("replay-sending", Tone::Busy, "Sending the messages again…");
            notes.push(note.strip().into_any_element());
        }
        if let Some((tone, text)) = self.said.clone() {
            notes.push(Note::new("replay-said", tone, text).strip().into_any_element());
        }
        if let Some(text) = self.held() {
            notes.push(Note::new("peek-held", Tone::Warning, text).strip().into_any_element());
        }
        if self.busy() && self.peek.get().is_some() {
            let stop = Button::new("peek-stop").fitted().outline().label("Stop");
            let stop = stop.on_click(cx.listener(|this, _, _, cx| {
                desk::Page::cancel(this, cx);
            }));
            let note = Note::new("peek-loading", Tone::Busy, "Receiving messages…");
            notes.push(note.strip().button(stop).into_any_element());
        }
        let retry = ui::handler(cx, |this: &mut Self, window, cx| this.ask(window, cx));
        let stale = self.peek.value.error().cloned().zip(self.peek.read_at());
        let stale = stale.and_then(|(e, at)| states::stale_bar("peek-stale", &e, at, retry, cx));
        notes.extend(stale.map(|n| div().child(n).into_any_element()));
        notes
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, window, cx| this.ask(window, cx));
        match &self.peek.value {
            Remote::Idle if self.asked => return states::cancelled(retry, cx).into_any_element(),
            Remote::Idle => return self.nothing(cx),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    desk::Page::cancel(this, cx);
                });
                let spinner = states::loading_stoppable("Receiving messages", stop, window, cx);
                let spoken = div().id("peek-loading").test_support().size_full();
                return spoken.child(spinner).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = (
                    "You can't receive messages from this subscription",
                    "the messages of a subscription",
                );
                return parts::failed(&self.project, words, e, retry, cx);
            }
            _ => {}
        }
        if self.desk.listing.read(cx).len(cx) > 0 {
            return self.desk.listing.clone().into_any_element();
        }
        if self.messages().next().is_some() {
            let text = "Any part of an ID, an ordering key or a text finds it.";
            return states::empty(IconName::SearchX, "No message matches", text, cx).into_any_element();
        }
        let text = "That is normal, also when messages wait: Pub/Sub may answer with none. Peek again.";
        let again = Button::new("peek-again")
            .fitted()
            .outline()
            .label("Peek again")
            .on_click(cx.listener(|this, _, window, cx| this.ask(window, cx)));
        states::empty(IconName::Mail, "No message received", text, cx)
            .child(again)
            .into_any_element()
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(message) = self.messages().find(|m| m.id == row).cloned() else {
            return;
        };
        self.open = Some(row.to_string());
        self.desk.panel.update(cx, |p, cx| p.show(message, cx));
        cx.notify();
    }

    fn is_open(&self) -> bool {
        self.open.is_some()
    }

    fn shut(&mut self) {
        self.open = None;
    }

    fn hides_open(&self, cx: &App) -> bool {
        let wanted = self.wanted(cx);
        self.open
            .as_ref()
            .is_some_and(|open| wanted.iter().all(|m| m.id != *open))
    }

    fn choose(&mut self, _: &str, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    /// What is known about the messages, without what is in them.
    fn sheet(&self, cx: &App) -> Sheet {
        let rows = self.wanted(cx).into_iter().map(|m| {
            vec![
                m.id.clone(),
                m.published.clone(),
                m.data.len().to_string(),
                m.deliveries.map(|d| d.to_string()).unwrap_or_default(),
            ]
        });
        Sheet {
            name: format!("Messages of {}", self.id),
            count: plural(self.desk.listing.read(cx).len(cx) as i128, "message", "messages"),
            text: table(&["ID", "Published", "Bytes", "Deliveries"], rows, None),
            whole: true,
        }
    }

    fn counted(&self, cx: &App) -> Option<(&'static str, String)> {
        let received = self.peek.get()?.messages.len();
        let shown = self.desk.listing.read(cx).len(cx);
        let words = match shown < received {
            true => format!("Showing {shown} of {received} received"),
            false => format!("Showing {received} received"),
        };
        Some(("peek-count", words))
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("peek-hands-back", "Every message is handed back")
    }

    fn read_at(&self, _: &App) -> Option<OffsetDateTime> {
        self.peek.read_at()
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        if self.peek.value.is_busy() {
            self.peek.cancel();
            cx.notify();
            return true;
        }
        // Escape drops the picks before it does anything else.
        let picked = !self.ticked.is_empty();
        if picked {
            self.untick(cx);
        }
        picked
    }
}

impl Focusable for MessagesPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.field(cx)
    }
}

impl Render for MessagesPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let off = self.off(cx).is_some() || self.sub(cx).is_none();
        let peek = Button::new("peek")
            .fitted()
            .primary()
            .icon(IconName::Eye)
            .label("Peek")
            .disabled(off || self.busy())
            .on_click(cx.listener(|this, _, window, cx| this.ask(window, cx)));
        let field = search_field(&self.desk.search, FIND, cx).id("search-pubsub");
        let header = Header::new("pubsub-bar").tabs((self.tabs)()).search(field).right(peek);
        let bar = v_flex().child(header.selection(self.selection(cx)));
        desk::frame(self, "messages-page", "Messages", bar, window, cx)
            .on_action(cx.listener(|this, _: &Receive, window, cx| this.ask(window, cx)))
            .on_action(cx.listener(|this, _: &Tick, _, cx| {
                if let Some(row) = this.desk.listing.read(cx).selected(cx) {
                    this.tick(row, cx);
                }
            }))
    }
}
