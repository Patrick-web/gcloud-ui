//! Publishing one message to a topic: what is typed stays, and nothing goes out without a question.

use super::catalog::Catalog;
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone};
use crate::ui::dialog::{self, Frame as _};
use crate::ui::prompt::Confirm;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::error::ErrorKind;
use cloud_core::format::{bytes, plural, short_name};
use cloud_core::pubsub::{Outgoing, subscribers};
use cloud_core::{CloudError, denied};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, WindowExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Role, TestSupportExt as _, Window, div};
use std::collections::BTreeMap;

/// The publish button of a topic, and what was typed for it.
pub struct Publisher {
    project: String,
    topic: String,
    catalog: Entity<Catalog>,
    data: Entity<TextareaState>,
    attributes: Entity<TextareaState>,
    key: Entity<InputState>,
    /// What came of the last try.
    said: Option<(Tone, String)>,
    sending: bool,
}

/// A field that can be found by this name.
fn named(id: &'static str, field: impl IntoElement) -> impl IntoElement {
    div().id(id).test_support().w_full().child(field)
}

/// `name=value`, one on each line.
fn attributes(text: &str) -> Result<BTreeMap<String, String>, String> {
    let lines = text.lines().filter(|l| !l.trim().is_empty());
    let mut all = BTreeMap::new();
    for line in lines {
        let Some((name, value)) = line.split_once('=') else {
            return Err(format!("Write each attribute as name=value. “{line}” has no “=”."));
        };
        if all.insert(name.trim().to_string(), value.to_string()).is_some() {
            return Err(format!("The attribute {} is written twice.", name.trim()));
        }
    }
    Ok(all)
}

/// Why it was not published, or may not have been.
fn failure(e: &CloudError) -> (Tone, String) {
    match e.may_have_happened() {
        true => (
            Tone::Warning,
            format!(
                "The message may or may not have been published. It is not sent again by itself. {}",
                e.explanation()
            ),
        ),
        false => {
            let role = match &e.kind {
                ErrorKind::PermissionDenied {
                    permission: Some(needed),
                    ..
                } => denied::role(&[needed.as_ref()]),
                _ => None,
            };
            let role = role
                .map(|(_, name)| format!(" The role {name} has it."))
                .unwrap_or_default();
            let said = format!("Not published. {}. {}{role}", e.title(), e.explanation());
            (Tone::Danger, said)
        }
    }
}

