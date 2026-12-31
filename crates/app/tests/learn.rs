//! The Learn section: the courses, and a lesson read as one page.

use crate::support::{Ui, gcloud, settings_for};
use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, PROD};
use gcloud_ui::shell::welcome;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{TestAppContext, px, size};

fn label(ui: &mut Ui, id: &str) -> String {
    let found = ui.find(id).unwrap_or_else(|| panic!("{id} is not on screen"));
    found.label().unwrap_or_default().to_string()
}

/// Opens Learn from the rail, and moves the mouse off it: an open rail lies over the courses.
fn open_learn(ui: &mut Ui) {
    ui.click("rail-learn");
    ui.with(|w, cx| w.hover("learn-page", cx));
}

/// The IAM course, which the list opens on once it is chosen.
fn iam(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::open(PROD, cx);
    open_learn(&mut ui);
    ui.click("learn-course-iam");
    ui
}

/// "Sam can’t open a file", the third lesson of IAM.
fn sam(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = iam(cx);
    ui.click("learn-lesson-3");
    ui
}

const SAM: &str = "iam/sam-cannot-open-a-file";

#[gpui_kit::test]
fn learn_opens_on_the_first_course_with_every_course_beside_it(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    open_learn(&mut ui);
    assert!(ui.shows("Google Cloud from zero"));
    assert_eq!(label(&mut ui, "learn-course-start"), "From zero, 0 of 4 lessons done");
    assert_eq!(label(&mut ui, "learn-course-iam"), "IAM, 0 of 14 lessons done");
    assert!(ui.find("learn-course-scheduler").is_some());
}

#[gpui_kit::test]
fn a_course_lists_its_lessons_and_opens_one(cx: &mut TestAppContext) {
    let mut ui = iam(cx);
    assert_eq!(label(&mut ui, "learn-lesson-3"), "Sam can’t open a file. Not started");
    ui.click("learn-lesson-3");
    assert_eq!(label(&mut ui, "learn-title"), "Sam can’t open a file");
    assert!(label(&mut ui, "learn-text-0-0").starts_with("Sam works at a company called Northwind."));
    assert_eq!(
        label(&mut ui, "learn-turn-1"),
        "Your turn. Why did Google Cloud stop Sam?"
    );
}

#[gpui_kit::test]
fn an_answer_says_why_and_can_be_changed(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    // Tall enough to hold the first question below the words before it.
    widen(&mut ui, 1440., 1200.);
    assert!(ui.find("learn-verdict-1").is_none());
    ui.click("learn-choice-1-1");
    assert!(label(&mut ui, "learn-verdict-1").starts_with("Not this one. Not this. Nothing is wrong"));
    ui.click("learn-choice-1-2");
    assert_eq!(
        label(&mut ui, "learn-verdict-1"),
        "Right. Yes. Google Cloud says no until something says yes."
    );
    // The other questions wait for their own answers.
    assert!(ui.find("learn-verdict-2").is_none());
}

#[gpui_kit::test]
fn done_marks_the_lesson_and_goes_back_to_its_course(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    ui.press("end");
    ui.click("learn-done");
    assert_eq!(label(&mut ui, "learn-lesson-3"), "Sam can’t open a file. Done");
    assert_eq!(label(&mut ui, "learn-course-iam"), "IAM, 1 of 14 lessons done");
    assert!(ui.settings().learn_read[SAM] > 1);
}

#[gpui_kit::test]
fn the_place_in_a_lesson_is_kept(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    ui.press("pagedown");
    ui.press("pagedown");
    ui.press("escape");
    let label = label(&mut ui, "learn-lesson-3");
    assert!(label.starts_with("Sam can’t open a file. On part "), "{label}");
    assert!(ui.settings().learn_read[SAM] >= 1);
}

#[gpui_kit::test]
fn a_lesson_under_way_opens_on_its_course_and_at_its_place(cx: &mut TestAppContext) {
    let mut settings = settings_for(PROD);
    settings.learn_read.insert(SAM.into(), 3);
    let mut ui = Ui::start(settings, None, FakeCloud::start(), cx);
    open_learn(&mut ui);
    assert!(ui.shows("IAM: who can do what"));
    ui.click("learn-lesson-3");
    let part = ui.find("learn-text-3-0").expect("the fourth part is drawn").bounds();
    let page = ui.find("learn").expect("the lesson").bounds();
    assert!(part.top() < page.top() + page.size.height / 2., "{part:?} in {page:?}");
}

