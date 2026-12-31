//! The drawings that stand beside a written lesson, read from `lessons/diagrams/<course>.txt`.
//!
//! A drawing is on a board `COLUMNS` wide, in rows half as high as a thing on it:
//!
//! ```text
//! == sam-cannot-open-a-file            the lesson; its drawings follow, in the order it describes them
//! -- "Sam is stopped at the gate."     one drawing, and the line under it
//! n sam 0,1 user . "Sam"               a thing: column,row[,wide[,high]], icon or -, marks, name
//! b proj 0,0,6,6 * "A project"         a frame around other things, with its name on its first row
//! t orders 0,0,6,3 . "Id|Total" "101|*12"   a table, head first; a `*` cell is lit
//! l sam gate > "asks"                  a line between two of them, with words if wanted
//! ```
//!
//! Marks: `.` none, `*` lit, `~` faded, `?` kept back until the part's questions are answered.
//! On a line also `>` an arrow, `<>` two, `x` cut, `:` dashed.

use std::sync::LazyLock;

pub const COLUMNS: u32 = 6;
/// The most rows of one drawing.
pub const ROWS: u32 = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marks {
    pub lit: bool,
    pub faded: bool,
    pub kept_back: bool,
    pub arrow: bool,
    pub both: bool,
    pub cut: bool,
    pub dashed: bool,
}

/// Where something stands, in columns and rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub column: u32,
    pub row: u32,
    pub wide: u32,
    pub high: u32,
}

impl Place {
    fn overlaps(&self, other: &Place) -> bool {
        self.column < other.column + other.wide
            && other.column < self.column + self.wide
            && self.row < other.row + other.high
            && other.row < self.row + self.high
    }

    fn holds(&self, other: &Place) -> bool {
        self.column <= other.column
            && self.row <= other.row
            && other.column + other.wide <= self.column + self.wide
            && other.row + other.high <= self.row + self.high
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Node { icon: Option<String>, name: String },
    Frame { name: String },
    Table { rows: Vec<Vec<(String, bool)>> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    pub id: String,
    pub place: Place,
    pub marks: Marks,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Places in `Drawing::things`.
    pub from: usize,
    pub to: usize,
    pub marks: Marks,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Drawing {
    pub caption: String,
    pub things: Vec<Thing>,
    pub lines: Vec<Line>,
}

impl Drawing {
    pub fn rows(&self) -> u32 {
        self.things
            .iter()
            .map(|t| t.place.row + t.place.high)
            .max()
            .unwrap_or(0)
    }

    /// What would show badly: off the board, on top of each other, or too long for its place.
    pub fn faults(&self) -> Vec<String> {
        /// Letters of small print that fit in one column.
        const LETTERS: u32 = 8;
        /// Fewer between two things side by side: the words stand on a chip of their own.
        const BETWEEN: u32 = 7;
        let mut out = vec![];
        if self.rows() > ROWS {
            out.push(format!("{} rows", self.rows()));
        }
        for (i, thing) in self.things.iter().enumerate() {
            let place = thing.place;
            if place.column + place.wide > COLUMNS {
                out.push(format!("{} is off the board", thing.id));
            }
            let room = (place.wide * LETTERS) as usize;
            let longest = |text: &str| text.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0);
            match &thing.kind {
                Kind::Node { name, icon } => {
                    if icon.is_some() && place.high < 2 {
                        out.push(format!("{}: one row has no room for an icon", thing.id));
                    }
                    // Two lines, broken between words.
                    if longest(name) > room || name.chars().count() > room * 2 {
                        out.push(format!("{}: no room for “{name}”", thing.id));
                    }
                }
                Kind::Frame { name } => {
                    if name.chars().count() > room {
                        out.push(format!("{}: no room for “{name}”", thing.id));
                    }
                }
                Kind::Table { rows } => {
                    let columns = rows.first().map_or(0, Vec::len);
                    if rows.len() as u32 != place.high || rows.iter().any(|r| r.len() != columns) {
                        out.push(format!("{}: rows and cells do not match its place", thing.id));
                    }
                    for c in 0..columns {
                        let widest = rows
                            .iter()
                            .filter_map(|r| r.get(c))
                            .map(|(t, _)| t.chars().count())
                            .max();
                        if widest.unwrap_or(0) > room / columns.max(1) {
                            out.push(format!("{}: column {} is too narrow", thing.id, c + 1));
                        }
                    }
                }
            }
            for other in &self.things[i + 1..] {
                let (a, b) = (&thing.place, &other.place);
                if !a.overlaps(b) {
                    continue;
                }
                let inside = match (&thing.kind, &other.kind) {
                    // What a frame holds leaves the row with the frame's name free.
                    (Kind::Frame { .. }, _) => a.holds(b) && b.row > a.row,
                    (_, Kind::Frame { .. }) => b.holds(a) && a.row > b.row,
                    _ => false,
                };
                if !inside {
                    out.push(format!("{} is on {}", thing.id, other.id));
                }
            }
        }
        for line in self.lines.iter().filter(|l| !l.words.is_empty()) {
            let (a, b) = (&self.things[line.from], &self.things[line.to]);
            let (p, q) = (a.place, b.place);
            if p.row < q.row + q.high && q.row < p.row + p.high {
                let gap = q
                    .column
                    .saturating_sub(p.column + p.wide)
                    .max(p.column.saturating_sub(q.column + q.wide));
                if line.words.chars().count() > (gap * BETWEEN) as usize {
                    out.push(format!("{} to {}: no room for the words “{}”", a.id, b.id, line.words));
                }
            }
        }
        out
    }
}

/// The words of a line, with what stands in quotes as one.
fn words(line: &str) -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        let (word, quoted, after) = match rest.strip_prefix('"') {
            Some(inner) => {
                let (word, after) = inner.split_once('"').unwrap_or((inner, ""));
                (word, true, after)
            }
            None => {
                let (word, after) = rest.split_once(' ').unwrap_or((rest, ""));
                (word, false, after)
            }
        };
        out.push((word.to_string(), quoted));
        rest = after.trim_start();
    }
    out
}

