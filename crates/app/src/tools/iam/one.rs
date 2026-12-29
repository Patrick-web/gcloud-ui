//! The page of one account: its roles in every project, its keys, and what it changed.

use super::actions::{Back, CopyAddress, Stop};
use super::catalog::Catalog;
use super::changes::Changes;
use super::credentials::Credentials;
use super::frame::Go;
use super::reach::Reach;
use super::state::{Memory, icon};
use super::survey::Survey;
use crate::state::AppState;
use crate::ui;
use crate::ui::cards;
use crate::ui::controls::{icon_button, views};
use crate::ui::details::Head;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::console;
use cloud_core::iam::Kind;
use cloud_core::iam::member::project_of;
use cloud_core::iam::reach::Who;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Role, TestSupportExt as _, Window, div,
};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Part {
    #[default]
    Roles,
    Keys,
    Changes,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::Roles => "Roles",
            Part::Keys => "Keys",
            Part::Changes => "Changes",
        }
    }
}

type To = Rc<dyn Fn(Part, &mut Window, &mut App)>;

/// The parts of the page, to choose from in the bar of each.
#[derive(Clone)]
pub struct Parts {
    shown: Part,
    /// Only a service account of a project has keys that can be read.
    keys: bool,
    to: To,
}

impl Parts {
    pub fn draw(&self) -> impl IntoElement + use<> {
        let to = self.to.clone();
        let keys = self.keys.then_some((Part::Keys, "Keys"));
        let all = [Some((Part::Roles, "Roles")), keys, Some((Part::Changes, "Changes"))];
        views(
            "account-parts",
            all.into_iter().flatten(),
            self.shown,
            move |part, window, cx| to(*part, window, cx),
        )
    }
}

pub struct One {
    project: String,
    pub who: Who,
    part: Part,
    to: To,
    /// To the page that this one was opened from.
    back: ui::Handler,
    go: Go,
    catalog: Entity<Catalog>,
    survey: Entity<Survey>,
    reach: Entity<Reach>,
    /// Made, and read, when first opened.
    keys: Option<Entity<Credentials>>,
    changes: Option<Entity<Changes>>,
}

impl One {
    pub fn new(
        (project, who): (String, Who),
        (catalog, survey): (Entity<Catalog>, Entity<Survey>),
        (go, back): (Go, ui::Handler),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        let to: To = Rc::new(move |part, window, cx| {
            this.update(cx, |this, cx| this.turn(part, window, cx)).ok();
        });
        let parts = parts(&who, Part::Roles, &to);
        let reach = cx.new(|cx| {
            let read = (catalog.clone(), survey.clone());
            Reach::new((&project, who.clone()), read, (go.clone(), parts), window, cx)
        });
        Self {
            project,
            who,
            part: Part::default(),
            to,
            back,
            go,
            catalog,
            survey,
            reach,
            keys: None,
            changes: None,
        }
    }

