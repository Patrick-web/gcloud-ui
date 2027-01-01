//! Where one is in Cloud Run. Nothing here draws.

use crate::state::AppState;
use gpui_kit::App;
use serde::{Deserialize, Serialize};

/// The page on screen: the services or the jobs, or one of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub jobs: bool,
    /// "location/name".
    pub open: Option<String>,
}

impl Place {
    pub fn list(jobs: bool) -> Self {
        Self { jobs, open: None }
    }
}

/// What the app remembers of this tool, for each project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub place: Place,
}

impl Memory {
    pub fn read(project: &str, cx: &App) -> Self {
        let kept = AppState::settings(cx).tool_state(project, super::ID).cloned();
        kept.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn edit(project: &str, cx: &mut App, change: impl FnOnce(&mut Self)) {
        let mut memory = Self::read(project, cx);
        change(&mut memory);
        if memory == Self::read(project, cx) {
            return;
        }
        let value = serde_json::to_value(memory).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }
}

/// What a service or a job is known by inside a project.
pub fn key(location: &str, id: &str) -> String {
    format!("{location}/{id}")
}
