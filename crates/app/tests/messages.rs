//! The messages in the corner: their order, the deck they form, and the way there by keyboard.
use crate::support;

use fakecloud::PROD;
use gcloud_ui::ui::notice;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Bounds, Pixels, Role, TestAppContext, px};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use support::Ui;

fn app(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main");
    ui
}

fn done(ui: &mut Ui, text: &'static str) {
    ui.with(|w, cx| notice::done(text, w, cx));
}

fn failed(ui: &mut Ui, text: &'static str) {
    ui.with(|w, cx| notice::failed(text, w, cx));
}

/// Lets time pass in small steps, as a clock does.
fn pass(ui: &mut Ui, millis: u64) {
    for _ in 0..millis / 50 {
        ui.cx.executor().advance_clock(Duration::from_millis(50));
        ui.settle();
    }
}

/// The messages that can be read, from the top to the bottom.
fn cards(ui: &mut Ui) -> Vec<(String, Bounds<Pixels>)> {
    ui.with(|w, _| {
        let mut all: Vec<_> = w
            .find_all_by_role(Role::Alert)
            .iter()
            .filter_map(|e| Some((e.label()?.to_string(), e.bounds())))
            .collect();
        all.sort_by(|a, b| a.1.bottom().partial_cmp(&b.1.bottom()).unwrap());
        all
    })
}

fn texts(ui: &mut Ui) -> Vec<String> {
    cards(ui).into_iter().map(|c| c.0).collect()
}

fn five(ui: &mut Ui) {
    failed(ui, "Couldn't download a.csv");
    for text in ["Copied one", "Copied two", "Copied three", "Copied four"] {
        done(ui, text);
    }
}

fn focused_card(ui: &mut Ui) -> Option<String> {
    ui.with(|w, cx| notice::focused(w, cx).map(|t| t.to_string()))
}

#[gpui_kit::test]
fn up_to_three_messages_stand_apart_and_four_form_a_deck(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    for text in ["Copied one", "Copied two", "Copied three"] {
        done(&mut ui, text);
    }
    pass(&mut ui, 1000);
    let all = cards(&mut ui);
    assert_eq!(all.len(), 3);
    assert!(all.windows(2).all(|p| p[0].1.bottom() < p[1].1.top()), "{all:?}");
    assert!(ui.find("notice-more").is_none());
    done(&mut ui, "Copied four");
    pass(&mut ui, 1000);
    assert_eq!(texts(&mut ui), ["Copied four"], "the others lie below it");
    let (more, front) = (ui.find("notice-more").unwrap().bounds(), cards(&mut ui)[0].1);
    assert!(
        more.bottom() < front.top() - px(20.),
        "two edges look out: {more:?} {front:?}"
    );
}

#[gpui_kit::test]
fn a_new_message_is_on_top_for_two_seconds_and_then_the_failure(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    five(&mut ui);
    pass(&mut ui, 1000);
    assert_eq!(texts(&mut ui), ["Copied four"]);
    pass(&mut ui, 1500);
    assert_eq!(texts(&mut ui), ["Couldn't download a.csv"]);
}

#[gpui_kit::test]
fn the_count_stands_above_the_deck_and_opens_it(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    five(&mut ui);
    assert_eq!(ui.find("notice-more").unwrap().label(), Some("5 messages, 1 failed"));
    ui.click("notice-more");
    pass(&mut ui, 600);
    let all = cards(&mut ui);
    assert_eq!(all.len(), 5);
    assert_eq!(all[4].0, "Couldn't download a.csv", "nearest to the corner");
    assert!(all.windows(2).all(|p| p[0].1.bottom() < p[1].1.top()), "{all:?}");
    assert_eq!(ui.find("notice-more").unwrap().label(), Some("Stack them"));
    ui.click("notice-more");
    pass(&mut ui, 600);
    assert_eq!(texts(&mut ui).len(), 1);
}

#[gpui_kit::test]
fn a_key_leads_to_the_messages_and_back(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    ui.press("cmd-p");
    let before = ui.with(|w, cx| w.focused(cx));
    assert!(before.is_some());
    five(&mut ui);
    ui.press("alt-t");
    assert_eq!(focused_card(&mut ui).as_deref(), Some("Couldn't download a.csv"));
    pass(&mut ui, 600);
    assert_eq!(cards(&mut ui).len(), 5, "the keyboard opens the deck");
    ui.press("up");
    assert_eq!(focused_card(&mut ui).as_deref(), Some("Copied four"));
    ui.press("down");
    ui.press("down");
    assert_eq!(
        focused_card(&mut ui).as_deref(),
        Some("Couldn't download a.csv"),
        "the last one"
    );
    ui.press("alt-t");
    assert_eq!(focused_card(&mut ui), None);
    assert!(ui.with(|w, cx| w.focused(cx)) == before, "back in the list of projects");
}

#[gpui_kit::test]
fn escape_closes_one_message_and_after_the_last_one_goes_back(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    ui.press("cmd-p");
    let before = ui.with(|w, cx| w.focused(cx));
    failed(&mut ui, "Couldn't download a.csv");
    failed(&mut ui, "Couldn't download b.csv");
    ui.press("alt-t");
    ui.press("escape");
    pass(&mut ui, 400);
    assert_eq!(texts(&mut ui), ["Couldn't download a.csv"]);
    assert_eq!(focused_card(&mut ui).as_deref(), Some("Couldn't download a.csv"));
    ui.press("escape");
    pass(&mut ui, 400);
    assert!(texts(&mut ui).is_empty());
    assert!(ui.with(|w, cx| w.focused(cx)) == before, "back in the list of projects");
}

