use crate::state::{AppState, PaletteEntry};
use crate::ui::{self, states};
use cloud_core::format::short_name;
use cloud_core::{Remote, Tickets};
use cloud_gcp::spanner::Instance;
use gpui_kit::TestSupportExt as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FocusHandle, Focusable, Role, Task, Window, div};
use time::OffsetDateTime;

pub struct SpannerView {
    project: String,
    focus: FocusHandle,
    instances: Remote<Vec<Instance>>,
    tickets: Tickets,
    task: Option<Task<()>>,
    loaded: OffsetDateTime,
}

impl SpannerView {
    pub fn new(project: String, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            focus: cx.focus_handle(),
            instances: Remote::Idle,
            tickets: Tickets::default(),
            task: None,
            loaded: OffsetDateTime::now_utc(),
        };
        this.load(cx);
        this
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    pub fn palette(&self) -> Vec<PaletteEntry> {
        vec![]
    }

    pub fn busy(&self) -> bool {
        self.instances.is_busy()
    }

    pub fn has_data(&self) -> bool {
        self.instances.value().is_some()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.task = None;
        self.tickets.revoke();
        self.instances.cancel();
        cx.notify();
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.instances.begin();
        let ticket = self.tickets.issue();
        let cloud = AppState::cloud(cx);
        let project = self.project.clone();
        let api = cloud.spanner.clone();
        let call = cloud.runtime.run(async move { api.instances(&project).await });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = call.await;
            this.update(cx, |this, cx| {
                if this.tickets.is_current(ticket) {
                    AppState::report(cx, &result);
                    if result.is_ok() {
                        this.loaded = OffsetDateTime::now_utc();
                    }
                    this.instances.finish(result);
                    cx.notify();
                }
            })
            .ok();
        }));
        cx.notify();
    }
}

impl Focusable for SpannerView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SpannerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let body = match &self.instances {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let cancel = ui::handler(cx, |this: &mut Self, _, cx| this.cancel(cx));
                states::loading("Loading instances", 6, cancel, window, cx).into_any_element()
            }
            Remote::Failed(e, None) => states::error("instances-error", e, retry, cx).into_any_element(),
            other => {
                let list = other.value().cloned().unwrap_or_default();
                if list.is_empty() {
                    states::empty("No Spanner instances", "This project has none yet.", cx).into_any_element()
                } else {
                    v_flex()
                        .children(list.into_iter().map(|i| {
                            h_flex()
                                .id(gpui_kit::SharedString::from(i.name.clone()))
                                .test_support()
                                .role(Role::ListItem)
                                .aria_label(i.display_name.clone())
                                .px_4()
                                .py_2()
                                .gap_3()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .child(i.display_name.clone())
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(short_name(&i.name).to_string()),
                                )
                        }))
                        .into_any_element()
                }
            }
        };
        let stale = match &self.instances {
            Remote::Failed(e, Some(_)) => {
                let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
                states::stale_bar("instances-stale", e, self.loaded, retry, cx)
            }
            _ => None,
        };
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .children(stale)
            .child(body)
    }
}
