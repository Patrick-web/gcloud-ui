//! The panel beside the list, about one account, one role or one change.

use super::about::{OPEN_ACCOUNT, Told, role};
use super::actions::{Back, OpenPage, Stop};
use super::catalog::Catalog;
use super::dossier::project_gap;
use super::permissions::Permissions;
use crate::ui::actions::{CursorDown, CursorUp, Find, OpenCursor};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{icon_button, views};
use crate::ui::details::Head;
use crate::ui::fact_list::{FactList, Followed};
use crate::ui::states;
use crate::ui::tokens::space;
use crate::ui::toolbar::Toolbar;
use cloud_core::iam::access::Grant;
use cloud_core::iam::role::Maker;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div,
};

pub enum PanelEvent {
    Step(isize),
    /// What a line leads to.
    Follow(String),
    /// To the page of this account, as Google writes it.
    Visit(String),
    Close,
}

pub struct Panel {
    project: String,
    catalog: Entity<Catalog>,
    /// What the page wants to be shown.
    base: Option<Told>,
    /// The role that was opened from it, by its name. It covers the rest.
    over: Option<String>,
    /// What is on screen: one of the two.
    shown: Option<Told>,
    facts: Entity<FactList>,
    /// What the role allows, while that is looked at.
    permissions: Option<Entity<Permissions>>,
    /// Where the keyboard could be in permissions that are gone.
    left: Vec<FocusHandle>,
    /// Said in place of the facts, when nothing was found.
    nothing: Option<(&'static str, String)>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<PanelEvent> for Panel {}

impl Panel {
    pub fn new(project: String, catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        let facts = cx.new(FactList::new);
        let subscriptions = [
            cx.subscribe(&facts, |this: &mut Self, _, Followed(target), cx| {
                let target = target.clone();
                if Maker::read(&target).is_some() {
                    this.show_role(target, cx);
                } else if this.role().is_some() {
                    cx.emit(PanelEvent::Visit(target));
                } else {
                    cx.emit(PanelEvent::Follow(target));
                }
            }),
            // The page writes its own part again itself.
            cx.observe(&catalog, |this: &mut Self, _, cx| {
                if this.over.is_some() {
                    this.write(cx);
                }
            }),
        ];
        Self {
            project,
            catalog,
            base: None,
            over: None,
            shown: None,
            facts,
            permissions: None,
            left: vec![],
            nothing: None,
            _subscriptions: subscriptions,
        }
    }

    fn role(&self) -> Option<&String> {
        self.shown.as_ref()?.role.as_ref()
    }

    pub fn show(&mut self, told: Told, cx: &mut Context<Self>) {
        let same = |old: &Told| (&old.title, &old.role, &old.page) == (&told.title, &told.role, &told.page);
        if !self.base.as_ref().is_some_and(same) {
            self.over = None;
        }
        self.base = Some(told);
        self.nothing = None;
        self.write(cx);
    }

    /// Shows this role over what the page shows, with a way back.
    pub fn show_role(&mut self, name: String, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.want_roles(vec![name.clone()], cx));
        self.over = Some(name);
        self.write(cx);
    }

    /// Back from the role to what it was opened from. False when there is nothing to go back to.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        if self.base.is_none() || self.over.take().is_none() {
            return false;
        }
        self.write(cx);
        true
    }

    /// The role that covers the rest, with who has it in the project.
    fn told(&self, name: &str, cx: &App) -> Told {
        let catalog = self.catalog.read(cx);
        let grants: Vec<Grant> = catalog.grants.iter().filter(|g| g.role == name).cloned().collect();
        let gap: Vec<String> = [project_gap(catalog), catalog.open()].into_iter().flatten().collect();
        let gap = (!gap.is_empty()).then(|| gap.join(" "));
        let title = format!("Who has it in {}", self.project);
        role(name, &grants, (gap.as_deref(), title), catalog.eye())
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        let told = match &self.over {
            Some(name) => Some(self.told(name, cx)),
            None => self.base.clone(),
        };
        let Some(told) = told else { return };
        match (&told.role, &self.permissions) {
            // The next role is looked at in the same way.
            (Some(name), Some(permissions)) => permissions.update(cx, |p, cx| p.turn(name, cx)),
            _ => self.leave_permissions(cx),
        }
        // A role gets its title only when it was read, and stays the same role.
        let same = |old: &Told| match (&old.role, &told.role) {
            (None, None) => old.title == told.title,
            (old, new) => old == new,
        };
        let other = !self.shown.as_ref().is_some_and(same);
        self.facts.update(cx, |f, cx| {
            if other {
                f.restart();
            }
            f.show(told.groups.clone(), "Everything about this line", cx)
        });
        self.shown = Some(told);
        cx.notify();
    }

    fn leave_permissions(&mut self, cx: &App) {
        if let Some(permissions) = self.permissions.take() {
            self.left = permissions.read(cx).handles(cx);
        }
    }

    /// Between what is known about the role and what it allows.
    fn turn(&mut self, allows: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.role().cloned().filter(|_| allows) else {
            self.leave_permissions(cx);
            return cx.notify();
        };
        if self.permissions.is_none() {
            let catalog = self.catalog.clone();
            self.permissions = Some(cx.new(|cx| Permissions::new(name, catalog, window, cx)));
        }
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// For another thing that can have the same title, and when the panel closes.
    pub fn restart(&mut self, cx: &mut Context<Self>) {
        self.leave_permissions(cx);
        (self.base, self.over, self.shown) = (None, None, None);
        self.facts.update(cx, |f, _| f.restart());
    }

    /// What was shown is not there any more in what was read.
    pub fn nothing(&mut self, title: &'static str, text: String, cx: &mut Context<Self>) {
        self.nothing = Some((title, text));
        cx.notify();
    }

    /// The way back, and the parts of a role.
    fn role_bar(&self, cx: &mut Context<Self>) -> Option<Toolbar> {
        self.role()?;
        let panel = cx.entity();
        let parts = views(
            "role-parts",
            [(false, "About"), (true, "Permissions")],
            self.permissions.is_some(),
            move |allows, window, cx| panel.update(cx, |p, cx| p.turn(*allows, window, cx)),
        );
        let back = self.over.as_ref().and(self.base.as_ref()).map(|base| {
            let label = format!("Back to {}", base.title);
            icon_button("panel-back", IconName::ArrowLeft, label.clone())
                .tooltip(format!("{label} (Esc)"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.back(cx);
                }))
        });
        let left = h_flex().gap(space::SM).children(back).child(parts);
        Some(Toolbar::new("role-bar").left(left))
    }
}

