//! Lessons: each is a file of words, pictures, moves and choices, and this is where somebody is in one.

mod course;
mod diagram;
mod file;
mod scene;

pub use course::{Course, Cover, Part, Planned, courses};
pub use diagram::{
    BOARD, BUBBLE, COLUMNS, Item, MESSAGE, Mark, ROW, Rect, UNKNOWN, ZONE, describe, place_bubble, speaker_box, tail_to,
};
pub use file::{Choice, GoesOn, Move, Script, Step, Table, scripts};
pub use scene::{Gate, Request, Scene};

/// Where somebody is in a lesson, and what they picked on this step.
#[derive(Debug, Clone, PartialEq)]
pub struct Lesson {
    script: &'static Script,
    step: usize,
    /// Which move of the step is shown.
    beat: usize,
    picked: Option<usize>,
}

impl Lesson {
    pub fn new(script: &'static Script, step: usize) -> Self {
        Self {
            script,
            step: step.min(script.steps.len() - 1),
            beat: 0,
            picked: None,
        }
    }

    pub fn script(&self) -> &'static Script {
        self.script
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn beat(&self) -> usize {
        self.beat
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    pub fn is_last(&self) -> bool {
        self.step + 1 == self.script.steps.len()
    }

    fn page(&self) -> &'static Step {
        &self.script.steps[self.step]
    }

    pub fn title(&self) -> &'static str {
        &self.page().title
    }

    pub fn about(&self) -> &'static str {
        &self.page().about
    }

    /// What can be picked on this step.
    pub fn choices(&self) -> &'static [Choice] {
        &self.page().choices
    }

    pub fn pick(&mut self, choice: usize) {
        if choice < self.choices().len() {
            self.picked = Some(choice);
            self.beat = 0;
        }
    }

    fn chosen(&self) -> Option<&'static Choice> {
        self.choices().get(self.picked?)
    }

    /// The moves to step through: those of the pick, when the step asks for one.
    pub fn moves(&self) -> &'static [Move] {
        match self.chosen() {
            Some(choice) => &choice.moves,
            None => &self.page().moves,
        }
    }

    pub fn now(&self) -> Option<&'static Move> {
        self.moves().get(self.beat)
    }

    /// Whether this is the last move, or there are none.
    pub fn at_end(&self) -> bool {
        self.beat + 1 >= self.moves().len()
    }

    /// The answer to what was picked. It waits for the moves to be seen.
    pub fn verdict(&self) -> Option<&'static Choice> {
        self.chosen().filter(|_| self.at_end())
    }

    pub fn can_go_on(&self) -> bool {
        if !self.at_end() {
            return true;
        }
        match self.page().goes_on {
            GoesOn::Always => true,
            GoesOn::Picked => self.picked.is_some(),
            GoesOn::Right => self.chosen().is_some_and(|c| c.right),
        }
    }

    /// One move, then the next step. From the last it starts again.
    pub fn on(&mut self) {
        if !self.can_go_on() {
        } else if !self.at_end() {
            self.beat += 1;
        } else {
            *self = Self::new(self.script, (self.step + 1) % self.script.steps.len());
        }
    }

    pub fn back(&mut self) {
        if self.beat > 0 {
            self.beat -= 1;
        } else if self.step > 0 {
            *self = Self::new(self.script, self.step - 1);
            self.beat = self.moves().len().saturating_sub(1);
        }
    }

    /// The picture of a step drawn as a gate.
    pub fn scene(&self) -> Option<&'static Scene> {
        self.chosen()
            .and_then(|c| c.picture.as_ref())
            .or(self.page().picture.as_ref())
    }

    /// The pieces on the board of a step drawn as a diagram.
    pub fn items(&self) -> Vec<&'static Item> {
        let names = match self.now() {
            Some(now) => &now.show,
            None => &self.page().still,
        };
        names.iter().flat_map(|n| &self.script.pieces[n]).collect()
    }

    /// Who has colour now, and whether they get it only when the message reaches them.
    pub fn lit(&self, id: &str) -> Option<bool> {
        let has = |list: &[String]| list.iter().any(|x| x == id);
        match self.now() {
            Some(now) if has(&now.late) => Some(true),
            Some(now) => has(&now.lit).then_some(false),
            None => has(&self.page().lit).then_some(false),
        }
    }

    /// Who has colour on a step that has no move to show.
    pub fn still_lit(&self) -> &'static [String] {
        &self.page().lit
    }

    /// The closing table that takes the place of a picture.
    pub fn summary(&self) -> Option<&'static Table> {
        self.page().summary.as_ref()
    }

    /// The closing answer that stands under the picture.
    pub fn answer(&self) -> Option<&'static Table> {
        self.page().answer.as_ref()
    }

    /// For the course list.
    pub fn progress(step: usize, of: usize) -> String {
        match step.min(of - 1) {
            0 => "Not started".into(),
            n if n + 1 == of => "Done".into(),
            n => format!("On step {} of {of}", n + 1),
        }
    }
}

#[cfg(test)]
mod tests;
