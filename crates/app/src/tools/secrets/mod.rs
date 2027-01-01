//! Secret Manager: the secrets of a project and their versions.

mod access;
pub mod act;
mod actions;
mod catalog;
mod columns;
mod form;
mod list;
mod offers;
mod secret;
mod state;
mod version;

use super::{PathPart, Tool, ToolInfo};
use crate::state::{AppState, PaletteEntry};
use crate::ui::browse::Go;
use crate::ui::controls::Fitted as _;
use crate::ui::{export, notice, states};
use catalog::Catalog;
use cloud_core::console;
use cloud_core::remote::Remote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use list::List;
use secret::SecretPage;
use state::{Memory, Place};
use std::rc::Rc;
use std::time::Duration;

const ID: &str = "secrets";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Secret Manager",
    icon: IconName::KeyRound,
    open,
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

fn open(project: &str, window: &mut Window, cx: &mut App) -> Box<dyn Tool> {
    let project = project.to_string();
    let pages = cx.new(|cx| Pages::new(project, window, cx));
    Box::new(Secrets(pages))
}

struct Secrets(Entity<Pages>);

struct Pages {
    project: String,
    catalog: Entity<Catalog>,
    place: Place,
    list: Entity<List>,
    /// The page of the secret that the place names.
    secret: Option<(Entity<SecretPage>, Subscription)>,
    /// For a page with nothing to type into.
    keyboard: FocusHandle,
    /// A new secret is on its way.
    creating: bool,
    /// The tool is not on screen.
    unseen: bool,
    _subscriptions: Vec<Subscription>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let list = cx.new(|cx| List::new(project.clone(), catalog.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&list, window, |this, _, go: &Go<Place>, window, cx| {
                this.go(go.0.clone(), window, cx);
            }),
            cx.subscribe_in(&list, window, |this, _, _: &list::NewSecret, window, cx| {
                this.ask_new(window, cx)
            }),
            // A page that was remembered can only be made once its secret was read.
            cx.observe_in(&catalog, window, |this, _, window, cx| this.arrive(window, cx)),
        ];
        Self {
            place: Memory::read(&project, cx).place,
            project,
            catalog,
            list,
            secret: None,
            keyboard: cx.focus_handle(),
            creating: false,
            unseen: false,
            _subscriptions: subscriptions,
        }
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place;
        let place = self.place.clone();
        Memory::edit(&self.project, cx, |m| m.place = place);
        if self.place.secret.is_none() {
            self.secret = None;
        }
        // Picking the secret that is open chooses it, and no longer one of its versions.
        if let Some((page, _)) = &self.secret
            && self.place.secret.as_deref() == Some(page.read(cx).name())
        {
            page.update(cx, |p, cx| p.unchoose(window, cx));
        }
        self.arrive(window, cx);
        self.focus_inside(window, cx);
        cx.notify();
    }

    fn ask_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.creating {
            return;
        }
        let pages = cx.weak_entity();
        let send = move |name: String, places: Vec<String>, window: &mut Window, cx: &mut App| {
            pages.update(cx, |p, cx| p.create(name, places, window, cx)).ok();
        };
        form::create(self.project.clone(), Rc::new(send), window, cx);
    }

    /// Creates a secret, says what came of it, and opens it.
    fn create(&mut self, name: String, places: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.creating, true) {
            return;
        }
        let about = gpui_kit::SharedString::from(format!("secrets/{}/{name}", self.project));
        notice::working(about.clone(), format!("Creating {name}…"), window, cx);
        let cloud = AppState::cloud(cx);
        let runtime = cloud.runtime.clone();
        let (project, sent) = (self.project.clone(), name.clone());
        let call = runtime.run(async move { cloud.secrets.create(&project, &sent, &places).await });
        let pages = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let result = call.await;
                cx.update(|window, cx| {
                    let health = result.as_ref().map(|_| ()).map_err(Clone::clone);
                    AppState::report(cx, &health);
                    act::said_created(about, &name, &result, window, cx);
                    pages
                        .update(cx, |p, cx| {
                            p.creating = false;
                            p.catalog.update(cx, |c, cx| c.load(cx));
                            // Only for someone who is still where they asked.
                            if result.is_ok() && p.place.secret.is_none() {
                                p.go(Place::secret(name.clone()), window, cx);
                            }
                        })
                        .ok();
                })
                .ok();
            })
            .detach();
    }

    /// What ⌘N does here, for the palette.
    fn new_of_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.place.secret, &self.secret) {
            (None, _) => self.ask_new(window, cx),
            (_, Some((page, _))) => page.update(cx, |p, cx| p.ask_value(window, cx)),
            _ => {}
        }
    }

    /// Makes the page that the place names, when what it needs was read.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(name) = self.place.secret.clone() else {
            return;
        };
        let Some(secret) = self.catalog.read(cx).secret(&name).cloned() else {
            self.secret = None;
            return;
        };
        if let Some((page, _)) = self.secret.as_ref().filter(|(p, _)| p.read(cx).name() == name) {
            // What the list says of it now.
            page.update(cx, |p, cx| p.facts(secret, cx));
            return;
        }
        let project = self.project.clone();
        let secrets = self.list.read(cx).listing_of();
        let page = cx.new(|cx| SecretPage::new(project, secret, secrets, window, cx));
        let changed = cx.observe(&page, |_, _, cx| cx.notify());
        self.secret = Some((page, changed));
        self.focus_inside(window, cx);
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match (&self.place.secret, &self.secret) {
            (None, _) => self.list.focus_handle(cx),
            (_, Some((page, _))) => page.read(cx).here(cx),
            _ => self.keyboard.clone(),
        }
    }

    fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        self.page_focus(cx).focus(window, cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        if let Some((page, _)) = &self.secret {
            page.update(cx, |p, cx| p.refresh(cx));
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let page = self.secret.as_ref().is_some_and(|(p, _)| p.read(cx).busy(cx));
        self.catalog.read(cx).secrets.value.is_busy() || page
    }

    fn has_data(&self, cx: &App) -> bool {
        match (&self.place.secret, &self.secret) {
            (None, _) => self.catalog.read(cx).secrets.get().is_some(),
            (_, Some((page, _))) => page.read(cx).has_data(cx),
            _ => false,
        }
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.place.secret, &self.secret) {
            (None, _) => self.list.update(cx, |p, cx| export::save(p, window, cx)),
            (_, Some((page, _))) => page.update(cx, |p, cx| p.export(window, cx)),
            _ => {}
        }
    }

    /// In the place of a secret's page while there is none.
    fn render_waiting(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let load = &self.catalog.read(cx).secrets;
        let retry = crate::ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
        });
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = crate::ui::handler(cx, |this: &mut Self, window, cx| {
                    this.go(Place::default(), window, cx);
                });
                return states::loading("Loading the secret", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return list::failed(&self.project, e, retry, cx),
            // It may be in the answer that is on its way.
            _ if load.value.is_busy() => {
                let stop = crate::ui::handler(cx, |this: &mut Self, window, cx| {
                    this.go(Place::default(), window, cx);
                });
                return states::loading("Loading the secret", stop, window, cx).into_any_element();
            }
            _ => {}
        }
        states::empty(
            IconName::FileQuestionMark,
            "This secret could not be found",
            "It may have been deleted since it was last open.",
            cx,
        )
        .child(
            Button::new("all-secrets")
                .fitted()
                .label("All secrets")
                .on_click(cx.listener(|this, _, window, cx| this.go(Place::default(), window, cx))),
        )
        .into_any_element()
    }
}