impl Focusable for Panel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.permissions {
            Some(permissions) => permissions.focus_handle(cx),
            None => self.facts.focus_handle(cx),
        }
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The keyboard stays in the panel when the search it was in goes away.
        if std::mem::take(&mut self.left).iter().any(|h| h.is_focused(window)) {
            let facts = self.facts.focus_handle(cx);
            window.defer(cx, move |window, cx| facts.focus(window, cx));
        }
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let shown = self.shown.as_ref();
        let title = shown.map(|t| t.title.clone()).unwrap_or_default();
        let mut head = Head::new("panel-title", title.clone()).icon(shown.map_or(IconName::User, |t| t.icon));
        // Without a list there are no rows to go through.
        if self.base.is_some() {
            head = head
                .button(
                    button(
                        "row-before",
                        IconName::ChevronUp,
                        "The row above",
                        cloud_core::platform::on_mac("⌥↑", "Alt+↑"),
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(-1)))),
                )
                .button(
                    button(
                        "row-after",
                        IconName::ChevronDown,
                        "The row below",
                        cloud_core::platform::on_mac("⌥↓", "Alt+↓"),
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(1)))),
                );
        }
        let head = head.button(
            button("close-panel", IconName::X, "Close the panel", "Esc")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close))),
        );
        // What is not in the list any more still has a page.
        let visit = shown.and_then(|t| t.page.clone()).map(|raw| {
            let open = Button::new("open-account")
                .fitted()
                .outline()
                .icon(IconName::ArrowRight)
                .label(OPEN_ACCOUNT)
                .tooltip_with_action(
                    "Its roles in every project, its keys and its changes",
                    &OpenPage,
                    Some("Iam"),
                )
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(PanelEvent::Visit(raw.clone()))));
            h_flex().flex_none().px(space::MD).py(space::SM).child(open)
        });
        let nothing = self.nothing.as_ref().filter(|_| self.over.is_none());
        let bar = self.role_bar(cx).filter(|_| nothing.is_none());
        let body = match (nothing, &self.permissions) {
            (Some((title, text)), _) => states::empty(IconName::FileQuestionMark, title, text, cx).into_any_element(),
            (None, Some(permissions)) => permissions.clone().into_any_element(),
            (None, None) => self.facts.clone().into_any_element(),
        };
        v_flex()
            .id("iam-panel")
            .test_support()
            .role(Role::Region)
            .aria_label(title)
            .size_full()
            .on_action(cx.listener(|this, _: &Back, _, cx| {
                if !this.back(cx) {
                    cx.propagate();
                }
            }))
            // While permissions are looked at, the keys work on them and not on the list behind.
            .when_some(self.permissions.clone().filter(|_| nothing.is_none()), |v, p| {
                let (up, down, find, stop) = (p.clone(), p.clone(), p.clone(), p);
                v.on_action(move |_: &CursorUp, _, cx| up.update(cx, |p, cx| p.step(-1, cx)))
                    .on_action(move |_: &CursorDown, _, cx| down.update(cx, |p, cx| p.step(1, cx)))
                    .on_action(|_: &OpenCursor, _, _| {})
                    .on_action(move |_: &Find, window, cx| find.focus_handle(cx).focus(window, cx))
                    .on_action(move |_: &Stop, window, cx| {
                        if !stop.update(cx, |p, cx| p.clear(window, cx)) {
                            cx.propagate();
                        }
                    })
            })
            .child(head)
            .children(visit)
            .children(bar)
            .child(div().flex_1().min_h_0().child(body))
    }
}
