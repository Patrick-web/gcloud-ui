//! Who can do what with one thing: what is given on it and on every level above.

use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::access::own_domains_strip;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Tone;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{Item, Listing, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::{self, states};
use cloud_core::format::{count, plural};
use cloud_core::iam::access::{self, Reading, Roles};
use cloud_core::iam::file::table;
use cloud_core::iam::member::Homes;
use cloud_core::iam::{Condition, Kind, Level, LevelKind, Member, Policy};
use cloud_core::{CloudError, Remote};
use cloud_gcp::Cloud;
use futures::future::BoxFuture;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};

const HEADS: [&str; 5] = ["Who", "Can", "Role", "Given on", "Note"];

/// The thing whose access is read, and what a tool says about it.
pub trait Subject: Sized + 'static {
    /// The keys of the tool.
    const KEYS: &'static str;
    /// The name of the list.
    const LIST: &'static str;
    /// "This secret".
    const THIS: &'static str;
    /// The start of a role's name which every role here has, and which is left out.
    const ROLE_PREFIX: &'static str;
    /// The names of the page and of its search box.
    const ID: &'static str;
    const SEARCH: &'static str;
    /// What the list leaves out.
    const LEFT_OUT: &'static str;
    /// Said when no grant was found.
    const NOBODY: &'static str;
    /// Said when anybody on the internet has a role here.
    const PUBLIC: Option<&'static str> = None;

    /// Anybody can use it, whatever the roles say.
    fn open_to_all(&self) -> bool {
        false
    }
    /// Said when no grant was found.
    fn nobody(&self) -> &'static str {
        Self::NOBODY
    }

    fn project(&self) -> &str;
    fn name(&self) -> &str;
    /// What is given on the thing itself.
    fn policy(&self, cloud: Cloud) -> BoxFuture<'static, Result<Policy, CloudError>>;
    /// The words for what a role with these permissions lets somebody do here.
    fn may(permissions: &[String]) -> Vec<&'static str>;
    /// The main action of the page.
    fn main(&self) -> AnyElement;

    /// Where the switch between the parts of the page goes, and the choice of layout.
    fn places(&self, parts: AnyElement, _: &mut Context<WhoCan<Self>>) -> (Option<AnyElement>, Option<AnyElement>) {
        (Some(parts), None)
    }

    /// The page with what stays beside it.
    fn beside(&self, body: AnyElement, _alone: bool, _: &mut App) -> AnyElement {
        body
    }
}

/// What was read, before it is judged.
struct Answer {
    /// `None` is the thing itself.
    policies: Vec<(Option<Level>, Policy)>,
    /// Every level above it, also one whose policy could not be read.
    above: Vec<Level>,
    missing: Vec<String>,
    roles: Roles,
}

/// One role, given to one member, in one place.
struct Grant {
    member: Member,
    role: String,
    on: Option<Level>,
    condition: Option<Condition>,
    /// `None` when the role could not be read, so that nobody knows.
    may: Option<Vec<&'static str>>,
}

impl Answer {
    /// Every grant that lets somebody do something with it, or might.
    fn grants(&self, may: fn(&[String]) -> Vec<&'static str>) -> Vec<Grant> {
        let mut all = vec![];
        for (on, policy) in &self.policies {
            for binding in &policy.bindings {
                let role = self.roles.get(&binding.role).and_then(|r| r.as_ref().ok());
                let may = role.map(|r| may(&r.permissions));
                if may.as_ref().is_some_and(Vec::is_empty) {
                    continue;
                }
                all.extend(binding.members.iter().map(|m| Grant {
                    member: Member::read(m),
                    role: binding.role.clone(),
                    on: on.clone(),
                    condition: binding.condition.clone(),
                    may: may.clone(),
                }));
            }
        }
        all
    }
}

/// An address without the ending that every account of Google's own has. Copying, the tooltip
/// and the export keep the whole of it.
fn short(name: &str) -> String {
    let short = name.strip_suffix(".gserviceaccount.com");
    let short = short.map(|s| s.strip_suffix(".iam").unwrap_or(s));
    short.unwrap_or(name).to_string()
}

fn given_on(on: &Option<Level>, this: &str) -> String {
    let Some(level) = on else {
        return this.into();
    };
    let kind = match level.kind {
        LevelKind::Project => return "This project".into(),
        LevelKind::Folder => "Folder",
        // A project has one organisation: its name says nothing more.
        LevelKind::Organization => return "Organisation".into(),
    };
    format!("{kind} {}", level.name.as_ref().unwrap_or(&level.id))
}

/// What of the project and above it could not be read, as the rest of a sentence.
fn unread(project: bool, above: bool) -> Option<&'static str> {
    match (project, above) {
        (true, true) => Some("this project, and the folders and organisation above it"),
        (true, false) => Some("this project"),
        (false, true) => Some("the folders and the organisation above the project"),
        (false, false) => None,
    }
}

pub struct WhoCan<S: Subject> {
    subject: S,
    answer: Load<Answer>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    /// The choice between the parts of the page.
    parts: Box<dyn Fn() -> AnyElement>,
    /// The window has no room for what stays beside.
    alone: bool,
    _subscriptions: Vec<Subscription>,
}

