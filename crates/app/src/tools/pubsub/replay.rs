//! Sending picked dead letters back to the topic they were first published to. The client
//! publishes each one and only then removes it from the dead-letter subscription.

use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::prompt::{Confirm, Later};
use cloud_core::format::{plural, short_name};
use cloud_core::pubsub::{Message, Pick, Subscription as Sub, original_topic, receives_dead_letters};
use cloud_gcp::pubsub::Replay;
use gpui_kit::{App, AppContext as _, SharedString, Window};
use std::rc::Rc;

/// Whether messages of this subscription can be sent back at all.
pub fn offered(sub: &Sub, all: &[Sub]) -> bool {
    receives_dead_letters(sub, all)
}

/// What one press of "Send again" would do.
pub struct Plan {
    pub picks: Vec<Pick>,
    /// Why some picked messages stay where they are.
    pub left_out: Option<String>,
}

/// The messages that can be sent, all to one topic. An error says why none can.
pub fn plan<'a>(picked: impl Iterator<Item = &'a Message>, sub: &Sub, all: &[Sub]) -> Result<Plan, String> {
    let (mut picks, mut why) = (Vec::<Pick>::new(), Vec::new());
    for message in picked {
        match original_topic(message, &sub.topic, all) {
            Ok(topic) => picks.push(Pick {
                id: message.id.clone(),
                topic,
            }),
            Err(reason) => why.push(reason),
        }
    }
    if picks.windows(2).any(|pair| pair[0].topic != pair[1].topic) {
        return Err("Pick messages of one topic at a time.".into());
    }
    let left_out = why.first().map(|reason| {
        let many = plural(why.len() as i128, "message is", "messages are");
        format!("{many} not sent. {reason}")
    });
    match (picks.is_empty(), left_out) {
        (true, left_out) => Err(left_out.unwrap_or_else(|| "Nothing is picked.".into())),
        (false, left_out) => Ok(Plan { picks, left_out }),
    }
}

/// Who gets what is published to this topic, in every project.
fn reaches(project: &str, topic: &str, window: &mut Window, cx: &mut App) -> Later {
    let cloud = AppState::cloud(cx);
    let (home, topic) = (project.to_string(), topic.to_string());
    let call = cloud.runtime.clone().run({
        let home = home.clone();
        async move { cloud.pubsub.topic_subscriptions(&home, &topic).await }
    });
    let line = cx.new(|_| SharedString::from("Finding the subscriptions…"));
    let shown = line.downgrade();
    let work = window.spawn(cx, async move |cx| {
        let text = match call.await {
            Ok(all) if all.is_empty() => "No subscription: the messages would be lost.".to_string(),
            Ok(all) => {
                let own = format!("projects/{home}/subscriptions/");
                let names = all.iter().map(|s| s.strip_prefix(&own).unwrap_or(s));
                names.collect::<Vec<_>>().join(", ")
            }
            Err(e) => format!("Not known. {}", e.title()),
        };
        shown.update(cx, |line, _| *line = text.into()).ok();
        cx.update(|window, _| window.refresh()).ok();
    });
    Later {
        line,
        work: Rc::new(work),
    }
}

/// Says what goes where, and asks.
pub fn ask(
    project: &str,
    plan: &Plan,
    done: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(topic) = plan.picks.first().map(|p| p.topic.clone()) else {
        return;
    };
    let name = short_name(&topic).to_string();
    let many = plural(plan.picks.len() as i128, "message", "messages");
    let mut warning = "Every subscription of the topic gets them again.".to_string();
    if let Some(left_out) = &plan.left_out {
        warning = format!("{warning} {left_out}");
    }
    let production = AppState::settings(cx).is_production(project);
    if production {
        warning = format!("This is a production project. {warning}");
    }
    let mut question = Confirm::new(format!("Send {many} again?"), "Send again")
        .fact("Topic", name.clone())
        .fact("Messages", many.clone())
        .later(reaches(project, &topic, window, cx))
        .warning(warning);
    if production {
        question = question.typed(name);
    }
    question.ask(done, window, cx);
}

/// What to say when it is over.
pub fn outcome(result: Result<Replay, cloud_core::CloudError>) -> (Tone, String) {
    match result {
        Ok(Replay { counts, stopped: None }) => {
            let all = counts.not_found == 0 && counts.kept == 0;
            (if all { Tone::Good } else { Tone::Warning }, counts.words())
        }
        Ok(Replay {
            counts,
            stopped: Some(e),
        }) => (Tone::Danger, format!("{} {}", counts.words(), e.explanation())),
        Err(e) => (Tone::Danger, format!("Nothing was sent. {}", e.explanation())),
    }
}
