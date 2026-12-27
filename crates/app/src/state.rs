//! What the whole app shares: the cloud, the settings, who may edit, and the health of the login.

use crate::store;
use cloud_core::projects::Project;
use cloud_core::settings::Settings;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::Cloud;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::{Dialog, DialogEntrance, DialogId};
use gpui_kit::{App, BorrowAppContext, Global, SharedString, Task, Window};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// Work that goes on while the user does something else, shown in the status bar.
#[derive(Clone)]
pub struct Activity {
    pub id: u64,
    pub title: SharedString,
    /// 0 to 1, or `None` when the end is not known.
    pub progress: Option<f32>,
    /// The project and the tool that show more of it.
    pub home: Option<(String, &'static str)>,
}

pub struct AppState {
    cloud: Cloud,
    settings: Settings,
    data_dir: PathBuf,
    /// Never saved: every start begins read-only.
    editing: HashSet<String>,
    /// A problem that affects every tool: the login or the connection.
    trouble: Option<CloudError>,
    activities: Vec<Activity>,
    next_activity: u64,
    damaged_settings: Option<PathBuf>,
    saving: Option<Task<()>>,
    layer: Option<DialogId>,
    /// The address of whoever is signed in.
    account: Option<String>,
    /// Names and numbers of the projects that this account can open.
    projects: Option<Vec<String>>,
}

impl Global for AppState {}

impl AppState {
    pub fn install(cloud: Cloud, data_dir: PathBuf, cx: &mut App) {
        let (settings, damaged_settings) = store::load(&data_dir);
        crate::theme::apply(settings.appearance, settings.accent, settings.font_size, cx);
        cx.set_global(Self {
            cloud,
            settings,
            data_dir,
            editing: HashSet::new(),
            trouble: None,
            activities: vec![],
            next_activity: 1,
            damaged_settings,
            saving: None,
            layer: None,
            account: None,
            projects: None,
        });
        // Changes are saved a moment later; quitting must not lose the last one.
        cx.on_app_quit(|cx| {
            Self::save_now(cx);
            async {}
        })
        .detach();
    }

    pub fn cloud(cx: &App) -> Cloud {
        cx.global::<Self>().cloud.clone()
    }

    pub fn settings(cx: &App) -> &Settings {
        &cx.global::<Self>().settings
    }

    pub fn account(cx: &App) -> Option<&str> {
        cx.global::<Self>().account.as_deref()
    }

    /// The projects of somebody else say nothing about this account.
    pub fn set_account(account: Option<String>, cx: &mut App) {
        if cx.global::<Self>().account != account {
            cx.update_global::<Self, _>(|s, _| {
                s.account = account;
                s.projects = None;
            });
        }
    }

    /// `None` until the list was read.
    pub fn projects(cx: &App) -> Option<&[String]> {
        cx.global::<Self>().projects.as_deref()
    }

    pub fn set_projects(all: &[Project], cx: &mut App) {
        let names = all.iter().flat_map(|p| [p.id.clone(), p.number.clone()]);
        let names = Some(names.filter(|n| !n.is_empty()).collect());
        if cx.global::<Self>().projects != names {
            cx.update_global::<Self, _>(|s, _| s.projects = names);
        }
    }

    pub fn own_domains(cx: &App) -> Option<Vec<String>> {
        Self::settings(cx).own_domains(Self::account(cx))
    }

    pub fn data_dir(cx: &App) -> &Path {
        &cx.global::<Self>().data_dir
    }

