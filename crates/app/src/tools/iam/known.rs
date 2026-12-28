//! What the logs said before. An entry of a log never changes, so what was read once stays true, also
//! when Google does not answer the next question. Nothing here draws.

use cloud_core::iam::log::{Ask, Change, Track};
use time::{Duration, OffsetDateTime};

/// One log, as far as it was read for one question.
struct Past {
    ask: Ask,
    began: OffsetDateTime,
    track: Track,
}

#[derive(Default)]
pub struct Pasts(Vec<Past>);

/// What is known of one log from earlier questions.
pub struct Known {
    pub changes: Vec<Change>,
    /// When the oldest part was read.
    pub at: OffsetDateTime,
    /// How far back is certain, together with what was read now. `None` when only a part is known.
    pub reached: Option<OffsetDateTime>,
    /// The whole time that is asked for is known.
    pub done: bool,
}

/// Every answer to `one` is an answer to `other` as well, apart from the time.
fn within(one: &Ask, other: &Ask) -> bool {
    let text = other.text.trim();
    one.of == other.of
        && (other.about.is_none() || one.about == other.about)
        && (text.is_empty() || (one.text.trim() == text && one.roles.iter().all(|r| other.roles.contains(r))))
}

impl Pasts {
    pub fn note(&mut self, ask: &Ask, began: OffsetDateTime, track: &Track) {
        let Some(reached) = track.reached(ask) else { return };
        // What reaches further back than the new answer is still needed.
        self.0.retain(|p| {
            let alike = p.track.level.same(&track.level) && within(&p.ask, ask) && within(ask, &p.ask);
            let further = p.track.reached(&p.ask).is_some_and(|t| t < reached);
            let shorter = track.done() && p.ask.back.days() <= ask.back.days();
            !alike || (further && !shorter)
        });
        self.0.push(Past {
            ask: ask.clone(),
            began,
            track: track.clone(),
        });
    }

