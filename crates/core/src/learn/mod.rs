//! Learn: courses of written lessons, each read from a file.

mod course;
mod draw;
mod written;

pub use course::{Course, Cover, Part, courses};
pub use draw::{COLUMNS, Drawing, Kind, Line, Marks, Place, ROWS, Thing, drawings};
pub use written::{Block, Choice, Lesson, Section, Source, Turn, lessons, plain};

#[cfg(test)]
mod tests;
