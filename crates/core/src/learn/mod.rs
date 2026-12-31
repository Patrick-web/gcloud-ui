//! Learn: courses of written lessons, each read from a file.

mod course;
mod written;

pub use course::{Course, Cover, Part, courses};
pub use written::{Block, Choice, Lesson, Section, Source, Turn, lessons, plain};

#[cfg(test)]
mod tests;
