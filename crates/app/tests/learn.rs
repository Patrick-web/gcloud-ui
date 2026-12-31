//! The Learn section: the course list and its lessons.

use crate::support::{Ui, gcloud, settings_for};
use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, PROD};
use gcloud_ui::shell::welcome;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

fn label(ui: &mut Ui, id: &str) -> String {
    let found = ui.find(id).unwrap_or_else(|| panic!("{id} is not on screen"));
    found.label().unwrap_or_default().to_string()
}

/// Opens Learn from the rail, and moves the mouse off it: an open rail lies over the courses.
fn open_learn(ui: &mut Ui) {
    ui.click("rail-learn");
    ui.with(|w, cx| w.hover("learn-page", cx));
}

/// The first course, opened from the rail.
fn learn(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::open(PROD, cx);
    open_learn(&mut ui);
    ui
}

/// The lesson, on its first step.
fn lesson(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = learn(cx);
    ui.click("learn-lesson-1");
    ui
}

fn step(ui: &mut Ui) -> String {
    label(ui, "learn-step")
}

fn on(ui: &mut Ui, times: usize) {
    for _ in 0..times {
        // Step 2 wants a guess first, steps 5 and 6 the right answer.
        match step(ui).as_str() {
            "Step 2 of 7" => ui.click("learn-choice-1"),
            "Step 5 of 7" | "Step 6 of 7" => ui.click("learn-choice-1"),
            _ => {}
        }
        ui.click("learn-next");
    }
}

#[gpui_kit::test]
fn the_course_list_names_the_course_its_lesson_and_how_far_you_are(cx: &mut TestAppContext) {
    let mut ui = learn(cx);
    assert!(ui.shows("IAM: who can do what"));
    assert_eq!(label(&mut ui, "learn-lesson-1"), "Sam can’t open a file. Not started");
    ui.click("learn-lesson-1");
    on(&mut ui, 2);
    ui.press("escape");
    assert_eq!(
        label(&mut ui, "learn-lesson-1"),
        "Sam can’t open a file. On step 3 of 7"
    );
}

#[gpui_kit::test]
fn next_and_back_move_one_step(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    assert_eq!(step(&mut ui), "Step 1 of 7");
    assert_eq!(label(&mut ui, "learn-title"), "Sam can’t open a file");
    assert!(ui.find("learn-back").is_none(), "there is nothing before the first");
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 2 of 7");
    ui.click("learn-back");
    assert_eq!(step(&mut ui), "Step 1 of 7");
}

#[gpui_kit::test]
fn the_arrows_move_and_the_right_one_waits_when_next_does(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 2 of 7");
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 2 of 7", "no guess yet");
    ui.click("learn-choice-0");
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 3 of 7");
    ui.press("left");
    assert_eq!(step(&mut ui), "Step 2 of 7");
}

#[gpui_kit::test]
fn every_guess_is_answered_and_next_waits_for_one(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    ui.click("learn-next");
    assert!(ui.find("learn-verdict").is_none());
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 2 of 7", "Next is off");
    for (choice, answer) in [
        (
            "learn-choice-0",
            "Not this one. The file is fine. Other people can read it.",
        ),
        ("learn-choice-2", "Not this one. Sam asked for the right file."),
        (
            "learn-choice-1",
            "Right. Google Cloud says no unless something says yes.",
        ),
    ] {
        ui.click(choice);
        assert_eq!(label(&mut ui, "learn-verdict"), answer);
    }
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 3 of 7");
}

#[gpui_kit::test]
fn only_the_smallest_role_that_works_goes_on(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    on(&mut ui, 4);
    assert_eq!(step(&mut ui), "Step 5 of 7");
    for (choice, answer, picture) in [
        (
            "learn-choice-0",
            "Not this one. It works, but Sam can now delete the bucket and every file in it. Too much.",
            "The gate is open.",
        ),
        (
            "learn-choice-2",
            "Not this one. This role only adds files. Sam still can’t read one.",
            "The gate is shut.",
        ),
    ] {
        ui.click(choice);
        assert_eq!(label(&mut ui, "learn-verdict"), answer);
        let shown = label(&mut ui, "learn-picture");
        assert!(shown.contains(picture), "{choice}: {shown}");
        ui.click("learn-next");
        assert_eq!(step(&mut ui), "Step 5 of 7", "{choice} must not go on");
    }
    ui.click("learn-choice-1");
    assert_eq!(
        label(&mut ui, "learn-verdict"),
        "Right. Sam can list and read the files here, and change nothing. It is the smallest one that works."
    );
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 6 of 7");
}

