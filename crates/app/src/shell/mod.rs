//! The window around the tools: project, login, palette, settings.

pub mod actions;
mod palette;
mod settings_view;
mod setup;
mod shortcuts;
pub mod state;
mod switcher;
mod view;

pub use view::Shell;
