//! A query to run and the job that runs it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    /// `STRING`, `INT64`, `DATE` and so on.
    pub kind: String,
    /// None is NULL.
    pub value: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub sql: String,
    pub params: Vec<Param>,
    /// None lets BigQuery take it from the tables.
    pub location: Option<String>,
    /// Google refuses the query, free of charge, when it would be billed for more. Always sent.
    pub maximum_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobRef {
    pub project: String,
    pub id: String,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JobState {
    #[default]
    Pending,
    Running,
    Done,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobError {
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Job {
    pub name: JobRef,
    pub state: JobState,
    pub error: Option<JobError>,
    pub sql: String,
    /// Who ran it. None when it is hidden from this reader.
    pub user: Option<String>,
    pub statement: Option<String>,
    pub bytes_billed: Option<u64>,
    pub bytes_processed: Option<u64>,
    pub cache_hit: bool,
    /// Milliseconds since 1970.
    pub created: Option<i64>,
    pub started: Option<i64>,
    pub ended: Option<i64>,
}

impl Job {
    pub fn outcome(&self) -> Outcome {
        match (self.state, &self.error) {
            (JobState::Pending, _) => Outcome::Queued,
            (JobState::Running, _) => Outcome::Running,
            (JobState::Done, None) => Outcome::Succeeded,
            (JobState::Done, Some(e)) if e.reason == "stopped" => Outcome::Cancelled,
            (JobState::Done, Some(_)) => Outcome::Failed,
        }
    }

    /// How long it ran, once it has ended.
    pub fn duration_ms(&self) -> Option<u64> {
        u64::try_from(self.ended?.checked_sub(self.started?)?).ok()
    }
}

/// Why a statement of this kind is not sent. None for a SELECT.
pub fn not_a_select(statement: &str) -> Option<String> {
    let what = match statement {
        "SELECT" => return None,
        "" => "BigQuery did not say what this is.".into(),
        "SCRIPT" => "This is a script of several statements: run one at a time.".into(),
        other => {
            let words = other.replace('_', " ");
            let article = if words.starts_with(['A', 'E', 'I', 'O', 'U']) {
                "an"
            } else {
                "a"
            };
            format!("This is {article} {words}.")
        }
    };
    Some(format!("Only SELECT queries run here. {what}"))
}

/// The line and column, both from 1, that a message about a query points at: `... at [3:12]`.
pub fn error_position(message: &str) -> Option<(usize, usize)> {
    let (_, place) = message.rsplit_once("at [")?;
    let (place, _) = place.split_once(']')?;
    let (line, column) = place.split_once(':')?;
    Some((line.parse().ok()?, column.parse().ok()?))
}

/// A parameter as it is sent, or what is wrong with it. The server checks the other types itself.
pub fn param_value(kind: &str, text: &str, null: bool) -> Result<Option<String>, String> {
    if null {
        return Ok(None);
    }
    let text = match kind {
        "INT64" => text
            .trim()
            .parse::<i64>()
            .map(|n| n.to_string())
            .map_err(|_| "Not a whole number"),
        "FLOAT64" => text
            .trim()
            .parse::<f64>()
            .map(|_| text.trim().to_string())
            .map_err(|_| "Not a number"),
        "BOOL" => match text.trim().to_ascii_lowercase().as_str() {
            word @ ("true" | "false") => Ok(word.to_string()),
            _ => Err("Type true or false"),
        },
        _ => Ok(text.to_string()),
    };
    text.map(Some).map_err(str::to_string)
}
