//! What is open, and what is remembered of it for each project.

use crate::state::AppState;
use cloud_core::bigquery::{TableKind, TableRef};
use cloud_core::spanner::request::Param;
use cloud_core::tabs;
use gpui_kit::App;
use gpui_kit::assets::IconName;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Doc {
    Table {
        dataset: String,
        table: String,
        kind: TableKind,
    },
    /// Where it runs, empty while that follows from the SQL.
    Query { location: String, sql: String },
}

impl Doc {
    pub fn icon(&self) -> IconName {
        match self {
            Doc::Table { kind, .. } => icon(*kind),
            Doc::Query { .. } => IconName::SquareTerminal,
        }
    }

    pub fn table_ref(&self, project: &str) -> Option<TableRef> {
        match self {
            Doc::Table { dataset, table, kind } => Some(TableRef {
                project: project.to_string(),
                dataset: dataset.clone(),
                id: table.clone(),
                kind: *kind,
            }),
            Doc::Query { .. } => None,
        }
    }
}

pub fn icon(kind: TableKind) -> IconName {
    match kind {
        TableKind::View | TableKind::MaterializedView => IconName::Eye,
        _ => IconName::Table,
    }
}

/// Which part of a table is looked at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Part {
    #[default]
    Schema,
    Details,
    Preview,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    pub part: Part,
    /// The saved query that the tab was opened from or kept as.
    pub saved_as: Option<String>,
    pub params: Vec<Param>,
}

pub type Tabs = tabs::Tabs<Doc, Extra>;
pub type Tab = tabs::Tab<Doc, Extra>;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub tabs: Tabs,
    pub explorer: bool,
    /// In rems.
    pub explorer_width: f32,
    /// The panel of a job in the history, in rems.
    pub job_width: Option<f32>,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            tabs: Tabs::default(),
            explorer: true,
            explorer_width: 17.,
            job_width: None,
        }
    }
}

impl Memory {
    pub fn read(project: &str, cx: &App) -> Self {
        let kept = AppState::settings(cx).tool_state(project, super::ID).cloned();
        kept.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn keep(&self, project: &str, cx: &mut App) {
        let value = serde_json::to_value(self).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }
}
