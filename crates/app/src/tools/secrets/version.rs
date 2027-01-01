//! One version of a secret, beside the list.

use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone, icon_button, production};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::facts::Facts;
use crate::ui::keys;
use crate::ui::listing::Item;
use crate::ui::note::Note;
use crate::ui::passing::Shown;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, dialog, disk, notice, states};
use cloud_core::CloudError;
use cloud_core::format::{ago, at_time, bytes};
use cloud_core::secrets::{State, Value, Verb, Version};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, Rems, Role, Task, TestSupportExt as _, Window, div,
    rems,
};
use std::io::Write as _;
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::Path;
use time::OffsetDateTime;

/// As high as a value grows before it scrolls.
const VALUE: Rems = rems(16.);

/// What stands around a value in its panel, in text sizes. A lower window shows less of the
/// value, so that a message at its foot leaves the buttons under the value free.
const AROUND: f32 = 35.;

/// The state as icon, word and colour together, with when a waiting destroy happens.
pub fn state_cell(version: &Version, now: OffsetDateTime) -> Item {
    let (icon, tone) = match version.state {
        State::Enabled => (IconName::CircleCheck, Tone::Good),
        State::Disabled => (IconName::CircleSlash, Tone::Warning),
        State::Destroyed => (IconName::CircleX, Tone::Quiet),
    };
    let item = Item::text(version.state.word()).icon(icon).tone(tone);
    match version.destroy_at {
        Some(at) => item.tail(format!("destroyed {}", ago(at, now))),
        None => item,
    }
}

pub enum Asked {
    Step(isize),
    Close,
    Change(Verb),
}

/// What the value is read for.
#[derive(Clone, Copy)]
enum Then {
    Show,
    Copy,
}

pub struct VersionPanel {
    project: String,
    secret: String,
    shown: Option<(Version, String)>,
    /// Held only while it is on screen.
    value: Shown<Value>,
    /// Dropping it stops the request, so that a late answer goes nowhere.
    asking: Option<Task<()>>,
    failed: Option<CloudError>,
    keyboard: FocusHandle,
    busy: bool,
}

impl EventEmitter<Asked> for VersionPanel {}

impl VersionPanel {
    pub fn new(project: String, secret: String, cx: &mut Context<Self>) -> Self {
        Self {
            project,
            secret,
            shown: None,
            value: Shown::default(),
            asking: None,
            failed: None,
            busy: false,
            keyboard: cx.focus_handle(),
        }
    }

