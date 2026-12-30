//! The settings of the app: a page in the place of the tool.

use crate::state::AppState;
use crate::theme::{ACCENTS, accent_colour, follow_settings};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, Way, icon_button, segments};
use crate::ui::page::{Page, Section, Setting};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, dialog};
use crate::updates;
use cloud_core::format::plural;
use cloud_core::settings::{Accent, Appearance, DEFAULT_FONT_SIZE, Density, domain};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, SharedString, Subscription, Window, div,
};

use super::about_section;
use super::update_section;

pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.appearance = appearance);
    follow_settings(cx);
}

pub fn set_density(density: Density, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.density = density);
    crate::theme::follow_settings(cx);
}

pub fn set_accent(accent: Accent, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.accent = accent);
    follow_settings(cx);
}

/// `None` is the size at the start.
fn set_size(steps: Option<i32>, cx: &mut App) {
    AppState::edit_settings(cx, |s| match steps {
        Some(n) => s.zoom(n),
        None => s.font_size = DEFAULT_FONT_SIZE,
    });
    follow_settings(cx);
}

pub(super) fn appearance_choice(cx: &App) -> Div {
    let choices = [
        (Appearance::System, "System"),
        (Appearance::Light, "Light"),
        (Appearance::Dark, "Dark"),
    ];
    let chosen = AppState::settings(cx).appearance;
    segments("appearance", choices, chosen, |value, _, cx| set_appearance(*value, cx))
}

pub(super) fn theme_choice(cx: &App) -> Div {
    let dark = cx.theme().mode.is_dark();
    let themes = ACCENTS.map(|(value, label, ..)| (value, Way::marked(label, accent_colour(value, dark, false))));
    let chosen = AppState::settings(cx).accent;
    segments("accent", themes, chosen, |value, _, cx| set_accent(*value, cx))
}