fn marks(text: &str) -> Result<Marks, String> {
    let mut out = Marks::default();
    let text = match text.contains("<>") {
        true => {
            out.both = true;
            text.replace("<>", "")
        }
        false => text.to_string(),
    };
    for c in text.chars() {
        match c {
            '.' => {}
            '*' => out.lit = true,
            '~' => out.faded = true,
            '?' => out.kept_back = true,
            '>' => out.arrow = true,
            'x' => out.cut = true,
            ':' => out.dashed = true,
            _ => return Err(format!("no mark “{c}”")),
        }
    }
    Ok(out)
}

fn place(text: &str, wide: u32, high: u32) -> Result<Place, String> {
    let numbers: Result<Vec<u32>, _> = text.split(',').map(str::parse).collect();
    match numbers.map_err(|_| format!("no place “{text}”"))?[..] {
        [column, row] => Ok(Place {
            column,
            row,
            wide,
            high,
        }),
        [column, row, wide] => Ok(Place {
            column,
            row,
            wide,
            high,
        }),
        [column, row, wide, high] => Ok(Place {
            column,
            row,
            wide,
            high,
        }),
        _ => Err(format!("no place “{text}”")),
    }
}

fn add(drawing: &mut Drawing, words: &[(String, bool)]) -> Result<(), String> {
    let text: Vec<&str> = words.iter().map(|(w, _)| w.as_str()).collect();
    let thing = |id: &str, place: Place, marks: Marks, kind: Kind| Thing {
        id: id.into(),
        place,
        marks,
        kind,
    };
    match text[..] {
        ["n", id, at, icon, mark, name] => {
            let icon = (icon != "-").then(|| icon.to_string());
            let kind = Kind::Node {
                icon,
                name: name.into(),
            };
            drawing.things.push(thing(id, place(at, 2, 2)?, marks(mark)?, kind));
        }
        ["b", id, at, mark, name] => {
            let kind = Kind::Frame { name: name.into() };
            drawing.things.push(thing(id, place(at, 6, 4)?, marks(mark)?, kind));
        }
        ["t", id, at, mark, _, ..] => {
            let cell = |c: &str| match c.strip_prefix('*') {
                Some(c) => (c.to_string(), true),
                None => (c.to_string(), false),
            };
            let rows = text[4..].iter().map(|r| r.split('|').map(cell).collect()).collect();
            drawing
                .things
                .push(thing(id, place(at, 6, 3)?, marks(mark)?, Kind::Table { rows }));
        }
        ["l", from, to, ref more @ ..] if more.len() <= 2 => {
            let of = |id: &str| {
                let found = drawing.things.iter().position(|t| t.id == id);
                found.ok_or(format!("no thing “{id}”"))
            };
            drawing.lines.push(Line {
                from: of(from)?,
                to: of(to)?,
                marks: marks(more.first().copied().unwrap_or("."))?,
                words: more.get(1).copied().unwrap_or("").into(),
            });
        }
        _ => return Err("not a line of a drawing".into()),
    }
    Ok(())
}

/// The drawings of one course's file, by the lesson.
pub(crate) fn parse(text: &str) -> Result<Vec<(String, Vec<Drawing>)>, String> {
    let mut out: Vec<(String, Vec<Drawing>)> = vec![];
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        let wrong = |why: &str| format!("line {}: {why}", number + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(lesson) = line.strip_prefix("== ") {
            out.push((lesson.trim().into(), vec![]));
            continue;
        }
        let drawings = &mut out.last_mut().ok_or_else(|| wrong("no lesson yet"))?.1;
        if let Some(caption) = line.strip_prefix("-- ") {
            let caption = caption.trim().trim_matches('"').into();
            drawings.push(Drawing {
                caption,
                ..Drawing::default()
            });
            continue;
        }
        let drawing = drawings.last_mut().ok_or_else(|| wrong("no drawing yet"))?;
        add(drawing, &words(line)).map_err(|why| wrong(&why))?;
    }
    Ok(out)
}

pub(crate) const FILES: [(&str, &str); 8] = [
    ("start", include_str!("../../lessons/diagrams/start.txt")),
    ("iam", include_str!("../../lessons/diagrams/iam.txt")),
    ("storage", include_str!("../../lessons/diagrams/storage.txt")),
    ("spanner", include_str!("../../lessons/diagrams/spanner.txt")),
    ("logs", include_str!("../../lessons/diagrams/logs.txt")),
    ("bigquery", include_str!("../../lessons/diagrams/bigquery.txt")),
    ("registry", include_str!("../../lessons/diagrams/registry.txt")),
    ("scheduler", include_str!("../../lessons/diagrams/scheduler.txt")),
];

/// The drawings of a lesson, such as `iam/sam-cannot-open-a-file`, in the order it describes them.
pub fn drawings(lesson: &str) -> &'static [Drawing] {
    static ALL: LazyLock<Vec<(String, Vec<Drawing>)>> = LazyLock::new(|| {
        let of = |(course, text): &(&str, &str)| {
            let lessons = parse(text).unwrap_or_default().into_iter();
            lessons
                .map(|(lesson, drawings)| (format!("{course}/{lesson}"), drawings))
                .collect::<Vec<_>>()
        };
        FILES.iter().flat_map(of).collect()
    });
    ALL.iter().find(|(id, _)| id == lesson).map_or(&[], |(_, d)| d)
}
