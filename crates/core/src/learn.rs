//! The first lesson, "Why can't Sam open this file?": its words and its rules.

pub const COURSE: &str = "IAM: who can do what";
pub const LESSON: &str = "Sam can’t open a file";
pub const STEPS: usize = 7;

pub const WHO: &str = "Sam";
pub const BUCKET: &str = "northwind-invoices";
/// A second one, on which Sam was given nothing.
pub const OTHER_BUCKET: &str = "northwind-payroll";

const SEE: &str = "See the list of files";
const READ: &str = "Read a file";

/// Title and the line under it, for each step.
const WORDS: [(&str, &str); STEPS] = [
    (
        LESSON,
        "Sam asks for an invoice in a bucket, Google’s name for a folder of files. Google Cloud says no.",
    ),
    ("What is your guess?", "Why did Google Cloud stop Sam?"),
    (
        "Sam was not allowed",
        "Each action needs its own key, called a permission. Sam has none.",
    ),
    (
        "Keys come in bunches",
        "A bunch of keys is called a role. You give people roles, not single keys.",
    ),
    (
        "Now you fix it",
        "Give Sam a role on this bucket. Choose the smallest one that works.",
    ),
    (
        "And another bucket?",
        "Sam now opens invoices. Can Sam read a file in northwind-payroll too?",
    ),
    (
        "Keep this one idea",
        "Who can do what, on which thing. Give the smallest role that works.",
    ),
];

const GUESS: usize = 1;
const FIX: usize = 4;
const THING: usize = 5;
const LAST: usize = STEPS - 1;

pub struct Choice {
    pub name: &'static str,
    pub right: bool,
    pub answer: &'static str,
}

pub const GUESSES: [Choice; 3] = [
    Choice {
        name: "The file is broken",
        right: false,
        answer: "The file is fine. Other people can read it.",
    },
    Choice {
        name: "Sam is not allowed to open it",
        right: true,
        answer: "Google Cloud says no unless something says yes.",
    },
    Choice {
        name: "Sam asked for the wrong file",
        right: false,
        answer: "Sam asked for the right file.",
    },
];

pub const THINGS: [Choice; 2] = [
    Choice {
        name: "Yes, Sam has the role",
        right: false,
        answer: "The role was given on northwind-invoices, and nowhere else.",
    },
    Choice {
        name: "No, not on that bucket",
        right: true,
        answer: "A role counts only on the thing it was given on.",
    },
];

/// Where the smallest role that works stands in `ROLES`.
pub const VIEWER: usize = 1;

pub struct Role {
    pub choice: Choice,
    pub keys: &'static [&'static str],
    pub opens: bool,
}

pub const ROLES: [Role; 3] = [
    Role {
        choice: Choice {
            name: "Storage Admin",
            right: false,
            answer: "It works, but Sam can now delete the bucket and every file in it. Too much.",
        },
        keys: &[SEE, READ, "Add or delete a file", "Delete the bucket"],
        opens: true,
    },
    Role {
        choice: Choice {
            name: "Storage Object Viewer",
            right: true,
            answer: "Sam can list and read the files here, and change nothing. It is the smallest one that works.",
        },
        keys: &[SEE, READ],
        opens: true,
    },
    Role {
        choice: Choice {
            name: "Storage Object Creator",
            right: false,
            answer: "This role only adds files. Sam still can’t read one.",
        },
        keys: &["Add a file"],
        opens: false,
    },
];

/// Where Sam's request ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Stopped,
    Arrives,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Shut,
    /// Shut, and not yet asked: the picture must not answer the question.
    Unasked,
    Open,
    /// It opens, and much more opens with it.
    TooWide,
}

/// What the picture of a step shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    pub bucket: &'static str,
    /// The file the bucket holds.
    pub file: &'static str,
    pub gate: Gate,
    pub request: Option<Request>,
    pub keys: &'static [&'static str],
    /// The name of the bunch, when the keys are one.
    pub role: Option<&'static str>,
    /// Whose the keys are, under them.
    pub caption: &'static str,
    /// They are Sam's, and stand over Sam.
    pub given: bool,
}

impl Scene {
    /// The picture in words, for whoever can't see it.
    pub fn describe(&self) -> String {
        let (bucket, file) = (self.bucket, self.file);
        let mut said = format!("{WHO}, a person. Google Cloud, a gate. {bucket}, a bucket with {file}.");
        match self.request {
            Some(Request::Stopped) => said.push_str(" Sam's request stops at the gate."),
            Some(Request::Arrives) => said.push_str(" Sam's request reaches the bucket."),
            None => {}
        }
        said.push_str(match self.gate {
            Gate::Open => " The gate is open.",
            Gate::TooWide => " The gate is open. Sam can do far too much.",
            Gate::Shut => " The gate is shut.",
            Gate::Unasked => " The gate has not answered yet.",
        });
        let keys = self.keys.join(", ");
        match self.role {
            Some(role) => said.push_str(&format!(" {role}, a role: {keys}.")),
            None if !self.keys.is_empty() => said.push_str(&format!(" Key: {keys}.")),
            None => said.push_str(" Sam has been given nothing yet."),
        }
        if !self.caption.is_empty() {
            said.push_str(&format!(" {}.", self.caption));
        }
        said
    }
}

