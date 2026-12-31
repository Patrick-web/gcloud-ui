//! What a lesson file holds. The files are packed into the app, so a lesson works offline; a fault in one
//! is found by the tests.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use super::{Item, Scene};

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub id: String,
    pub course: String,
    /// What the course is about, under its name in the list.
    pub about: String,
    pub title: String,
    pub minutes: u32,
    /// The person of the gate picture.
    #[serde(default)]
    pub who: String,
    /// Named groups of picture pieces, so that a picture is a list of names.
    #[serde(default)]
    pub pieces: BTreeMap<String, Vec<Item>>,
    #[serde(rename = "step")]
    pub steps: Vec<Step>,
}

/// What lets "Next" be pressed at the end of a step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoesOn {
    #[default]
    Always,
    /// Any guess.
    Picked,
    Right,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub title: String,
    pub about: String,
    #[serde(default)]
    pub goes_on: GoesOn,
    #[serde(default, rename = "choice")]
    pub choices: Vec<Choice>,
    #[serde(default, rename = "move")]
    pub moves: Vec<Move>,
    /// The pieces shown when there is no move to show.
    #[serde(default)]
    pub still: Vec<String>,
    #[serde(default)]
    pub lit: Vec<String>,
    /// A gate picture, for a lesson drawn that way.
    pub picture: Option<Scene>,
    pub summary: Option<Table>,
    pub answer: Option<Table>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub name: String,
    pub right: bool,
    pub answer: String,
    pub picture: Option<Scene>,
    #[serde(default, rename = "move")]
    pub moves: Vec<Move>,
}

/// One small move: a sentence, who says it, who takes part, and the picture.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub say: String,
    /// The figure or zone that says it. Without one it is nobody's, and stands above the picture.
    #[serde(default)]
    pub by: String,
    /// The name on the bubble, when it is not that of `by`.
    #[serde(default)]
    pub called: String,
    #[serde(default)]
    pub lit: Vec<String>,
    /// Lit when the message arrives.
    #[serde(default)]
    pub late: Vec<String>,
    pub show: Vec<String>,
}

/// Rows of names and values.
#[derive(Debug, PartialEq, Deserialize)]
pub struct Table {
    pub rows: Vec<(String, String)>,
}

static SCRIPTS: LazyLock<Vec<Script>> = LazyLock::new(|| {
    [
        include_str!("../../lessons/sam-cannot-open-a-file.toml"),
        include_str!("../../lessons/what-is-spanner.toml"),
    ]
    .iter()
    .map(|text| toml::from_str(text).expect("a lesson file that the tests have read"))
    .collect()
});

/// Every lesson, in the order of the list.
pub fn scripts() -> &'static [Script] {
    &SCRIPTS
}
