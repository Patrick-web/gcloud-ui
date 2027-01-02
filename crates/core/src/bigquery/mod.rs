//! BigQuery: what datasets, tables, queries and jobs are, how its rows are read, and what a query
//! is expected to cost.

pub mod complete;
mod cost;
mod job;
mod literal;
mod schema;
pub mod sql;
#[cfg(test)]
mod tests;
mod value;

pub use cost::{Accuracy, DEFAULT_LIMIT, Estimate, confirmed_limit};
pub use job::{Job, JobError, JobRef, JobState, Outcome, Param, Query, error_position, not_a_select, param_value};
pub use literal::insert;
pub use schema::{Field, Mode};
use serde::{Deserialize, Serialize};
pub use value::{rows, timestamp};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dataset {
    pub project: String,
    pub id: String,
    pub location: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableKind {
    #[default]
    Table,
    View,
    MaterializedView,
    External,
    Snapshot,
    Other,
}

impl TableKind {
    pub fn from_wire(text: &str) -> Self {
        match text {
            "TABLE" => Self::Table,
            "VIEW" => Self::View,
            "MATERIALIZED_VIEW" => Self::MaterializedView,
            "EXTERNAL" => Self::External,
            "SNAPSHOT" => Self::Snapshot,
            _ => Self::Other,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Table => "Table",
            Self::View => "View",
            Self::MaterializedView => "Materialized view",
            Self::External => "External table",
            Self::Snapshot => "Snapshot",
            Self::Other => "Other",
        }
    }

    /// Whether its rows can be read without a query.
    pub fn has_preview(self) -> bool {
        matches!(self, Self::Table | Self::Snapshot)
    }
}

/// A table or view as a list names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableRef {
    pub project: String,
    pub dataset: String,
    pub id: String,
    pub kind: TableKind,
}

/// A table or view with all that is said about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    pub name: TableRef,
    pub description: String,
    pub fields: Vec<Field>,
    pub rows: Option<u64>,
    pub bytes: Option<u64>,
    /// In words, such as "By day on ordered_at".
    pub partitioning: Option<String>,
    pub clustering: Vec<String>,
    pub location: String,
    /// Milliseconds since 1970.
    pub created: Option<i64>,
    pub modified: Option<i64>,
    pub expires: Option<i64>,
    /// The SQL of a view.
    pub view: Option<String>,
}

/// The name of a table as SQL accepts it.
pub fn quoted_name(table: &TableRef) -> String {
    let path = format!("{}.{}.{}", table.project, table.dataset, table.id);
    format!("`{}`", path.replace('\\', "\\\\").replace('`', "\\`"))
}
