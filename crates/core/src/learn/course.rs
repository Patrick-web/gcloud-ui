//! The courses of Learn: what each is about, and its lessons in the reading order of the list.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{Lesson, lessons};

/// The reading order: `1. [title](folder/file.md)` under `### Level n`.
const ORDER: &str = include_str!("../../../../docs/courses/README.md");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    /// The folder of its lessons.
    pub id: String,
    pub group: String,
    /// The short name, for the side list.
    pub name: String,
    pub title: String,
    pub about: String,
    pub cover: Option<Cover>,
    /// What somebody can do after it.
    #[serde(default)]
    pub can: Vec<String>,
    #[serde(skip)]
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
    /// A computer, the cloud and what it costs.
    Zero,
    /// Files kept, and shared with one person.
    Files,
    /// Many rows, and one question over them.
    Query,
    /// Versions of a program, and the one that runs.
    Images,
    /// Work that runs on time, and is tried again.
    Timetable,
}

#[derive(Debug)]
pub struct Part {
    pub name: String,
    pub lessons: Vec<&'static Lesson>,
}

impl Course {
    pub fn lessons(&self) -> impl Iterator<Item = &'static Lesson> {
        self.parts.iter().flat_map(|p| p.lessons.iter().copied())
    }

    fn read_parts(&mut self) {
        let folder = format!("]({}/", self.id);
        let mut level = "";
        for line in ORDER.lines() {
            if line.starts_with("## ") {
                level = "";
            } else if let Some(name) = line.strip_prefix("### ") {
                level = name;
            } else if let Some((_, rest)) = line.split_once(&folder) {
                let Some(file) = rest.strip_suffix(".md)") else {
                    continue;
                };
                let id = format!("{}/{file}", self.id);
                let Some(lesson) = lessons().iter().find(|l| l.id == id) else {
                    continue;
                };
                let name = if level.is_empty() { "The basics" } else { level };
                match self.parts.last_mut().filter(|p| p.name == name) {
                    Some(part) => part.lessons.push(lesson),
                    None => self.parts.push(Part {
                        name: name.into(),
                        lessons: vec![lesson],
                    }),
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct File {
    course: Vec<Course>,
}

static COURSES: LazyLock<Vec<Course>> = LazyLock::new(|| {
    let mut file: File =
        toml::from_str(include_str!("../../lessons/courses.toml")).expect("a list that the tests have read");
    file.course.iter_mut().for_each(Course::read_parts);
    file.course
});

/// Every course, in the order of the list.
pub fn courses() -> &'static [Course] {
    &COURSES
}
