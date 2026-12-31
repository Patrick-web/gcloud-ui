//! A written lesson, read from its Markdown file: parts to read, and questions among them.

use std::sync::LazyLock;

/// The files, packed in by the build.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/lessons.rs"));

#[derive(Debug, PartialEq)]
pub struct Lesson {
    /// The folder and name of the file, as in `iam/what-is-iam`.
    pub id: String,
    pub title: String,
    /// Where it stands in its course and how long it takes, as the file says it.
    pub line: String,
    pub minutes: u32,
    pub sections: Vec<Section>,
    pub sources: Vec<Source>,
}

#[derive(Debug, PartialEq)]
pub struct Section {
    pub heading: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, PartialEq)]
pub enum Block {
    /// Markdown: paragraphs, tables, lists and code.
    Prose(String),
    Turn(Turn),
    /// Where a drawing belongs, with what the lesson says it shows.
    Diagram(String),
}

/// "Your turn": a question with answers to pick from.
#[derive(Debug, PartialEq)]
pub struct Turn {
    pub question: String,
    pub choices: Vec<Choice>,
}

#[derive(Debug, PartialEq)]
pub struct Choice {
    pub name: String,
    pub right: bool,
    pub answer: String,
}

#[derive(Debug, PartialEq)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub note: String,
}

/// Without the marks of Markdown, for a button or a label.
pub fn plain(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

impl Lesson {
    /// How far somebody is, when `reached` parts are behind them. One more than the last means done.
    pub fn progress(&self, reached: usize) -> String {
        let of = self.sections.len();
        match reached {
            0 => "Not started".into(),
            n if n >= of => "Done".into(),
            n => format!("On part {} of {of}", n + 1),
        }
    }

    fn read(id: &str, text: &str) -> Self {
        let mut lines = text.lines().peekable();
        let title = lines.next().and_then(|l| l.strip_prefix("# ")).unwrap_or_default();
        let line = lines.by_ref().find(|l| !l.is_empty()).unwrap_or_default();
        let minutes = line
            .split(" minute")
            .next()
            .and_then(|before| before.rsplit(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let mut lesson = Self {
            id: id.into(),
            title: title.into(),
            line: line.into(),
            minutes,
            sections: vec![],
            sources: vec![],
        };
        let mut prose = String::new();
        let mut code = false;
        while let Some(line) = lines.next() {
            if line.starts_with("```") {
                code = !code;
            } else if code {
            } else if line == "---" {
                lesson.sources = lines.by_ref().filter_map(Source::read).collect();
                continue;
            } else if let Some(heading) = line.strip_prefix("## ") {
                lesson.keep(&mut prose);
                lesson.sections.push(Section {
                    heading: heading.into(),
                    blocks: vec![],
                });
                continue;
            } else if let Some(note) = line.strip_prefix("> **Diagram") {
                lesson.keep(&mut prose);
                let shows = note.split_once("Shows:").map_or(note, |(_, s)| s);
                lesson.push(Block::Diagram(plain(shows.trim())));
                continue;
            } else if let Some(question) = line.strip_prefix("**Your turn.** ") {
                lesson.keep(&mut prose);
                let mut choices: Vec<Choice> = vec![];
                while let Some(next) = lines.peek() {
                    if let Some(name) = next.strip_prefix("- ") {
                        let marked = name.strip_suffix(" ✓");
                        choices.push(Choice {
                            name: plain(marked.unwrap_or(name)),
                            right: marked.is_some(),
                            answer: String::new(),
                        });
                    } else if let (Some(answer), Some(choice)) = (next.strip_prefix("  - "), choices.last_mut()) {
                        choice.answer = plain(answer);
                    } else if !next.is_empty() || !choices.is_empty() {
                        break;
                    }
                    lines.next();
                }
                lesson.push(Block::Turn(Turn {
                    question: question.into(),
                    choices,
                }));
                continue;
            }
            prose.push_str(line);
            prose.push('\n');
        }
        lesson.keep(&mut prose);
        lesson
    }

    fn keep(&mut self, prose: &mut String) {
        let text = std::mem::take(prose);
        if !text.trim().is_empty() {
            self.push(Block::Prose(text.trim().into()));
        }
    }

    /// Onto the part being read. Words before the first heading make a part of their own.
    fn push(&mut self, block: Block) {
        if self.sections.is_empty() {
            self.sections.push(Section {
                heading: String::new(),
                blocks: vec![],
            });
        }
        self.sections.last_mut().expect("just made").blocks.push(block);
    }
}

impl Source {
    /// `- [name](url): note`
    fn read(line: &str) -> Option<Self> {
        let (name, rest) = line.strip_prefix("- [")?.split_once("](")?;
        let (url, note) = rest.split_once(')')?;
        Some(Self {
            name: name.into(),
            url: url.into(),
            note: note.trim_start_matches(':').trim().into(),
        })
    }
}

static LESSONS: LazyLock<Vec<Lesson>> =
    LazyLock::new(|| FILES.iter().map(|(id, text)| Lesson::read(id, text)).collect());

/// Every written lesson.
pub fn lessons() -> &'static [Lesson] {
    &LESSONS
}
