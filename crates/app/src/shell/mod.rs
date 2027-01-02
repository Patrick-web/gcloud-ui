//! The window around the tools: project, login, palette, settings.

mod about_section;
pub mod actions;
mod commands;
pub mod components;
mod copies;
mod guide;
mod learn;
mod palette;
mod path;
pub mod questions;
mod rail;
mod sample_grid;
mod sample_queries;
mod sample_query;
mod sample_rows;
mod settings_view;
mod setup;
mod shortcuts;
pub mod state;
mod status;
mod switcher;
mod title_bar;
mod update_section;
mod view;
pub mod welcome;
mod whats_new;

pub use view::Shell;