#[gpui_kit::test]
fn the_same_message_again_counts_instead_of_piling_up(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    done(&mut ui, "Copied the address");
    pass(&mut ui, 4000);
    done(&mut ui, "Copied the address");
    assert_eq!(texts(&mut ui), ["Copied the address, 2 times"]);
    pass(&mut ui, 3000);
    assert_eq!(texts(&mut ui).len(), 1, "its time starts again");
    pass(&mut ui, 3000);
    assert!(texts(&mut ui).is_empty());
}

#[gpui_kit::test]
fn two_messages_with_a_button_never_become_one(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    let ran = Rc::new(Cell::new(0));
    for value in [1, 10] {
        let ran = ran.clone();
        ui.with(|w, cx| {
            let run = move |_: &mut _, _: &mut _| ran.set(ran.get() + value);
            notice::done_with("Deleted 1 file", "Restore", run, w, cx);
        });
    }
    pass(&mut ui, 6000);
    assert_eq!(texts(&mut ui).len(), 2, "one with a button stays");
    // The keyboard is on the button, so that Enter is enough.
    ui.press("alt-t");
    ui.press("enter");
    pass(&mut ui, 400);
    assert_eq!((ran.get(), texts(&mut ui).len()), (10, 1));
}

#[gpui_kit::test]
fn every_message_can_be_closed_without_pointing_at_it_first(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    done(&mut ui, "Copied the address");
    pass(&mut ui, 400);
    let (card, close) = (cards(&mut ui)[0].1, ui.find("notice-close").unwrap().bounds());
    assert!(card.contains(&close.center()));
    ui.click("notice-close");
    pass(&mut ui, 400);
    assert!(texts(&mut ui).is_empty());
}

#[gpui_kit::test]
fn a_message_that_goes_by_itself_shows_the_time_it_has_left(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    done(&mut ui, "Copied the address");
    pass(&mut ui, 500);
    let left = |ui: &mut Ui| ui.find("notice-left-1").expect("a bar").bounds().size.width;
    let early = left(&mut ui);
    pass(&mut ui, 2500);
    let later = left(&mut ui);
    assert!(later < early * 0.6, "{early:?} {later:?}");
    ui.press("alt-t");
    let held = left(&mut ui);
    pass(&mut ui, 3000);
    assert_eq!(left(&mut ui), held, "it waits while it is read");
}

#[gpui_kit::test]
fn a_failure_has_no_time_bar(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    failed(&mut ui, "a.csv");
    pass(&mut ui, 500);
    assert_eq!(texts(&mut ui).len(), 1);
    assert!(ui.find("notice-left-1").is_none());
}

#[gpui_kit::test]
fn no_message_goes_while_somebody_reads_it(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    done(&mut ui, "Copied the address");
    ui.press("alt-t");
    pass(&mut ui, 8000);
    assert_eq!(texts(&mut ui).len(), 1);
    ui.press("alt-t");
    pass(&mut ui, 6000);
    assert!(texts(&mut ui).is_empty());
}

#[gpui_kit::test]
fn more_messages_than_fit_can_all_be_reached(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    const NAMES: [&str; 14] = [
        "a.csv", "b.csv", "c.csv", "d.csv", "e.csv", "f.csv", "g.csv", "h.csv", "i.csv", "j.csv", "k.csv", "l.csv",
        "m.csv", "n.csv",
    ];
    for name in NAMES {
        failed(&mut ui, name);
    }
    ui.press("alt-t");
    pass(&mut ui, 600);
    let whole = ui.find("notices").unwrap().bounds();
    let card = cards(&mut ui).into_iter().find(|c| c.0 == "n.csv").unwrap().1;
    assert!(
        card.bottom() <= whole.bottom(),
        "the keyboard starts at the lowest one: {card:?} {whole:?}"
    );
    for _ in 1..NAMES.len() {
        ui.press("up");
    }
    pass(&mut ui, 200);
    assert_eq!(focused_card(&mut ui).as_deref(), Some("a.csv"));
    let bar = ui.find("notice-more").unwrap().bounds();
    let card = cards(&mut ui).into_iter().find(|c| c.0 == "a.csv").unwrap().1;
    assert!(bar.top() > px(0.) && card.top() >= bar.bottom(), "{bar:?} {card:?}");
    ui.press("up");
    assert_eq!(ui.find("notice-more").unwrap().label(), Some("Stack them"));
    ui.press("enter");
    pass(&mut ui, 600);
    assert_eq!(texts(&mut ui).len(), 1, "stacked again, by keyboard");
}

#[gpui_kit::test]
fn the_key_says_when_there_is_no_message(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    ui.press("alt-t");
    ui.settle();
    assert_eq!(texts(&mut ui), ["No messages"]);
}

#[gpui_kit::test]
fn a_message_waits_while_another_app_is_in_front(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    done(&mut ui, "Copied the address");
    gpui_kit::VisualTestContext::from_window(ui.window, ui.cx).deactivate_window();
    pass(&mut ui, 8000);
    assert_eq!(texts(&mut ui).len(), 1);
    ui.with(|w, _| w.activate_window());
    pass(&mut ui, 6000);
    assert!(texts(&mut ui).is_empty());
}

#[gpui_kit::test]
fn a_message_can_be_closed_above_a_question(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    ui.press("cmd-/");
    ui.until_text("Shortcuts");
    failed(&mut ui, "Couldn't download a.csv");
    pass(&mut ui, 600);
    ui.click("notice-close");
    pass(&mut ui, 400);
    assert!(texts(&mut ui).is_empty());
    assert!(
        ui.with(gpui_kit::component::WindowExt::has_active_dialog),
        "the question stays"
    );
}