pub struct Settings {
    focus: FocusHandle,
    /// Opened to see about a new version, which is told at the end.
    pub(super) at_updates: bool,
    new_domain: Entity<InputState>,
    /// What is wrong with the domain that was written.
    wrong: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl Settings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_domain = cx.new(|cx| InputState::new(window, cx).placeholder("example.com"));
        Self {
            focus: cx.focus_handle(),
            at_updates: false,
            wrong: None,
            _subscriptions: vec![
                cx.observe_global::<AppState>(|_, cx| cx.notify()),
                cx.observe_global::<updates::Updates>(|_, cx| cx.notify()),
                cx.subscribe_in(&new_domain, window, |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.add_domain(window, cx),
                    InputEvent::Change => {
                        this.wrong = None;
                        cx.notify();
                    }
                    _ => {}
                }),
            ],
            new_domain,
        }
    }

    fn add_domain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match domain(&self.new_domain.read(cx).value()) {
            Ok(name) => {
                let mut all = AppState::own_domains(cx).unwrap_or_default();
                if !all.contains(&name) {
                    all.push(name);
                    AppState::edit_settings(cx, |s| s.domains = Some(all));
                }
                self.new_domain.update(cx, |i, cx| i.set_value("", window, cx));
                self.wrong = None;
            }
            Err(why) => self.wrong = Some(why),
        }
        cx.notify();
    }

    fn access(&self, cx: &Context<Self>) -> Section {
        let all = AppState::own_domains(cx).unwrap_or_default();
        let lines = all.iter().map(|name| {
            let rest: Vec<String> = all.iter().filter(|d| *d != name).cloned().collect();
            let remove = icon_button(
                ui::id(format!("remove-domain-{name}")),
                IconName::X,
                format!("Remove {name}"),
            )
            .on_click(move |_, _, cx| {
                let rest = rest.clone();
                AppState::edit_settings(cx, |s| s.domains = Some(rest));
            });
            h_flex()
                .justify_between()
                .gap(space::SM)
                .child(div().min_w_0().truncate().child(name.clone()))
                .child(remove)
        });
        let none = all.is_empty().then(|| {
            let text = "None, so everybody counts as outside.";
            div().text_color(cx.theme().muted_foreground).child(text)
        });
        let add = Button::new("add-domain")
            .fitted()
            .outline()
            .label("Add")
            .on_click(cx.listener(|this, _, window, cx| this.add_domain(window, cx)));
        let field = Input::new(&self.new_domain)
            .in_form()
            .id("new-domain")
            .fitted()
            .aria_label("A domain of yours");
        let wrong = self.wrong.clone();
        let control = v_flex()
            .w(width::PANEL)
            .gap(space::SM)
            .text_body()
            .children(lines)
            .children(none)
            .child(h_flex().gap(space::SM).child(field).child(add))
            .children(wrong.map(|why| dialog::says("domain-wrong", Tone::Danger, why, cx)));
        Section::new("Access").child(Setting::new(
            "Your domains",
            "IAM marks people, groups and domains that are not from here as outside. It starts with the domain of your login.",
            control,
        ))
    }

    fn look(&self, cx: &App) -> Section {
        let s = AppState::settings(cx);
        let (appearance, themes) = (appearance_choice(cx), theme_choice(cx));
        let densities = [
            (Density::Standard, "Standard"),
            (Density::Comfortable, "Comfortable"),
            (Density::Spacious, "Spacious"),
        ];
        let density = segments("density", densities, s.density, |value, _, cx| set_density(*value, cx));
        let step = |id: &'static str, label: SharedString, steps: Option<i32>| {
            let button = Button::new(id).fitted().outline().label(label);
            button.on_click(move |_: &ClickEvent, _, cx| set_size(steps, cx))
        };
        let percent = format!("{:.0}%", s.font_size / DEFAULT_FONT_SIZE * 100.);
        let size = h_flex()
            .gap(space::SM)
            .child(step("smaller", "Smaller".into(), Some(-1)))
            .child(step("size-reset", percent.into(), None))
            .child(step("larger", "Larger".into(), Some(1)));
        let hours = segments(
            "hours",
            [(false, "24 hour"), (true, "12 hour")],
            s.twelve_hours,
            |on, _, cx| {
                let on = *on;
                AppState::edit_settings(cx, |s| s.twelve_hours = on);
            },
        );
        Section::new("Look")
            .child(Setting::new(
                "Appearance",
                "System follows the setting of your Mac.",
                appearance,
            ))
            .child(Setting::new(
                "Theme",
                "Red and amber are kept for danger and warnings.",
                themes,
            ))
            .child(Setting::new("Size", "Everything grows and shrinks together.", size))
            .child(Setting::new(
                "Density",
                "The room around rows and fields. The text keeps its size.",
                density,
            ))
            .child(Setting::new(
                "Time",
                "How the time of day is written. Copies and exports are not changed.",
                hours,
            ))
    }

    fn queries(&self, cx: &App) -> Section {
        let s = AppState::settings(cx);
        let kept: usize = s.history.values().map(Vec::len).sum();
        let keep = Switch::new("keep-history")
            .accessibility_label("Keep query history")
            .checked(s.keep_history)
            .on_change(|next, _, cx| {
                let next = *next;
                AppState::edit_settings(cx, |s| s.keep_history = next);
            });
        Section::new("Queries")
            .child(Setting::new(
                "Keep query history",
                cloud_core::platform::on_mac(
                    "The text of your queries stays on this Mac. Results are never saved.",
                    "The text of your queries stays on this computer. Results are never saved.",
                ),
                keep,
            ))
            .when(kept > 0, |section| {
                let clear = Button::new("clear-history")
                    .fitted()
                    .outline()
                    .label(format!("Clear {}", plural(kept as i64, "query", "queries")))
                    .on_click(|_, _, cx| AppState::edit_settings(cx, |s| s.history.clear()));
                section.child(Setting::new("Clear query history", "Saved queries stay.", clear))
            })
    }
}

impl Focusable for Settings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let folder = AppState::data_dir(cx).display().to_string();
        div().size_full().child(
            Page::new("settings", "Settings")
                .closes(&self.focus)
                .from_the_end(self.at_updates)
                .child(self.look(cx))
                .child(self.queries(cx))
                .child(self.access(cx))
                .child(update_section::section(cx))
                .child(about_section::section(cx))
                .child(
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Settings are kept in {folder}")),
                ),
        )
    }
}
