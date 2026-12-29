//! The page with everybody who has access to the project.

use super::about::{About, tell};
use super::actions::*;
use super::catalog::Catalog;
use super::frame::{Desk, Go, Page, Place, frame, new_desk, places, visit};
use super::older;
use super::state::{COPY, Group, Memory, Narrow, Wanted, behind, counted, key, need, rows, total, unsure};
use crate::shell::actions::OpenSettings;
use crate::state::AppState;
use crate::ui::access::{Report, barred, mark, permission};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Filter, Tone, filters, icon_button, search_field, segments};
use crate::ui::desk::{self, Page as _, helps, keep_to_list, missing, no_match, one_bar, search, strip, tally};
use crate::ui::export::{self, Sheet};
use crate::ui::listing::heads_led;
use crate::ui::note::Note;
use crate::ui::tokens::{space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::Remote;
use cloud_core::denied::{Sort, Unread};
use cloud_core::format::plural;
use cloud_core::iam::access::{Count, Grant, Look};
use cloud_core::iam::file;
use cloud_core::iam::reach::Who;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find an account, a role or a level";

/// Said below the list, always: a list that looks whole but is not would mislead.
const LEFT_OUT: &str =
    "Not in this list: the members of groups, deny rules, and access to single things such as one bucket.";

pub struct Access {
    pub project: String,
    pub catalog: Entity<Catalog>,
    go: Go,
    desk: Desk,
    group: Group,
    look: Option<Look>,
    /// What each filter finds, in everything that was read.
    found: Vec<(Look, Count)>,
    /// How many roles have shown their title so far.
    titled: usize,
    /// What the panel shows, while it is open.
    about: Option<About>,
    _subscriptions: Vec<Subscription>,
}

impl Access {
    pub fn new(project: String, catalog: Entity<Catalog>, go: Go, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Memory {
            group, access: kept, ..
        } = Memory::read(&project, cx);
        let (desk, mut subscriptions) = new_desk(
            (&project, &catalog),
            FIND,
            "Access",
            heads_led(group.heads()),
            window,
            cx,
        );
        desk.write(&kept.find, window, cx);
        subscriptions.push(cx.observe(&catalog, |this: &mut Self, catalog, cx| {
            let catalog = catalog.read(cx);
            this.found = counted(&catalog.grants, &catalog.known);
            this.arrange(cx);
        }));
        Self {
            project,
            catalog,
            go,
            desk,
            group,
            look: kept.look,
            found: vec![],
            titled: 0,
            about: None,
            _subscriptions: subscriptions,
        }
    }

    fn narrowed(&self, cx: &App) -> bool {
        self.look.is_some() || !self.desk.query(cx).is_empty()
    }

    fn look_at(&mut self, look: Option<Look>, cx: &mut Context<Self>) {
        self.look = look;
        self.arrange(cx);
    }

    fn gather_by(&mut self, group: Group, cx: &mut Context<Self>) {
        self.group = group;
        Memory::edit(&self.project, cx, |m| m.group = group);
        self.desk
            .listing
            .update(cx, |l, cx| l.set_heads(heads_led(group.heads()), cx));
        self.arrange(cx);
    }

    fn at<'a>(&self, row: &str, cx: &'a App) -> Option<&'a Grant> {
        let grants = &self.catalog.read(cx).grants;
        grants.iter().find(|g| key(g, self.group) == row)
    }

    /// Shows an account or a role beside the list. A search that leaves it out is ended.
    pub fn show(&mut self, about: About, window: &mut Window, cx: &mut Context<Self>) {
        self.tell(about, cx);
        if self.hides_open(cx) {
            self.look = None;
            search(self, "", window, cx);
        }
    }

    fn tell(&mut self, about: About, cx: &mut Context<Self>) {
        self.about = Some(about);
        self.fill(cx);
        cx.notify();
    }

    /// Writes into the panel what is known now.
    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some(about) = &self.about else { return };
        let catalog = self.catalog.read(cx);
        let gap = catalog.open();
        let told = tell(about, &catalog.grants, gap.as_deref(), catalog.eye());
        self.desk.panel.update(cx, |p, cx| match told {
            Some(told) => p.show(told, cx),
            None => {
                let text = ["No role was found in what was read.".into(), gap.unwrap_or_default()].join(" ");
                p.nothing("No role here any more", text.trim().into(), cx)
            }
        });
    }

    /// The address of the account in a row, or the name of its role.
    fn copy(&self, row: &str, address: bool, cx: &mut Context<Self>) {
        if let Some(g) = self.at(row, cx) {
            let text = if address { g.member.address() } else { &g.role };
            ui::copy(if address { "Account" } else { "Role" }, text.to_string(), cx);
        }
    }

    /// Which roles the filter could not judge, and why.
    fn unsure(&self, catalog: &Catalog) -> Option<String> {
        self.look.and_then(|look| unsure(look, &catalog.grants, catalog.eye()))
    }

    /// Why the list on screen can lack something. `None` only when nothing does.
    fn lacks(&self, cx: &App) -> Option<String> {
        let catalog = self.catalog.read(cx);
        let parts = [catalog.open(), catalog.roles_older(), self.unsure(catalog)];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
            Remote::Failed(e, None) => match permission(e) {
                Some(needed) => {
                    let report = own_report(&self.project, needed, e);
                    return barred("access-error", "You can't see who has access", &report, &retry, cx);
                }
                None => return states::error("access-error", e, retry, cx).into_any_element(),
            },
            _ => {}
        }
        let open = self.unsure(catalog).is_some();
        match self.desk.listing.read(cx).len(cx) {
            0 => {
                let (title, hint) = match (self.desk.query(cx).is_empty(), self.look) {
                    (true, None) => (
                        "No roles in what was read",
                        "Nobody has a role on this project, and none was found above it.",
                    ),
                    (true, Some(_)) => ("No role matches", "Press the filter again to see every role."),
                    (false, None) => ("No role matches", "Any part of an account, a role or a level finds it."),
                    (false, Some(_)) => ("No role matches", "Only what the filter finds was searched."),
                };
                let narrowed = self.look.is_some() || !self.desk.query(cx).is_empty();
                // What a role allows can be more by now.
                let older = self.look == Some(Look::Acting) && catalog.roles_older().is_some();
                let title = no_match(title, narrowed && (catalog.open().is_some() || open || older));
                let text = [hint.to_string(), catalog.open().unwrap_or_default()].join(" ");
                states::empty(title, text.trim(), cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    fn roles_again(&self, cx: &Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.roles_again(cx));
        })
    }

    /// What is missing or from an earlier time, in one bar with one button.
    fn render_gaps(&self, cx: &Context<Self>) -> Option<Note> {
        let catalog = self.catalog.read(cx);
        let all = ui::handler(cx, |this: &mut Self, _, cx| this.refresh(cx));
        let levels = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_above(cx));
        });
        let roles = self.roles_again(cx);
        // The filter says it itself, about the roles that it could not judge.
        let unread = catalog.roles_gap().filter(|_| self.look != Some(Look::Acting));
        let gap = catalog.gap();
        let old = older::news(&catalog.all_older(), gap.is_none() && unread.is_none(), cx);
        // One reason for everything is one gap, and its button reads everything again.
        let (id, button, again) = match catalog.old_parts() {
            [true, false, false, false] => ("access-stale", "access-stale-action", &all),
            [true, _, _, false] if catalog.old_for_one_reason() => ("access-stale", "access-stale-action", &all),
            [false, true, _, false] => ("above-stale", "above-again", &levels),
            [false, false, true, false] => ("above-older", "above-again", &levels),
            [false, false, false, true] => ("roles-older", "roles-again", &roles),
            _ => ("access-gaps", "access-gaps-again", &all),
        };
        let gaps = [
            (id, old, button, again),
            ("above-missing", gap, "above-again", &levels),
            ("roles-missing", unread, "roles-again", &roles),
        ];
        let errors = [
            catalog.own.value.error(),
            catalog.above.value.error(),
            catalog.roles.value.error(),
        ];
        let report = catalog.report();
        let details = (!report.places.is_empty()).then(|| report.details_button("access-details"));
        let more = details.into_iter().chain(helps("access-help", errors, &all));
        one_bar(gaps, ("access-gaps", "access-gaps-again", &all), more)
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

    fn render_acts(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let copy = match self.group {
            Group::Role => "Copy the name of the role",
            _ => "Copy the address of the account",
        };
        let selected = self.desk.listing.read(cx).selected(cx).is_some();
        h_flex()
            .gap(space::SM)
            .child(
                icon_button("copy", IconName::Copy, copy)
                    .disabled(!selected)
                    .tooltip_with_action(copy, &CopyAddress, Some("Iam"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selected(cx))),
            )
            .child(export::button(self, cx))
    }

    fn render_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let catalog = self.catalog.read(cx);
        catalog.own.get()?;
        let shown = self.desk.listing.read(cx).len(cx);
        let words = total(&catalog.grants, shown, self.group, self.narrowed(cx), catalog.whole());
        let lock = catalog
            .gap()
            .map(|_| mark("access-unknown", "Inherited roles unknown", cx));
        Some(
            h_flex()
                .gap(space::SM)
                .children(lock)
                .child(tally("access-count", words, cx)),
        )
    }
}