    /// While a change of this version is on its way, no other can be asked for.
    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        cx.notify();
    }

    pub fn show(&mut self, version: Version, aliases: String, cx: &mut Context<Self>) {
        let same = self.shown.as_ref().is_some_and(|(v, _)| v.number == version.number);
        if !same || !version.can_reveal() {
            self.hide(cx);
        }
        self.shown = Some((version, aliases));
        cx.notify();
    }

    /// Drops the value, and what was asked for one. True when there was something to drop.
    pub fn hide(&mut self, cx: &mut Context<Self>) -> bool {
        let held = self.value.get().is_some() || self.asking.is_some();
        if held || self.failed.is_some() {
            self.value.hide();
            self.asking = None;
            self.failed = None;
            cx.notify();
        }
        held
    }

    pub fn shows_value(&self) -> bool {
        self.value.get().is_some()
    }

    pub fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.value.get() {
            Some(_) => {
                self.hide(cx);
            }
            None => self.read(Then::Show, window, cx),
        }
    }

    pub fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.value.get().cloned() {
            Some(value) => take(&value, &self.what(), window, cx),
            None => self.read(Then::Copy, window, cx),
        }
    }

    /// The version in words, for what is said of it.
    fn what(&self) -> String {
        let number = self.shown.as_ref().map_or(0, |(v, _)| v.number);
        format!("version {number} of {}", self.secret)
    }

    /// The one place a value is asked for: one version, by its number.
    fn read(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        let Some(number) = self
            .shown
            .as_ref()
            .filter(|(v, _)| v.can_reveal())
            .map(|(v, _)| v.number)
        else {
            return;
        };
        let (cloud, project, secret) = (AppState::cloud(cx), self.project.clone(), self.secret.clone());
        let runtime = cloud.runtime.clone();
        let call = runtime.run(async move { cloud.secrets.value(&project, &secret, number).await });
        self.failed = None;
        self.asking = Some(cx.spawn_in(window, async move |this, cx| {
            let got = call.await;
            this.update_in(cx, |this, window, cx| {
                this.asking = None;
                let health = got.as_ref().map(|_| ()).map_err(Clone::clone);
                AppState::report(cx, &health);
                match got {
                    Ok(value) => match then {
                        Then::Show => this.value.show(value, |p: &mut Self| &mut p.value, cx),
                        Then::Copy => take(&value, &this.what(), window, cx),
                    },
                    Err(e) => this.failed = Some(e),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The one way a value reaches the disk: into a file that the user picks.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(value) = self.value.get().cloned() else {
            return;
        };
        let folder = disk::whole_path(&disk::downloads(cx));
        let picked = cx.prompt_for_new_path(&folder, Some(&self.secret));
        cx.spawn_in(window, async move |_, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let work = cx
                .background_executor()
                .spawn(async move { write(&path, value.bytes()) });
            let written = work.await;
            cx.update(|window, cx| match written {
                Ok(()) => notice::done(format!("Saved the value to “{name}”."), window, cx),
                Err(e) => notice::failed(format!("The value could not be saved. {e}"), window, cx),
            })
            .ok();
        })
        .detach();
    }

    /// What can be done to the version itself.
    fn render_changes(&self, version: &Version, cx: &mut Context<Self>) -> Option<AnyElement> {
        let all = [
            (Verb::Enable, "enable-version", "Enable"),
            (Verb::Disable, "disable-version", "Disable"),
            (Verb::Destroy, "destroy-version", "Destroy"),
        ];
        let buttons: Vec<_> = all
            .into_iter()
            .filter(|(verb, ..)| version.allows(*verb))
            .map(|(verb, id, label)| {
                let button = Button::new(id).fitted().outline().label(label);
                let button = button.disabled(self.busy);
                let button = button.when(verb == Verb::Destroy, |b| b.danger());
                button.on_click(cx.listener(move |_, _, _, cx| cx.emit(Asked::Change(verb))))
            })
            .collect();
        let line = cx.theme().border;
        let row = h_flex().gap(space::SM).pt(space::MD).border_t_1().border_color(line);
        (!buttons.is_empty()).then(|| row.children(buttons).into_any_element())
    }

    fn render_value(&self, version: &Version, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if !version.can_reveal() {
            let why = match version.state {
                State::Destroyed => "This version is destroyed, so it has no value any more.",
                _ => "This version is disabled, so its value can't be read.",
            };
            return said("value-off", why.to_string()).into_any_element();
        }
        let failed = self.failed.as_ref().map(|e| {
            let text = format!("The value could not be read. {}", e.explanation());
            Note::new("value-error", Tone::Warning, text)
        });
        let button = |id: &'static str, label: &'static str| Button::new(id).fitted().outline().label(label);
        let asking = self.asking.is_some();
        let copy = button("copy-value", "Copy value")
            .icon(IconName::Copy)
            .disabled(asking)
            .children(keys::shown("cmd-c"))
            .tooltip(cloud_core::platform::on_mac("Copy value (⌘C)", "Copy value (Ctrl+C)"))
            .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx)));
        let hide = button("hide-value", "Hide")
            .tooltip("Hide (R or Esc)")
            .on_click(cx.listener(|this, _, _, cx| {
                this.hide(cx);
            }));
        let body = match self.value.get().map(|v| (v.text(), v.bytes().len())) {
            None => {
                let reveal = button("reveal-value", "Reveal")
                    .loading(asking)
                    .children(keys::shown("r"))
                    .tooltip("Reveal (R)")
                    .on_click(cx.listener(|this, _, window, cx| this.reveal(window, cx)));
                v_flex().child(h_flex().gap(space::SM).child(reveal).child(copy))
            }
            Some((Some(text), _)) => v_flex()
                .gap(space::SM)
                .child(
                    dialog::code("secret-value", text.to_string(), most_of_value(window))
                        .labelled("Secret value, shown"),
                )
                .child(h_flex().gap(space::SM).child(hide).child(copy)),
            Some((None, size)) => {
                let save = button("save-value", "Save to a file")
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
                let what = format!("The value is not text ({}), so it is not shown.", bytes(size as u64));
                v_flex()
                    .gap(space::SM)
                    .child(said("value-binary", what))
                    .child(h_flex().gap(space::SM).child(save).child(hide))
            }
        };
        body.gap(space::SM).children(failed).into_any_element()
    }
}

fn most_of_value(window: &Window) -> Rems {
    let high = window.viewport_size().height / window.rem_size();
    rems((high - AROUND).clamp(6., VALUE.0))
}

/// A line of the panel that a screen reader is told too.
fn said(id: &'static str, text: String) -> impl IntoElement {
    let line = div().id(id).test_support().role(Role::Label);
    line.aria_label(text.clone()).text_body().child(text)
}

/// Puts a value on the clipboard, or says why it can't be.
fn take(value: &Value, what: &str, window: &mut Window, cx: &mut App) {
    match value.text() {
        Some(text) => ui::copy_secret(text.to_string(), what, cx),
        None => notice::warn("This value is not text. Reveal it to save it to a file.", window, cx),
    }
}

/// Writes a file that only its owner can read.
fn write(path: &Path, value: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(value)
}

impl Side for VersionPanel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.hide(cx);
        self.shown = None;
        cx.notify();
    }

    fn back(&mut self, cx: &mut Context<Self>) -> bool {
        self.hide(cx)
    }
}

