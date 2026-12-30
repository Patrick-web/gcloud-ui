//! What is on screen as a file for a spreadsheet, for every page. A file that lacks something says so
//! in its name, in its last line and on screen.

use crate::load::{self, Load};
use crate::ui::actions::Export;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::{disk, notice};
use cloud_core::{CloudError, Remote};
use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::{App, Context, Window};
use std::path::PathBuf;

pub const LABEL: &str = "Export the list to a CSV file";

/// The longest name, in bytes. The disk takes 255, and "not complete" and a number come after it.
const LONGEST: usize = 180;

pub struct Sheet {
    /// The name of the file, without its ending.
    pub name: String,
    /// How much it holds, in words.
    pub count: String,
    pub text: String,
    pub whole: bool,
}

pub trait Exports: Sized + 'static {
    /// The name that the keys of the tool are bound to.
    const KEYS: &'static str;

    fn saving(&self) -> &Load<()>;
    fn saving_mut(&mut self) -> &mut Load<()>;
    /// There is something to write.
    fn ready(&self, cx: &App) -> bool;
    fn sheet(&self, cx: &App) -> Sheet;
}

/// All reasons why something is missing, as one text.
pub fn lacks(all: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let all: Vec<String> = all.into_iter().flatten().collect();
    (!all.is_empty()).then(|| all.join(" "))
}

fn can<V: Exports>(view: &V, cx: &App) -> bool {
    view.ready(cx) && !matches!(view.saving().value, Remote::Loading)
}

pub fn button<V: Exports>(view: &V, cx: &Context<V>) -> Button {
    Button::new("export")
        .fitted()
        .outline()
        .icon(IconName::Download)
        .label("Export")
        .disabled(!can(view, cx))
        .tooltip_with_action(LABEL, &Export, Some(V::KEYS))
        .on_click(cx.listener(|view, _, window, cx| save(view, window, cx)))
}

/// An account of another cloud has slashes in its name.
fn file_name(name: &str, whole: bool) -> String {
    let safe = |c: char| {
        if matches!(c, '/' | ':') || c.is_control() {
            '-'
        } else {
            c
        }
    };
    let mut name: String = name.chars().map(safe).collect();
    name.truncate(name.floor_char_boundary(LONGEST));
    let end = if whole { "" } else { ", not complete" };
    format!("{name}{end}.csv")
}

/// What every message of an export is about, so the next one takes its place.
const EXPORTED: &str = "the newest export of a list";

pub fn save<V: Exports>(view: &mut V, window: &mut Window, cx: &mut Context<V>) {
    if !can(view, cx) {
        return;
    }
    let Sheet {
        name,
        count,
        text,
        whole,
    } = view.sheet(cx);
    let target = disk::whole_path(&disk::downloads(cx)).join(file_name(&name, whole));
    // A disk that fails says nothing about the connection, so its error is part of the answer.
    let work = async move { Ok(disk::save(&target, &text)) };
    let handle = window.window_handle();
    let tell = move |_: &mut V, saved: Result<PathBuf, CloudError>, cx: &mut Context<V>| {
        let tell = move |window: &mut Window, cx: &mut App| match saved {
            Ok(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let text = format!("Exported {count} to “{name}”.");
                let show = move |_: &mut Window, cx: &mut App| cx.reveal_path(&path);
                let said = match whole {
                    true => (Tone::Good, text),
                    false => (
                        Tone::Warning,
                        format!("{text} The list is not complete. The last line of the file says why."),
                    ),
                };
                // One message for the newest export: several would cover the end of the list.
                notice::offer(EXPORTED.into(), said, (cloud_core::platform::REVEAL, show), window, cx);
            }
            Err(e) => {
                let text = format!(
                    "The list could not be exported. {} Nothing was written.",
                    e.explanation()
                );
                notice::failed(text, window, cx);
            }
        };
        cx.defer(move |cx| {
            handle.update(cx, |_, window, cx| tell(window, cx)).ok();
        });
    };
    load::start_with(view, cx, V::saving_mut, work, tell);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_never_a_path_and_never_too_long() {
        assert_eq!(file_name("Roles of a/b:c", true), "Roles of a-b-c.csv");
        let long = file_name(&"é".repeat(400), false);
        assert!(long.len() < 220 && long.ends_with("é, not complete.csv"), "{long}");
    }
}