#[gpui_kit::test]
fn escape_goes_back_to_the_list_and_then_closes(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    ui.press("escape");
    assert!(ui.find("learn-lesson-3").is_some());
    ui.press("escape");
    assert!(ui.find("learn-page").is_none());
}

#[gpui_kit::test]
fn a_question_is_answered_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    // "All lessons" first, then the first answer: the lists at the sides come after the page.
    ui.press("tab");
    ui.press("tab");
    ui.press("enter");
    assert!(label(&mut ui, "learn-verdict-1").starts_with("Not this one."));
}

#[gpui_kit::test]
fn learn_opens_without_a_login(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until("the sign-in page", |w, _| w.try_find("learn-basics").is_some());
    ui.click("learn-basics");
    ui.click("learn-lesson-1");
    assert_eq!(label(&mut ui, "learn-title"), "What is “the cloud”?");
}

#[gpui_kit::test]
fn search_opens_a_course_and_a_lesson_by_name(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-k");
    ui.input("Learn: Spanner");
    ui.press("enter");
    ui.until("the Spanner course", |w, _| w.try_find("learn-lesson-1").is_some());
    assert!(ui.shows("Spanner: a database that keeps working"));
    ui.press("cmd-k");
    ui.input("Sam can");
    ui.press("enter");
    ui.until("the lesson", |w, _| w.try_find("learn-title").is_some());
    assert_eq!(label(&mut ui, "learn-title"), "Sam can’t open a file");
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

/// The words that the line for this part of "On this page" says.
fn part(ui: &mut Ui, at: usize) -> String {
    label(ui, &format!("learn-go-{at}"))
}

fn widen(ui: &mut Ui, width: f32, height: f32) {
    let window = ui.window;
    ui.cx.simulate_window_resize(window, size(px(width), px(height)));
    ui.settle();
}

#[gpui_kit::test]
fn each_drawing_stands_in_the_text_where_the_lesson_has_it(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    assert!(label(&mut ui, "learn-diagram-1").contains("closed gate"));
    let drawing = ui.find("learn-diagram-1").unwrap().bounds();
    let words = ui.find("learn-text-0-0").unwrap().bounds();
    let question = ui.find("learn-turn-1").unwrap().bounds();
    assert!(drawing.top() >= words.bottom(), "{drawing:?} is not under {words:?}");
    assert!(
        drawing.bottom() <= question.top(),
        "{drawing:?} is not above {question:?}"
    );
    assert!(drawing.left() < words.right() && drawing.right() > words.left());
    // All of them are on the page, not one at a time.
    assert!(label(&mut ui, "learn-diagram-2").contains("gate open"));
    assert!(ui.find("learn-diagram-4").is_some());
}

#[gpui_kit::test]
fn the_lessons_of_the_course_stand_on_the_left(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    assert_eq!(label(&mut ui, "learn-outline-3"), "Sam can’t open a file. Not started");
    let list = ui.find("learn-outline").unwrap().bounds();
    let title = ui.find("learn-title").unwrap().bounds();
    assert!(list.right() <= title.left(), "{list:?} is not left of {title:?}");
    ui.click("learn-outline-4");
    assert_eq!(label(&mut ui, "learn-title"), "Who can be given access?");
}

#[gpui_kit::test]
fn on_this_page_says_where_the_reader_is_and_goes_to_a_part(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    let list = ui.find("learn-on-page").unwrap().bounds();
    let title = ui.find("learn-title").unwrap().bounds();
    assert!(list.left() >= title.right(), "{list:?} is not right of {title:?}");
    assert_eq!(part(&mut ui, 0), "Sam is told no, reading now");
    assert_eq!(part(&mut ui, 3), "A role counts where you give it");
    ui.click("learn-go-3");
    assert_eq!(part(&mut ui, 3), "A role counts where you give it, reading now");
    assert_eq!(part(&mut ui, 0), "Sam is told no");
    let words = ui.find("learn-text-3-0").unwrap().bounds();
    let page = ui.find("learn").unwrap().bounds();
    assert!(words.top() < page.top() + page.size.height / 2., "{words:?}");
    // Scrolling moves the mark too.
    ui.press("end");
    assert!(part(&mut ui, 5).ends_with(", reading now"));
    ui.press("home");
    assert!(part(&mut ui, 0).ends_with(", reading now"));
}

#[gpui_kit::test]
fn the_right_side_holds_only_the_parts_of_the_page(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    // Tall enough to hold the first question below the words before it.
    widen(&mut ui, 1440., 1200.);
    ui.click("learn-choice-1-2");
    assert!(ui.find("learn-go-0").is_some());
    assert!(ui.find("learn-answered").is_none());
    assert!(ui.find("learn-left").is_none());
    assert!(!ui.shows("This lesson"));
}

#[gpui_kit::test]
fn the_course_is_a_tree_of_folders(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    assert_eq!(label(&mut ui, "learn-tree"), "IAM, 0 of 14 lessons done");
    let course = ui.find("learn-tree").unwrap().bounds();
    let level = ui.find("learn-level-1").unwrap().bounds();
    let lesson = ui.find("learn-outline-1").unwrap().bounds();
    let next = ui.find("learn-level-2").unwrap().bounds();
    // Each step in stands further to the right.
    assert!(
        course.left() < level.left() && level.left() < lesson.left(),
        "{course:?} {level:?} {lesson:?}"
    );
    assert!(course.bottom() <= level.top() && level.bottom() <= lesson.top());
    let last = ui.find("learn-outline-5").unwrap().bounds();
    assert!(next.top() >= last.bottom() && next.left() == level.left());
}

#[gpui_kit::test]
fn a_lesson_starts_with_where_it_is_and_what_it_is_about(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    let course = cloud_core::learn::courses().iter().find(|c| c.id == "iam").unwrap();
    assert_eq!(
        label(&mut ui, "learn-place"),
        format!("IAM · {} · Lesson 3 · 3 min read", course.parts[0].name)
    );
    let place = ui.find("learn-place").unwrap().bounds();
    let title = ui.find("learn-title").unwrap().bounds();
    assert!(place.bottom() <= title.top());
    // Large enough to be read at ease.
    assert_eq!(title.size.height, px(40.));
}

#[gpui_kit::test]
fn a_drawing_does_not_give_away_the_answer(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    // Tall enough for the question of the fourth part to be in sight.
    widen(&mut ui, 1440., 3000.);
    ui.click("learn-go-3");
    assert!(ui.find("learn-diagram-3-kept-back").is_some());
    ui.click("learn-choice-3-1");
    assert!(ui.find("learn-diagram-3").is_some());
    assert!(
        ui.find("learn-diagram-3-kept-back").is_none(),
        "answered, and still kept back"
    );
}

#[gpui_kit::test]
fn in_narrower_windows_the_sides_make_way_the_right_one_first(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    widen(&mut ui, 1000., 700.);
    assert!(ui.find("learn-outline").is_some());
    assert!(ui.find("learn-on-page").is_none());
    widen(&mut ui, 820., 600.);
    assert!(ui.find("learn-outline").is_none());
    assert!(ui.find("learn-on-page").is_none());
    assert!(ui.find("learn-diagram-1").is_some(), "the drawing is gone");
    // The way back stays.
    ui.click("learn-all");
    assert!(ui.find("learn-lesson-3").is_some());
}

#[gpui_kit::test]
fn the_lesson_fills_the_room_between_the_sides(cx: &mut TestAppContext) {
    let mut ui = sam(cx);
    widen(&mut ui, 1440., 1200.);
    let question = ui.find("learn-turn-1").unwrap().bounds();
    assert!(question.size.width >= px(700.), "{:?}", question.size);
    // In a very wide window the lines stop growing.
    widen(&mut ui, 2200., 1200.);
    let question = ui.find("learn-turn-1").unwrap().bounds();
    assert!(question.size.width <= px(948.), "{:?}", question.size);
}

#[gpui_kit::test]
fn a_course_starts_with_its_name_and_picture(cx: &mut TestAppContext) {
    let mut ui = iam(cx);
    widen(&mut ui, 1440., 900.);
    // The way out stands beside the head, not on a line of its own above it.
    let close = ui.find("close-page").unwrap().bounds();
    let picture = ui.find("learn-cover").unwrap().bounds();
    assert!(
        close.left() >= picture.right() && picture.top() - close.top() < px(40.),
        "{close:?} {picture:?}"
    );
}
