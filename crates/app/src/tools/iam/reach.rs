//! The roles of one account on every project that can be opened.

use super::catalog::Catalog;
use super::found::{self, HEADS, Spot};
use super::frame::{Desk, Go, Page, frame, new_desk};
use super::one::Parts;
use super::survey::Survey;
use crate::state::AppState;
use crate::ui::access::{Report, mark};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, search_field};
use crate::ui::desk::{self, Page as _, keep_to_list, missing_from, no_match, strip, tally};
use crate::ui::export::{self, Sheet};
use crate::ui::listing::heads_led;
use crate::ui::tokens::{space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::format::{count, plural};
use cloud_core::iam::Member;
use cloud_core::iam::reach::{Way, Who};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find a project, a role or a level";

/// Said below the list, always.
const LEFT_OUT: &str = "Not in this list: projects that you can't open, roles through a group, deny rules, and access to single things such as one bucket.";

pub struct Reach {
    who: Who,
    catalog: Entity<Catalog>,
    survey: Entity<Survey>,
    go: Go,
    parts: Parts,
    desk: Desk,
    spots: Vec<Spot>,
    titled: usize,
    /// The line that the panel shows, while it is open.
    about: Option<String>,
    _subscriptions: Vec<Subscription>,
}

const ALONE: &str = "The list of your projects is not known, so only this project was read.";

impl Reach {
    pub fn new(
        (project, who): (&str, Who),
        (catalog, survey): (Entity<Catalog>, Entity<Survey>),
        (go, parts): (Go, Parts),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (desk, mut subscriptions) = new_desk(
            (project, &catalog),
            FIND,
            "Roles of the account",
            heads_led(&HEADS),
            window,
            cx,
        );
        subscriptions.push(cx.observe(&survey, |this: &mut Self, _, cx| this.gather(cx)));
        // The titles of the roles.
        subscriptions.push(cx.observe(&catalog, |this: &mut Self, _, cx| this.arrange(cx)));
        let mut this = Self {
            who,
            catalog,
            survey,
            go,
            parts,
            desk,
            spots: vec![],
            titled: 0,
            about: None,
            _subscriptions: subscriptions,
        };
        this.gather(cx);
        this
    }

    /// Looks through everything that was read.
    fn gather(&mut self, cx: &mut Context<Self>) {
        self.spots = found::spots(&self.who, self.survey.read(cx));
        let mut names: Vec<String> = vec![];
        for spot in &self.spots {
            if let Spot::Role(f) = spot
                && !names.contains(&f.grant.role)
            {
                names.push(f.grant.role.clone());
            }
        }
        let roles = self.catalog.read(cx).eye().roles;
        names.retain(|name| !roles.contains_key(name));
        if !names.is_empty() {
            self.catalog.update(cx, |c, cx| c.want_roles(names, cx));
        }
        self.arrange(cx);
    }

    /// The account as Google writes it where it was given a role.
    pub fn named(&self) -> Option<&Member> {
        self.spots.iter().find_map(|s| match s {
            Spot::Role(f) if f.way == Way::Itself => Some(&f.grant.member),
            _ => None,
        })
    }

    fn at(&self, row: &str) -> Option<&Spot> {
        self.spots.iter().find(|s| s.id() == row)
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some(row) = &self.about else { return };
        let catalog = self.catalog.read(cx);
        let told = self
            .at(row)
            .map(|s| found::tell(s, &self.who, found::older_of(s, self.survey.read(cx)), &catalog.eye()));
        let gap = found::gap(self.survey.read(cx), "").unwrap_or_default();
        self.desk.panel.update(cx, |p, cx| match told {
            Some(told) => p.show(told, cx),
            None => {
                let text = format!("It was not in what was read last. {gap}");
                p.nothing("Not in the list any more", text.trim().into(), cx)
            }
        });
    }

    fn render_strips(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let survey = self.survey.read(cx);
        let (read, of) = (survey.read(), survey.projects().len());
        let far = format!(
            "{} of {}",
            count(read as i128),
            plural(of as i128, "project", "projects")
        );
        let again = ui::handler(cx, |this: &mut Self, _, cx| {
            this.survey.update(cx, |s, cx| s.again(cx));
            this.catalog.update(cx, |c, cx| c.roles_again(cx));
        });
        let catalog = self.catalog.read(cx);
        let older = [found::older(survey), catalog.roles_older()];
        let report = Report {
            what: "who has access",
            places: survey.places(),
        };
        let said = older[0].as_deref().unwrap_or_default();
        let gaps = [found::brief(survey, &report.places, said), catalog.roles_gap()];
        let join = |all: [Option<String>; 2]| all.into_iter().flatten().collect::<Vec<_>>().join(" ");
        let alone = AppState::projects(cx).is_none().then(|| ALONE.to_string());
        let parts = [alone.unwrap_or_default(), join(older), join(gaps)];
        let said: Vec<&str> = parts.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
        let text = said.join(" ");
        let mut all = vec![];
        let ask = "Try these again";
        let details = || (!report.places.is_empty()).then(|| report.details_button("reach-details"));
        // One bar for all of it. What was stopped has it as well, and goes on with all of it.
        let bar = match parts.each_ref().map(|p| !p.is_empty()) {
            _ if survey.halted() => None,
            [false, false, false] => None,
            [true, false, false] => Some(strip("reach-alone", Tone::Warning, text.clone())),
            [false, true, false] => Some(missing_from(
                "reach-stale",
                text.clone(),
                ("reach-stale-again", ask, &again),
                None,
            )),
            [false, false, true] => Some(missing_from(
                "reach-missing",
                text.clone(),
                ("reach-again", ask, &again),
                details(),
            )),
            _ => Some(missing_from(
                "reach-gaps",
                text.clone(),
                ("reach-again", ask, &again),
                details(),
            )),
        };
        all.extend(bar.map(IntoElement::into_any_element));
        let button = |id: &'static str, label: &'static str| Button::new(id).fitted().outline().label(label);
        if survey.busy() {
            let text = match read == of {
                true => format!("Read {far}. The folders and organisations above them are still being read."),
                false => format!("Read {far}. More roles may follow."),
            };
            let stop = button("reach-stop", "Stop").on_click(cx.listener(|this, _, _, cx| {
                this.survey.update(cx, |s, cx| s.cancel(cx));
            }));
            all.push(strip("reach-reading", Tone::Busy, text).button(stop).into_any_element());
        }
        if survey.halted() {
            let text = format!("Stopped. Read {far}, so roles can be missing here. {text}");
            let on = button("reach-go-on", "Go on").on_click(ui::on_click(&again));
            all.push(
                strip("reach-stopped", Tone::Warning, text.trim().to_string())
                    .button(h_flex().gap(space::SM).children(details()).child(on))
                    .into_any_element(),
            );
        }
        all
    }

    fn render_empty(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let survey = self.survey.read(cx);
        let searched = !self.desk.query(cx).is_empty();
        if survey.busy() && !searched {
            let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                this.cancel(cx);
            });
            return states::loading("Reading the roles in every project", stop, window, cx).into_any_element();
        }
        let whole = survey.whole() && AppState::projects(cx).is_some();
        let of = plural(survey.projects().len() as i128, "project", "projects");
        let (title, text) = match (searched, whole) {
            (true, _) => (
                no_match("No role matches", !whole).to_string(),
                "Any part of a project, a role or a level finds it.".to_string(),
            ),
            (false, true) => (
                format!("No roles in {of}"),
                "It can still have access through a group.".to_string(),
            ),
            (false, false) => (
                "No roles in what was read".to_string(),
                "It can have roles in the projects that were not read, or through a group.".to_string(),
            ),
        };
        states::empty(IconName::ShieldQuestionMark, &title, &text, cx).into_any_element()
    }
}