#[gpui_kit::test]
fn a_role_counts_only_on_the_thing_it_was_given_on(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    on(&mut ui, 5);
    let asked = label(&mut ui, "learn-picture");
    assert!(
        asked.contains("northwind-payroll, a bucket with salaries.csv."),
        "{asked}"
    );
    assert!(asked.contains("The gate has not answered yet."), "{asked}");
    ui.click("learn-choice-0");
    assert_eq!(
        label(&mut ui, "learn-verdict"),
        "Not this one. The role was given on northwind-invoices, and nowhere else."
    );
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 6 of 7");
    ui.click("learn-choice-1");
    assert_eq!(
        label(&mut ui, "learn-verdict"),
        "Right. A role counts only on the thing it was given on."
    );
    let shown = label(&mut ui, "learn-picture");
    assert!(shown.contains("The gate is shut."), "{shown}");
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 7 of 7");
}

#[gpui_kit::test]
fn the_last_step_answers_as_a_table_and_starts_again(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    on(&mut ui, 6);
    assert_eq!(
        label(&mut ui, "learn-table"),
        "Who: Sam. Can do what (role): Storage Object Viewer. On which thing: northwind-invoices"
    );
    assert_eq!(label(&mut ui, "learn-next"), "Done");
    ui.click("learn-again");
    assert_eq!(step(&mut ui), "Step 1 of 7");
}

#[gpui_kit::test]
fn done_on_the_last_step_goes_back_to_the_list(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    on(&mut ui, 6);
    ui.click("learn-next");
    assert_eq!(label(&mut ui, "learn-lesson-1"), "Sam can’t open a file. Done");
}

#[gpui_kit::test]
fn the_picture_says_in_words_what_it_shows(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    let mut seen = vec![];
    for _ in 0..7 {
        seen.push(label(&mut ui, "learn-picture"));
        if seen.len() < 7 {
            on(&mut ui, 1);
        }
    }
    let scene = "Sam, a person. Google Cloud, a gate. northwind-invoices, a bucket with invoice-0412.pdf.";
    let other = "Sam, a person. Google Cloud, a gate. northwind-payroll, a bucket with salaries.csv.";
    let stopped = format!("{scene} Sam's request stops at the gate. The gate is shut.");
    let viewer = "Storage Object Viewer, a role: See the list of files, Read a file.";
    assert_eq!(
        seen,
        [
            format!("{stopped} Sam has been given nothing yet."),
            format!("{stopped} Sam has been given nothing yet."),
            format!("{stopped} Key: Read a file. Sam does not have this key."),
            format!(
                "{stopped} Storage Admin, a role: See the list of files, Read a file, \
                 Add or delete a file, Delete the bucket. A role. Sam does not have it yet."
            ),
            format!("{stopped} Sam has been given nothing yet."),
            format!("{other} The gate has not answered yet. {viewer} Given to Sam, on northwind-invoices."),
            format!(
                "{scene} Sam's request reaches the bucket. The gate is open. {viewer} \
                 Given to Sam, on this bucket."
            ),
        ]
    );
}

#[gpui_kit::test]
fn the_step_is_remembered_after_a_restart(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    on(&mut ui, 2);
    assert_eq!(ui.settings().learn_step, 2);
}

#[gpui_kit::test]
fn a_lesson_left_in_the_middle_goes_on_from_there(cx: &mut TestAppContext) {
    let mut settings = settings_for(PROD);
    settings.learn_step = 3;
    let mut ui = Ui::start(settings, None, FakeCloud::start(), cx);
    open_learn(&mut ui);
    ui.click("learn-lesson-1");
    assert_eq!(step(&mut ui), "Step 4 of 7");
}

#[gpui_kit::test]
fn escape_goes_back_to_the_list_and_then_closes(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    ui.press("escape");
    assert!(ui.find("learn-lesson-1").is_some());
    ui.press("escape");
    assert!(ui.find("learn").is_none());
}

#[gpui_kit::test]
fn the_arrows_still_move_after_the_palette_is_closed(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    ui.press("tab");
    ui.press("cmd-k");
    ui.input("Learn");
    // The first clears the search, the second closes the palette.
    ui.press("escape");
    ui.press("escape");
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 2 of 7");
}

#[gpui_kit::test]
fn learn_opens_from_the_palette(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-k");
    ui.input("learn");
    ui.press("enter");
    ui.until("the course list", |w, _| w.try_find("learn-lesson-1").is_some());
}

#[gpui_kit::test]
fn learn_opens_without_a_login(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until("the sign-in page", |w, _| w.try_find("learn-basics").is_some());
    ui.click("learn-basics");
    ui.click("learn-lesson-1");
    assert_eq!(step(&mut ui), "Step 1 of 7");
}

#[gpui_kit::test]
fn the_welcome_offers_to_learn_the_basics(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    gcloud_ui::store::save(dir.path(), &Settings::default()).unwrap();
    let mut ui = Ui::start_after(dir, None, FakeCloud::start(), welcome::on_first_launch, cx);
    for _ in 0..4 {
        ui.click("welcome-next");
    }
    ui.click("welcome-learn");
    assert!(ui.find("welcome-step").is_none());
    assert!(ui.settings().onboarded);
    assert!(ui.find("learn-lesson-1").is_some());
}