    /// Something was read before.
    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// What earlier answers add to a log that can't be read, or not to its end.
    pub fn of(&self, ask: &Ask, began: OffsetDateTime, track: &Track) -> Option<Known> {
        let start = began - Duration::days(ask.back.days());
        let useful = |p: &&Past| p.track.level.same(&track.level) && p.ask.of == ask.of;
        let mut pasts: Vec<&Past> = self.0.iter().filter(useful).collect();
        pasts.sort_by_key(|p| std::cmp::Reverse(p.began));

        // Only a question that was as wide says that nothing else was there, and only when it is
        // certain which of its answers are meant now.
        let covers = |p: &&&Past| within(ask, &p.ask) && (ask.exact() || within(&p.ask, ask));
        let mut reached = track.reached(ask);
        let mut at: Option<OffsetDateTime> = None;
        for past in pasts.iter().filter(covers) {
            let joins = reached.is_none_or(|t| t <= past.began);
            let far = past.track.reached(&past.ask).filter(|_| joins);
            if let Some(far) = far.filter(|far| reached.is_none_or(|t| *far < t)) {
                (reached, at) = (Some(far), Some(past.began));
            }
        }
        let mut changes: Vec<Change> = vec![];
        for past in pasts {
            let answers = within(&past.ask, ask);
            let new = |c: &&Change| {
                (answers || ask.finds(c))
                    && c.at.is_none_or(|t| t >= start)
                    && !track.changes.iter().chain(&changes).any(|k| k.id == c.id)
            };
            let new: Vec<Change> = past.track.changes.iter().filter(new).cloned().collect();
            if !new.is_empty() {
                at = Some(at.map_or(past.began, |t| t.min(past.began)));
            }
            changes.extend(new);
        }
        Some(Known {
            changes,
            at: at?,
            reached,
            done: reached.is_some_and(|t| t <= start),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_core::iam::Level;
    use cloud_core::iam::log::{About, Back, Page};
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-12-27 12:00 UTC);

    fn entry(id: &str, at: OffsetDateTime) -> Change {
        let at = at.format(&time::format_description::well_known::Rfc3339).unwrap();
        Change::read(serde_json::json!({"insertId": id, "timestamp": at}))
    }

    fn ask(back: Back) -> Ask {
        Ask { back, ..Ask::default() }
    }

    /// A log that was read to the end of the time.
    fn read(ask: &Ask, began: OffsetDateTime, days: &[i64]) -> Track {
        let mut track = Track::new(Level::project("p"), began);
        let changes = days.iter().map(|d| entry(&d.to_string(), NOW - Duration::days(*d)));
        track.take(
            ask,
            Page {
                changes: changes.collect(),
                next: None,
            },
        );
        while track.step(ask).is_some() {
            track.take(ask, Page::default());
        }
        track
    }

    fn unread() -> Track {
        Track::new(Level::project("p"), NOW)
    }

    #[test]
    fn a_shorter_time_is_known_whole_and_a_longer_one_in_part() {
        let mut pasts = Pasts::default();
        let (began, month) = (NOW - Duration::minutes(5), ask(Back::Month));
        pasts.note(&month, began, &read(&month, began, &[1, 20]));
        let week = pasts.of(&ask(Back::Week), NOW, &unread()).unwrap();
        assert_eq!(week.changes.len(), 1, "the other is too old");
        assert!(week.done && week.at == began);
        let all = pasts.of(&ask(Back::All), NOW, &unread()).unwrap();
        assert_eq!(all.changes.len(), 2);
        assert!(!all.done && all.reached == Some(began - Duration::days(30)));
    }

    #[test]
    fn a_narrow_answer_never_says_that_nothing_else_was_there() {
        let keys = Ask {
            about: Some(About::ALL[0]),
            ..ask(Back::Week)
        };
        let mut pasts = Pasts::default();
        pasts.note(&keys, NOW, &read(&keys, NOW, &[1]));
        let known = pasts.of(&ask(Back::Week), NOW, &unread()).unwrap();
        assert_eq!(known.changes.len(), 1);
        assert!(known.reached.is_none() && !known.done);
    }

    #[test]
    fn a_wide_answer_says_what_a_narrow_question_finds() {
        let week = ask(Back::Week);
        let of = |id: &str, method: &str, address: &str| {
            Change::read(serde_json::json!({
                "insertId": id,
                "timestamp": "2026-12-26T12:00:00Z",
                "protoPayload": {
                    "serviceName": "iam.googleapis.com",
                    "methodName": format!("google.iam.admin.v1.{method}"),
                    "requestMetadata": {"callerIp": address},
                    "authenticationInfo": {"principalEmail": "Mara@northwind.example"},
                },
            }))
        };
        let mut track = Track::new(Level::project("p"), NOW);
        let changes = vec![
            of("key", "CreateServiceAccountKey", "203.0.113.77"),
            of("account", "CreateServiceAccount", "203.0.113.7"),
        ];
        track.take(&week, Page { changes, next: None });
        let mut pasts = Pasts::default();
        pasts.note(&week, NOW, &track);
        let known = |about: Option<About>, text: &str| {
            let ask = Ask {
                about,
                text: text.into(),
                ..week.clone()
            };
            let known = pasts.of(&ask, NOW, &unread())?;
            let ids = known
                .changes
                .iter()
                .map(|c| c.id.split('|').nth(1).unwrap().to_string());
            Some((ids.collect::<Vec<_>>(), known.done))
        };
        // A kind and an address are certain, so what is not among them is not there.
        assert_eq!(known(Some(About::Keys), ""), Some((vec!["key".into()], true)));
        assert_eq!(known(Some(About::Accounts), ""), Some((vec!["account".into()], true)));
        assert_eq!(known(Some(About::Roles), ""), Some((vec![], true)));
        assert_eq!(known(None, "203.0.113.7"), Some((vec!["account".into()], true)));
        // Google can find a text where this app does not look.
        assert_eq!(
            known(None, "mara@"),
            Some((vec!["key".into(), "account".into()], false))
        );
        assert_eq!(known(None, "nobody"), None);
    }

    #[test]
    fn a_time_that_nobody_read_is_never_bridged() {
        let week = ask(Back::Week);
        let began = NOW - Duration::days(3);
        let mut pasts = Pasts::default();
        pasts.note(&week, began, &read(&week, began, &[4]));
        // One page came, back to one day ago. Two days between are open.
        let mut track = unread();
        let page = Page {
            changes: vec![entry("new", NOW - Duration::days(1))],
            next: Some("more".into()),
        };
        track.take(&week, page);
        let known = pasts.of(&week, NOW, &track).unwrap();
        assert_eq!(known.changes.len(), 1);
        assert!(!known.done && known.reached == Some(NOW - Duration::days(1)));
    }

    #[test]
    fn a_new_answer_takes_the_place_of_the_old_one_but_not_of_what_goes_further() {
        let mut pasts = Pasts::default();
        for back in [Back::Month, Back::Week, Back::Week] {
            pasts.note(&ask(back), NOW, &read(&ask(back), NOW, &[1]));
        }
        assert_eq!(pasts.0.len(), 2);
        pasts.note(&ask(Back::Month), NOW, &read(&ask(Back::Month), NOW, &[1]));
        assert_eq!(pasts.0.len(), 1);
    }
}