impl Render for Pages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.unseen = false;
        let page = match (&self.place.secret, &self.secret) {
            (None, _) => self.list.clone().into_any_element(),
            (_, Some((page, _))) => page.clone().into_any_element(),
            _ => div()
                .track_focus(&self.keyboard)
                .size_full()
                .child(self.render_waiting(window, cx))
                .into_any_element(),
        };
        v_flex()
            .key_context("Secrets")
            .size_full()
            .on_action(
                cx.listener(|this, _: &actions::New, window, cx| match this.place.secret {
                    Some(_) => cx.propagate(),
                    None => this.ask_new(window, cx),
                }),
            )
            // What no page had a use for leads one page up.
            .on_action(
                cx.listener(|this, _: &actions::Stop, window, cx| match this.place.secret {
                    Some(_) => this.go(Place::default(), window, cx),
                    None => cx.propagate(),
                }),
            )
            .child(page)
    }
}

impl Tool for Secrets {
    fn conceal(&self, cx: &mut App) {
        self.0.update(cx, |pages, cx| {
            pages.unseen = true;
            if let Some((page, _)) = &pages.secret {
                page.update(cx, |p, cx| p.conceal(cx));
            }
        });
    }

    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        let Some(name) = self.0.read(cx).place.secret.clone() else {
            return vec![];
        };
        let to = self.0.downgrade();
        let place = Place::secret(name.clone());
        vec![PathPart {
            id: "path-secret",
            spoken: format!("Secret {name}").into(),
            name: name.into(),
            icon: IconName::KeyRound,
            mark: None,
            open: Rc::new(move |window, cx| {
                let place = place.clone();
                to.update(cx, |p, cx| p.go(place, window, cx)).ok();
            }),
            switch: None,
        }]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.go(Place::default(), window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.read(cx).page_focus(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.refresh(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).has_data(cx)
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        let catalog = self.0.read(cx).catalog.clone();
        catalog.update(cx, |c, cx| c.cancel(cx));
    }

    fn unsaved(&self, _: &App) -> Vec<String> {
        vec![]
    }

    fn unsaved_for(&self, _: &App) -> Option<Duration> {
        None
    }

    fn abandon(&self, _: &mut App) {}

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        offers::entries(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        let catalog = self.0.read(cx).catalog.clone();
        cx.observe(&catalog, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        let load = &self.0.read(cx).catalog.read(cx).secrets;
        let e = load.value.error()?;
        Some(format!("Secrets are not listed: {}", e.title()))
    }

    fn console_url(&self, cx: &App) -> String {
        let pages = self.0.read(cx);
        match &pages.place.secret {
            Some(name) => console::secret(&pages.project, name),
            None => console::secrets(&pages.project),
        }
    }

    fn place(&self, cx: &App) -> Option<String> {
        serde_json::to_string(&self.0.read(cx).place).ok()
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        if let Ok(place) = serde_json::from_str(place) {
            self.0.update(cx, |p, cx| p.go(place, window, cx));
        }
    }
}