/// The second lesson, on its first step.
fn spanner(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = learn(cx);
    ui.click("learn-course-spanner");
    ui.click("learn-lesson-2");
    ui
}

/// The second lesson, on the given step.
fn spanner_at(step: usize, cx: &mut TestAppContext) -> Ui<'_> {
    let mut settings = settings_for(PROD);
    settings.learn_steps.insert("what-is-spanner".into(), step - 1);
    let mut ui = Ui::start(settings, None, FakeCloud::start(), cx);
    open_learn(&mut ui);
    ui.click("learn-course-spanner");
    ui.click("learn-lesson-2");
    ui
}

#[gpui_kit::test]
fn the_list_has_a_second_course_about_spanner(cx: &mut TestAppContext) {
    let mut ui = learn(cx);
    ui.click("learn-course-spanner");
    assert!(ui.shows("Spanner: a database that keeps working"));
    assert_eq!(label(&mut ui, "learn-lesson-2"), "What is Spanner?. Not started");
}

#[gpui_kit::test]
fn a_step_is_seen_one_move_at_a_time_with_who_says_it(cx: &mut TestAppContext) {
    let mut ui = spanner(cx);
    assert_eq!(step(&mut ui), "Step 1 of 8");
    assert_eq!(label(&mut ui, "learn-moves"), "Move 1 of 3");
    assert_eq!(label(&mut ui, "learn-say"), "Sam: Sam presses Buy.");
    assert!(ui.find("learn-back").is_none());
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 1 of 8");
    assert_eq!(
        label(&mut ui, "learn-say"),
        "Browser: The browser sends the order to the shop's server."
    );
    assert!(label(&mut ui, "learn-picture").contains("A message: new order."));
    ui.press("right");
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 2 of 8");
    ui.press("left");
    assert_eq!(label(&mut ui, "learn-moves"), "Move 3 of 3", "back at the last move");
}

#[gpui_kit::test]
fn the_question_is_answered_after_its_moves(cx: &mut TestAppContext) {
    let mut ui = spanner_at(3, cx);
    assert!(label(&mut ui, "learn-picture").contains("101 Ana £12"));
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 3 of 8", "nothing asked yet");
    ui.click("learn-choice-0");
    assert!(ui.find("learn-verdict").is_none());
    for _ in 0..4 {
        ui.click("learn-next");
    }
    assert_eq!(
        label(&mut ui, "learn-verdict"),
        "Right. Only Sam's rows made the trip. Ana's order stayed where it is."
    );
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 4 of 8");
}

#[gpui_kit::test]
fn a_guess_that_misses_is_no_fault_and_says_what_happens_meanwhile(cx: &mut TestAppContext) {
    let mut ui = spanner_at(4, cx);
    ui.click("learn-choice-0");
    assert_eq!(label(&mut ui, "learn-say"), "Meanwhile: The power goes out.");
    assert_eq!(
        label(&mut ui, "learn-verdict"),
        "Not quite. True for one database in one place. Spanner does something else."
    );
    ui.click("learn-next");
    assert_eq!(step(&mut ui), "Step 5 of 8");
}

#[gpui_kit::test]
fn two_zones_off_needs_the_right_answer(cx: &mut TestAppContext) {
    let mut ui = spanner_at(7, cx);
    ui.click("learn-choice-0");
    assert_eq!(
        label(&mut ui, "learn-verdict"),
        "Not this one. One copy could be out of step with the others, and nobody could tell."
    );
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 7 of 8");
    ui.click("learn-choice-1");
    for _ in 0..3 {
        ui.click("learn-next");
    }
    assert_eq!(step(&mut ui), "Step 8 of 8");
}

#[gpui_kit::test]
fn the_picture_says_which_zone_is_off(cx: &mut TestAppContext) {
    let mut ui = spanner_at(6, cx);
    ui.click("learn-choice-1");
    let said = label(&mut ui, "learn-picture");
    assert!(said.contains("Zone B, no power."), "{said}");
    assert!(said.contains("Zone A, a full copy."), "{said}");
}

#[gpui_kit::test]
fn a_move_can_be_played_again_and_keeps_its_place(cx: &mut TestAppContext) {
    let mut ui = spanner(cx);
    ui.click("learn-next");
    assert!(ui.find("learn-picture-turn-0-1-0").is_some());
    ui.click("learn-replay");
    assert!(ui.find("learn-picture-turn-0-1-1").is_some(), "by button");
    ui.press("r");
    assert!(ui.find("learn-picture-turn-0-1-2").is_some(), "by key");
    assert_eq!(label(&mut ui, "learn-moves"), "Move 2 of 3");
}

