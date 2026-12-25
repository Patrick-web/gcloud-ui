//! A link that lets anybody read one file until it runs out. It is shown and copied, and kept nowhere.

use super::catalog::api;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui;
use cloud_core::storage::{Object, sign};
use cloud_core::{CloudError, ErrorKind, Remote, format};
use cloud_gcp::storage::At;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Role, SharedString, Subscription, Task, TestSupportExt as _, Window, div, rems,
};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const TIMES: [(&str, u32); 5] = [
    ("15 minutes", 15 * 60),
    ("1 hour", 3600),
    ("1 day", 24 * 3600),
    ("3 days", 3 * 24 * 3600),
    ("7 days, the longest", sign::LONGEST_SECONDS),
];

struct Made {
    url: SharedString,
    until: String,
}

/// Why there is no link, with the account that could not sign.
fn failure(e: &CloudError, account: &str) -> String {
    match &e.kind {
        ErrorKind::PermissionDenied { permission, .. } => {
            let permission = permission.as_deref().unwrap_or("iam.serviceAccounts.signBlob");
            format!(
                "No link was made. Your account needs the permission {permission} on {account}. \
                 Choose another service account, or ask someone who manages access to grant it."
            )
        }
        ErrorKind::NotFound => format!("No link was made. There is no service account {account}."),
        _ => format!("No link was made. {}. {}", e.title(), e.explanation()),
    }
}

pub struct Link {
    at: At,
    object: Object,
    accounts: Load<Vec<String>>,
    account: Entity<InputState>,
    time: usize,
    making: Option<Task<()>>,
    made: Option<Made>,
    failed: Option<String>,
    main: FocusHandle,
    _event: Subscription,
}

impl Link {
    pub fn open(at: At, object: Object, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let title = format!("Make a link to {}", cloud_core::storage::place::leaf(&object.name));
        let view = cx.new(|cx| Self::new(at, object, window, cx));
        let main = view.read(cx).main.clone();
        window.open_dialog(cx, move |dialog, window, _| {
            dialog
                .title(title.clone())
                .on_ok(|_, _, _| false)
                .w(rems(36.).to_pixels(window.rem_size()))
                .child(view.clone())
        });
        main.focus(window, cx);
    }

