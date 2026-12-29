//! The panel beside the list of versions: one version, and the command that gets it.

use crate::ui::controls::{Fitted as _, Tone, icon_button, segments};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::dialog::code;
use crate::ui::facts::Facts;
use crate::ui::note::Note;
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::format::bytes;
use cloud_core::registry::{By, Format, Repository, Version, best_tag, command, short_id};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, Rems, Role, SharedString, TestSupportExt as _,
    Window, div, rems,
};

/// As high as a long command grows before it scrolls.
const COMMAND: Rems = rems(10.);

pub enum Asked {
    Step(isize),
    Close,
}

#[derive(Clone)]
pub struct Shown {
    pub repository: Repository,
    pub package: String,
    /// The whole name that Google gives the package in an address.
    pub package_id: String,
    pub version: Version,
    /// When it was pushed, as this app writes a time.
    pub pushed: SharedString,
}

impl Shown {
    fn title(&self) -> String {
        match best_tag(&self.version.tags) {
            Some(tag) if self.repository.format == Format::Docker => tag.to_string(),
            _ => short_id(&self.version.id).to_string(),
        }
    }

    fn resource(&self) -> String {
        let repository = self.repository.resource();
        format!("{repository}/packages/{}/versions/{}", self.package_id, self.version.id)
    }
}

pub struct VersionPanel {
    shown: Option<Shown>,
    by: By,
    keyboard: FocusHandle,
}

impl EventEmitter<Asked> for VersionPanel {}

impl VersionPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            shown: None,
            by: By::Tag,
            keyboard: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, shown: Shown, cx: &mut Context<Self>) {
        self.shown = Some(shown);
        cx.notify();
    }

    fn render_command(&self, shown: &Shown, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let docker = shown.repository.format == Format::Docker;
        let tagged = !shown.version.tags.is_empty();
        let by = if tagged { self.by } else { By::Digest };
        let mut lines = vec![];
        if docker && tagged {
            let panel = cx.entity().downgrade();
            let ways = [(By::Tag, "By tag"), (By::Digest, "By digest")];
            lines.push(
                segments("version-by", ways, by, move |by, _, cx| {
                    let by = *by;
                    panel
                        .update(cx, |p, cx| {
                            p.by = by;
                            cx.notify();
                        })
                        .ok();
                })
                .into_any_element(),
            );
        }
        let copy = |label: &'static str, what: &'static str, text: String| {
            let button = Button::new("copy-version")
                .primary()
                .fitted()
                .icon(IconName::Copy)
                .label(label)
                .on_click(move |_, _, cx| ui::copy(what, text.clone(), cx));
            // In a row, so that it is as wide as its words.
            h_flex().child(button).into_any_element()
        };
        match command(&shown.repository, &shown.package, &shown.version, by) {
            Some(text) => {
                let label = if docker {
                    "Copy pull command"
                } else {
                    "Copy install command"
                };
                lines.push(code("version-command", text.clone(), COMMAND).into_any_element());
                lines.push(copy(label, "Command", text));
            }
            None => {
                let why = match shown.repository.format {
                    Format::Other(_) => "This app knows no install command for this format.",
                    _ => "One of the names has characters that can't go safely into a command.",
                };
                lines.push(Note::new("no-command", Tone::Quiet, why).into_any_element());
                lines.push(copy("Copy version name", "Version name", shown.resource()));
            }
        }
        lines
    }
}

impl Side for VersionPanel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.shown = None;
        cx.notify();
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for VersionPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

impl Render for VersionPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let shown = self.shown.clone();
        let title = shown.as_ref().map(Shown::title).unwrap_or_default();
        let head = Head::new("panel-title", title)
            .icon(IconName::Package)
            .button(
                button("row-before", IconName::ChevronUp, "The row above", "⌥↑")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(-1)))),
            )
            .button(
                button("row-after", IconName::ChevronDown, "The row below", "⌥↓")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Close))),
            );
        let body = match &shown {
            Some(shown) => {
                let version = &shown.version;
                let tags = match version.tags.is_empty() {
                    true => "None".to_string(),
                    false => version.tags.join(", "),
                };
                let kind = if shown.repository.format == Format::Docker {
                    "Digest"
                } else {
                    "Version"
                };
                let mut facts = Facts::default().fact("Tags", tags).fact(kind, version.id.clone());
                if let Some(size) = version.size {
                    facts = facts.fact("Size", bytes(size));
                }
                facts = facts.fact("Pushed", shown.pushed.clone());
                let command = self.render_command(shown, cx);
                v_flex()
                    .id("version-body")
                    .size_full()
                    .overflow_y_scroll()
                    .p(space::MD)
                    .gap(space::MD)
                    .children(command)
                    .child(facts)
                    .into_any_element()
            }
            None => states::empty("No version chosen", "Choose one in the list.", cx).into_any_element(),
        };
        v_flex()
            .id("version-panel")
            .test_support()
            .role(Role::Region)
            .aria_label("Version")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}
