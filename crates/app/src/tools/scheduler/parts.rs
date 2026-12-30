//! What the three pages of the tool share: the switch between the two lists, the pages that stand
//! for a list that can't be read, and how a state and an outcome look in a cell.

use super::state::{Memory, Place, View};
use crate::ui::browse::Go;
use crate::ui::columns;
use crate::ui::controls::{Fitted as _, Tone, folder_tabs};
use crate::ui::listing::Item;
use crate::ui::listing::{Listing, Note};
use crate::ui::{self, access, states};
use cloud_core::CloudError;
use cloud_core::denied::{Sort, Unread};
use cloud_core::format::{ago, parse_time, plural};
use cloud_core::scheduling::{Outcome, State};
use cloud_gcp::Missed;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter};
use time::OffsetDateTime;

/// The switch between the jobs and the queues.
pub fn switch<V: EventEmitter<Go<Place>> + 'static>(shown: View, cx: &mut Context<V>) -> AnyElement {
    let page = cx.entity().downgrade();
    let ways = [(View::Jobs, "Scheduled jobs"), (View::Queues, "Task queues")];
    folder_tabs("scheduler-view", ways, shown, move |view, _, cx| {
        let view = *view;
        page.update(cx, |_, cx| cx.emit(Go(Place::view(view)))).ok();
    })
    .into_any_element()
}

/// The locations that could not be read, as one line.
pub fn missed(what: &str, missed: &[Missed]) -> Option<String> {
    let first = missed.first()?;
    let places: Vec<&str> = missed.iter().map(|m| m.location.as_str()).collect();
    Some(format!(
        "The {what} of {} could not be read. {}",
        places.join(", "),
        first.error.explanation()
    ))
}

/// Why a list of the project can't be read.
pub fn failed(
    project: &str,
    (title, what): (&'static str, &'static str),
    e: &CloudError,
    retry: ui::Handler,
    cx: &App,
) -> AnyElement {
    let Some(permission) = access::permission(e) else {
        return states::error("scheduler-error", e, retry, cx).into_any_element();
    };
    let report = access::Report {
        what,
        places: vec![Unread {
            sort: Sort::Project,
            name: project.to_string(),
            id: format!("projects/{project}"),
            permission: Some(permission.to_string()),
            why: e.explanation(),
        }],
    };
    access::barred("scheduler-barred", title, &report, &retry, cx)
}

/// A project that has none of them, with the command that makes one.
pub fn none(title: &str, text: &str, command: String, cx: &App) -> AnyElement {
    states::empty(title, text, cx)
        .child(
            Button::new("copy-create")
                .fitted()
                .icon(IconName::Copy)
                .label("Copy the command that creates one")
                .on_click(move |_, _, cx| ui::copy("Command", command.clone(), cx)),
        )
        .into_any_element()
}

pub fn state(state: State) -> Item {
    let (icon, tone) = match state {
        State::Running => (IconName::CircleCheck, Tone::Good),
        State::Paused => (IconName::Pause, Tone::Warning),
        State::Disabled => (IconName::CircleSlash, Tone::Quiet),
        State::Broken => (IconName::CircleX, Tone::Danger),
    };
    Item::text(state.word()).icon(icon).tone(tone)
}

/// How a try ended, in a word or in the words of Google.
pub fn outcome(outcome: &Outcome) -> Item {
    match outcome {
        Outcome::Succeeded => Item::text("Succeeded").icon(IconName::CircleCheck).tone(Tone::Good),
        Outcome::Failed(why) => Item::text(format!("Failed: {why}"))
            .icon(IconName::CircleX)
            .tone(Tone::Danger),
    }
}

/// The same with how long ago it was under it, sorted by that time.
pub fn last_run(result: Option<&Outcome>, when: &str, now: OffsetDateTime) -> Item {
    let Some(result) = result else {
        return Item::text("Never ran").tone(Tone::Quiet);
    };
    match parse_time(when) {
        Some(t) => outcome(result).below(ago(t, now)).ordered(t.unix_timestamp() as f64),
        None => outcome(result),
    }
}

/// `5 jobs in europe-west1 and us-central1`, or `No jobs`. `missed` says that some were not read.
pub fn counted<'a>(
    all: usize,
    (one, many): (&str, &str),
    locations: impl Iterator<Item = &'a str>,
    missed: bool,
) -> String {
    if all == 0 && !missed {
        return format!("No {many}");
    }
    let mut at: Vec<&str> = locations.collect();
    at.sort_unstable();
    at.dedup();
    let mut words = plural(all as i128, one, many);
    if missed {
        words = format!("At least {words}");
    }
    match at[..] {
        [] => words,
        [only] => format!("{words} in {only}"),
        [first, second] => format!("{words} in {first} and {second}"),
        _ => format!("{words} in {} locations", at.len()),
    }
}

/// `shown` as a column, when the tool is not set to lists.
pub fn in_columns(project: &str, listing: &Entity<Listing>, note: Note, cx: &mut App) {
    let column = (!Memory::read(project, cx).list).then_some(note);
    listing.update(cx, |l, cx| l.show_as(column, cx));
}

/// The choice between columns and lists.
pub fn layout<V: 'static>(project: &str, cx: &mut Context<V>) -> impl IntoElement + use<V> {
    let (list, project) = (Memory::read(project, cx).list, project.to_string());
    let page = cx.entity().downgrade();
    columns::choice(list, move |list, _, cx| {
        let list = *list;
        Memory::edit(&project, cx, |m| m.list = list);
        page.update(cx, |_, cx| cx.notify()).ok();
    })
}
