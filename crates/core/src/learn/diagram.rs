//! The diagram picture: pieces on a board 900 wide and 360 high, the room each takes, and where the
//! bubble of a speaker goes so that it covers none of them.

use serde::Deserialize;

pub const BOARD: (f32, f32) = (900., 360.);
/// A zone is a box of this size.
pub const ZONE: (f32, f32) = (240., 96.);
/// The place for a database that nobody has chosen yet.
pub const UNKNOWN: (f32, f32) = (120., 100.);
/// The columns and rows of a table.
pub const COLUMNS: [f32; 3] = [70., 70., 60.];
pub const ROW: f32 = 28.;
/// A message travels as a picture of this size, with its words under it.
pub const MESSAGE: f32 = 26.;
/// The width of a speech bubble.
pub const BUBBLE: f32 = 240.;
/// A letter, on average, and a line of 14 pixel text, when the board is at its smallest.
const LETTER: f32 = 9.;
const LINE: f32 = 25.;
const AIR: f32 = 8.;
const STEP: f32 = 6.;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Off,
    Done,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Item {
    Figure {
        id: String,
        icon: String,
        at: (f32, f32),
        size: f32,
        name: String,
        #[serde(default)]
        sub: String,
        #[serde(default)]
        off: bool,
    },
    Zone {
        id: String,
        at: (f32, f32),
        name: String,
        sub: String,
        #[serde(default)]
        off: bool,
        #[serde(default)]
        done: bool,
    },
    Wire {
        from: (f32, f32),
        to: (f32, f32),
    },
    Message {
        icon: String,
        from: (f32, f32),
        to: (f32, f32),
        #[serde(default)]
        text: String,
    },
    /// A few words over somebody.
    Note {
        at: (f32, f32),
        text: String,
    },
    Unknown {
        at: (f32, f32),
        text: String,
    },
    Table {
        at: (f32, f32),
        head: [String; 3],
        rows: Vec<[String; 3]>,
        /// The rows that are picked out.
        #[serde(default)]
        hits: Vec<usize>,
    },
    Mark {
        icon: Mark,
        at: (f32, f32),
        size: f32,
    },
}

/// A place on the board.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn around((x, y): (f32, f32), w: f32, h: f32) -> Self {
        Self {
            x: x - w / 2.,
            y: y - h / 2.,
            w,
            h,
        }
    }

    pub fn overlap(&self, other: &Rect) -> f32 {
        let across = (self.x + self.w).min(other.x + other.w) - self.x.max(other.x);
        let down = (self.y + self.h).min(other.y + other.h) - self.y.max(other.y);
        across.max(0.) * down.max(0.)
    }
}

fn wide(text: &str) -> f32 {
    text.chars().count() as f32 * LETTER
}

impl Item {
    /// The room it takes. A wire takes none: a bubble may cross one.
    pub fn room(&self) -> Vec<Rect> {
        match self {
            Item::Figure {
                at, size, name, sub, ..
            } => {
                let under = at.1 + size / 2. + 2.;
                let lines = if sub.is_empty() { 1. } else { 2. };
                let across = wide(name).max(wide(sub));
                vec![
                    Rect::around(*at, *size, *size),
                    Rect::around((at.0, under + lines * LINE / 2.), across, lines * LINE),
                ]
            }
            Item::Zone { at, .. } => vec![Rect {
                x: at.0,
                y: at.1,
                w: ZONE.0,
                h: ZONE.1,
            }],
            Item::Wire { .. } => vec![],
            // Where it stops.
            Item::Message { to, text, .. } => vec![Rect::around(
                (to.0, to.1 + LINE / 2.),
                wide(text).max(MESSAGE),
                MESSAGE + LINE,
            )],
            Item::Note { at, text } => vec![Rect::around(*at, wide(text) + 28., 34.)],
            Item::Unknown { at, text } => vec![
                Rect {
                    x: at.0,
                    y: at.1,
                    w: UNKNOWN.0,
                    h: UNKNOWN.1,
                },
                Rect::around((at.0 + UNKNOWN.0 / 2., at.1 + UNKNOWN.1 + LINE), wide(text), LINE),
            ],
            Item::Table { at, rows, .. } => vec![Rect {
                x: at.0,
                y: at.1,
                w: COLUMNS.iter().sum(),
                h: ROW * (rows.len() + 1) as f32,
            }],
            Item::Mark { at, size, .. } => vec![Rect::around(*at, *size, *size)],
        }
    }

    fn id(&self) -> Option<&str> {
        match self {
            Item::Figure { id, .. } | Item::Zone { id, .. } => Some(id),
            _ => None,
        }
    }
}

/// The picture of whoever speaks, and their name.
pub fn speaker_box<'a>(items: &[&'a Item], by: &str) -> Option<(Rect, &'a str)> {
    let item = items.iter().copied().find(|i| i.id() == Some(by))?;
    let name = match item {
        Item::Figure { name, .. } | Item::Zone { name, .. } => name,
        _ => return None,
    };
    Some((item.room()[0], name))
}

/// How high the bubble of a sentence is, with the speaker's name over it.
pub fn bubble_height(say: &str) -> f32 {
    let lines = (wide(say) / (BUBBLE - 36.)).ceil().max(1.);
    LINE * (lines + 1.) + 16.
}

