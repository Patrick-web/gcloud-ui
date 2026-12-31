//! The gate picture: a person, Google Cloud as a gate, and a bucket.

use serde::Deserialize;

/// Where the person's request ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Request {
    Stopped,
    Arrives,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gate {
    Shut,
    /// Shut, and not yet asked: the picture must not answer the question.
    Unasked,
    Open,
    /// It opens, and much more opens with it.
    TooWide,
}

/// What the picture of a step shows.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub bucket: String,
    /// The file the bucket holds.
    pub file: String,
    pub gate: Gate,
    pub request: Option<Request>,
    #[serde(default)]
    pub keys: Vec<String>,
    /// The name of the bunch, when the keys are one.
    pub role: Option<String>,
    /// Whose the keys are, under them.
    #[serde(default)]
    pub caption: String,
    /// They are the person's, and stand over them.
    #[serde(default)]
    pub given: bool,
}

impl Scene {
    /// The picture in words, for whoever can't see it.
    pub fn describe(&self, who: &str) -> String {
        let (bucket, file) = (&self.bucket, &self.file);
        let mut said = format!("{who}, a person. Google Cloud, a gate. {bucket}, a bucket with {file}.");
        match self.request {
            Some(Request::Stopped) => said.push_str(&format!(" {who}'s request stops at the gate.")),
            Some(Request::Arrives) => said.push_str(&format!(" {who}'s request reaches the bucket.")),
            None => {}
        }
        said.push_str(&match self.gate {
            Gate::Open => " The gate is open.".into(),
            Gate::TooWide => format!(" The gate is open. {who} can do far too much."),
            Gate::Shut => " The gate is shut.".into(),
            Gate::Unasked => " The gate has not answered yet.".into(),
        });
        let keys = self.keys.join(", ");
        match &self.role {
            Some(role) => said.push_str(&format!(" {role}, a role: {keys}.")),
            None if !self.keys.is_empty() => said.push_str(&format!(" Key: {keys}.")),
            None => said.push_str(&format!(" {who} has been given nothing yet.")),
        }
        if !self.caption.is_empty() {
            said.push_str(&format!(" {}.", self.caption));
        }
        said
    }
}
