//! The courses of Learn: what each is about and which lessons it has, written and planned.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{Script, scripts};

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    pub id: String,
    pub group: String,
    /// The short name, for the side list.
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub about: String,
    pub cover: Option<Cover>,
    /// What somebody can do after it.
    #[serde(default)]
    pub can: Vec<String>,
    #[serde(default, rename = "part")]
    pub parts: Vec<Part>,
}

/// The picture at the top of a course.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    /// A person and what they can reach.
    Access,
    /// One database in three places.
    Copies,
    /// Many lines, and the ones that matter.
    Lines,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub name: String,
    #[serde(rename = "lesson")]
    pub lessons: Vec<Planned>,
}

/// A lesson in the list of a course.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Planned {
    /// The file of a written lesson.
    pub id: Option<String>,
    pub title: String,
    pub minutes: u32,
}

impl Planned {
    pub fn script(&self) -> Option<&'static Script> {
        scripts().iter().find(|s| Some(&s.id) == self.id.as_ref())
    }
}

impl Course {
    pub fn lessons(&self) -> impl Iterator<Item = &Planned> {
        self.parts.iter().flat_map(|p| &p.lessons)
    }
}

#[derive(Deserialize)]
struct File {
    course: Vec<Course>,
}

static COURSES: LazyLock<Vec<Course>> = LazyLock::new(|| {
    let file: File =
        toml::from_str(include_str!("../../lessons/courses.toml")).expect("a list that the tests have read");
    file.course
});

/// Every course, in the order of the list.
pub fn courses() -> &'static [Course] {
    &COURSES
}
