use super::actions::*;
use super::components::Components;
use super::copies::{self, Copies};
use super::guide::{self, Guide};
use super::learn::Learn;
use super::palette::Palette;
use super::settings_view::Settings;
use super::state::{Screen, ShellState};
use super::switcher::Switcher;
use super::whats_new;
use super::{questions, setup, shortcuts};
use crate::demo;
use crate::report;
use crate::state::AppState;
use crate::tools::{TOOLS, Tool};
use crate::ui::cards;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::note::Note;
use crate::ui::prompt::Confirm;
use crate::ui::tokens::height;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, notice, states};
use crate::updates;
use cloud_core::copies::Origin;
use cloud_core::explain::Card;
use cloud_core::learn::Lesson;
use cloud_core::{CloudError, ErrorKind, console};
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, Role, Subscription, Task, TestSupportExt as _, Window, div,
};
use std::any::TypeId;
use std::collections::HashMap;
use std::rc::Rc;

/// Settings and the like: they belong to the app, not to a tool.
struct OwnPage {
    name: &'static str,
    view: AnyView,
    focus: FocusHandle,
}

pub struct Shell {
    pub(super) state: ShellState,
    pub(super) focus: FocusHandle,
    /// Around the tool.
    work_area: FocusHandle,
    /// The last key moved the keyboard on (false) or back (true).
    tabbed: Option<bool>,
    /// A key that came from outside the tool goes to it once, also when the tool has no place for it.
    passing_on: bool,
    /// Every tool that was opened, by project and tool. Kept, so nothing is lost by switching.
    pub(super) tools: HashMap<(String, usize), Rc<dyn Tool>>,
    login: Option<Task<()>>,
    listing: Option<Task<()>>,
    switcher: Option<Entity<Switcher>>,
    /// A page of the app itself, in the place of the tool until it is closed.
    page: Option<OwnPage>,
    /// Around the tools at the left.
    pub(super) rail: FocusHandle,
    /// The pointer is over it.
    pub(super) rail_open: bool,
    /// The step of the welcome, while it is on screen.
    pub(super) welcome: Option<usize>,
    messages: Entity<notice::Messages>,
    _subscriptions: Vec<Subscription>,
}

#[derive(Clone, Copy)]
pub(super) enum Leaving {
    Quit,
    /// Into the version that was just installed.
    Restart,
    /// The app starts again, with sample data or with the user's own account.
    Sample(bool),
}