/// The project itself, which could not be read.
fn own_report(project: &str, needed: &str, e: &CloudError) -> Report {
    let place = Unread {
        sort: Sort::Project,
        name: project.to_string(),
        id: format!("projects/{project}"),
        permission: Some(needed.to_string()),
        why: need(e),
    };
    Report {
        what: "who has access",
        places: vec![place],
    }
}

/// Whose domain counts as the own one while nobody set any. Colleagues can have others.
fn assumed_domains(cx: &App) -> Option<String> {
    let own = AppState::own_domains(cx).filter(|_| AppState::settings(cx).domains.is_none())?;
    let from = match own.is_empty() {
        true => "Everybody counts as outside, because anybody can have an address like yours.".to_string(),
        false => format!("Only {} counts as yours, the domain of your login.", own.join(", ")),
    };
    Some(format!("{from} Add the other domains of your company in Settings."))
}

impl desk::Page for Access {
    type Side = super::panel::Panel;
    const KEYS: &'static str = super::frame::KEYS;

    fn desk(&self) -> &Desk {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let narrow = Narrow {
            find: self.desk.query(cx),
            look: self.look,
        };
        let wanted = Wanted {
            query: &narrow.find,
            look: narrow.look,
        };
        let catalog = self.catalog.read(cx);
        let eye = catalog.eye();
        let rows = rows(&catalog.grants, self.group, wanted, eye);
        let roles = eye.roles.len();
        let titled = std::mem::replace(&mut self.titled, roles) != roles;
        self.desk.listing.update(cx, |l, cx| {
            if titled {
                l.reworded(cx);
            }
            l.set_rows(rows, cx);
        });
        Memory::edit(&self.project, cx, |m| m.access = narrow);
        keep_to_list(self, cx);
        self.fill(cx);
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let catalog = self.catalog.read(cx);
        if catalog.own.get().is_none() {
            return vec![];
        }
        let roles_again = self.roles_again(cx);
        let still = matches!(catalog.above.value, Remote::Loading);
        let reading = still.then(|| {
            let text = "Reading the folders and the organisation above this project. More roles may follow.";
            strip("above-reading", Tone::Busy, text)
        });
        let unsure = self.unsure(catalog);
        let unread = self.look == Some(Look::Acting) && catalog.roles_gap().is_some();
        let unsure = unsure.map(|text| match unread {
            true => missing("look-unsure", text, ("roles-again", &roles_again), None),
            false => strip("look-unsure", Tone::Warning, text),
        });
        let own = self.look.filter(|look| *look == Look::Outside);
        let own = own.and_then(|_| assumed_domains(cx)).map(|text| {
            let set = Button::new("set-domains")
                .fitted()
                .outline()
                .label("Open Settings")
                .tooltip_with_action("Open Settings", &OpenSettings, None)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx));
            strip("own-domains", Tone::Quiet, text).button(set)
        });
        let typed = self.typed(cx).map(|raw| {
            let text =
                "No role here names this account itself. Its page has its roles in every project that you can open.";
            let open = Button::new("open-typed")
                .fitted()
                .outline()
                .label("Open its page")
                .tooltip_with_action("Open its page", &OpenPage, Some("Iam"))
                .on_click(cx.listener(move |this, _, window, cx| visit(this, raw.clone(), window, cx)));
            strip("typed-account", Tone::Quiet, text).button(open)
        });
        let mut all: Vec<AnyElement> = vec![];
        let above = self.render_gaps(cx).into_iter().chain(reading);
        all.extend(above.map(IntoElement::into_any_element));
        all.push(self.render_looks(cx));
        let below = [unsure, own, typed].into_iter().flatten();
        all.extend(below.map(IntoElement::into_any_element));
        all
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.render_body(window, cx)
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let about = self.at(row, cx).map(|g| match self.group {
            Group::Role => About::Role(g.role.clone()),
            _ => About::Account(g.member.raw.clone()),
        });
        if let Some(about) = about {
            self.tell(about, cx);
        }
    }

    fn is_open(&self) -> bool {
        self.about.is_some()
    }

    fn shut(&mut self) {
        self.about = None;
    }

    fn hides_open(&self, cx: &App) -> bool {
        let is = |g: &Grant| match &self.about {
            Some(About::Account(raw)) => g.member.raw == *raw,
            Some(About::Role(name)) => g.role == *name,
            None => false,
        };
        let grants = &self.catalog.read(cx).grants;
        let shown = behind(grants, self.group, self.desk.listing.read(cx).ids(cx));
        grants.iter().any(is) && !shown.into_iter().any(is)
    }

    /// The address of the account in the selected row, or the name of the role when rows are roles.
    fn listed(&self, cx: &App) -> bool {
        self.catalog.read(cx).own.get().is_some() && self.desk.listing.read(cx).len(cx) > 0
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let lacks = self.lacks(cx);
        let catalog = self.catalog.read(cx);
        let shown = behind(&catalog.grants, self.group, self.desk.listing.read(cx).ids(cx));
        let eye = catalog.eye();
        Sheet {
            name: format!("Access to {}", self.project),
            count: plural(shown.len() as i128, "role", "roles"),
            text: file::csv(&shown, eye.roles, eye.known, eye.clock.now, lacks.as_deref()),
            whole: lacks.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("left-out", LEFT_OUT)
    }

    fn read_at(&self, cx: &App) -> Option<OffsetDateTime> {
        self.catalog.read(cx).read_at()
    }

    fn widen(&mut self, cx: &mut Context<Self>) -> bool {
        let narrowed = self.look.is_some();
        if narrowed {
            self.look_at(None, cx);
        }
        narrowed
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        self.catalog.update(cx, |c, cx| c.cancel(cx))
    }

    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        super::frame::choose(self, row, act, window, cx)
    }
}

