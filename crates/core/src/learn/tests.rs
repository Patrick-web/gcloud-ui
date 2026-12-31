use super::*;

const GUESS: usize = 1;
const FIX: usize = 4;
/// The smallest role that works.
const VIEWER: usize = 1;

fn sam(step: usize) -> Lesson {
    Lesson::new(&scripts()[0], step)
}

fn spanner(step: usize) -> Lesson {
    Lesson::new(&scripts()[1], step)
}

#[test]
fn a_guess_is_needed_and_then_the_right_role() {
    let mut lesson = sam(GUESS);
    lesson.on();
    assert_eq!(lesson.step(), GUESS);
    lesson.pick(0);
    lesson.on();
    assert_eq!(lesson.step(), GUESS + 1);

    let mut lesson = sam(FIX);
    for wrong in [0, 2, 7] {
        lesson.pick(wrong);
        assert!(!lesson.can_go_on(), "{wrong}");
    }
    lesson.pick(VIEWER);
    assert!(lesson.can_go_on());
}

#[test]
fn it_stays_inside_the_lesson() {
    let mut lesson = sam(99);
    assert!(lesson.is_last());
    lesson.on();
    assert_eq!(lesson.step(), 0);
    lesson.back();
    assert_eq!(lesson.step(), 0);
}

#[test]
fn a_step_change_forgets_the_pick() {
    let mut lesson = sam(GUESS);
    lesson.pick(1);
    lesson.back();
    lesson.on();
    assert_eq!(lesson.picked(), None);
}

#[test]
fn the_course_list_says_how_far_somebody_is() {
    assert_eq!(Lesson::progress(0, 7), "Not started");
    assert_eq!(Lesson::progress(2, 7), "On step 3 of 7");
    assert_eq!(Lesson::progress(6, 7), "Done");
}

#[test]
fn a_step_is_seen_one_move_at_a_time() {
    let mut lesson = spanner(0);
    assert_eq!(lesson.moves().len(), 3);
    lesson.on();
    lesson.on();
    assert_eq!((lesson.step(), lesson.beat()), (0, 2));
    lesson.on();
    assert_eq!((lesson.step(), lesson.beat()), (1, 0));
    lesson.back();
    assert_eq!((lesson.step(), lesson.beat()), (0, 2), "back at the last move");
}

#[test]
fn the_answer_waits_for_the_moves_and_a_wrong_one_without_moves_does_not() {
    let mut lesson = spanner(5);
    lesson.on();
    assert_eq!((lesson.step(), lesson.beat()), (5, 0), "nothing picked yet");
    lesson.pick(0);
    assert!(lesson.verdict().is_none());
    for _ in 0..3 {
        lesson.on();
    }
    assert!(lesson.verdict().is_some_and(|c| c.right));

    let mut lesson = spanner(6);
    lesson.pick(0);
    assert!(lesson.verdict().is_some_and(|c| !c.right));
    assert!(!lesson.can_go_on());
}

/// The check that a lesson file has to pass: every name in it exists, and no text is too long.
#[test]
fn every_lesson_file_holds_together() {
    for script in scripts() {
        for (n, step) in script.steps.iter().enumerate() {
            let here = format!("{} step {}", script.id, n + 1);
            assert!(step.title.chars().count() <= 40, "{here}: title");
            assert!(step.about.chars().count() <= 110, "{here}: about");
            assert!(
                step.goes_on == GoesOn::Always || !step.choices.is_empty(),
                "{here}: nothing to pick"
            );
            assert!(
                step.goes_on != GoesOn::Right || step.choices.iter().any(|c| c.right),
                "{here}: no right choice"
            );
            let moves = step.moves.iter().chain(step.choices.iter().flat_map(|c| &c.moves));
            let pieces = moves.clone().flat_map(|m| &m.show).chain(&step.still);
            for name in pieces {
                assert!(script.pieces.contains_key(name), "{here}: no piece called {name}");
            }
            for m in moves {
                assert!(m.say.chars().count() <= 70, "{here}: {}", m.say);
            }
            for c in &step.choices {
                assert!(c.answer.chars().count() <= 100, "{here}: {}", c.answer);
            }
        }
    }
}

/// Every picture that can be reached, with each pick.
fn every_move(lesson: usize) -> Vec<Lesson> {
    let script = &scripts()[lesson];
    let mut all = vec![];
    for step in 0..script.steps.len() {
        let start = Lesson::new(script, step);
        let picks: Vec<_> = match start.choices().len() {
            0 => vec![None],
            n => (0..n).map(Some).collect(),
        };
        for pick in picks {
            let mut at = start.clone();
            if let Some(i) = pick {
                at.pick(i);
            }
            all.push(at.clone());
            while !at.at_end() {
                at.on();
                all.push(at.clone());
            }
        }
    }
    all
}

#[test]
fn no_bubble_covers_a_piece_of_its_picture() {
    let mut faults = vec![];
    for lesson in every_move(1) {
        let Some(now) = lesson.now() else { continue };
        if now.by.is_empty() {
            continue;
        }
        let items = lesson.items();
        let bubble = place_bubble(&items, &now.by, &now.say);
        let covered: f32 = items.iter().flat_map(|i| i.room()).map(|r| bubble.overlap(&r)).sum();
        if covered > 0. {
            faults.push(format!(
                "step {} move {}: {}",
                lesson.step() + 1,
                lesson.beat() + 1,
                now.say
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_bubble_has_a_tail_only_straight_to_its_speaker() {
    let figure = |id: &str, y: f32| Item::Figure {
        id: id.into(),
        icon: "person".into(),
        at: (120., y),
        size: 40.,
        name: "A".into(),
        sub: String::new(),
        off: false,
    };
    let items = [figure("a", 220.), figure("b", 120.)];
    let items: Vec<&Item> = items.iter().collect();
    let (speaker, _) = speaker_box(&items, "a").unwrap();
    let beside = Rect {
        x: speaker.x + speaker.w + 20.,
        ..speaker
    };
    let past_b = Rect {
        x: speaker.x,
        y: 0.,
        w: 200.,
        h: 60.,
    };
    let corner = Rect {
        x: 600.,
        y: 0.,
        w: 200.,
        h: 60.,
    };
    assert!(tail_to(&items, beside, "a").is_some());
    assert!(tail_to(&items, past_b, "a").is_none());
    assert!(tail_to(&items, corner, "a").is_none());
}

#[test]
fn every_written_lesson_is_in_one_course_and_every_course_holds_together() {
    let mut listed = vec![];
    for course in courses() {
        for lesson in course.lessons() {
            if let Some(id) = &lesson.id {
                let script = lesson.script().unwrap_or_else(|| panic!("{id} has no file"));
                assert_eq!(lesson.title, script.title, "{id}");
                listed.push(id.clone());
            }
        }
        // A course that opens has all that its page shows.
        let opens = !course.parts.is_empty();
        assert_eq!(course.cover.is_some(), opens, "{}", course.id);
        assert_eq!(!course.title.is_empty(), opens, "{}", course.id);
        assert_eq!(!course.about.is_empty(), opens, "{}", course.id);
        assert_eq!(!course.can.is_empty(), opens, "{}", course.id);
    }
    let written: Vec<_> = scripts().iter().map(|s| s.id.clone()).collect();
    assert_eq!(listed, written);
}