impl<S: Subject> EventEmitter<Go<()>> for WhoCan<S> {}

impl<S: Subject> WhoCan<S> {
    /// For what can change while the page is open.
    pub fn subject_mut(&mut self) -> &mut S {
        &mut self.subject
    }

    pub fn new(subject: S, parts: Box<dyn Fn() -> AnyElement>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[2].rest = true;
        // Beside a column there is less room, and the note has to stay in sight.
        heads[0].share = 2.;
        // A warning is read whole.
        heads[4].share = 2.;
        let (search, listing, wired) = browse::wire("Find who, or a role", S::LIST, heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        // Who counts as outside follows the projects and the own domains.
        subscriptions.push(cx.observe_global::<AppState>(|this, cx| this.arrange(cx)));
        let mut this = Self {
            subject,
            answer: Load::default(),
            search,
            listing,
            saving: Load::default(),
            parts,
            alone: false,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    pub fn has_data(&self) -> bool {
        self.answer.get().is_some()
    }

    pub fn busy(&self) -> bool {
        self.answer.value.is_busy()
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.subject.project().to_string());
        let own = self.subject.policy(cloud.clone());
        let work = async move {
            let level = Level::project(&project);
            let (own, of_project, above) =
                futures::join!(own, cloud.iam.policy(&project, &level), cloud.iam.above(&project),);
            // Without what is given on the thing itself there is no list at all.
            let mut policies = vec![(None, own?)];
            let mut missing = vec![];
            let mut readings = vec![Reading {
                level,
                policy: of_project,
            }];
            let mut unread_above = false;
            match above {
                Ok(above) => readings.extend(above),
                Err(_) => unread_above = true,
            }
            let unread_project = readings.first().is_some_and(|r| r.policy.is_err());
            let above = readings.iter().map(|r| r.level.clone()).collect();
            for reading in readings {
                match reading.policy {
                    Ok(policy) => policies.push((Some(reading.level), policy)),
                    Err(_) if reading.level.kind == LevelKind::Project => {}
                    Err(_) => missing.push(given_on(&Some(reading.level), S::THIS)),
                }
            }
            missing.extend(unread(unread_project, unread_above).map(str::to_string));
            let named: Vec<Reading> = policies
                .iter()
                .map(|(on, policy)| Reading {
                    level: on.clone().unwrap_or_else(|| Level::project(&project)),
                    policy: Ok(policy.clone()),
                })
                .collect();
            // A role that can't be read is shown as unknown.
            let roles = cloud.iam.roles(&project, &access::named(&named)).await;
            Ok::<_, CloudError>(Answer {
                policies,
                above,
                missing,
                roles: roles.unwrap_or_default(),
            })
        };
        let keep = |_: &mut Self, found: Answer, cx: &mut Context<Self>| {
            let page = cx.entity();
            cx.defer(move |cx| page.update(cx, Browse::arrange));
            found
        };
        load::start_with(self, cx, load::place(|v: &mut Self| &mut v.answer), work, keep);
    }

    /// Whether this is somebody to look at twice, and in which words.
    fn marks(&self, grant: &Grant, cx: &App) -> (String, Option<Tone>) {
        let above = self.answer.get().map(|a| a.above.as_slice()).unwrap_or_default();
        let homes = AppState::projects(cx).map(|all| Homes::new(self.subject.project(), above, all));
        let domains = AppState::own_domains(cx);
        let mut words = vec![];
        let mut tone = None;
        if grant.member.kind == Kind::Public {
            (words, tone) = (vec!["Public"], Some(Tone::Danger));
        } else {
            // Not knowing is said: nothing would read as one of the own.
            let word = match grant.member.outside(domains.as_deref(), homes.as_ref()) {
                Some(true) => Some("Outside"),
                None => Some("May be outside"),
                Some(false) => None,
            };
            if let Some(word) = word {
                (words, tone) = (vec![word], Some(Tone::Warning));
            }
        }
        if grant.member.kind == Kind::Deleted {
            words.push(grant.member.word());
        }
        if grant.condition.is_some() {
            words.push("Only under a condition");
        }
        (words.join(", "), tone)
    }

    /// Those with the search in one of their columns.
    fn wanted(&self, cx: &App) -> Vec<(Grant, [String; 5], Option<Tone>)> {
        let query = browse::query(self, cx);
        let grants = self.answer.get().map(|a| a.grants(S::may)).unwrap_or_default();
        let roles = self.answer.get().map(|a| &a.roles);
        let rows = grants.into_iter().map(|g| {
            let can = match &g.may {
                Some(may) => may.join(", "),
                None => "Unknown".into(),
            };
            let whole = roles.map_or_else(|| g.role.clone(), |all| access::title(&g.role, all));
            // Every role of this view is about this kind of thing: the words that say so are left out.
            let role = whole.strip_prefix(S::ROLE_PREFIX).unwrap_or(&whole).to_string();
            let (note, tone) = self.marks(&g, cx);
            let cells = [short(&g.member.name), can, role, given_on(&g.on, S::THIS), note];
            (g, cells, tone)
        });
        rows.filter(|(g, cells, _)| {
            let title = roles.map(|all| access::title(&g.role, all)).unwrap_or_default();
            // The cell leaves out the end of an address: the whole of it is found too.
            let mut all = cells.iter().chain([&g.member.name, &g.role, &title]);
            all.any(|c| c.to_lowercase().contains(&query))
        })
        .collect()
    }

    fn render_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        match &self.answer.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading("Loading who has access", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("access-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        match self.listing.read(cx).len(cx) {
            0 if browse::query(self, cx).is_empty() => {
                states::empty(IconName::SearchX, "Nobody was found", self.subject.nobody(), cx).into_any_element()
            }
            0 => states::empty(
                IconName::SearchX,
                "No grant matches",
                "A name, a role or a level finds it.",
                cx,
            )
            .into_any_element(),
            _ => self.listing.clone().into_any_element(),
        }
    }

    pub fn alone(&mut self, alone: bool) {
        self.alone = alone;
    }
}

impl<S: Subject> Browse for WhoCan<S> {
    type To = ();
    const OPENS: bool = false;

    fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    fn listing(&self) -> &Entity<Listing> {
        &self.listing
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let rows = self.wanted(cx).into_iter().map(|(g, cells, tone)| {
            let [who, can, role, on, note] = cells;
            let note = Item::text(note);
            Row {
                id: format!("{}|{}|{on}", g.member.raw, g.role),
                items: vec![
                    Item::text(who).exact(g.member.address().to_string()),
                    Item::text(can),
                    Item::text(role).exact(g.role.clone()),
                    Item::text(on),
                    match tone {
                        Some(tone) => note.tone(tone),
                        None => note,
                    },
                ],
                acts: vec![],
            }
        });
        let rows = rows.collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    /// A grant has no page of its own.
    fn open(&mut self, _: &str, _: &mut Context<Self>) {}

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.busy();
        if loading {
            self.answer.cancel();
            cx.notify();
        }
        loading
    }
}

impl<S: Subject> Exports for WhoCan<S> {
    const KEYS: &'static str = S::KEYS;

    fn saving(&self) -> &Load<()> {
        &self.saving
    }

    fn saving_mut(&mut self) -> &mut Load<()> {
        &mut self.saving
    }

    fn ready(&self, cx: &App) -> bool {
        self.listing.read(cx).len(cx) > 0
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let rows = self.wanted(cx).into_iter().map(|(g, cells, _)| {
            let [_, can, _, on, note] = cells;
            vec![g.member.raw, can, g.role, on, note]
        });
        let missing = self.answer.get().filter(|a| !a.missing.is_empty());
        let missing = missing.map(|a| a.missing.join(", "));
        Sheet {
            name: format!("Access to {}", self.subject.name()),
            count: plural(self.listing.read(cx).len(cx) as i128, "grant", "grants"),
            text: table(&HEADS, rows, missing.as_deref()),
            whole: missing.is_none(),
        }
    }
}

impl<S: Subject> Focusable for WhoCan<S> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        browse::focus(self, cx)
    }
}

