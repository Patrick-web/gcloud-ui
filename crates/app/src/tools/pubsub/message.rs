//! One received message, beside the list.

use crate::ui::controls::{Fitted as _, Tone, icon_button};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::facts::Facts;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, dialog, disk, notice};
use cloud_core::format::{bytes, count, date_time};
use cloud_core::pubsub::{Body, Message, cut};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, Rems, Role, TestSupportExt as _, Window, div, rems,
};

/// How much of a message is drawn. A larger one can be saved and read whole.
const DRAWN: usize = 20_000;
const BODY: Rems = rems(24.);
const ATTRIBUTES: Rems = rems(10.);

pub enum Asked {
    Step(isize),
    Close,
}

pub struct MessagePanel {
    shown: Option<Message>,
    keyboard: FocusHandle,
}

impl EventEmitter<Asked> for MessagePanel {}

impl MessagePanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            shown: None,
            keyboard: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, message: Message, cx: &mut Context<Self>) {
        self.shown = Some(message);
        cx.notify();
    }

    /// Asks where, and writes the bytes of the message there.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(message) = &self.shown else {
            return;
        };
        let (name, data) = (
            format!("message-{}", message.id.replace('/', "-")),
            message.data.clone(),
        );
        let folder = disk::whole_path(&disk::downloads(cx));
        let answer = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |_, window| {
            let Ok(Ok(Some(path))) = answer.await else {
                return;
            };
            let to = path.clone();
            let written = window.background_spawn(async move { disk::write_private(&to, &data) });
            let written = written.await;
            window
                .update(|window, cx| match written {
                    Ok(()) => notice::done(format!("Saved to {}", path.display()), window, cx),
                    Err(e) => notice::warn(format!("The file could not be written. {e}"), window, cx),
                })
                .ok();
        })
        .detach();
    }

    fn body(&self, message: &Message, cx: &mut Context<Self>) -> AnyElement {
        let save = Button::new("save-message")
            .fitted()
            .outline()
            .icon(IconName::Download)
            .label("Save to file")
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        let mut copy = None;
        let shown = match Body::of(&message.data) {
            _ if message.data.is_empty() => {
                dialog::says("message-empty", Tone::Quiet, "This message has no data.", cx).into_any_element()
            }
            Body::Binary(size) => {
                let text = format!("{} that are not text.", bytes(size as u64));
                dialog::says("message-binary", Tone::Quiet, text, cx).into_any_element()
            }
            Body::Json(text) | Body::Text(text) => {
                let (start, left) = cut(&text, DRAWN);
                let more = (left > 0).then(|| {
                    let text = format!(
                        "The last {} is not shown. Save it to a file to read it all.",
                        bytes(left as u64)
                    );
                    dialog::says("message-cut", Tone::Warning, text, cx)
                });
                let whole = String::from_utf8_lossy(&message.data).into_owned();
                copy = Some(
                    Button::new("copy-message")
                        .fitted()
                        .outline()
                        .icon(IconName::Copy)
                        .label("Copy")
                        .on_click(cx.listener(move |_, _, window, cx| {
                            ui::copy("Message", whole.clone(), cx);
                            notice::done("Copied the message".to_string(), window, cx);
                        })),
                );
                v_flex()
                    .gap(space::SM)
                    .child(dialog::code("message-body", start.to_string(), BODY))
                    .children(more)
                    .into_any_element()
            }
        };
        v_flex()
            .gap(space::SM)
            .child(div().text_label().child("Data"))
            .child(shown)
            .child(h_flex().gap(space::SM).children(copy).child(save))
            .into_any_element()
    }

    fn render_message(&self, message: &Message, cx: &mut Context<Self>) -> AnyElement {
        let zone = ui::local_offset();
        let key = match message.ordering_key.as_str() {
            "" => "None",
            key => key,
        };
        let deliveries = match message.deliveries {
            Some(times) => count(i128::from(times)),
            None => "Not counted".to_string(),
        };
        let facts = Facts::default()
            .fact("Published", date_time(&message.published, zone))
            .fact("Ordering key", key.to_string())
            .fact("Size", bytes(message.data.len() as u64))
            .fact("Deliveries", deliveries);
        let attributes = message
            .attributes
            .iter()
            .map(|(name, value)| format!("{name}: {value}"));
        let attributes = attributes.collect::<Vec<_>>().join("\n");
        let attributes = match attributes.is_empty() {
            true => dialog::says("message-no-attributes", Tone::Quiet, "None", cx).into_any_element(),
            false => dialog::code("message-attributes", attributes, ATTRIBUTES).into_any_element(),
        };
        let body = self.body(message, cx);
        v_flex()
            .id("message-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .gap(space::MD)
            .child(facts)
            .child(div().text_label().child("Attributes"))
            .child(attributes)
            .child(body)
            .into_any_element()
    }
}

impl Side for MessagePanel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.shown = None;
        cx.notify();
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for MessagePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

impl Render for MessagePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match &self.shown {
            Some(message) => format!("Message {}", message.id),
            None => "Message".to_string(),
        };
        let head = Head::new("panel-title", title)
            .icon(IconName::Mail)
            .button(
                icon_button("row-before", IconName::ChevronUp, "The row above")
                    .tooltip("The row above")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(-1)))),
            )
            .button(
                icon_button("row-after", IconName::ChevronDown, "The row below")
                    .tooltip("The row below")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(1)))),
            )
            .button(
                icon_button("close-panel", IconName::X, "Close")
                    .tooltip("Close")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Close))),
            );
        let content = match self.shown.clone() {
            Some(message) => self.render_message(&message, cx),
            None => div().into_any_element(),
        };
        v_flex()
            .id("message-panel")
            .key_context("MessagePanel")
            .test_support()
            .role(Role::Region)
            .aria_label("Message")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(content))
    }
}
