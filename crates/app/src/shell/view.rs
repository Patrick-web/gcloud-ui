use super::actions::*;
use super::palette::Palette;
use super::state::{Screen, ShellState};
use super::switcher::Switcher;
use super::{settings_view, setup, shortcuts};
use crate::state::AppState;
use crate::tools::{TOOLS, Tool};
use crate::ui::{self, notice, states};
use cloud_core::{CloudError, console};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, TitleBar, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable, Role, SharedString, Subscription, Task, TestSupportExt as _, Window,
    div,
};
use std::collections::HashMap;

/// The palette group of the shell's own commands.
pub(super) const ACTIONS: &str = "Actions";

/// The shortcuts of the tools, in the order of the rail.
const TOOL_KEYS: &[&str] = &[
    "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
];

pub struct Shell {
    pub(super) state: ShellState,
    focus: FocusHandle,
    /// Every tool that was opened, by project and tool. Kept, so nothing is lost by switching.
    tools: HashMap<(String, usize), Box<dyn Tool>>,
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
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut this = Self {
            state,
            focus,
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
                notice::warn(text, window, cx);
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
        on::<ShowShortcuts>(window, cx, |_, window, cx| shortcuts::open(window, cx));
        on::<ZoomIn>(window, cx, |s, _, cx| s.zoom(Some(1), cx));
        on::<ZoomOut>(window, cx, |s, _, cx| s.zoom(Some(-1), cx));
        on::<ZoomReset>(window, cx, |s, _, cx| s.zoom(None, cx));
    }

    pub fn state(&self) -> &ShellState {
        &self.state
    }

    fn current_key(&self) -> Option<(String, usize)> {
        Some((self.state.project.clone()?, self.state.tool))
    }

    fn current(&self) -> Option<&dyn Tool> {
        self.tools.get(&self.current_key()?).map(Box::as_ref)
    }