impl desk::Page for Reach {
    type Side = super::panel::Panel;
    const KEYS: &'static str = super::frame::KEYS;

    fn desk(&self) -> &Desk {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let eye = self.catalog.read(cx).eye();
        let rows = found::rows(&self.spots, &self.who, &eye, &self.desk.query(cx));
        let roles = eye.roles.len();
        let titled = std::mem::replace(&mut self.titled, roles) != roles;
        self.desk.listing.update(cx, |l, cx| {
            if titled {
                l.reworded(cx);
            }
            l.set_rows(rows, cx);
        });
        keep_to_list(self, cx);
        self.fill(cx);
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.render_strips(cx)
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.desk.listing.read(cx).len(cx) {
            0 => self.render_empty(window, cx),
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        if self.about.as_deref() != Some(row) {
            self.about = Some(row.into());
            self.desk.panel.update(cx, |p, cx| p.restart(cx));
        }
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
        let Some(row) = &self.about else { return false };
        self.at(row).is_some() && !self.desk.listing.read(cx).ids(cx).any(|id| id == row)
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let (survey, eye) = (self.survey.read(cx), self.catalog.read(cx).eye());
        let ids = self.desk.listing.read(cx).ids(cx);
        let shown: Vec<&Spot> = ids.filter_map(|id| self.at(id)).collect();
        let roles = shown.iter().filter(|s| matches!(s, Spot::Role(_))).count();
        let alone = AppState::projects(cx).is_none();
        let lacks = export::lacks([
            alone.then(|| ALONE.to_string()),
            found::older(survey),
            found::gap(survey, ""),
            survey.busy().then(|| "Some projects are still being read.".into()),
            survey
                .halted()
                .then(|| "The reading was stopped before the end.".into()),
        ]);
        Sheet {
            name: format!("Roles of {}", self.who.address()),
            count: plural(roles as i128, "role", "roles"),
            text: found::table(&shown, &self.who, &eye, lacks.as_deref()),
            whole: lacks.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("reach-left-out", LEFT_OUT)
    }

    fn read_at(&self, cx: &App) -> Option<OffsetDateTime> {
        self.survey.read(cx).read_at()
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        self.survey.update(cx, |s, cx| s.cancel(cx))
    }

    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        super::frame::choose(self, row, act, window, cx)
    }
}

impl Page for Reach {
    fn go(&self) -> &Go {
        &self.go
    }

