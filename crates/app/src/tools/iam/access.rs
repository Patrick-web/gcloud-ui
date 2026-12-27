//! The page with everybody who has access to the project.

use super::about::{About, tell};
use super::actions::*;
use super::catalog::Catalog;
use super::frame::{
    Desk, Go, Page, Place, frame, keep_to_list, left_out, missing, no_match, places, search, strip, tally, visit,
};
use super::state::{COPY, Group, Memory, Narrow, Wanted, behind, counted, key, rows, total, unsure};
use crate::load::{self, Load};
use crate::shell::actions::OpenSettings;
use crate::state::AppState;
use crate::ui::controls::{Filter, Tone, filters, icon_button, search_field, segments};
use crate::ui::listing::heads;
use crate::ui::tokens::{space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, disk, notice, states};
use cloud_core::Remote;
use cloud_core::format::plural;
use cloud_core::iam::access::{Count, Grant, Look};
use cloud_core::iam::file;
use cloud_core::iam::reach::Who;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};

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
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl Access {
    pub fn new(project: String, catalog: Entity<Catalog>, go: Go, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Memory {
            group, access: kept, ..
        } = Memory::read(&project, cx);
        let (desk, mut subscriptions) =
            Desk::new((&project, &catalog), FIND, "Access", heads(group.heads()), window, cx);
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
            saving: Load::default(),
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
            .update(cx, |l, cx| l.set_heads(heads(group.heads()), cx));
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
            ui::copy(text.to_string(), cx);
        }
    }

    /// Why the list on screen can lack something. `None` only when nothing does.
    fn lacks(&self, cx: &App) -> Option<String> {
        let catalog = self.catalog.read(cx);
        let parts = [
            catalog.open(),
            self.look.and_then(|look| unsure(look, &catalog.grants, catalog.eye())),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    fn can_export(&self, cx: &App) -> bool {
        self.catalog.read(cx).own.get().is_some()
            && self.desk.listing.read(cx).len(cx) > 0
            && !matches!(self.saving.value, Remote::Loading)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_export(cx) {
            return;
        }
        let lacks = self.lacks(cx);
        let catalog = self.catalog.read(cx);
        let shown = behind(&catalog.grants, self.group, self.desk.listing.read(cx).ids(cx));
        let eye = catalog.eye();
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
        // One reason for everything is said once, and its button reads everything again.
        let old = old.filter(|_| !catalog.old_for_one_reason());
        let above_stale = old.and_then(|e| states::stale_bar("above-stale", e, above.at, again.clone()));
        let older = catalog.older_levels().filter(|_| !catalog.old_for_one_reason());
        let older = older.map(|text| missing("above-older", text, ("above-again", &again), None));
        let gap = catalog.gap();
        let bar = gap
            .clone()
            .map(|gap| missing("above-missing", gap, ("above-again", &again), None));
        let still = matches!(above.value, Remote::Loading);
        let reading = still.then(|| {
            let text = "Reading the folders and the organisation above this project. More roles may follow.";
            strip("above-reading", Tone::Busy, text)
        });
        let unsure = self.look.and_then(|look| unsure(look, &catalog.grants, catalog.eye()));
        let open = unsure.clone().map(|text| strip("look-unsure", Tone::Warning, text));
        let own = self.look.filter(|look| *look == Look::Outside);
        let own = own.and_then(|_| assumed_domains(cx)).map(|text| {
            let set = Button::new("set-domains")
                .small()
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
                .small()
                .outline()
                .label("Open its page")
                .tooltip_with_action("Open its page", &OpenPage, Some("Iam"))
                .on_click(cx.listener(move |this, _, window, cx| visit(this, raw.clone(), window, cx)));
            strip("typed-account", Tone::Quiet, text).button(open)
        });
        let body = match self.desk.listing.read(cx).len(cx) {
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
                let title = no_match(title, narrowed && (catalog.open().is_some() || unsure.is_some()));
                let text = [Some(hint.to_string()), catalog.open(), unsure]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                states::empty(title, &text.join(" "), cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .children(stale)
            .children(above_stale)
            .children(older)
            .children(bar)
            .children(reading)
            .child(self.render_looks(cx))
            .children(open)
            .children(own)
            .children(typed)
            .child(div().flex_1().min_h_0().child(body))
            .child(left_out("left-out", LEFT_OUT, cx))
            .into_any_element()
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
            .child(
                Button::new("export")
                    .small()
                    .outline()
                    .icon(IconName::Download)
                    .label("Export")
                    .disabled(!self.can_export(cx))
                    .tooltip_with_action("Export the access list to a CSV file", &Export, Some("Iam"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
    }

    fn render_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let catalog = self.catalog.read(cx);
        catalog.own.get()?;
        let shown = self.desk.listing.read(cx).len(cx);
        let words = total(&catalog.grants, shown, self.group, self.narrowed(cx), catalog.whole());
        Some(tally("access-count", words, cx))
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

impl Page for Access {
    fn desk(&self) -> &Desk {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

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

    fn act(&mut self, row: &str, act: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.copy(row, act == COPY, cx);
    }

    /// The address of the account in the selected row, or the name of the role when rows are roles.
    fn copy_selected(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.desk.selected(cx) {
            self.copy(&row, self.group != Group::Role, cx);
        }
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save(window, cx);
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