impl Publisher {
    pub fn new(
        project: String,
        topic: String,
        catalog: Entity<Catalog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lines = |hint: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| TextareaState::new(window, cx).placeholder(hint).auto_grow(3, 8))
        };
        Self {
            data: lines("Text or JSON", window, cx),
            attributes: lines("name=value, one on each line", window, cx),
            key: cx.new(|cx| InputState::new(window, cx).placeholder("None")),
            project,
            topic,
            catalog,
            said: None,
            sending: false,
        }
    }

    fn message(&self, cx: &App) -> Result<Outgoing, String> {
        let message = Outgoing {
            data: self.data.read(cx).value().as_bytes().to_vec(),
            attributes: attributes(&self.attributes.read(cx).value())?,
            ordering_key: self.key.read(cx).value().to_string(),
        };
        message.check()?;
        Ok(message)
    }

    fn open(this: Entity<Self>, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let first = this.read(cx).data.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let form = this.read(cx);
            let data = Textarea::new(&form.data).aria_label("Data");
            let attributes = Textarea::new(&form.attributes).aria_label("Attributes");
            let key = Input::new(&form.key).in_form().aria_label("Ordering key");
            let said = form.said.clone();
            let said = said.map(|(tone, text)| dialog::says("publish-said", tone, text, cx));
            let body = dialog::body()
                .child(dialog::field("Data", named("publish-data", data)))
                .child(dialog::field("Attributes", named("publish-attributes", attributes)))
                .child(dialog::field("Ordering key", named("publish-key", key)))
                .children(said);
            let go = this.clone();
            let send = Button::new("publish-send").primary().label("Publish…");
            // Once it is published there is nothing left to cancel.
            let done = form.said.as_ref().is_some_and(|(tone, _)| *tone == Tone::Good);
            let leave = if done { "Close" } else { "Cancel" };
            let answers = dialog::buttons(
                dialog::cancel("publish-cancel").label(leave),
                [send.on_click(move |_, window, cx| Self::review(go.clone(), window, cx))],
            );
            let title = format!("Publish to {}", form.topic);
            dialog
                .titled(title, width::DIALOG, window, cx)
                .child(body)
                .answers(answers, cx)
        });
        first.update(cx, |s, cx| s.focus(window, cx));
    }

    /// Says what is about to go where, and asks.
    fn review(this: Entity<Self>, window: &mut Window, cx: &mut App) {
        let message = match this.read(cx).message(cx) {
            Ok(message) => message,
            Err(why) => {
                this.update(cx, |p, cx| {
                    p.said = Some((Tone::Danger, why));
                    cx.notify();
                });
                window.refresh();
                return;
            }
        };
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            let form = this.read(cx);
            let (project, topic) = (form.project.clone(), form.topic.clone());
            let full = format!("projects/{project}/topics/{topic}");
            let catalog = form.catalog.read(cx);
            let listeners = match catalog.subscriptions.get() {
                None => "The subscriptions of this project could not be read.".to_string(),
                Some(subs) => match subscribers(&full, subs) {
                    all if all.is_empty() => "No subscription: the message will be lost.".to_string(),
                    all => all.into_iter().map(short_name).collect::<Vec<_>>().join(", "),
                },
            };
            let size = format!(
                "{} of data, {}",
                bytes(message.data.len() as u64),
                plural(message.attributes.len() as i128, "attribute", "attributes")
            );
            let mut question = Confirm::new(format!("Publish a message to {topic}?"), "Publish")
                .fact("Topic", topic.clone())
                .fact("Reaches", listeners)
                .fact("Message", size);
            if AppState::settings(cx).is_production(&project) {
                question = question.warning("This is a production project.").typed(topic);
            }
            let send = move |window: &mut Window, cx: &mut App| Self::send(this.clone(), message.clone(), window, cx);
            question.ask(send, window, cx);
        });
    }

    fn send(this: Entity<Self>, message: Outgoing, window: &mut Window, cx: &mut App) {
        let (project, topic) = {
            let form = this.read(cx);
            (form.project.clone(), form.topic.clone())
        };
        if !AppState::can_edit(cx, &project) {
            return;
        }
        this.update(cx, |p, cx| {
            p.sending = true;
            p.said = None;
            cx.notify();
        });
        let cloud = AppState::cloud(cx);
        let full = format!("projects/{project}/topics/{topic}");
        let runtime = cloud.runtime.clone();
        let call = runtime.run(async move { cloud.pubsub.publish(&project, &full, &message).await });
        let page = this.downgrade();
        // It goes on when the page is left: a message half sent helps nobody.
        window
            .spawn(cx, async move |window| {
                let answer = call.await;
                window.update(|window, cx| {
                    let Some(this) = page.upgrade() else {
                        return;
                    };
                    this.update(cx, |p, cx| p.answered(answer, window, cx));
                    window.defer(cx, move |window, cx| Self::open(this, window, cx));
                })
            })
            .detach();
    }

    fn answered(&mut self, answer: Result<String, CloudError>, window: &mut Window, cx: &mut Context<Self>) {
        self.sending = false;
        self.said = Some(match answer {
            Ok(id) => {
                // Sent once: it does not wait here to be sent again.
                for field in [&self.data, &self.attributes] {
                    field.update(cx, |s, cx| s.set_value("", window, cx));
                }
                self.key.update(cx, |s, cx| s.set_value("", window, cx));
                (Tone::Good, format!("Published. Message ID: {id}"))
            }
            Err(e) => failure(&e),
        });
        cx.notify();
    }
}

impl Render for Publisher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let off = !AppState::can_edit(cx, &self.project);
        let why = "Publishing needs editing on";
        let label = if self.sending { "Publishing…" } else { "Publish…" };
        let button = Button::new("publish")
            .fitted()
            .primary()
            .icon(IconName::Send)
            .label(label)
            .disabled(off || self.sending)
            .when(off, |b| b.tooltip(why))
            .on_click(cx.listener(|this, _, window, cx| {
                this.said = None;
                let page = cx.entity();
                window.defer(cx, move |window, cx| Self::open(page, window, cx));
            }));
        let words = off.then(|| {
            div()
                .id("publish-off")
                .test_support()
                .role(Role::Label)
                .aria_label(why)
                .text_label()
                .text_color(roles(cx).quiet)
                .child(why)
        });
        h_flex().gap(space::SM).children(words).child(button)
    }
}