    fn role_of(&self, row: &str, _: &App) -> Option<String> {
        match self.at(row)? {
            Spot::Role(found) => Some(found.grant.role.clone()),
            _ => None,
        }
    }

    fn act(&mut self, row: &str, act: &str, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(spot) = self.at(row) {
            ui::copy("Value", found::copied(spot, act), cx);
        }
    }

    fn copy_selected(&self, cx: &mut Context<Self>) {
        ui::copy("Account", self.who.address().to_string(), cx);
    }
}

impl Focusable for Reach {
    /// One types a project first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.search.focus_handle(cx)
    }
}

impl Render for Reach {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.desk.listing.read(cx).len(cx);
        let shown = (!self.desk.query(cx).is_empty()).then_some(shown);
        let words = found::total(&self.spots, shown, self.survey.read(cx));
        let find = search_field(&self.desk.search, FIND, cx).id("search-reach");
        let bar = Toolbar::new("reach-bar")
            .left(self.parts.draw())
            .left(div().w(width::TEXT).max_w_full().child(find))
            .right({
                let gap = !self.survey.read(cx).places().is_empty();
                let lock = gap.then(|| mark("reach-unknown", "Some roles unknown", cx));
                h_flex()
                    .gap(space::SM)
                    .children(lock)
                    .child(tally("reach-count", words, cx))
            })
            .right(export::button(self, cx));
        frame(self, "reach", "Roles of the account", bar, window, cx)
    }
}