    /// Changes the settings and writes them shortly after, away from the interface thread.
    pub fn edit_settings(cx: &mut App, edit: impl FnOnce(&mut Settings)) {
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let Some((dir, settings)) = cx.update(|cx| {
                cx.try_global::<Self>()
                    .map(|s| (s.data_dir.clone(), s.settings.clone()))
            }) else {
                return;
            };
            cx.background_executor()
                .spawn(async move { store::save(&dir, &settings).ok() })
                .await;
        });
        cx.update_global::<Self, _>(|state, _| {
            edit(&mut state.settings);
            state.saving = Some(task);
        });
    }

    pub fn save_now(cx: &App) {
        let state = cx.global::<Self>();
        store::save(&state.data_dir, &state.settings).ok();
    }

    pub fn can_edit(cx: &App, project: &str) -> bool {
        cx.global::<Self>().editing.contains(project)
    }

    pub fn set_editing(cx: &mut App, project: &str, on: bool) {
        let project = project.to_string();
        cx.update_global::<Self, _>(|s, _| {
            if on {
                s.editing.insert(project);
            } else {
                s.editing.remove(&project);
            }
        });
    }

    pub fn trouble(cx: &App) -> Option<&CloudError> {
        cx.global::<Self>().trouble.as_ref()
    }

    /// Tools pass every outcome through here, so a lost login or connection is shown once, for all.
    pub fn report<T>(cx: &mut App, result: &Result<T, CloudError>) {
        let trouble = match result {
            Err(e) if e.is_login() || e.kind == ErrorKind::Offline => Some(e.clone()),
            // Any answer, also a refusal, proves that both work again.
            _ => None,
        };
        if cx.global::<Self>().trouble != trouble {
            cx.update_global::<Self, _>(|s, _| s.trouble = trouble);
        }
    }

    pub fn activities(cx: &App) -> &[Activity] {
        &cx.global::<Self>().activities
    }

    pub fn start_activity(cx: &mut App, title: impl Into<SharedString>, home: Option<(String, &'static str)>) -> u64 {
        let title = title.into();
        cx.update_global::<Self, _>(|s, _| {
            let id = s.next_activity;
            s.next_activity += 1;
            s.activities.push(Activity {
                id,
                title,
                progress: None,
                home,
            });
            id
        })
    }

    pub fn set_activity_progress(cx: &mut App, id: u64, progress: f32) {
        cx.update_global::<Self, _>(|s, _| {
            if let Some(a) = s.activities.iter_mut().find(|a| a.id == id) {
                a.progress = Some(progress.clamp(0.0, 1.0));
            }
        });
    }

    /// Whether the user is looking at this tool in this project.
    pub fn is_on_screen(cx: &App, project: &str, tool: &str) -> bool {
        let s = Self::settings(cx);
        s.last_project.as_deref() == Some(project) && s.last_tool.as_deref() == Some(tool)
    }

    pub fn end_activity(cx: &mut App, id: u64) {
        cx.update_global::<Self, _>(|s, _| s.activities.retain(|a| a.id != id));
    }

    /// The damaged file that was set aside at the start, told once.
    pub fn take_damaged_settings(cx: &mut App) -> Option<PathBuf> {
        cx.update_global::<Self, _>(|s, _| s.damaged_settings.take())
    }
}

/// Closes the shell's own layer. False when a question waits for an answer.
pub fn leave_layer(window: &mut Window, cx: &mut App) -> bool {
    if let Some(id) = cx.global::<AppState>().layer {
        window.close_dialog_by_id(id, cx);
    }
    !window.has_active_dialog(cx)
}

/// Opens one of the shell's own layers: palette, switcher, shortcuts. It takes the place
/// of another one, but never of a question that waits for an answer.
pub fn open_layer(
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
) {
    if !leave_layer(window, cx) {
        return;
    }
    // Opened by a shortcut many times a day, so it is simply there: no animation.
    let id = window.open_dialog(cx, move |dialog, window, cx| {
        build(dialog, window, cx).entrance(DialogEntrance::None)
    });
    cx.global_mut::<AppState>().layer = Some(id);
}

/// Something the palette can do.
#[derive(Clone)]
pub struct PaletteEntry {
    pub label: SharedString,
    pub detail: SharedString,
    pub icon: gpui_kit::assets::IconName,
    /// A project marked as production.
    pub production: bool,
    /// The shortcut that does the same, such as `cmd-r`.
    pub keys: Option<&'static str>,
    /// The page that lists it, besides the first one.
    pub page: Option<&'static PalettePage>,
    pub leads: Leads,
}

/// What Enter does on a line of the palette.
#[derive(Clone)]
pub enum Leads {
    Run(PaletteAction),
    /// To the lines of one kind, in the palette itself.
    Page(&'static PalettePage),
}

/// Lines of one kind, on a page of their own.
#[derive(Debug, PartialEq, Eq)]
pub struct PalettePage {
    pub name: &'static str,
    pub find: &'static str,
    pub no_match: &'static str,
    /// Said when there is nothing of this kind at all.
    pub none: &'static str,
}

pub type PaletteAction = Rc<dyn Fn(&mut gpui_kit::Window, &mut App)>;
