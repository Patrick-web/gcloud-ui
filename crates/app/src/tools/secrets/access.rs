//! Who can read, add to or manage one secret: what is given on it and on every level above.

use super::columns;
use crate::load::{self, Load};
use crate::shell::actions::Visit;
use crate::state::AppState;
use crate::ui::access::own_domains_strip;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::{Fitted as _, Tone};
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::format::{count, plural};
use cloud_core::iam::access::{self, Reading, Roles};
use cloud_core::iam::file::table;
use cloud_core::iam::member::Homes;
use cloud_core::iam::{Condition, Kind, Level, LevelKind, Member, Policy};
use cloud_core::logging::read::{Span, Time};
use cloud_core::logging::share::View;
use cloud_core::secrets::{May, may};
use cloud_core::{CloudError, Remote};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};

const HEADS: [&str; 5] = ["Who", "Can", "Role", "Given on", "Note"];

/// What was read, before it is judged.
struct Answer {
    /// `None` is the secret itself.
    policies: Vec<(Option<Level>, Policy)>,
    /// Every level above the secret, also one whose policy could not be read.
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
    may: Option<Vec<May>>,
}

impl Answer {
    /// Every grant that lets somebody do something with the value, or might.
    fn grants(&self) -> Vec<Grant> {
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

fn given_on(on: &Option<Level>) -> String {
    let Some(level) = on else {
        return "This secret".into();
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

pub struct Access {
    project: String,
    secret: String,
    answer: Load<Answer>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    /// The choice between the parts of the secret's page.
    parts: Box<dyn Fn() -> AnyElement>,
    /// All secrets, which stay beside this view in columns.
    secrets: Entity<Listing>,
    /// The window has no room for them.
    alone: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<()>> for Access {}

impl Access {
    pub fn new(
        project: String,
        secret: String,
        parts: Box<dyn Fn() -> AnyElement>,
        secrets: Entity<Listing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[2].rest = true;
        // Beside the secrets column there is less room, and the note has to stay in sight.
        heads[0].share = 2.;
        // A warning is read whole.
        heads[4].share = 2.;
        let (search, listing, wired) = browse::wire("Find who, or a role", "Secrets", heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        // Who counts as outside follows the projects and the own domains.
        subscriptions.push(cx.observe_global::<AppState>(|this, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            secret,
            answer: Load::default(),
            search,
            listing,
            saving: Load::default(),
            parts,
            secrets,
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
        let (cloud, project, name) = (AppState::cloud(cx), self.project.clone(), self.secret.clone());
        let work = async move {
            let level = Level::project(&project);
            let (own, of_project, above) = futures::join!(
                cloud.secrets.policy(&project, &name),
                cloud.iam.policy(&project, &level),
                cloud.iam.above(&project),
            );
            // Without what is given on the secret there is no list at all.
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
                    Err(_) => missing.push(given_on(&Some(reading.level))),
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
        let homes = AppState::projects(cx).map(|all| Homes::new(&self.project, above, all));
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
        let grants = self.answer.get().map(Answer::grants).unwrap_or_default();
        let roles = self.answer.get().map(|a| &a.roles);
        let rows = grants.into_iter().map(|g| {
            let can = match &g.may {
                Some(may) => may.iter().map(|m| m.word()).collect::<Vec<_>>().join(", "),
                None => "Unknown".into(),
            };
            let whole = roles.map_or_else(|| g.role.clone(), |all| access::title(&g.role, all));
            // Every role of this view is about secrets: the words that say so are left out.
            let role = whole.strip_prefix("Secret Manager ").unwrap_or(&whole).to_string();
            let (note, tone) = self.marks(&g, cx);
            let cells = [short(&g.member.name), can, role, given_on(&g.on), note];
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
                return states::loading("Loading who has access", 6, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("access-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        match self.listing.read(cx).len(cx) {
            0 if browse::query(self, cx).is_empty() => states::empty(
                "Nobody was found",
                "No role that was read lets anybody read, add to or manage this secret.",
                cx,
            )
            .into_any_element(),
            0 => states::empty("No grant matches", "A name, a role or a level finds it.", cx).into_any_element(),
            _ => self.listing.clone().into_any_element(),
        }
    }

    pub fn alone(&mut self, alone: bool) {
        self.alone = alone;
    }

    /// Leads to who did read the value in the last week.
    fn logs_button(&self) -> AnyElement {
        let query = format!(
            "protoPayload.methodName:\"AccessSecretVersion\"\nprotoPayload.resourceName:\"secrets/{}/versions/\"",
            self.secret
        );
        let view = View {
            project: self.project.clone(),
            query,
            time: Time::Span(Span::Day7),
            line: None,
        };
        let link = view.link();
        Button::new("access-logs")
            .fitted()
            .icon(IconName::FileText)
            .label("Reads in Logs")
            .on_click(move |_, window, cx| {
                let visit = Visit {
                    tool: "logging".into(),
                    place: link.clone(),
                };
                window.dispatch_action(Box::new(visit), cx);
            })
            .into_any_element()
    }
}

impl Browse for Access {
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

impl Exports for Access {
    const KEYS: &'static str = "Secrets";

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
            name: format!("Access to {}", self.secret),
            count: plural(self.listing.read(cx).len(cx) as i128, "grant", "grants"),
            text: table(&HEADS, rows, missing.as_deref()),
            whole: missing.is_none(),
        }
    }
}

impl Focusable for Access {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        browse::focus(self, cx)
    }
}

impl Render for Access {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = self.render_body(window, cx);
        if self.secrets.read(cx).is_column() && !self.alone {
            body = listing::side_by_side(std::slice::from_ref(&self.secrets), body, cx);
        }
        let layout = h_flex()
            .gap(space::SM)
            .child((self.parts)())
            .child(columns::layout(&self.project, cx));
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
        let grants = self.answer.get().map(Answer::grants).unwrap_or_default();
        let outside = grants.iter().any(|g| self.marks(g, cx).1 == Some(Tone::Warning));
        let own = outside.then(|| own_domains_strip(cx)).flatten();
        strips.extend(own.map(IntoElement::into_any_element));
        let shown = self.listing.read(cx).len(cx);
        let words = self.answer.get().map(|a| {
            let all = a.grants().len();
            let whole = plural(all as i128, "grant", "grants");
            match shown == all {
                true => whole,
                false => format!("{} of {whole}", count(shown as i128)),
            }
        });
        let around = Around {
            id: "secret-access",
            bar: "access-bar",
            search: "search-secrets",
            left_out: (
                "access-left-out",
                "Group members and deny rules are not shown. Reads are logged only when data access logs are on",
            ),
            title: self.secret.clone(),
            count: ("access-count", words),
            parts: None,
            layout: Some(layout.into_any_element()),
            find: Some("Find who, or a role"),
            main: Some(self.logs_button()),
            strips,
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}