    pub fn turn(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        Memory::edit(&self.project, cx, |m| m.part = part);
        let parts = parts(&self.who, part, &self.to);
        match part {
            Part::Roles => {}
            Part::Keys if self.keys.is_none() => {
                let home = self.home(cx).unwrap_or_default();
                // What is known about the open project serves here as well.
                let catalog = match home == self.project {
                    true => self.catalog.clone(),
                    false => cx.new(|cx| Catalog::new(home.clone(), cx)),
                };
                let go = self.go.clone();
                let account = (home, self.who.address().to_string());
                self.keys = Some(cx.new(|cx| Credentials::new(account, catalog, (go, parts), window, cx)));
            }
            Part::Changes if self.changes.is_none() => {
                let (project, catalog, go) = (self.project.clone(), self.catalog.clone(), self.go.clone());
                let of = Some((self.who.clone(), parts));
                self.changes = Some(cx.new(|cx| Changes::new(project, catalog, (go, of), window, cx)));
            }
            _ => {}
        }
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// The project that the account belongs to, by its id when that is known.
    fn home(&self, cx: &App) -> Option<String> {
        let home = self.who.member.home()?;
        Some(project_of(home, AppState::projects(cx).unwrap_or_default()))
    }

    fn page(&self) -> AnyView {
        match (self.part, &self.keys, &self.changes) {
            (Part::Keys, Some(keys), _) => keys.clone().into(),
            (Part::Changes, _, Some(changes)) => changes.clone().into(),
            _ => self.reach.clone().into(),
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.survey.update(cx, |s, cx| s.load(cx));
        if let Some(keys) = &self.keys {
            keys.update(cx, |k, cx| k.refresh(cx));
        }
        if let Some(changes) = &self.changes {
            changes.update(cx, |c, cx| c.refresh(cx));
        }
    }

    pub fn busy(&self, cx: &App) -> bool {
        self.survey.read(cx).busy()
            || self.keys.as_ref().is_some_and(|k| k.read(cx).busy(cx))
            || self
                .changes
                .as_ref()
                .is_some_and(|c| c.read(cx).timeline.read(cx).busy())
    }

    /// Stops and keeps what is there. False when nothing was being read.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let mut any = self.survey.update(cx, |s, cx| s.cancel(cx));
        if let Some(keys) = &self.keys {
            any |= keys.update(cx, |k, cx| k.cancel(cx));
        }
        if let Some(changes) = &self.changes {
            let timeline = changes.read(cx).timeline.clone();
            any |= timeline.update(cx, |t, cx| t.cancel(cx));
        }
        any
    }

    pub fn has_data(&self, cx: &App) -> bool {
        match (self.part, &self.keys, &self.changes) {
            (Part::Keys, Some(k), _) => k.read(cx).roster.read(cx).accounts.get().is_some(),
            (Part::Changes, _, Some(c)) => c.read(cx).timeline.read(cx).begun(),
            _ => self.survey.read(cx).read() > 0,
        }
    }

    pub fn console_url(&self, cx: &App) -> String {
        match (self.part, &self.keys, &self.changes) {
            (Part::Keys, Some(keys), _) => console::service_accounts(&keys.read(cx).home),
            (Part::Changes, _, Some(changes)) => {
                console::log(&self.project, &changes.read(cx).timeline.read(cx).filter())
            }
            _ => console::access(&self.project),
        }
    }

    fn render_head(&self, cx: &mut Context<Self>) -> AnyElement {
        // An address that was typed does not say whether it is a person or a group.
        let member = self.reach.read(cx).named().unwrap_or(&self.who.member);
        let kind = match member.kind {
            Kind::Person if self.reach.read(cx).named().is_none() => "Person or group",
            _ => member.word(),
        };
        let copy = "Copy the address of the account";
        Head::new("account-title", self.who.address().to_string())
            .icon(icon(member.kind))
            .button(
                div()
                    .flex_none()
                    .pr(space::SM)
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(kind),
            )
            .button(
                icon_button("copy-account", IconName::Copy, copy)
                    .tooltip_with_action(copy, &CopyAddress, Some("Iam"))
                    .on_click(cx.listener(|this, _, _, cx| ui::copy("Account", this.who.address().to_string(), cx))),
            )
            .into_any_element()
    }
}

fn parts(who: &Who, shown: Part, to: &To) -> Parts {
    let keys = who.member.kind == Kind::ServiceAccount && who.member.home().is_some();
    Parts {
        shown,
        keys,
        to: to.clone(),
    }
}

impl Focusable for One {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (self.part, &self.keys, &self.changes) {
            (Part::Keys, Some(keys), _) => keys.focus_handle(cx),
            (Part::Changes, _, Some(changes)) => changes.focus_handle(cx),
            _ => self.reach.focus_handle(cx),
        }
    }
}

impl Render for One {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("account")
            .key_context("Iam")
            .test_support()
            .role(Role::Region)
            .aria_label("One account")
            .size_full()
            .on_action(cx.listener(|this, _: &Back, window, cx| {
                let back = this.back.clone();
                window.defer(cx, move |window, cx| back(window, cx));
            }))
            // The parts that are no lists leave these to the page.
            .on_action(
                cx.listener(|this, _: &CopyAddress, _, cx| ui::copy("Account", this.who.address().to_string(), cx)),
            )
            .on_action(cx.listener(|this, _: &Stop, _, cx| {
                if !this.cancel(cx) {
                    cx.propagate();
                }
            }))
            .child(self.render_head(cx))
            .children(cards::strip("account-parts", self.part.name(), cx))
            .child(div().flex_1().min_h_0().child(self.page()))
    }
}