    fn screen(&self) -> Screen {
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
                this.state.finish_projects(ticket, result);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn open_project(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.state.project = Some(project.to_string());
        AppState::edit_settings(cx, |s| s.visit(project));
        self.open_tool(window, cx);
        self.focus_tool(window, cx);
        cx.notify();
    }

    fn select_tool(&mut self, tool: usize, window: &mut Window, cx: &mut Context<Self>) {
        if tool >= TOOLS.len() {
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
        if let Some(key) = self.current_key()
            && !self.tools.contains_key(&key)
        {
            let tool = (TOOLS[key.1].open)(&key.0, window, cx);
            self.tools.insert(key, tool);
        }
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
        if self.state.account.value().is_none() {
            return;
        }
        let shell = cx.entity();
        let switcher = cx.new(|cx| Switcher::new(shell, true, window, cx));
        Switcher::open(switcher, window, cx);
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shell = cx.entity();
        let entries = self.palette_entries(&shell, cx);
        let palette = cx.new(|cx| Palette::new(entries, window, cx));
        Palette::open(palette, window, cx);
    }

    fn palette_entries(&self, shell: &Entity<Self>, cx: &App) -> Vec<(&'static str, crate::state::PaletteEntry)> {
        use crate::state::PaletteEntry;
        use std::rc::Rc;
        let mut out = vec![];
        if self.screen() == Screen::Tool
            && let Some(project) = &self.state.project
        {
            // The current tool first, then the others that are open in this project.
            let mut open: Vec<_> = self.tools.iter().filter(|((p, _), _)| p == project).collect();
            open.sort_by_key(|((_, t), _)| (*t != self.state.tool, *t));
            for ((_, index), tool) in open {
                for mut entry in tool.palette(cx) {
                    let (shell, index, run) = (shell.clone(), *index, entry.run.clone());
                    entry.run = Rc::new(move |window, cx| {
                        shell.update(cx, |s, cx| {
                            if s.state.tool != index {
                                s.select_tool(index, window, cx)
                            }
                        });
                        run(window, cx);
                    });
                    out.push((TOOLS[index].name, entry));
                }
            }
        }
        let command = |label: &'static str,
                       detail: &str,
                       keys: Option<&'static str>,
                       icon: IconName,
                       action: Box<dyn gpui_kit::Action>| {
            let action = Rc::new(action);
            (
                ACTIONS,
                PaletteEntry {
                    label: label.into(),
                    detail: detail.to_string().into(),
                    icon,
                    keys,
                    run: Rc::new(move |window, cx| window.dispatch_action(action.boxed_clone(), cx)),
                },
            )
        };
        let project = self.state.project.clone().unwrap_or_default();
        for (i, t) in TOOLS.iter().enumerate() {
            let mut entry = command(t.name, "", TOOL_KEYS.get(i).copied(), t.icon, Box::new(SelectTool(i)));
            entry.0 = "Tools";
            out.push(entry);
        }
        if !project.is_empty() {
            let editing = AppState::can_edit(cx, &project);
            let production = AppState::settings(cx).is_production(&project);
            out.push(command(
                if editing {
                    "Switch editing off"
                } else {
                    "Switch editing on…"
                },
                &project,
                Some("cmd-shift-e"),
                IconName::PencilLine,
                Box::new(ToggleEditing),
            ));
            out.push(command(
                if production {
                    "Remove the production mark"
                } else {
                    "Mark as production"
                },
                &project,
                None,
                IconName::ShieldAlert,
                Box::new(ToggleProduction),
            ));
            out.push(command(
                "Open in the web console",
                &project,
                Some("cmd-shift-o"),
                IconName::ExternalLink,
                Box::new(OpenInConsole),
            ));
        }
        out.push(command(
            "Refresh",
            "",
            Some("cmd-r"),
            IconName::RotateCw,
            Box::new(Refresh),
        ));
        out.push(command(
            "Switch project…",
            "",
            Some("cmd-p"),
            IconName::FolderKanban,
            Box::new(SwitchProject),
        ));
        out.push(command(
            "Settings…",
            "",
            Some("cmd-,"),
            IconName::Settings,
            Box::new(OpenSettings),
        ));
        out.push(command(
            "Shortcuts",
            "",
            Some("cmd-/"),
            IconName::Keyboard,
            Box::new(ShowShortcuts),
        ));
        for listed in self.state.switcher(AppState::settings(cx), "").0 {
            let (shell, id) = (shell.clone(), listed.project.id.clone());
            out.push((
                "Projects",
                PaletteEntry {
                    label: listed.project.name.into(),
                    detail: listed.project.id.into(),
                    icon: IconName::FolderKanban,
                    keys: None,
                    run: Rc::new(move |window, cx| shell.update(cx, |s, cx| s.open_project(&id, window, cx))),
                },
            ));
        }
        out
    }

    fn toggle_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.state.project.clone() else {
            return;
        };
        if AppState::can_edit(cx, &project) {
            AppState::set_editing(cx, &project, false);
            return;
        }
        if window.has_active_dialog(cx) {
            return;
        }
        let production = AppState::settings(cx).is_production(&project);
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let target = project.clone();
            let text = if production {
                "This is a production project. Every change still shows what it will do first, and deleting asks you to type the name. Editing switches off when you quit."
            } else {
                "Every change still shows what it will do first. Editing switches off when you quit."
            };
            dialog
                .confirm()
                .title(format!("Switch editing on for {project}?"))
                .description(text)
                .ok_text("Switch editing on")
                .when(production, |d| d.ok_variant(gpui_kit::component::button::ButtonVariant::Danger))
                .on_ok(move |_, _, cx| {
                    AppState::set_editing(cx, &target, true);
                    true
                })
                .border_color(cx.theme().border)
        });
    }

    fn toggle_production(&mut self, cx: &mut Context<Self>) {
        if let Some(project) = self.state.project.clone() {
            AppState::edit_settings(cx, |s| {
                let next = !s.is_production(&project);
                s.set_production(&project, next);
            });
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

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let project = self.state.project.clone();
        let production = project
            .as_deref()
            .is_some_and(|p| AppState::settings(cx).is_production(p));
        let editing = project.as_deref().is_some_and(|p| AppState::can_edit(cx, p));
        let signed_in = self.state.account.value().is_some();
        let name = self.state.project_name().map(str::to_string);
        let shows_id = name.as_ref() != project.as_ref();

        TitleBar::new()
            .h_11()
            .when(production, |bar| {
                bar.bg(theme.background.blend(theme.danger.opacity(0.14)))
                    .border_color(theme.danger)
            })
            .child(
                h_flex()
                    .gap_2()
                    .min_w_0()
                    .child(
                        Button::new("project")
                            .ghost()
                            .small()
                            .disabled(!signed_in)
                            .accessibility_label(match &project {
                                Some(p) => format!("Project {p}"),
                                None => "Choose a project".into(),
                            })
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(Icon::new(IconName::FolderKanban).small())
                                    .child(
                                        div()
                                            .max_w_80()
                                            .truncate()
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .child(name.unwrap_or_else(|| "Choose a project".into())),
                                    )
                                    .when(shows_id, |row| {
                                        row.child(
                                            div()
                                                .max_w_64()
                                                .truncate()
                                                .text_color(theme.muted_foreground)
                                                .child(project.clone().unwrap_or_default()),
                                        )
                                    })
                                    .child(Icon::new(IconName::ChevronsUpDown).xsmall()),
                            )
                            .on_click(cx.listener(|this, _, window, cx| this.open_switcher(window, cx))),
                    )
                    .when(production, |row| {
                        row.child(
                            div()
                                .id("production-mark")
                                .test_support()
                                .role(Role::Status)
                                .aria_label("Production project")
                                .child(Tag::danger().small().child("PRODUCTION")),
                        )
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .pr_2()
                    .when(project.is_some() && signed_in, |row| {
                        row.child(
                            Button::new("editing")
                                .small()
                                .icon(if editing { IconName::PencilLine } else { IconName::Lock })
                                .label(if editing { "Editing on" } else { "Read-only" })
                                .map(|b| if editing { b.warning() } else { b.ghost() })
                                .tooltip_with_action(
                                    if editing {
                                        "Switch editing off"
                                    } else {
                                        "Switch editing on for this project"
                                    },
                                    &ToggleEditing,
                                    None,
                                )
                                .on_click(cx.listener(|this, _, window, cx| this.toggle_editing(window, cx))),
                        )
                    })
                    .child(
                        Button::new("palette")
                            .small()
                            .outline()
                            .icon(IconName::Search)
                            .accessibility_label("Find anything")
                            .child(
                                h_flex()
                                    .gap_6()
                                    .text_color(theme.muted_foreground)
                                    .child("Find anything")
                                    .children(
                                        gpui_kit::Keystroke::parse("cmd-k")
                                            .ok()
                                            .map(gpui_kit::component::kbd::Kbd::new),
                                    ),
                            )
                            .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx))),
                    )
                    .child(
                        Button::new("more")
                            .ghost()
                            .small()
                            .icon(IconName::Ellipsis)
                            .accessibility_label("Project and app menu")
                            .dropdown_menu({
                                let focus = self.focus.clone();
                                move |menu, _, _| {
                                    menu.action_context(focus.clone())
                                        .when(project.is_some(), |menu| {
                                            menu.menu_with_check(
                                                "Production project",
                                                production,
                                                Box::new(ToggleProduction),
                                            )
                                            .menu("Open in the web console", Box::new(OpenInConsole))
                                            .separator()
                                        })
                                        .menu("Refresh", Box::new(Refresh))
                                        .menu("Shortcuts", Box::new(ShowShortcuts))
                                        .menu("Settings…", Box::new(OpenSettings))
                                }
                            }),
                    ),
            )
    }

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
                    .h_12()
                    .p_0()
                    .accessibility_label(tool.name)
                    .aria_selected(selected)
                    .tooltip_with_action(tool.name, &SelectTool(i), None)
                    .child(
                        v_flex()
                            .items_center()
                            .gap_1()
                            .child(Icon::new(tool.icon).when(selected, |i| i.text_color(theme.primary)))
                            .child(div().text_xs().child(tool.name)),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.select_tool(i, window, cx)))
            }))
    }

    /// Shown above a tool that still has its data when the login or the connection is gone.
    fn render_trouble(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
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
        let account = match self.state.account.value() {
            Some(a) => a.email.clone(),
            None if self.state.account.is_busy() => "Checking your login".into(),
            None => "Not signed in".into(),
        };
        let muted = cx.theme().muted_foreground;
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
            .right(h_flex().gap_4().children(AppState::activities(cx).iter().map(|a| {
                h_flex()
                    .id(("activity", a.id))
                    .test_support()
                    .role(Role::Status)
                    .aria_label(a.title.clone())
                    .gap_2()
                    .child(a.title.clone())
                    .map(|row| match a.progress {
                        Some(p) => row
                            .child(Progress::new(("activity-bar", a.id)).w_20().value(p * 100.0))
                            .child(format!("{:.0}%", p * 100.0)),
                        None => row.child(gpui_kit::component::spinner::Spinner::new().xsmall()),
                    })
            })))
    }

    fn render_work_area(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let screen = self.screen();
        if screen != Screen::ChooseProject {
            self.switcher = None;
        }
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
            self.focus.focus(window, cx);
        }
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
            .on_action(cx.listener(|this, _: &ToggleProduction, _, cx| this.toggle_production(cx)))
            .on_action(cx.listener(|this, a: &SelectTool, window, cx| this.select_tool(a.0, window, cx)))
            .on_action(cx.listener(|this, _: &SignIn, window, cx| this.sign_in(window, cx)))
            .on_action(cx.listener(|this, _: &OpenInConsole, _, cx| this.open_in_console(cx)))
            .on_action(|_: &InstallGcloudHelp, _, cx| cx.open_url(setup::INSTALL_URL))
            .child(self.render_title_bar(cx))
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
                            .child(div().flex_1().min_h_0().child(work_area)),
                    ),
            )
            .child(self.render_status_bar(cx))
    }
}