impl<S: Subject> Render for WhoCan<S> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = self.render_body(window, cx);
        body = self.subject.beside(body, self.alone, cx);
        let (parts, layout) = self.subject.places((self.parts)(), cx);
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let read_at = self.answer.read_at();
        let stale = self.answer.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("access-stale", &e, at, retry, cx));
        let mut strips: Vec<AnyElement> = stale.into_iter().map(IntoElement::into_any_element).collect();
        if let Some(missing) = self.answer.get().map(|a| &a.missing).filter(|m| !m.is_empty()) {
            let words = format!("This list may be incomplete. Not read: {}.", missing.join(", "));
            strips.push(
                Note::new("access-missing", Tone::Warning, words)
                    .strip()
                    .into_any_element(),
            );
        }
        // Of every grant: the sentence does not come and go with the search.
        let grants = self.answer.get().map(|a| a.grants(S::may)).unwrap_or_default();
        let public = self.subject.open_to_all() || grants.iter().any(|g| g.member.kind == Kind::Public);
        if let Some(words) = S::PUBLIC.filter(|_| public) {
            strips.push(
                Note::new("access-public", Tone::Warning, words)
                    .strip()
                    .into_any_element(),
            );
        }
        let outside = grants.iter().any(|g| self.marks(g, cx).1 == Some(Tone::Warning));
        let own = outside.then(|| own_domains_strip(cx)).flatten();
        strips.extend(own.map(IntoElement::into_any_element));
        let shown = self.listing.read(cx).len(cx);
        let words = self.answer.get().map(|a| {
            let all = a.grants(S::may).len();
            let whole = plural(all as i128, "grant", "grants");
            match shown == all {
                true => whole,
                false => format!("{} of {whole}", count(shown as i128)),
            }
        });
        let around = Around {
            id: S::ID,
            bar: "access-bar",
            search: S::SEARCH,
            left_out: ("access-left-out", S::LEFT_OUT),
            title: self.subject.name().to_string(),
            count: ("access-count", words),
            parts,
            layout,
            find: Some("Find who, or a role"),
            main: Some(self.subject.main()),
            strips,
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}