impl Leaving {
    fn go(self, cx: &mut App) {
        match self {
            Self::Quit => cx.quit(),
            Self::Restart => updates::restart(cx),
            Self::Sample(sample) => demo::switch(sample, cx),
        }
    }
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ids: Vec<_> = TOOLS.iter().map(|t| t.id).collect();
        let state = ShellState::new(AppState::settings(cx), &ids);
        let subscriptions = vec![
            cx.observe_global_in::<AppState>(window, |_, _, cx| cx.notify()),
            cx.observe_global_in::<updates::Updates>(window, |_, _, cx| cx.notify()),
            // What the keyboard was on is gone, such as a button that did its work.
            cx.observe_keystrokes(|this, e, window, cx| {
                let key = &e.keystroke;
                let command = key.modifiers.secondary(cx) || (key.modifiers.control && key.key == "tab");
                if command
                    && this.welcome.is_none()
                    && !this.passing_on
                    && e.action.is_none()
                    && this.outside_the_tool(window, cx)
                {
                    // The shortcuts of the tool work from the title bar as well.
                    let key = key.clone();
                    cx.defer_in(window, move |this, window, cx| {
                        this.focus_tool(window, cx);
                        let shell = cx.weak_entity();
                        window.defer(cx, move |window, cx| {
                            shell.update(cx, |this, _| this.passing_on = true).ok();
                            window.dispatch_keystroke(key, cx);
                            shell.update(cx, |this, _| this.passing_on = false).ok();
                        });
                    });
                }
                this.tabbed = (key.key == "tab" && !key.modifiers.control).then_some(key.modifiers.shift);
            }),
            cx.on_focus_lost(window, |_, window, cx| {
                let lost = window.focused(cx);
                cx.defer_in(window, move |this, window, cx| {
                    // Unless somebody gave the keyboard a new place meanwhile.
                    if this.welcome.is_none() && (window.focused(cx) != lost || window.has_active_dialog(cx)) {
                        return;
                    }
                    match this.tabbed.take() {
                        // The kit has a stop that shows nothing: go on to the next.
                        Some(true) => window.focus_prev(cx),
                        Some(false) => window.focus_next(cx),
                        None if this.welcome.is_some() => this.focus.focus(window, cx),
                        None => this.focus_tool(window, cx),
                    }
                });
            }),
            cx.observe_window_appearance(window, |_, _, cx| crate::theme::follow_settings(cx)),
            cx.observe_window_bounds(window, |_, window, cx| {
                let b = window.window_bounds().get_bounds();
                AppState::edit_settings(cx, |s| {
                    s.window = Some(cloud_core::settings::WindowPlace {
                        x: b.origin.x.into(),
                        y: b.origin.y.into(),
                        width: b.size.width.into(),
                        height: b.size.height.into(),
                    })
                });
            }),
        ];
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let waits = |s: &Self, cx: &App| {
                let mut all = s.tools.values();
                all.any(|t| !t.unsaved(cx).is_empty() || !t.running(cx).is_empty())
            };
            if !shell.read_with(cx, |s, cx| waits(s, cx)).unwrap_or(false) {
                shell
                    .update(cx, |s, cx| s.tools.values().for_each(|t| t.conceal(cx)))
                    .ok();
                return true;
            }
            shell.update(cx, |s, cx| s.quit(window, cx)).ok();
            false
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut this = Self {
            state,
            focus,
            work_area: cx.focus_handle(),
            tabbed: None,
            passing_on: false,
            tools: HashMap::new(),
            login: None,
            listing: None,
            switcher: None,
            page: None,
            rail: cx.focus_handle(),
            rail_open: false,
            welcome: super::welcome::due(AppState::settings(cx), cx).then_some(0),
            messages: notice::Messages::install(cx),
            _subscriptions: subscriptions,
        };
        Self::listen_everywhere(window, cx);
        Self::keep_what_the_keyboard_copies(cx);
        cards::listen(cx);
        let shell = cx.weak_entity();
        AppState::set_whereabouts(
            move |cx| shell.upgrade().map(|s| s.read(cx).origin(cx)).unwrap_or_default(),
            cx,
        );
        this.check_login(window, cx);
        this.say_what_happened(window, cx);
        if let Some(aside) = AppState::take_damaged_settings(cx) {
            // The window's layers exist only after this view does.
            cx.defer_in(window, move |_, window, cx| {
                let text = format!(
                    "Your settings could not be read, so the app starts fresh. The old file is kept as {}.",
                    aside.display()
                );
                notice::important(text, window, cx);
            });
        }
        if let Some(aside) = AppState::take_damaged_copies(cx) {
            cx.defer_in(window, move |_, window, cx| {
                let text = format!(
                    "Some of your saved copies could not be read. The whole old file is kept as {}.",
                    aside.display()
                );
                notice::important(text, window, cx);
            });
        }
        this
    }

    /// Layers sit beside the shell, not inside it. Commands that also work while one is open
    /// are therefore heard by the app.
    fn listen_everywhere(window: &Window, cx: &mut Context<Self>) {
        fn on<A: gpui_kit::Action + 'static>(
            window: &Window,
            cx: &mut Context<Shell>,
            run: fn(&mut Shell, &mut Window, &mut Context<Shell>),
        ) {
            let (handle, shell) = (window.window_handle(), cx.weak_entity());
            let app: &mut App = cx;
            app.on_action(move |_: &A, cx| {
                let shell = shell.clone();
                // The window is still busy with the key press.
                cx.defer(move |cx| {
                    handle
                        .update(cx, |_, window, cx| {
                            shell.update(cx, |s, cx| {
                                // Behind the welcome only quitting makes sense.
                                // The size of the text is wanted there as well.
                                let allowed = [
                                    TypeId::of::<Quit>(),
                                    TypeId::of::<ZoomIn>(),
                                    TypeId::of::<ZoomOut>(),
                                    TypeId::of::<ZoomReset>(),
                                ];
                                if s.welcome.is_none() || allowed.contains(&TypeId::of::<A>()) {
                                    run(s, window, cx)
                                }
                            })
                        })
                        .ok();
                });
            });
        }
        on::<OpenPalette>(window, cx, Self::open_palette);
        on::<SwitchProject>(window, cx, Self::open_switcher);
        on::<OpenSettings>(window, cx, Self::open_settings);
        on::<OpenCopies>(window, cx, Self::open_copies);
        on::<CheckForUpdates>(window, cx, |s, window, cx| {
            s.settings_at(true, window, cx);
            updates::check(cx);
        });
        on::<ShowWhatsNew>(window, cx, |_, window, cx| whats_new::open(window, cx));
        on::<ReportProblem>(window, cx, |_, window, cx| {
            // What is shared is read before the browser opens.
            let text = report::text(AppState::data_dir(cx));
            let ask = Confirm::new("Report a problem", "Open on GitHub")
                .text("Your browser opens with this text, for you to finish and send. Anyone can read it once it is sent.")
                .read(text.clone());
            ask.ask(move |_, cx| cx.open_url(&report::issue(&text)), window, cx);
        });
        on::<TrySampleData>(window, cx, |s, window, cx| s.try_sample_data(window, cx));
        on::<LeaveSampleData>(window, cx, |s, window, cx| s.leave(Leaving::Sample(false), window, cx));
        on::<RestartToUpdate>(window, cx, |s, window, cx| s.leave(Leaving::Restart, window, cx));
        on::<OpenGuide>(window, cx, Self::open_guide);
        on::<OpenLearn>(window, cx, Self::open_learn);
        on::<WhatIsThis>(window, cx, |_, window, cx| cards::ask(!cards::asking(cx), window, cx));
        on::<notice::GoToMessages>(window, cx, |s, window, cx| {
            s.messages.update(cx, |m, cx| m.toggle(window, cx))
        });
        on::<ShowShortcuts>(window, cx, |s, window, cx| shortcuts::open(s.state.tool, window, cx));
        on::<Quit>(window, cx, Self::quit);
        on::<ZoomIn>(window, cx, |s, _, cx| s.zoom(Some(1), cx));
        on::<ZoomOut>(window, cx, |s, _, cx| s.zoom(Some(-1), cx));
        on::<ZoomReset>(window, cx, |s, _, cx| s.zoom(None, cx));
    }

    pub fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(Leaving::Quit, window, cx);
    }

    /// Says what is new, and restarts only when told to.
    pub(super) fn offer_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let updates::State::Ready(found) = updates::state(cx).clone() else {
            return;
        };
        let mut ask = Confirm::new(format!("Restart to use {}?", found.version), "Restart now")
            .cancel("Later")
            .text("It is downloaded and installed. Otherwise it starts the next time you open the app.")
            .start_on_action();
        if !found.notes.trim().is_empty() {
            ask = ask.fact("What is new", found.notes.trim().to_string());
        }
        let shell = cx.entity();
        ask.ask(
            move |window, cx| shell.update(cx, |s, cx| s.leave(Leaving::Restart, window, cx)),
            window,
            cx,
        );
    }

    /// Asks first when something is not saved, in whichever project it is.
    pub(super) fn leave(&mut self, how: Leaving, window: &mut Window, cx: &mut Context<Self>) {
        let unsaved: Vec<String> = self.tools.values().flat_map(|t| t.unsaved(cx)).collect();
        let mut running: Vec<String> = self.tools.values().flat_map(|t| t.running(cx)).collect();
        // A restart for an update only happens once it is here. Starting again for other data does not wait.
        if let (Leaving::Sample(_), updates::State::Downloading(found, _)) = (how, updates::state(cx)) {
            running.push(format!("Download of version {}", found.version));
        }
        let word = match how {
            Leaving::Quit => "quit",
            Leaving::Restart | Leaving::Sample(_) => "restart",
        };
        let action = match (unsaved.is_empty(), running.is_empty()) {
            (true, true) => {
                how.go(cx);
                return;
            }
            (true, false) => format!("Stop and {word}"),
            (false, true) => format!("Roll back and {word}"),
            (false, false) => format!("Roll back, stop and {word}"),
        };
        let mut ask = Confirm::new(format!("{action}?"), action)
            .cancel("Keep it open")
            .danger();
        if !unsaved.is_empty() {
            ask = ask.fact("Not saved", unsaved.join("\n")).text(match how {
                Leaving::Quit => "Quitting undoes the changes that are not saved.",
                Leaving::Restart | Leaving::Sample(_) => "Restarting undoes the changes that are not saved.",
            });
        }
        if !running.is_empty() {
            ask = ask
                .fact("Running", running.join("\n"))
                .text("What is done already stays done. The rest is left as it is.");
        }
        let shell = cx.entity();
        ask.ask(
            move |_, cx| {
                shell.update(cx, |s, cx| s.tools.values().for_each(|t| t.abandon(cx)));
                // Lets the servers hear of it. They end it by themselves otherwise.
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(400))
                        .await;
                    cx.update(|cx| how.go(cx));
                })
                .detach();
            },
            window,
            cx,
        );
    }

    /// Changes that wait for a commit in a tool or project that is not on screen.
    pub(super) fn unsaved_elsewhere(&self, cx: &App) -> Option<(String, usize)> {
        let here = self.current_key();
        let mut keys: Vec<_> = self
            .tools
            .iter()
            .filter(|(key, tool)| Some(*key) != here.as_ref() && !tool.unsaved(cx).is_empty())
            .map(|(key, _)| key.clone())
            .collect();
        keys.sort();
        keys.into_iter().next()
    }

    pub(super) fn go_to(&mut self, (project, tool): (String, usize), window: &mut Window, cx: &mut Context<Self>) {
        self.state.tool = tool;
        AppState::edit_settings(cx, |s| s.last_tool = Some(TOOLS[tool].id.to_string()));
        self.open_project(&project, window, cx);
    }

    pub fn state(&self) -> &ShellState {
        &self.state
    }

    /// The project whose state is on screen. None on the pages before that.
    pub(super) fn open_project_id(&self) -> Option<String> {
        self.state.project.clone().filter(|_| self.screen() == Screen::Tool)
    }

    /// Every tool that is not on screen drops what must not stay unseen.
    fn conceal_unseen(&self, cx: &mut App) {
        let on_tool = self.page.is_none() && self.screen() == Screen::Tool;
        let seen = self.current_key().filter(|_| on_tool);
        let unseen = self.tools.iter().filter(|(key, _)| Some(*key) != seen.as_ref());
        unseen.for_each(|(_, tool)| tool.conceal(cx));
    }

    fn current_key(&self) -> Option<(String, usize)> {
        Some((self.state.project.clone()?, self.state.tool))
    }

    pub(super) fn current(&self) -> Option<&dyn Tool> {
        self.tools.get(&self.current_key()?).map(Rc::as_ref)
    }

    pub(super) fn screen(&self) -> Screen {
        self.state.screen(self.current().is_some())
    }

    // Login

    pub fn check_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ticket = self.state.begin_login();
        let cloud = AppState::cloud(cx);
        let auth = cloud.auth.clone();
        self.wait_for_login(
            ticket,
            cloud.runtime.run(async move { auth.account().await }),
            window,
            cx,
        );
    }

    pub fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ticket = self.state.begin_login();
        self.state.signing_in = true;
        let cloud = AppState::cloud(cx);
        let auth = cloud.auth.clone();
        self.wait_for_login(
            ticket,
            cloud.runtime.run(async move { auth.sign_in().await }),
            window,
            cx,
        );
    }

    fn wait_for_login(
        &mut self,
        ticket: cloud_core::Ticket,
        call: cloud_gcp::Call<cloud_gcp::Account>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.login = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                if !this.state.finish_login(ticket, result.clone()) {
                    return;
                }
                AppState::report(cx, &result);
                let account = this.state.account.value().map(|a| a.email.clone());
                AppState::set_account(account, cx);
                if result.is_ok() {
                    this.load_projects(cx);
                    // Whatever failed while the login was gone gets another chance.
                    match this.current() {
                        Some(tool) => tool.refresh(window, cx),
                        None => this.open_tool(window, cx),
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        self.login = None;
        self.state.cancel_sign_in();
        cx.notify();
    }

    // Projects

    pub fn load_projects(&mut self, cx: &mut Context<Self>) {
        let ticket = self.state.begin_projects();
        let cloud = AppState::cloud(cx);
        let api = cloud.projects.clone();
        let call = cloud.runtime.run(async move { api.list().await });
        self.listing = Some(cx.spawn(async move |this, cx| {
            let result = call.await;
            this.update(cx, |this, cx| {
                AppState::report(cx, &result);
                // Only what was read just now says which projects this account can open.
                if this.state.finish_projects(ticket, result.clone())
                    && let Ok(all) = &result
                {
                    AppState::set_projects(all, cx);
                }
                this.remember_names(cx);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn remember_names(&self, cx: &mut App) {
        let Some(all) = self.state.projects.value() else {
            return;
        };
        if AppState::settings(cx).clone().remember_names(all) {
            AppState::edit_settings(cx, |s| {
                s.remember_names(all);
            });
        }
    }

    pub fn open_project(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.page = None;
        self.state.project = Some(project.to_string());
        // A typed id may have a mistake in it. It is remembered once something was read from it.
        let settings = AppState::settings(cx);
        let listed = self
            .state
            .projects
            .value()
            .is_some_and(|all| all.iter().any(|p| p.id == project));
        if listed || settings.name_of(project).is_some() || settings.recents.iter().any(|p| p == project) {
            AppState::edit_settings(cx, |s| s.visit(project));
        }
        self.remember_names(cx);
        self.open_tool(window, cx);
        self.focus_tool(window, cx);
        cx.notify();
    }

    fn remember_visit(&self, cx: &mut Context<Self>) {
        if let Some(project) = self.open_project_id()
            && AppState::settings(cx).recents.first() != Some(&project)
            && self.current().is_some_and(|t| t.has_data(cx))
        {
            cx.defer(move |cx| AppState::edit_settings(cx, |s| s.visit(&project)));
        }
    }

    pub(super) fn select_tool(&mut self, tool: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Opening a tool would take the place of the page about the login.
        if tool >= TOOLS.len() || !matches!(self.screen(), Screen::Tool | Screen::ChooseProject) {
            return;
        }
        self.page = None;
        self.state.tool = tool;
        AppState::edit_settings(cx, |s| s.last_tool = Some(TOOLS[tool].id.to_string()));
        self.open_tool(window, cx);
        self.focus_tool(window, cx);
        cx.notify();
    }

    /// Creates the current tool for the current project the first time it is needed.
    fn open_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a tool holds messages above goes with it.
        crate::ui::notice::lift(gpui_kit::Pixels::ZERO, cx);
        if let Some(key) = self.current_key() {
            self.open_one(key, window, cx);
        }
    }

    fn open_one(&mut self, key: (String, usize), window: &mut Window, cx: &mut Context<Self>) {
        let (project, tool) = key.clone();
        let open = || (TOOLS[tool].open)(&project, window, cx).into();
        self.tools.entry(key).or_insert_with(open);
    }

    /// The keyboard is in the title bar or the tool rail.
    fn outside_the_tool(&self, window: &mut Window, cx: &mut App) -> bool {
        self.screen() == Screen::Tool && !self.work_area.contains_focused(window, cx) && !window.has_active_dialog(cx)
    }

    /// What is on screen now: the origin of a copy that is made here.
    fn origin(&self, cx: &App) -> Origin {
        let on_tool = self.page.is_none() && self.screen() == Screen::Tool;
        let tool = self.current().filter(|_| on_tool);
        Origin {
            tool: tool.map_or_else(String::new, |_| TOOLS[self.state.tool].id.to_string()),
            project: self.state.project.clone().unwrap_or_default(),
            of: tool
                .and_then(|t| t.path(cx).pop())
                .map_or_else(String::new, |part| part.name.to_string()),
            what: String::new(),
            place: tool.and_then(|t| t.place(cx)).unwrap_or_default(),
        }
    }

    pub(super) fn open_components(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = cx.new(|cx| Components::new(window, cx));
        self.show_page("components", page, window, cx);
    }

    /// Text that was selected and copied with the keyboard, in an editor or a field, is kept like
    /// any other copy.
    fn keep_what_the_keyboard_copies(cx: &mut Context<Self>) {
        let held = |cx: &App| cx.read_from_clipboard().and_then(|c| c.text());
        cx.intercept_keystrokes(move |event, _, cx| {
            let key = &event.keystroke;
            if !(key.modifiers.secondary(cx) && key.key == "c") {
                return;
            }
            // Only what this key press puts there: the clipboard may hold another app's text.
            let before = held(cx);
            // Twice, so that a control that copies for itself has recorded it under its own name.
            cx.defer(move |cx| {
                cx.defer(move |cx| {
                    let new = held(cx).filter(|t| before.as_ref() != Some(t));
                    let known = |t: &String| AppState::copies(cx).all().first().is_some_and(|c| c.text == *t);
                    if let Some(text) = new.filter(|t| !known(t)) {
                        let from = AppState::whereabouts(cx);
                        let what = "Selected text".into();
                        AppState::keep_copy(&text, Origin { what, ..from }, cx);
                    }
                });
            });
        })
        .detach();
    }

    fn open_copies(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shell = cx.weak_entity();
        let go: copies::Go = Rc::new(move |from, window, cx| {
            shell.update(cx, |s, cx| s.go_to_source(from, window, cx)).ok();
        });
        let page = cx.new(|cx| Copies::new(go, window, cx));
        self.show_page("copies", page, window, cx);
    }

    /// To the project and the tool that a copy was made in.
    fn go_to_source(&mut self, from: &Origin, window: &mut Window, cx: &mut Context<Self>) {
        if !from.project.is_empty() && self.state.project.as_ref() != Some(&from.project) {
            self.open_project(&from.project, window, cx);
        }
        self.visit(&from.tool, &from.place, window, cx);
    }

    fn visit(&mut self, tool: &str, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tool) = TOOLS.iter().position(|t| t.id == tool) {
            self.select_tool(tool, window, cx);
            if !place.is_empty()
                && let Some(tool) = self.current()
            {
                tool.return_to(place, window, cx);
            }
        }
    }

    /// What happened since the app last ran: it broke, or it was updated.
    fn say_what_happened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let version = env!("CARGO_PKG_VERSION");
        let last = AppState::settings(cx).last_version.clone();
        if last != version {
            AppState::edit_settings(cx, |s| s.last_version = version.into());
        }
        // Somebody who is being welcomed has nothing to catch up on.
        if self.welcome.is_some() {
            return;
        }
        let crashed = report::new_crash(AppState::data_dir(cx)).is_some();
        let updated = !last.is_empty() && last != version;
        // The window's layers exist only after this view does.
        cx.defer_in(window, move |_, window, cx| {
            if updated {
                whats_new::open(window, cx);
            }
            if crashed {
                notice::offer(
                    "crash".into(),
                    (Tone::Warning, "Something went wrong last time".into()),
                    ("Report a problem", |window: &mut Window, cx: &mut App| {
                        window.dispatch_action(Box::new(ReportProblem), cx)
                    }),
                    window,
                    cx,
                );
            }
        });
    }

    fn open_guide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shell = cx.weak_entity();
        let show: guide::Show = Rc::new(move |card, window, cx| {
            shell.update(cx, |s, cx| s.show_me(card, window, cx)).ok();
        });
        let page = cx.new(|cx| Guide::new(show, window, cx));
        self.show_page("guide", page, window, cx);
    }

    pub(super) fn open_learn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = cx.new(Learn::new);
        self.show_page("learn", page, window, cx);
    }

    /// Learn, on a course, and in one of its lessons when search names it.
    pub(super) fn open_learn_at(
        &mut self,
        course: usize,
        lesson: Option<&'static Lesson>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = cx.new(Learn::new);
        self.show_page("learn", page.clone(), window, cx);
        page.update(cx, |p, cx| p.show(course, lesson, window, cx));
    }

    /// To where the card is about, with its tab shown.
    fn show_me(&mut self, card: &'static Card, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tool) = TOOLS.iter().position(|t| t.id == card.tool) {
            self.select_tool(tool, window, cx);
        }
        cards::show_me(card, cx);
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_at(false, window, cx);
    }

    fn settings_at(&mut self, updates: bool, window: &mut Window, cx: &mut Context<Self>) {
        // It has been seen, and would lie on top of the page. A report still includes the crash.
        notice::settled("crash".into(), window, cx);
        let page = cx.new(|cx| Settings::new(window, cx));
        page.update(cx, |page, _| page.at_updates = updates);
        self.show_page("settings", page, window, cx);
    }

    /// Takes the place of the tool, and of the palette, but never of a question.
    fn show_page<P: Render + Focusable>(
        &mut self,
        name: &'static str,
        page: Entity<P>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !crate::state::leave_layer(window, cx) {
            return;
        }
        let focus = page.focus_handle(cx);
        focus.focus(window, cx);
        self.page = Some(OwnPage {
            name,
            view: page.into(),
            focus,
        });
        cx.notify();
    }

    pub(super) fn page_name(&self) -> Option<&'static str> {
        self.page.as_ref().map(|p| p.name)
    }

    /// Back to where one was.
    fn close_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page.take().is_some() {
            self.focus_tool(window, cx);
            cx.notify();
        }
    }

    fn focus_tool(&self, window: &mut Window, cx: &mut App) {
        if let Some(page) = &self.page {
            return page.focus.focus(window, cx);
        }
        match self.current() {
            Some(tool) => tool.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
    }

    // Commands

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.screen() {
            Screen::Tool => {
                if let Some(tool) = self.current() {
                    tool.refresh(window, cx);
                }
            }
            Screen::ChooseProject => self.load_projects(cx),
            _ => self.check_login(window, cx),
        }
    }

    /// To where the open tool starts, or to the choice of a project when none is open.
    pub(super) fn open_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = None;
        match self.current().filter(|_| self.screen() == Screen::Tool) {
            Some(tool) => tool.home(window, cx),
            None => self.open_switcher(window, cx),
        }
        cx.notify();
    }

    pub(super) fn open_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_project(None, window, cx);
    }

    /// After a choice, the keyboard goes back to where it is told, or else into the tool.
    pub(super) fn switch_project(&mut self, back: Option<FocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen(), Screen::Tool | Screen::ChooseProject) {
            return;
        }
        let (shell, current) = (cx.entity(), self.state.project.clone());
        let switcher = cx.new(|cx| Switcher::new(shell, current, true, window, cx).back_to(back));
        Switcher::open(switcher, window, cx);
    }

    /// Everything of every tool can be found, also of one that was not looked at yet.
    /// Says whether there is a project to do it for.
    pub(super) fn open_every_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(project) = self.open_project_id() else {
            return false;
        };
        for i in 0..TOOLS.len() {
            self.open_one((project.clone(), i), window, cx);
        }
        true
    }

    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shell = cx.entity();
        // The palette asks the tools of the shell, which is in use until this returns.
        window.defer(cx, move |window, cx| {
            let palette = cx.new(|cx| Palette::new(shell, window, cx));
            Palette::open(palette, window, cx);
        });
    }

    pub(super) fn toggle_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_id() else {
            return;
        };
        if AppState::can_edit(cx, &project) {
            AppState::set_editing(cx, &project, false);
            self.ask_about_running(&project, window, cx);
        } else if !window.has_active_dialog(cx) {
            let name = self
                .state
                .project_name(AppState::settings(cx))
                .unwrap_or_default()
                .to_string();
            questions::switch_editing_on(project, name, window, cx);
        }
    }

    /// Editing went off. Work that began before it goes on by itself, so this asks what becomes of it.
    fn ask_about_running(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tools = || self.tools.iter().filter(|(key, _)| key.0 == project).map(|(_, t)| t);
        let running: Vec<String> = tools().flat_map(|t| t.changing(cx)).collect();
        if running.is_empty() || window.has_active_dialog(cx) {
            return;
        }
        tools().for_each(|t| t.hold_changing(true, cx));
        let (shell, project) = (cx.weak_entity(), project.to_string());
        let (go_on, of) = (shell.clone(), project.clone());
        let says = format!("{project} is read-only now. What began before that waits for your answer.");
        let stop = move |window: &mut Window, cx: &mut App| {
            let stopped = shell.update(cx, |this, cx| {
                let tools = this.tools.iter().filter(|(key, _)| key.0 == project);
                tools.filter(|(_, t)| t.stop_changing(cx)).count()
            });
            if stopped.is_ok_and(|n| n == 0) {
                crate::ui::notice::warn("It was done already, so nothing was stopped", window, cx);
            }
        };
        let question = Confirm::new("Stop what is still running?", "Stop it")
            .start_on_action()
            .dismissed(stop.clone())
            .or("Let it finish", move |_, cx| {
                go_on
                    .update(cx, |this, cx| {
                        let tools = this.tools.iter().filter(|(key, _)| key.0 == of);
                        tools.for_each(|(_, t)| t.hold_changing(false, cx));
                    })
                    .ok();
            })
            .text(says);
        question
            .fact("Running", running.join("\n"))
            .text("What is done already stays done. The rest is left as it is.")
            .ask(stop, window, cx);
    }

    fn toggle_production(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_id() else {
            return;
        };
        if !AppState::settings(cx).is_production(&project) {
            questions::mark_as_production(&project, cx);
            self.ask_about_running(&project, window, cx);
        } else if !window.has_active_dialog(cx) {
            let (shell, of) = (cx.weak_entity(), project.clone());
            let then = move |window: &mut Window, cx: &mut App| {
                shell
                    .update(cx, |this, cx| this.ask_about_running(&of, window, cx))
                    .ok();
            };
            questions::remove_production_mark(project, then, window, cx);
        }
    }

    fn zoom(&mut self, steps: Option<i32>, cx: &mut Context<Self>) {
        AppState::edit_settings(cx, |s| match steps {
            Some(n) => s.zoom(n),
            None => s.font_size = cloud_core::settings::DEFAULT_FONT_SIZE,
        });
        crate::theme::follow_settings(cx);
    }

    fn open_in_console(&mut self, cx: &mut Context<Self>) {
        let url = match (self.current(), &self.state.project) {
            (Some(tool), _) => tool.console_url(cx),
            (None, Some(p)) => console::project_home(p),
            _ => return,
        };
        cx.open_url(&url);
    }

    // Drawing

    /// Shown above a tool that still has its data when the login or the connection is gone.
    fn render_trouble(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // Without data, the tool's own page tells the same.
        if !self.current().is_some_and(|t| t.has_data(cx)) {
            return None;
        }
        let error: CloudError = AppState::trouble(cx)?.clone();
        let retry = ui::handler(cx, |this: &mut Self, window, cx| {
            this.check_login(window, cx);
        });
        let button = match self.state.signing_in {
            true => Some(
                Button::new("trouble-cancel")
                    .fitted()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_sign_in(cx))),
            ),
            false => states::remedy_button("trouble-action", &error, &retry),
        };
        let note = match self.state.signing_in {
            true => Note::new("trouble", Tone::Warning, "Finish signing in in your browser.")
                .title("Waiting for your browser"),
            false => Note::new("trouble", Tone::Warning, error.explanation()).title(error.title()),
        };
        let note = note.role(Role::Alert).strip();
        Some(match button {
            Some(button) => note.button(button),
            None => note,
        })
    }

    fn render_work_area(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let screen = self.screen();
        if screen != Screen::ChooseProject {
            self.switcher = None;
        }
        if let Some(page) = &self.page {
            return page.view.clone().into_any_element();
        }
        let login_error = AppState::trouble(cx).filter(|e| e.is_login()).cloned();
        match screen {
            Screen::Checking => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(space::MD)
                .child(gpui_kit::component::spinner::Spinner::new())
                .child(
                    div()
                        .id("checking")
                        .test_support()
                        .role(Role::Status)
                        .aria_label("Checking your Google Cloud login")
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child("Checking your Google Cloud login"),
                )
                .when(
                    states::takes_long(format!("checking-{}", self.state.attempt()), window, cx),
                    |col| {
                        let text = "gcloud is slow to answer. It may be waiting for the network.";
                        col.child(
                            div()
                                .id("slow-check")
                                .test_support()
                                .role(Role::Status)
                                .aria_label(text)
                                .text_body()
                                .text_color(cx.theme().muted_foreground)
                                .child(text),
                        )
                        .child(
                            Button::new("check-again")
                                .fitted()
                                .outline()
                                .label("Check again")
                                .on_click(cx.listener(|this, _, window, cx| this.check_login(window, cx))),
                        )
                    },
                )
                .into_any_element(),
            Screen::Setup(error) => setup::render(&error, self.state.signing_in, cx).into_any_element(),
            Screen::ChooseProject => {
                let shell = cx.entity();
                let switcher = self
                    .switcher
                    .get_or_insert_with(|| cx.new(|cx| Switcher::new(shell, None, false, window, cx)))
                    .clone();
                v_flex()
                    .size_full()
                    .items_center()
                    .pt(space::XXL)
                    .gap(space::LG)
                    .child(div().text_title().child("Choose a project"))
                    .child(div().w_full().max_w(width::LAYER).child(switcher))
                    .into_any_element()
            }
            Screen::Tool => match self.current() {
                // There is one login, so every project tells the same about it.
                Some(tool) if !tool.has_data(cx) && (self.state.signing_in || login_error.is_some()) => {
                    let error = login_error.unwrap_or_else(|| CloudError::new(ErrorKind::SessionExpired, ""));
                    setup::render(&error, self.state.signing_in, cx).into_any_element()
                }
                Some(tool) => div().size_full().child(tool.view()).into_any_element(),
                None => div().into_any_element(),
            },
        }
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Shortcuts travel from the focused element. When it disappeared, start from the shell again.
        // The shell itself has nothing to type into: once there is a tool, that gets the keyboard. A tool
        // that opens while a layer is open must not take the keyboard away from it.
        let nowhere = window.focused(cx).is_none();
        let something = self.page.is_some() || self.current().is_some();
        if (nowhere || self.focus.is_focused(window)) && !window.has_active_dialog(cx) && something {
            self.focus_tool(window, cx);
        } else if nowhere {
            self.focus.focus(window, cx);
        }
        if let Some(step) = self.welcome {
            return self.render_welcome(step, cx);
        }
        self.conceal_unseen(cx);
        self.remember_visit(cx);
        let work_area = self.render_work_area(window, cx);
        v_flex()
            .id("shell")
            .key_context("Shell")
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &Refresh, window, cx| this.refresh(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleEditing, window, cx| this.toggle_editing(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleProduction, window, cx| this.toggle_production(window, cx)))
            .on_action(cx.listener(|this, a: &SelectTool, window, cx| this.select_tool(a.0, window, cx)))
            .on_action(cx.listener(|this, a: &Visit, window, cx| this.visit(&a.tool, &a.place, window, cx)))
            .on_action(cx.listener(|this, _: &SignIn, window, cx| this.sign_in(window, cx)))
            .on_action(cx.listener(|this, _: &OpenInConsole, _, cx| this.open_in_console(cx)))
            .on_action(cx.listener(|this, _: &ClosePage, window, cx| this.close_page(window, cx)))
            .on_action(|_: &InstallGcloudHelp, _, cx| cx.open_url(setup::INSTALL_URL))
            .child(self.render_title_bar(window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .relative()
                    // The rail lies over the page when it is wide.
                    .when(self.has_rail(), |row| row.pl(height::TOP_BAR))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .when(demo::showing(cx), |col| col.child(sample_note()))
                            .when(self.screen() == Screen::Tool, |col| {
                                col.children(self.render_trouble(cx))
                            })
                            .child(div().flex_1().min_h_0().track_focus(&self.work_area).child(work_area)),
                    )
                    .when(self.has_rail(), |row| row.child(self.render_rail(window, cx))),
            )
            .child(self.messages.clone())
            .into_any_element()
    }
}

/// Said all the time, so that nobody takes the samples for their own.
fn sample_note() -> Note {
    let text = "Sample data: nothing here is real. Your Google Cloud account is not touched.";
    let own = Button::new("leave-sample-data")
        .fitted()
        .label("Use your own account")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(LeaveSampleData), cx));
    Note::new("sample-data-note", Tone::Quiet, text).strip().button(own)
}
