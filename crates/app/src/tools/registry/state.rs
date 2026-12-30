//! Where one is in Artifact Registry. Nothing here draws.

use crate::state::AppState;
use gpui_kit::App;
use serde::{Deserialize, Serialize};

/// The page on screen: all repositories, one of them, or one package of one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// "location/name".
    pub repository: Option<String>,
    /// As Google writes it in the name of a package.
    pub package: Option<String>,
}

impl Place {
    pub fn repository(key: impl Into<String>) -> Self {
        Self {
            repository: Some(key.into()),
            package: None,
        }
    }

    pub fn package(repository: impl Into<String>, package: impl Into<String>) -> Self {
        Self {
            repository: Some(repository.into()),
            package: Some(package.into()),
        }
    }

    /// The page above this one. None on the first.
    pub fn up(&self) -> Option<Self> {
        match (&self.repository, &self.package) {
            (Some(key), Some(_)) => Some(Self::repository(key.clone())),
            (Some(_), None) => Some(Self::default()),
            _ => None,
        }
    }
}

/// What the app remembers of this tool, for each project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub place: Place,
    /// The width of the panel of a version, as it was left.
    pub panel: Option<f32>,
    /// Tables, in the place of columns.
    pub list: bool,
}

impl Memory {
    pub fn read(project: &str, cx: &App) -> Self {
        let kept = AppState::settings(cx).tool_state(project, super::ID).cloned();
        kept.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn edit(project: &str, cx: &mut App, change: impl FnOnce(&mut Self)) {
        let mut memory = Self::read(project, cx);
        change(&mut memory);
        memory.keep(project, cx);
    }

    fn keep(&self, project: &str, cx: &mut App) {
        if *self == Self::read(project, cx) {
            return;
        }
        let value = serde_json::to_value(self).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }
}