impl Page for Access {
    fn go(&self) -> &Go {
        &self.go
    }

    fn whose(&self, row: &str, cx: &App) -> Option<String> {
        let g = self.at(row, cx).filter(|_| self.group != Group::Role)?;
        Who::new(&g.member).map(|w| w.member.raw)
    }

    fn role_of(&self, row: &str, cx: &App) -> Option<String> {
        self.at(row, cx).map(|g| g.role.clone())
    }

    fn typed(&self, cx: &App) -> Option<String> {
        let who = Who::typed(&self.desk.query(cx))?;
        let grants = &self.catalog.read(cx).grants;
        (!grants.iter().any(|g| who.is(&g.member.raw))).then_some(who.member.raw)
    }

    fn act(&mut self, row: &str, act: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.copy(row, act == COPY, cx);
    }

    fn copy_selected(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.desk.selected(cx) {
            self.copy(&row, self.group != Group::Role, cx);
        }
    }
}

impl Focusable for Access {
    /// One types a name first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.search.focus_handle(cx)
    }
}

impl Render for Access {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        let ways = segments("access-group", Group::WAYS, self.group, move |group, _, cx| {
            this.update(cx, |this, cx| this.gather_by(*group, cx)).ok();
        });
        let search = search_field(&self.desk.search, FIND, cx).id("search-access");
        let bar = Toolbar::new("access-bar")
            .left(places(Place::Access, &self.go))
            .left(div().w(width::TEXT).max_w_full().child(search))
            .right(h_flex().gap(space::MD).children(self.render_count(cx)).child(ways))
            .right(self.render_acts(cx));
        frame(self, "access", "Who has access", bar, window, cx)
    }
}