#[gpui_kit::test]
fn the_last_step_is_a_table_and_the_place_in_each_lesson_is_its_own(cx: &mut TestAppContext) {
    let mut ui = spanner_at(8, cx);
    assert!(ui.shows("two of the three copies must agree"));
    assert!(ui.find("learn-replay").is_none());
    ui.click("learn-next");
    assert_eq!(label(&mut ui, "learn-lesson-2"), "What is Spanner?. Done");
    assert_eq!(label(&mut ui, "learn-course-spanner"), "Spanner, 1 of 5 lessons done");
    ui.click("learn-course-iam");
    assert_eq!(label(&mut ui, "learn-lesson-1"), "Sam can’t open a file. Not started");
}

#[gpui_kit::test]
fn enter_presses_continue_again_and_again(cx: &mut TestAppContext) {
    let mut ui = spanner(cx);
    // All lessons, Play again, Continue.
    for _ in 0..3 {
        ui.press("tab");
    }
    ui.press("enter");
    assert_eq!(label(&mut ui, "learn-moves"), "Move 2 of 3");
    ui.press("enter");
    assert_eq!(label(&mut ui, "learn-moves"), "Move 3 of 3");
}

#[gpui_kit::test]
fn the_picked_answer_keeps_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    ui.press("right");
    ui.press("tab");
    ui.press("tab");
    ui.press("enter");
    assert!(label(&mut ui, "learn-verdict").starts_with("Not this one. The file is fine."));
    ui.press("tab");
    ui.press("enter");
    assert!(
        label(&mut ui, "learn-verdict").starts_with("Right."),
        "the answer after it"
    );
}

#[gpui_kit::test]
fn the_arrows_still_move_after_back_has_gone(cx: &mut TestAppContext) {
    let mut ui = lesson(cx);
    ui.click("learn-next");
    ui.click("learn-back");
    assert!(ui.find("learn-back").is_none());
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 2 of 7");
}

#[gpui_kit::test]
fn the_side_list_opens_one_course_at_a_time(cx: &mut TestAppContext) {
    let mut ui = learn(cx);
    assert_eq!(label(&mut ui, "learn-course-iam"), "IAM, 0 of 5 lessons done");
    assert!(ui.shows("IAM: who can do what"));
    assert_eq!(
        label(&mut ui, "learn-cover"),
        "A person, joined to a bucket and a database, and not to a server."
    );
    assert_eq!(
        label(&mut ui, "learn-planned-2"),
        "Who, what, on which thing. Not written yet"
    );
    ui.click("learn-course-logs");
    assert!(ui.shows("Logs: find out what happened"));
    let chosen = ui.find("learn-course-logs").and_then(|row| row.selected());
    assert_eq!(chosen, Some(true));
    assert!(ui.find("learn-lesson-1").is_none());
}

#[gpui_kit::test]
fn a_course_that_is_still_to_come_does_not_open(cx: &mut TestAppContext) {
    let mut ui = learn(cx);
    assert_eq!(label(&mut ui, "learn-course-bigquery"), "BigQuery, coming soon");
    ui.click("learn-course-bigquery");
    assert!(ui.shows("IAM: who can do what"));
}

#[gpui_kit::test]
fn a_course_is_chosen_with_the_keyboard_too(cx: &mut TestAppContext) {
    let mut ui = learn(cx);
    // The list stands before the page, so back from the page is its last course that opens.
    ui.press("shift-tab");
    ui.press("enter");
    assert!(ui.shows("Logs: find out what happened"));
}

#[gpui_kit::test]
fn leaving_a_lesson_comes_back_to_its_course(cx: &mut TestAppContext) {
    let mut ui = spanner(cx);
    ui.press("escape");
    assert!(ui.find("learn-lesson-2").is_some());
}

#[gpui_kit::test]
fn search_opens_a_course_by_its_name(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-k");
    ui.input("Learn: Spanner");
    ui.press("enter");
    ui.until("the Spanner course", |w, _| w.try_find("learn-lesson-2").is_some());
    assert!(ui.shows("Spanner: a database that keeps working"));
}

#[gpui_kit::test]
fn search_starts_a_lesson_by_its_name(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-k");
    ui.input("Sam can");
    ui.press("enter");
    ui.until("the lesson", |w, _| w.try_find("learn-title").is_some());
    assert_eq!(step(&mut ui), "Step 1 of 7");
}

#[gpui_kit::test]
fn learn_opens_on_the_course_of_the_lesson_under_way(cx: &mut TestAppContext) {
    let mut ui = spanner_at(3, cx);
    ui.press("escape");
    ui.press("escape");
    open_learn(&mut ui);
    assert!(ui.shows("Spanner: a database that keeps working"));
}