    fn new(at: At, object: Object, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let account = cx.new(|cx| InputState::new(window, cx).placeholder("name@project.iam.gserviceaccount.com"));
        let event = cx.subscribe_in(&account, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::PressEnter { .. } => this.make(window, cx),
            InputEvent::Change => this.start_over(cx),
            _ => {}
        });
        let (api, project) = (api(cx), at.project.clone());
        let mut this = Self {
            at,
            object,
            accounts: Load::default(),
            account,
            time: 1,
            making: None,
            made: None,
            failed: None,
            main: cx.focus_handle(),
            _event: event,
        };
        load::start(&mut this, cx, |v| &mut v.accounts, async move {
            api.accounts(&project).await
        });
        this
    }

    /// The account in the field, or the first one while nothing is typed.
    fn signer(&self, cx: &App) -> Option<String> {
        let typed = self.account.read(cx).value().trim().to_string();
        match typed.is_empty() {
            false => Some(typed),
            true => self.accounts.get().and_then(|a| a.first()).cloned(),
        }
    }

    /// A link that was made says something else than the fields now.
    fn start_over(&mut self, cx: &mut Context<Self>) {
        self.making = None;
        self.made = None;
        self.failed = None;
        cx.notify();
    }

    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(account) = self.signer(cx).filter(|_| self.making.is_none()) else {
            return;
        };
        self.failed = None;
        let now = OffsetDateTime::now_utc();
        let seconds = TIMES[self.time].1;
        // The live file: the link then keeps working when a newer one takes its place.
        let generation = (!self.object.is_live()).then_some(self.object.generation);
        let link = sign::link(&self.at.bucket, &self.object.name, generation, &account, now, seconds);
        let (api, project) = (api(cx), self.at.project.clone());
        let signing = {
            let (account, text) = (account.clone(), link.to_sign.clone());
            AppState::cloud(cx)
                .runtime
                .run(async move { api.sign(&project, &account, &text).await })
        };
        self.making = Some(cx.spawn_in(window, async move |this, cx| {
            let result = signing.await;
            this.update_in(cx, |this, window, cx| {
                this.making = None;
                match result {
                    Ok(signature) => {
                        let until = now + time::Duration::seconds(seconds.into());
                        let until = until.format(&Rfc3339).unwrap_or_default();
                        this.made = Some(Made {
                            url: link.finish(&signature).into(),
                            until: format::date_time(&until, ui::local_offset()),
                        });
                        this.main.focus(window, cx);
                    }
                    Err(e) => this.failed = Some(failure(&e, &account)),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn render_account(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let all = self.accounts.get().cloned().unwrap_or_default();
        let signer = self.signer(cx);
        let view = cx.entity();
        let muted = cx.theme().muted_foreground;
        let note = match &self.accounts.value {
            Remote::Loading => Some("Loading the service accounts of this project…".to_string()),
            Remote::Failed(e, None) => Some(format!(
                "The service accounts can't be listed: {} You can type one.",
                e.explanation()
            )),
            _ if all.is_empty() => Some("This project has no service account that can sign.".into()),
            _ => None,
        };
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .child("Signed by the service account")
                    .when(!all.is_empty(), |row| {
                        row.child(
                            Button::new("link-accounts")
                                .xsmall()
                                .outline()
                                .label("Choose")
                                .accessibility_label("Choose a service account")
                                .dropdown_caret(true)
                                .dropdown_menu(move |menu, _, _| {
                                    all.iter().fold(menu, |menu, name| {
                                        let (view, account) = (view.clone(), name.clone());
                                        let item = PopupMenuItem::new(name.clone())
                                            .checked(signer.as_ref() == Some(name))
                                            .on_click(move |_, window, cx| {
                                                view.update(cx, |this, cx| {
                                                    let input = this.account.clone();
                                                    input.update(cx, |s, cx| s.set_value(account.clone(), window, cx));
                                                    this.start_over(cx);
                                                    this.main.focus(window, cx);
                                                })
                                            });
                                        menu.item(item)
                                    })
                                }),
                        )
                    }),
            )
            .child(Input::new(&self.account).aria_label("Service account"))
            .children(note.map(|n| div().text_color(muted).child(n)))
    }

    fn render_time(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        let chosen = self.time;
        let label = TIMES[chosen].0;
        v_flex().gap_1().items_start().child("Works for").child(
            Button::new("link-time")
                .outline()
                .label(label)
                .accessibility_label(format!("Works for: {label}"))
                .dropdown_caret(true)
                .dropdown_menu(move |menu, _, _| {
                    TIMES.iter().enumerate().fold(menu, |menu, (i, (name, _))| {
                        let view = view.clone();
                        menu.item(
                            PopupMenuItem::new(*name)
                                .checked(i == chosen)
                                .on_click(move |_, window, cx| {
                                    view.update(cx, |this, cx| {
                                        this.time = i;
                                        this.start_over(cx);
                                        this.main.focus(window, cx);
                                    })
                                }),
                        )
                    })
                }),
        )
    }

    fn render_made(&self, made: &Made, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let text = format!("Works until {}, for anybody who has it.", made.until);
        v_flex()
            .gap_2()
            .child(
                div()
                    .id("link-made")
                    .test_support()
                    .role(Role::Code)
                    .aria_label(made.url.clone())
                    .max_h(rems(7.))
                    .overflow_y_scroll()
                    .p_2p5()
                    .rounded(theme.radius)
                    .bg(theme.muted)
                    .font_family(theme.mono_font_family.clone())
                    .text_xs()
                    .child(made.url.clone()),
            )
            .child(
                div()
                    .id("link-until")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .child(text),
            )
    }
}

impl Render for Link {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let first = self.accounts.get().and_then(|a| a.first()).cloned();
        let typed = !self.account.read(cx).value().is_empty();
        let hint = first.filter(|_| !typed).map(|a| format!("Signs as {a}."));
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let making = self.making.is_some();
        let ready = self.signer(cx).is_some() && !making;
        let made = self.made.as_ref().map(|m| self.render_made(m, cx).into_any_element());
        let button = match &self.made {
            Some(m) => {
                let url = m.url.clone();
                Button::new("link-copy")
                    .primary()
                    .label("Copy the link")
                    .on_click(move |_, window, cx| {
                        ui::copy(url.to_string(), cx);
                        ui::notice::done("Copied the link", window, cx);
                    })
            }
            None => Button::new("link-make")
                .primary()
                .label("Make the link")
                .loading(making)
                .disabled(!ready)
                .on_click(cx.listener(|this, _, window, cx| this.make(window, cx))),
        };
        v_flex()
            .gap_3()
            .pt_2()
            .pb_4()
            .text_sm()
            .child(
                div()
                    .text_color(muted)
                    .child("Anybody who gets the link can read this file until it runs out, without signing in."),
            )
            .child(self.render_time(cx))
            .child(self.render_account(cx))
            .children(hint.map(|h| div().text_color(muted).child(h)))
            .children(self.failed.clone().map(|text| {
                div()
                    .id("link-failed")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(text.clone())
                    .text_color(danger)
                    .child(text)
            }))
            .children(made)
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("link-close")
                            .label(if self.made.is_some() { "Close" } else { "Cancel" })
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(button.track_focus(&self.main)),
            )
    }
}