/// The way from a bubble straight to its speaker, and whether it goes up or down. None when the
/// speaker is off to a corner, where a tail would point past it.
fn tail_side(bubble: Rect, speaker: Rect) -> Option<(Rect, bool)> {
    const WIDE: f32 = 32.;
    let shared = |a: f32, aw: f32, b: f32, bw: f32| (a.max(b), (a + aw).min(b + bw) - a.max(b));
    let (x, w) = shared(bubble.x, bubble.w, speaker.x, speaker.w);
    let (y, h) = shared(bubble.y, bubble.h, speaker.y, speaker.h);
    let between = |a: f32, aw: f32, b: f32, bw: f32| ((a + aw).min(b + bw), (a.max(b) - (a + aw).min(b + bw)).max(0.));
    if w >= WIDE {
        let (top, high) = between(bubble.y, bubble.h, speaker.y, speaker.h);
        Some((Rect { x, y: top, w, h: high }, true))
    } else if h >= WIDE {
        let (left, across) = between(bubble.x, bubble.w, speaker.x, speaker.w);
        Some((
            Rect {
                x: left,
                y,
                w: across,
                h,
            },
            false,
        ))
    } else {
        None
    }
}

/// The tail's way, when it passes nothing but the speaker.
fn tail_way(taken: &[Rect], bubble: Rect, speaker: Rect) -> Option<(Rect, bool)> {
    let theirs = |r: &Rect| r.x + AIR == speaker.x && r.y + AIR == speaker.y;
    tail_side(bubble, speaker).filter(|(gap, _)| taken.iter().all(|r| theirs(r) || gap.overlap(r) <= 0.))
}

/// A bubble has a tail only where it points at its speaker and nothing else.
pub fn tail_to(items: &[&Item], bubble: Rect, by: &str) -> Option<(Rect, bool)> {
    let (speaker, _) = speaker_box(items, by)?;
    tail_way(&air_round(items), bubble, speaker)
}

/// Every piece with a little air round it.
fn air_round(items: &[&Item]) -> Vec<Rect> {
    let wider = |r: Rect| Rect {
        x: r.x - AIR,
        y: r.y - AIR,
        w: r.w + AIR * 2.,
        h: r.h + AIR * 2.,
    };
    items.iter().flat_map(|i| i.room()).map(wider).collect()
}

/// Where the bubble goes: as near the speaker as it can while covering nothing, over them before beside
/// them or under them.
pub fn place_bubble(items: &[&Item], by: &str, say: &str) -> Rect {
    let (w, h) = (BUBBLE, bubble_height(say));
    let at = |x: f32, y: f32| Rect { x, y, w, h };
    // Without a speaker in the picture it stands as near the foot as it can.
    let foot = Rect {
        x: BOARD.0 / 2.,
        y: BOARD.1,
        w: 0.,
        h: 0.,
    };
    let speaker = speaker_box(items, by).map_or(foot, |(r, _)| r);
    let taken = air_round(items);
    let cost = |place: &Rect| {
        // A piece itself counts for far more than the air round it.
        let covered: f32 = items.iter().flat_map(|i| i.room()).map(|r| place.overlap(&r)).sum();
        let close: f32 = taken.iter().map(|r| place.overlap(r)).sum();
        let across = (speaker.x - place.x - w).max(place.x - speaker.x - speaker.w).max(0.);
        let down = (speaker.y - place.y - h).max(place.y - speaker.y - speaker.h).max(0.);
        let aside = (place.x + w / 2. - speaker.x - speaker.w / 2.).abs();
        let under = if place.y > speaker.y { 30. } else { 0. };
        // Rather where a tail can reach.
        let astray = if tail_way(&taken, *place, speaker).is_some() {
            0.
        } else {
            400.
        };
        covered * 1_000_000. + close * 100. + astray + across.hypot(down) * 4. + aside + under
    };
    let columns = ((BOARD.0 - w) / STEP) as usize;
    let rows = ((BOARD.1 - h) / STEP) as usize;
    (0..=columns)
        .flat_map(|x| (0..=rows).map(move |y| at(x as f32 * STEP, y as f32 * STEP)))
        .min_by(|a, b| cost(a).total_cmp(&cost(b)))
        .unwrap_or_else(|| at(0., 0.))
}

/// The picture in words, for whoever can't see it.
pub fn describe(items: &[&Item]) -> String {
    let said = items.iter().filter_map(|item| match item {
        Item::Figure { name, sub, off, .. } | Item::Zone { name, sub, off, .. } => {
            let mut said = name.clone();
            if !sub.is_empty() {
                said = format!("{said}, {sub}");
            }
            // The zones say so in their own words.
            if *off && !matches!(item, Item::Zone { .. }) {
                said.push_str(", off");
            }
            if matches!(item, Item::Zone { done: true, .. }) {
                said.push_str(", saved");
            }
            Some(said)
        }
        Item::Message { text, .. } if !text.is_empty() => Some(format!("A message: {text}")),
        Item::Note { text, .. } | Item::Unknown { text, .. } => Some(text.clone()),
        Item::Table { head, rows, hits, .. } => {
            let line = |(i, row): (usize, &[String; 3])| {
                let picked = if hits.contains(&i) { ", picked out" } else { "" };
                format!("{}{picked}", row.join(" "))
            };
            let rows: Vec<_> = rows.iter().enumerate().map(line).collect();
            Some(format!("A table of {}: {}", head.join(", "), rows.join("; ")))
        }
        _ => None,
    });
    said.map(|s| format!("{}.", s.trim_end_matches(['.', '?'])))
        .collect::<Vec<_>>()
        .join(" ")
}