impl Focusable for VersionPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

/// The moment, and how long ago or ahead it is.
fn moment(t: OffsetDateTime, now: OffsetDateTime) -> String {
    format!("{}, {}", at_time(t, ui::local_offset()), ago(t, now))
}

impl Render for VersionPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let title = self.shown.as_ref().map(|(v, _)| format!("Version {}", v.number));
        let head = Head::new("panel-title", title.unwrap_or_default())
            .icon(IconName::KeyRound)
            .button(
                button(
                    "row-before",
                    IconName::ChevronUp,
                    "The row above",
                    cloud_core::platform::on_mac("⌥↑", "Alt+↑"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(-1)))),
            )
            .button(
                button(
                    "row-after",
                    IconName::ChevronDown,
                    "The row below",
                    cloud_core::platform::on_mac("⌥↓", "Alt+↓"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Close))),
            );
        let body = match &self.shown {
            Some((version, aliases)) => {
                let now = OffsetDateTime::now_utc();
                let mut facts = Facts::default().fact("State", version.state.word().to_string());
                if !aliases.is_empty() {
                    facts = facts.fact("Aliases", aliases.clone());
                }
                if let Some(t) = version.created {
                    facts = facts.fact("Created", moment(t, now));
                }
                if let Some(t) = version.destroy_at {
                    facts = facts.fact("Will be destroyed", moment(t, now));
                }
                if let Some(t) = version.destroyed {
                    facts = facts.fact("Destroyed", moment(t, now));
                }
                let marked = AppState::settings(cx).is_production(&self.project);
                let marked = marked.then(|| {
                    let tag = production(cx);
                    h_flex().id("secret-production").test_support().child(tag)
                });
                let value = self.render_value(version, window, cx);
                let changes = self.render_changes(version, cx);
                v_flex()
                    .id("secret-version-body")
                    .size_full()
                    .overflow_y_scroll()
                    .p(space::MD)
                    .gap(space::MD)
                    .children(marked)
                    .child(facts)
                    .child(value)
                    .children(changes)
                    .into_any_element()
            }
            None => states::empty(
                IconName::MousePointerClick,
                "No version chosen",
                "Choose one in the list.",
                cx,
            )
            .into_any_element(),
        };
        v_flex()
            .id("secret-version-panel")
            .key_context("SecretVersionPanel")
            .test_support()
            .role(Role::Region)
            .aria_label("Version")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}