/// Where somebody is in the lesson, and what they picked on this step.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lesson {
    step: usize,
    picked: Option<usize>,
}

impl Lesson {
    pub fn at(step: usize) -> Self {
        Self {
            step: step.min(LAST),
            picked: None,
        }
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    pub fn is_last(&self) -> bool {
        self.step == LAST
    }

    pub fn title(&self) -> &'static str {
        WORDS[self.step].0
    }

    pub fn about(&self) -> &'static str {
        WORDS[self.step].1
    }

    /// What can be picked on this step.
    pub fn choices(&self) -> Vec<&'static Choice> {
        match self.step {
            GUESS => GUESSES.iter().collect(),
            FIX => ROLES.iter().map(|r| &r.choice).collect(),
            THING => THINGS.iter().collect(),
            _ => vec![],
        }
    }

    pub fn pick(&mut self, choice: usize) {
        if choice < self.choices().len() {
            self.picked = Some(choice);
        }
    }

    /// The answer to what was picked.
    pub fn verdict(&self) -> Option<&'static Choice> {
        self.choices().get(self.picked?).copied()
    }

    /// Any guess goes on. The answers after it have to be right.
    pub fn can_go_on(&self) -> bool {
        match self.step {
            GUESS => self.picked.is_some(),
            FIX | THING => self.verdict().is_some_and(|c| c.right),
            _ => true,
        }
    }

    /// From the last step it starts again.
    pub fn on(&mut self) {
        if self.can_go_on() {
            *self = Self::at((self.step + 1) % STEPS);
        }
    }

    pub fn back(&mut self) {
        if self.step > 0 {
            *self = Self::at(self.step - 1);
        }
    }

    pub fn scene(&self) -> Scene {
        let viewer = &ROLES[VIEWER];
        let admin = &ROLES[0];
        let shut = Scene {
            bucket: BUCKET,
            file: "invoice-0412.pdf",
            gate: Gate::Shut,
            request: None,
            keys: &[],
            role: None,
            caption: "",
            given: false,
        };
        let with = |role: &'static Role| Scene {
            bucket: BUCKET,
            file: "invoice-0412.pdf",
            gate: match (role.opens, role.choice.right) {
                (false, _) => Gate::Shut,
                (true, true) => Gate::Open,
                (true, false) => Gate::TooWide,
            },
            request: Some(if role.opens { Request::Arrives } else { Request::Stopped }),
            keys: role.keys,
            role: Some(role.choice.name),
            caption: "Given to Sam, on this bucket",
            given: true,
        };
        // Until a role is given, the request waits at the gate.
        let shut = Scene {
            request: Some(Request::Stopped),
            ..shut
        };
        match self.step {
            2 => Scene {
                keys: &[READ],
                caption: "Sam does not have this key",
                ..shut
            },
            3 => Scene {
                keys: admin.keys,
                role: Some(admin.choice.name),
                caption: "A role. Sam does not have it yet",
                ..shut
            },
            FIX => self.picked.map_or(shut, |i| with(&ROLES[i])),
            THING => Scene {
                bucket: OTHER_BUCKET,
                file: "salaries.csv",
                gate: self.picked.map_or(Gate::Unasked, |_| Gate::Shut),
                request: self.picked.map(|_| Request::Stopped),
                caption: "Given to Sam, on northwind-invoices",
                ..with(viewer)
            },
            LAST => with(viewer),
            _ => shut,
        }
    }

    /// For the course list.
    pub fn progress(step: usize) -> String {
        match step.min(LAST) {
            0 => "Not started".into(),
            LAST => "Done".into(),
            n => format!("On step {} of {STEPS}", n + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guess_is_needed_and_then_the_right_role() {
        let mut lesson = Lesson::at(GUESS);
        lesson.on();
        assert_eq!(lesson.step(), GUESS);
        lesson.pick(0);
        lesson.on();
        assert_eq!(lesson.step(), GUESS + 1);

        let mut lesson = Lesson::at(FIX);
        for wrong in [0, 2, 7] {
            lesson.pick(wrong);
            assert!(!lesson.can_go_on(), "{wrong}");
        }
        lesson.pick(VIEWER);
        assert!(lesson.can_go_on());
    }

    #[test]
    fn it_stays_inside_the_lesson() {
        let mut lesson = Lesson::at(99);
        assert!(lesson.is_last());
        lesson.on();
        assert_eq!(lesson.step(), 0);
        lesson.back();
        assert_eq!(lesson.step(), 0);
    }

    #[test]
    fn a_step_change_forgets_the_pick() {
        let mut lesson = Lesson::at(GUESS);
        lesson.pick(1);
        lesson.back();
        lesson.on();
        assert_eq!(lesson.picked(), None);
    }

    #[test]
    fn the_course_list_says_how_far_somebody_is() {
        assert_eq!(Lesson::progress(0), "Not started");
        assert_eq!(Lesson::progress(2), "On step 3 of 7");
        assert_eq!(Lesson::progress(6), "Done");
    }
}
