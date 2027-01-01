//! Where one is in Pub/Sub, and what is worked out about it. Nothing here draws.

use crate::state::AppState;
use cloud_core::pubsub::{Subscription, Topic};
use gpui_kit::App;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Which of the two lists is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    #[default]
    Subscriptions,
    Topics,
}

/// The page on screen: one of the two lists, or one thing of it. It holds names only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub view: View,
    /// The short name of the subscription or the topic that is open.
    pub open: Option<String>,
}

impl Place {
    pub fn view(view: View) -> Self {
        Self { view, open: None }
    }

    pub fn open(view: View, id: impl Into<String>) -> Self {
        Self {
            view,
            open: Some(id.into()),
        }
    }

    /// The page above this one. None on the two lists.
    pub fn up(&self) -> Option<Self> {
        self.open.as_ref().map(|_| Self::view(self.view))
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
        let before = Self::read(project, cx);
        let mut memory = before.clone();
        change(&mut memory);
        if memory != before {
            let value = serde_json::to_value(memory).unwrap_or_default();
            AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
        }
    }
}

/// How many subscriptions listen to a topic. `elsewhere` has the ones of other projects, asked for
/// where none of this project listens. None is not known.
pub fn listeners(
    topic: &Topic,
    here: Option<&[Subscription]>,
    elsewhere: Option<&HashMap<String, Vec<String>>>,
) -> Option<usize> {
    match here?.iter().filter(|s| s.topic == topic.resource).count() {
        0 => elsewhere?.get(&topic.resource).map(Vec::len),
        n => Some(n),
    }
}

/// The project in a full name such as `projects/p/subscriptions/s`.
pub fn project_of(resource: &str) -> &str {
    resource.split('/').nth(1).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_listens_only_when_that_was_asked_everywhere() {
        let topic = Topic {
            resource: "projects/p/topics/t".into(),
            ..Topic::default()
        };
        let none: &[Subscription] = &[];
        let asked = HashMap::from([(topic.resource.clone(), vec![])]);
        assert_eq!(listeners(&topic, Some(none), Some(&asked)), Some(0));
        assert_eq!(listeners(&topic, Some(none), Some(&HashMap::new())), None);
        assert_eq!(listeners(&topic, None, Some(&asked)), None);
    }
}
