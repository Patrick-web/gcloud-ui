//! The window around the tools: project, login, palette, settings.

pub mod actions;
mod commands;
mod palette;
pub mod questions;
mod settings_view;
mod setup;
mod shortcuts;
pub mod state;
mod switcher;
mod title_bar;
mod view;

pub use view::Shell;
