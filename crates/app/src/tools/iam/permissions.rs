//! What one role allows, with a search: roles of Google can have thousands of permissions.

use super::about::{GONE, stands};
use super::catalog::Catalog;
use crate::ui::controls::search_field;
use crate::ui::desk::{no_match, strip, tally};
use crate::ui::listing::{Item, Listing, Row, heads};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::format::{count, plural};
use cloud_core::iam::Role as Allowed;
use cloud_core::{CloudError, ErrorKind, Remote};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div,
};

const FIND: &str = "Find a permission";
const NONE_NAMED: &str = "Google names no permissions for this role. That is no proof that it allows nothing: look at it in the web console.";

pub struct Permissions {
    role: String,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    _subscriptions: [Subscription; 2],
}

impl Permissions {
    pub fn new(role: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(FIND));
        let subscriptions = [
            cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.arrange(cx);
                }
            }),
            cx.observe(&catalog, |this: &mut Self, _, cx| this.arrange(cx)),
        ];
        let mut this = Self {
            role,
            catalog,
            search,
            listing: cx.new(|cx| Listing::new("Permissions", heads(&["Permission"]), window, cx)),
            _subscriptions: subscriptions,
        };
        this.arrange(cx);
        this
    }

    /// Of another role, with the same search.
    pub fn turn(&mut self, role: &str, cx: &mut Context<Self>) {
        if self.role != role {
            self.role = role.into();
            self.arrange(cx);
        }
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    fn known<'a>(&self, cx: &'a App) -> Option<&'a Result<Allowed, CloudError>> {
        self.catalog.read(cx).eye().roles.get(&self.role)
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let words: Vec<&str> = query.split_whitespace().collect();
        let all = self.known(cx).and_then(|r| r.as_ref().ok());
        let found = all.into_iter().flat_map(|r| &r.permissions).filter(|p| {
            let text = p.to_lowercase();
            words.iter().all(|word| text.contains(word))
        });
        let rows = found.map(|p| Row {
            id: p.clone(),
            items: vec![Item::code(p.clone())],
            acts: vec![],
        });
        let rows = rows.collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    pub fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        self.listing.update(cx, |l, cx| l.step(by, cx));
    }

    /// Where the keyboard can be in here.
    pub fn handles(&self, cx: &App) -> Vec<FocusHandle> {
        vec![self.search.focus_handle(cx), self.listing.focus_handle(cx)]
    }

    /// Lets go of the search. False when there was none.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.query(cx).is_empty() {
            return false;
        }
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.arrange(cx);
        self.search.focus_handle(cx).focus(window, cx);
        true
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            let name = this.role.clone();
            this.catalog.update(cx, |c, cx| c.want_roles(vec![name], cx));
        });
        match self.known(cx) {
            Some(Ok(role)) if role.permissions.is_empty() => {
                states::empty(IconName::ShieldQuestionMark, "No permissions are named", NONE_NAMED, cx)
                    .into_any_element()
            }
            Some(Ok(_)) if self.listing.read(cx).len(cx) == 0 => states::empty(
                IconName::SearchX,
                no_match("No permission matches", false),
                "Any part of a name finds it, such as “storage delete”.",
                cx,
            )
            .into_any_element(),
            Some(Ok(_)) => self.listing.clone().into_any_element(),
            Some(Err(e)) if e.kind == ErrorKind::NotFound => {
                states::empty(IconName::FileQuestionMark, "The role was not found", GONE, cx).into_any_element()
            }
            Some(Err(e)) => states::error("permissions-error", e, retry, cx).into_any_element(),
            None => match &self.catalog.read(cx).roles.value {
                Remote::Loading | Remote::Refreshing(_) => {
                    let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                        this.catalog.update(cx, |c, cx| c.cancel(cx));
                    });
                    states::loading("Loading the permissions", stop, window, cx).into_any_element()
                }
                Remote::Failed(e, _) => states::error("permissions-error", e, retry, cx).into_any_element(),
                _ => states::cancelled(retry, cx).into_any_element(),
            },
        }
    }
}

impl Focusable for Permissions {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Render for Permissions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.render_body(window, cx);
        let role = self.known(cx).and_then(|r| r.as_ref().ok());
        let total = role.map(|r| r.permissions.len()).filter(|all| *all > 0).map(|all| {
            let of = plural(all as i128, "permission", "permissions");
            let words = match self.query(cx).is_empty() {
                true => of,
                false => format!("{} of {of}", count(self.listing.read(cx).len(cx) as i128)),
            };
            tally("permissions-count", words, cx)
        });
        let standing = role
            .and_then(|r| stands(r.standing()))
            .map(|(state, tone, note)| strip("role-standing", tone, format!("{state}. {note}")));
        let search = search_field(&self.search, FIND, cx).id("search-permissions");
        v_flex()
            .id("permissions")
            .test_support()
            .role(Role::Region)
            .aria_label("What the role allows")
            .size_full()
            .child(
                Toolbar::new("permissions-bar")
                    .left(div().flex_1().child(search))
                    .right(div().children(total)),
            )
            .children(standing)
            .child(div().flex_1().min_h_0().child(body))
    }
}
