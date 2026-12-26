use super::actions::*;
use super::palette::Palette;
use super::state::{Screen, ShellState};
use super::switcher::Switcher;
use super::{questions, settings_view, setup, shortcuts};
use crate::state::AppState;
use crate::tools::{TOOLS, Tool};
use crate::ui::prompt::Confirm;
use crate::ui::{self, notice, states};
use cloud_core::{CloudError, ErrorKind, console};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable, Role, SharedString, Subscription, Task, TestSupportExt as _, Window,
    div,
};
use std::collections::HashMap;
use std::rc::Rc;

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
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ids: Vec<_> = TOOLS.iter().map(|t| t.id).collect();
        let state = ShellState::new(AppState::settings(cx), &ids);
        let subscriptions = vec![
            cx.observe_global_in::<AppState>(window, |_, _, cx| cx.notify()),
            // What the keyboard was on is gone, such as a button that did its work.
            cx.observe_keystrokes(|this, e, window, cx| {
                let key = &e.keystroke;
                let command = key.modifiers.platform || (key.modifiers.control && key.key == "tab");
                if command && !this.passing_on && e.action.is_none() && this.outside_the_tool(window, cx) {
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
                    if window.focused(cx) != lost || window.has_active_dialog(cx) {
                        return;
                    }
                    match this.tabbed.take() {
                        // The kit has a stop that shows nothing: go on to the next.
                        Some(true) => window.focus_prev(cx),
                        Some(false) => window.focus_next(cx),
                        None => this.focus_tool(window, cx),
                    }
                });
            }),
            cx.observe_window_appearance(window, |_, _, cx| {
                let s = AppState::settings(cx);
                let (appearance, size) = (s.appearance, s.font_size);
                crate::theme::apply(appearance, size, cx);
            }),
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
            _subscriptions: subscriptions,
        };
        Self::listen_everywhere(window, cx);
        this.check_login(window, cx);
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
        this
    }

    /// Layers sit beside the shell, not inside it. Commands that also work while one is open
    /// are therefore heard by the app.
    fn listen_everywhere(window: &Window, cx: &mut Context<Self>) {
        fn on<A: gpui_kit::Action>(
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
                        .update(cx, |_, window, cx| shell.update(cx, |s, cx| run(s, window, cx)))
                        .ok();
                });
            });
        }
        on::<OpenPalette>(window, cx, Self::open_palette);
        on::<SwitchProject>(window, cx, Self::open_switcher);
        on::<OpenSettings>(window, cx, |_, window, cx| settings_view::open(window, cx));
        on::<ShowShortcuts>(window, cx, |s, window, cx| shortcuts::open(s.state.tool, window, cx));
        on::<Quit>(window, cx, Self::quit);
        on::<ZoomIn>(window, cx, |s, _, cx| s.zoom(Some(1), cx));
        on::<ZoomOut>(window, cx, |s, _, cx| s.zoom(Some(-1), cx));
        on::<ZoomReset>(window, cx, |s, _, cx| s.zoom(None, cx));
    }

    /// Asks first when something is not saved, in whichever project it is.
    pub fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let unsaved: Vec<String> = self.tools.values().flat_map(|t| t.unsaved(cx)).collect();
        let running: Vec<String> = self.tools.values().flat_map(|t| t.running(cx)).collect();
        let action = match (unsaved.is_empty(), running.is_empty()) {
            (true, true) => {
                cx.quit();
                return;
            }
            (true, false) => "Stop and quit",
            (false, true) => "Roll back and quit",
            (false, false) => "Roll back, stop and quit",
        };
        let mut ask = Confirm::new(format!("{action}?"), action)
            .cancel("Keep it open")
            .danger();
        if !unsaved.is_empty() {
            ask = unsaved.into_iter().fold(ask, Confirm::text);
            ask = ask.text("These changes are not saved. Quitting undoes them.");
        }
        if !running.is_empty() {
            ask = running.into_iter().fold(ask, Confirm::text);
            ask = ask.text("What is done already stays done. The rest is left as it is.");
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
                    cx.update(|cx| cx.quit());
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
                if result.is_ok() {
                    this.load_projects(cx);
                    // Whatever failed while the login was gone gets another chance.
                    match this.current() {
                        Some(tool) => tool.refresh(window, cx),
                        None => {
                            this.open_tool(window, cx);
                            // The keyboard is still where it was at the start: in no field.
                            if this.focus.is_focused(window) {
                                this.focus_tool(window, cx);
                            }
                        }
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
                this.state.finish_projects(ticket, result);
                this.remember_names(cx);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn remember_names(&self, cx: &mut App) {
        if let Some(all) = self.state.projects.value()
            && AppState::settings(cx).clone().remember_names(all)
        {
            AppState::edit_settings(cx, |s| {
                s.remember_names(all);
            });
        }
    }

    pub fn open_project(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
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
        self.state.tool = tool;
        AppState::edit_settings(cx, |s| s.last_tool = Some(TOOLS[tool].id.to_string()));
        self.open_tool(window, cx);
        self.focus_tool(window, cx);
        cx.notify();
    }

    /// Creates the current tool for the current project the first time it is needed.
    fn open_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a tool holds messages above goes with it.
        crate::ui::notice::lift(gpui_kit::px(0.), cx);
        if let Some(key) = self.current_key() {
            self.open_one(key, window, cx);
        }
    }

    fn open_one(&mut self, key: (String, usize), window: &mut Window, cx: &mut Context<Self>) {
        let (project, tool) = key.clone();
        let open = || (TOOLS[tool].open)(&project, window, cx).into();
        self.tools.entry(key).or_insert_with(open);
    }

    /// The keyboard is in the title bar, the tool rail or the status bar.
    fn outside_the_tool(&self, window: &mut Window, cx: &mut App) -> bool {
        self.screen() == Screen::Tool && !self.work_area.contains_focused(window, cx) && !window.has_active_dialog(cx)
    }

    fn focus_tool(&self, window: &mut Window, cx: &mut App) {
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

    pub(super) fn open_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen(), Screen::Tool | Screen::ChooseProject) {
            return;
        }
        let shell = cx.entity();
        let switcher = cx.new(|cx| Switcher::new(shell, true, window, cx));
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
        let says = format!("{project} is read-only now. This began before that, and waits for your answer:");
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
        running
            .into_iter()
            .fold(question, Confirm::text)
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
        let s = AppState::settings(cx);
        let (appearance, size) = (s.appearance, s.font_size);
        crate::theme::apply(appearance, size, cx);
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

    fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .w_20()
            .h_full()
            .flex_none()
            .p_2()
            .gap_1()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .children(TOOLS.iter().enumerate().map(|(i, tool)| {
                let selected = i == self.state.tool;
                Button::new(SharedString::from(format!("tool-{}", tool.id)))
                    .ghost()
                    .selected(selected)
                    .w_full()
                    .h_auto()
                    .min_h_12()
                    .px_0()
                    .py_1p5()
                    .accessibility_label(tool.name)
                    .aria_selected(selected)
                    .tooltip_with_action(tool.name, &SelectTool(i), None)
                    .child(
                        v_flex()
                            .items_center()
                            .gap_1()
                            .child(Icon::new(tool.icon).when(selected, |i| i.text_color(theme.primary)))
                            .child(
                                div()
                                    .w_16()
                                    .whitespace_normal()
                                    .text_center()
                                    .text_xs()
                                    .child(tool.name),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.select_tool(i, window, cx)))
            }))
    }

    /// Shown above a tool that still has its data when the login or the connection is gone.
    fn render_trouble(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // Without data, the tool's own page tells the same.
        if !self.current().is_some_and(|t| t.has_data(cx)) {
            return None;
        }
        let error: CloudError = AppState::trouble(cx)?.clone();
        let theme = cx.theme();
        let retry = ui::handler(cx, |this: &mut Self, window, cx| {
            this.check_login(window, cx);
        });
        let text = format!("{}. {}", error.title(), error.explanation());
        Some(
            h_flex()
                .id("trouble")
                .test_support()
                .role(Role::Alert)
                .aria_label(text)
                .w_full()
                .px_4()
                .py_2()
                .gap_3()
                .text_sm()
                .bg(theme.warning.opacity(0.14))
                .border_b_1()
                .border_color(theme.warning.opacity(0.4))
                .child(Icon::new(IconName::TriangleAlert).small().text_color(theme.warning))
                .child(div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child(error.title()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.muted_foreground)
                        .child(error.explanation()),
                )
                .child(if self.state.signing_in {
                    Button::new("trouble-cancel")
                        .small()
                        .label("Waiting for the browser… Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_sign_in(cx)))
                        .into_any_element()
                } else {
                    div()
                        .children(states::remedy_button("trouble-action", &error, &retry))
                        .into_any_element()
                }),
        )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let words = |e: &CloudError| match e.kind {
            ErrorKind::Offline => "no connection",
            ErrorKind::SessionExpired => "session expired",
            ErrorKind::GcloudMissing => "gcloud not installed",
            _ => "not signed in",
        };
        let trouble = AppState::trouble(cx).filter(|e| e.is_login() || e.kind == ErrorKind::Offline);
        let account = match (self.state.account.value(), trouble.or(self.state.account.error())) {
            _ if self.state.signing_in => "Waiting for your browser".into(),
            (Some(a), Some(e)) => format!("{}, {}", a.email, words(e)),
            (Some(a), None) => a.email.clone(),
            _ if self.state.account.is_busy() => "Checking your login".into(),
            (None, Some(e)) => cloud_core::format::sentence(words(e)),
            (None, None) => "Not signed in".into(),
        };
        let muted = cx.theme().muted_foreground;
        let refreshing = self.current().is_some_and(|t| t.busy(cx) && t.has_data(cx));
        // The tool on screen shows its own work better.
        let elsewhere: Vec<_> = AppState::activities(cx)
            .iter()
            .filter(|a| {
                let home = a.home.as_ref();
                !home.is_some_and(|(p, t)| AppState::is_on_screen(cx, p, t))
            })
            .cloned()
            .collect();
        StatusBar::new()
            .text_color(muted)
            .left(
                h_flex()
                    .id("account")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(account.clone())
                    .gap_1()
                    .child(Icon::new(IconName::CircleUser).xsmall())
                    .child(account),
            )
            .right(
                h_flex()
                    .gap_4()
                    .when(refreshing, |row| {
                        row.child(
                            h_flex()
                                .id("refreshing")
                                .test_support()
                                .role(Role::Status)
                                .aria_label("Refreshing")
                                .gap_2()
                                .child(gpui_kit::component::spinner::Spinner::new().xsmall())
                                .child("Refreshing")
                                .child(Button::new("cancel-refresh").xsmall().ghost().label("Cancel").on_click(
                                    cx.listener(|this, _, window, cx| {
                                        if let Some(tool) = this.current() {
                                            tool.cancel(window, cx);
                                        }
                                    }),
                                )),
                        )
                    })
                    .children(elsewhere.into_iter().map(|a| {
                        let there = a.home.clone();
                        let name = there.clone().map(|(project, tool)| {
                            Button::new(("activity-home", a.id))
                                .xsmall()
                                .ghost()
                                .label(a.title.clone())
                                .accessibility_label(format!("Go to: {}", a.title))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(at) = TOOLS.iter().position(|t| t.id == tool) {
                                        this.go_to((project.clone(), at), window, cx);
                                    }
                                }))
                        });
                        h_flex()
                            .id(("activity", a.id))
                            .test_support()
                            .role(Role::Status)
                            .aria_label(a.title.clone())
                            .gap_2()
                            .map(|row| match name {
                                Some(button) => row.child(button),
                                None => row.child(a.title.clone()),
                            })
                            .map(|row| match a.progress {
                                Some(p) => row
                                    .child(Progress::new(("activity-bar", a.id)).w_20().value(p * 100.0))
                                    .child(format!("{:.0}%", p * 100.0)),
                                None => row.child(gpui_kit::component::spinner::Spinner::new().xsmall()),
                            })
                    })),
            )
    }

    fn render_work_area(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let screen = self.screen();
        if screen != Screen::ChooseProject {
            self.switcher = None;
        }
        let login_error = AppState::trouble(cx).filter(|e| e.is_login()).cloned();
        match screen {
            Screen::Checking => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(gpui_kit::component::spinner::Spinner::new())
                .child(
                    div()
                        .id("checking")
                        .test_support()
                        .role(Role::Status)
                        .aria_label("Checking your Google Cloud login")
                        .text_sm()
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
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(text),
                        )
                        .child(
                            Button::new("check-again")
                                .small()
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
                    .get_or_insert_with(|| cx.new(|cx| Switcher::new(shell, false, window, cx)))
                    .clone();
                v_flex()
                    .size_full()
                    .items_center()
                    .pt_16()
                    .gap_4()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child("Choose a project"),
                    )
                    .child(div().w_full().max_w(gpui_kit::rems(40.)).child(switcher))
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
        if window.focused(cx).is_none() {
            match self.screen() {
                Screen::Tool if !window.has_active_dialog(cx) => self.focus_tool(window, cx),
                _ => self.focus.focus(window, cx),
            }
        }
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
            .on_action(cx.listener(|this, _: &SignIn, window, cx| this.sign_in(window, cx)))
            .on_action(cx.listener(|this, _: &OpenInConsole, _, cx| this.open_in_console(cx)))
            .on_action(|_: &InstallGcloudHelp, _, cx| cx.open_url(setup::INSTALL_URL))
            .child(self.render_title_bar(window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .when(self.screen() == Screen::Tool, |row| row.child(self.render_rail(cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .when(self.screen() == Screen::Tool, |col| {
                                col.children(self.render_trouble(cx))
                            })
                            .child(div().flex_1().min_h_0().track_focus(&self.work_area).child(work_area)),
                    ),
            )
            .child(self.render_status_bar(cx))
    }
}
