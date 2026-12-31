//! Where one is in Secret Manager. Nothing here draws, and no value is ever kept.

use crate::state::AppState;
use gpui_kit::App;
use serde::{Deserialize, Serialize};

/// The page on screen: all secrets, or one of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub secret: Option<String>,
}

impl Place {
    pub fn secret(name: impl Into<String>) -> Self {
        Self {
            secret: Some(name.into()),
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
    /// A list rather than columns.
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
        if memory == Self::read(project, cx) {
            return;
        }
        let value = serde_json::to_value(memory).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }
}
