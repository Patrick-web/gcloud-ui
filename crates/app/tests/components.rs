//! The shared pieces by themselves, on the screen that shows them all.
use crate::support;

use fakecloud::PROD;
use gcloud_ui::shell::components::LONG;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Bounds, Pixels, Role, TestAppContext, px, size};
use support::{Edge, Ui};

/// The screen, in a window so high that nothing has to be scrolled to.
fn components(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::open(PROD, cx);
    ui.cx.simulate_window_resize(ui.window, size(px(1200.), px(22000.)));
    ui.press("cmd-k");
    ui.input("components");
    ui.press("enter");
    ui.until("the screen", |w, _| w.try_find("components").is_some());
    ui
}

fn said(ui: &mut Ui) -> String {
    ui.find("piece-says").unwrap().label().unwrap().to_string()
}

fn place(ui: &mut Ui, id: &str) -> Bounds<Pixels> {
    ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds()
}

/// Nothing sticks out on either side.
fn holds(ui: &mut Ui, outer: &str, inner: &str) {
    let (o, i) = (place(ui, outer), place(ui, inner));
    assert!(
        i.left() >= o.left() && i.right() <= o.right(),
        "{inner} {i:?} is not in {outer} {o:?}"
    );
    assert!(i.size.width > px(10.), "{inner} has no room left: {i:?}");
}

#[gpui_kit::test]
fn the_screen_opens_by_name_and_escape_goes_back(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.press("escape");
    assert!(ui.find("components").is_none());
    ui.until_text("Commerce main");
    ui.press("down");
    ui.press("cmd-k");
    ui.input("components");
    ui.press("enter");
    assert!(ui.find("components").is_some());
    // Another tool is another place.
    ui.press("cmd-2");
    assert!(ui.find("components").is_none());
}

#[gpui_kit::test]
fn a_table_shows_all_of_its_focus_ring_only_to_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click_label("Ready");
    ui.settle();
    assert!(ui.find("table-focus").is_none(), "after a click");
    ui.press("down");
    let (ring, around) = (place(&mut ui, "table-focus"), place(&mut ui, "Backups"));
    assert!(
        ring.left() >= around.left()
            && ring.right() <= around.right()
            && ring.top() >= around.top()
            && ring.bottom() <= around.bottom(),
        "{ring:?} is cut off by {around:?}"
    );
    ui.press("enter");
    assert_eq!(said(&mut ui), "Opened orders-before-move");
    // A long name ends before the next column.
    let name = place(&mut ui, &format!("open-Backups-{LONG}-0"));
    let size = place(&mut ui, "sort-Backups-Size");
    assert!(name.right() <= size.left(), "{name:?} {size:?}");
}

/// What a cell of the grid says, from the top left.
fn grid_cells(ui: &mut Ui) -> Vec<String> {
    let all = ui.with(|w, _| w.find_all_by_role(Role::GridCell));
    let grid = place(ui, "piece-results");
    let inside = all.into_iter().filter(|c| grid.contains(&c.bounds().center()));
    inside.filter_map(|c| c.label().map(str::to_string)).collect()
}

#[gpui_kit::test]
fn the_grid_sorts_its_rows_and_offers_what_the_tool_says(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let before = grid_cells(&mut ui);
    // Nothing, an empty text and the word NULL are told apart.
    for said in ["NULL", "empty text", "the text NULL"] {
        assert!(before.iter().any(|c| c == said), "{said}: {before:?}");
    }
    ui.click("header-Customer");
    ui.settle();
    let sorted = grid_cells(&mut ui);
    let customers: Vec<&String> = sorted.iter().filter(|c| c.starts_with("C-")).collect();
    assert_eq!(customers, ["C-2", "C-2", "C-7", "C-9"]);
    ui.with(|w, cx| w.right_click("header-Note", cx));
    ui.click_role(Role::MenuItem, "Count the values");
    assert_eq!(said(&mut ui), "Counted Note");
}

#[gpui_kit::test]
fn the_row_panel_of_the_grid_shows_every_value_and_follows_links(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click_label("Leave at the door");
    ui.press("space");
    ui.until("the panel", |w, _| w.try_find("row-panel").is_some());
    let label = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    assert_eq!(label(&mut ui, "value-Delivery.city"), "city: Porto");
    ui.click("open-Customer");
    assert_eq!(said(&mut ui), "Opened customer C-7");
}

/// What is on the clipboard, and what Copies has put on the disk.
fn copied_and_written(ui: &mut Ui) -> (String, String) {
    ui.cx.executor().advance_clock(std::time::Duration::from_millis(400));
    ui.settle();
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text());
    let file = std::fs::read_to_string(ui.dir.path().join("copies.json"));
    (copied.unwrap_or_default(), file.unwrap_or_default())
}

#[gpui_kit::test]
fn a_secret_or_private_value_of_the_grid_is_copied_but_never_written(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click_label("Leave at the door");
    // The private column, from its cell.
    ui.press("cmd-c");
    let (copied, file) = copied_and_written(&mut ui);
    assert_eq!(copied, "Leave at the door");
    assert!(!file.contains("Leave at the door"), "{file}");
    // A whole row holds both.
    ui.press("alt-cmd-c");
    let (copied, file) = copied_and_written(&mut ui);
    assert!(copied.contains("blue-heron"), "{copied}");
    assert!(!file.contains("blue-heron"), "{file}");
    ui.press("space");
    ui.until("the panel", |w, _| w.try_find("row-panel").is_some());
    // An ordinary value is kept.
    ui.click("value-Customer");
    ui.press("cmd-c");
    assert!(copied_and_written(&mut ui).1.contains("C-7"));
    for (line, value) in [
        ("value-Token", "blue-heron"),
        ("value-Delivery.password", "Porto-door"),
        ("value-Note", "Leave at the door"),
    ] {
        ui.click(line);
        ui.press("cmd-c");
        let (copied, file) = copied_and_written(&mut ui);
        assert_eq!(copied, value, "{line}");
        assert!(!file.contains(value), "{line}: {file}");
        // The same from its menu.
        ui.with(|w, cx| w.right_click(gpui_kit::SharedString::from(line), cx));
        ui.click_role(Role::MenuItem, "Copy the value");
        let (_, file) = copied_and_written(&mut ui);
        assert!(!file.contains(value), "{line} from the menu: {file}");
    }
    // A copy that the tool adds to the menu.
    ui.with(|w, cx| w.right_click("value-Token", cx));
    ui.click_role(Role::MenuItem, "Copy the column as JSON");
    let (copied, file) = copied_and_written(&mut ui);
    assert_eq!(copied, "\"Token\"");
    assert!(!file.contains("Token"), "{file}");
}

#[gpui_kit::test]
fn a_cell_has_a_quiet_second_line_only_when_there_is_something_to_say(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let below = ui.find("below-0-0").unwrap();
    assert_eq!(below.label(), Some("Copies the orders of the day"));
    let list = place(&mut ui, "Nightly jobs");
    assert!(below.bounds().bottom() <= list.bottom());
    holds(&mut ui, "Nightly jobs", "below-0-0");
    // A row with nothing to add has one line.
    assert!(ui.find("below-1-0").is_none());
}

#[gpui_kit::test]
fn a_list_as_a_column_has_its_entries_and_no_table(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let column = "Backups in a column";
    holds(&mut ui, column, &format!("entry-{LONG}"));
    let entry = place(&mut ui, &format!("entry-{LONG}"));
    let list = place(&mut ui, column);
    assert!(
        entry.left() >= list.left() && entry.right() <= list.right(),
        "a long name is cut"
    );
    assert!(entry.size.height > px(36.), "two lines high");
}

#[gpui_kit::test]
fn a_split_is_dragged_between_its_least_and_its_most(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let side = |ui: &mut Ui| ui.in_text_sizes("split-side").0;
    assert!((side(&mut ui) - 20.).abs() < 0.2);
    ui.drag_edge("split-side", Edge::Left, -80.);
    let wide = side(&mut ui);
    assert!(wide > 23., "{wide}");
    // Larger text makes the side larger with it.
    ui.press("cmd-=");
    assert!((side(&mut ui) - wide).abs() < 0.2);
    ui.press("cmd-0");
    ui.drag_edge("split-side", Edge::Left, -2000.);
    assert!((side(&mut ui) - 32.).abs() < 0.2, "the most");
    ui.drag_edge("split-side", Edge::Left, 2000.);
    assert!((side(&mut ui) - 12.).abs() < 0.2, "the least");
    // What is beside it has all the rest.
    let (work, side) = (place(&mut ui, "split-work"), place(&mut ui, "split-side"));
    assert!((work.right() - side.left()).abs() <= px(1.), "{work:?} {side:?}");
}

#[gpui_kit::test]
fn every_control_does_what_it_says_once(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for (id, answer) in [
        ("main", "Upload"),
        ("plain", "Download"),
        ("deleting", "Delete"),
        ("copying", "Copied"),
        ("piece-before", "The row before"),
        ("piece-after", "The next row"),
        ("piece-close", "Close the details"),
        ("page-back", "Back"),
        ("note-help", "Try again"),
        ("piece-error-action", "Again"),
        ("load-again", "Again"),
        ("piece-switch", "Off"),
        ("piece-row-2", "Row 2"),
    ] {
        ui.click(id);
        assert_eq!(said(&mut ui), answer, "{id}");
    }
    ui.click("off");
    ui.click("works");
    assert_eq!(said(&mut ui), "Row 2", "a button that is off or at work does nothing");
}

#[gpui_kit::test]
fn every_kind_of_control_works_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for (id, answer) in [
        ("main", "Upload"),
        ("copying", "Copied"),
        ("piece-close", "Close the details"),
        ("page-back", "Back"),
        ("note-help", "Try again"),
        ("piece-switch", "Off"),
        ("piece-error-action", "Again"),
    ] {
        for _ in 0..160 {
            if ui.find(id).unwrap().focused() == Some(true) {
                break;
            }
            ui.press("tab");
        }
        assert_eq!(ui.find(id).unwrap().focused(), Some(true), "Tab never reaches {id}");
        ui.press("space");
        assert_eq!(said(&mut ui), answer, "{id}");
    }
}

#[gpui_kit::test]
fn a_place_without_data_says_why(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for says in [
        "Loading tables",
        "No tables yet",
        "Create one with a CREATE TABLE statement",
        "Google Cloud had a problem",
        "loaded 4 minutes ago",
    ] {
        assert!(ui.shows(says), "{says}: {:#?}", ui.labels());
    }
}

#[gpui_kit::test]
fn a_button_without_words_says_its_name(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    assert_eq!(ui.find("copying").unwrap().label(), Some("Copy the address"));
    let names = ui.labels_of(Role::Button);
    assert!(names.iter().all(|n| !n.is_empty()), "{names:?}");
}

#[gpui_kit::test]
fn segments_give_the_value_that_was_chosen(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click_role(Role::Tab, "DDL");
    assert_eq!(said(&mut ui), "Way 2");
    ui.click_role(Role::Tab, "Data");
    assert_eq!(said(&mut ui), "Way 0");
    let wide = place(&mut ui, "ways").size.width;
    let tabs = ui.with(|w, _| {
        let of = |name: &str| w.find_all_by_label(name).first().unwrap().bounds();
        of("DDL").right() - of("Data").left()
    });
    assert!(wide < tabs + px(16.), "as wide as its words: {wide} for {tabs}");
}

#[gpui_kit::test]
fn a_segment_with_an_icon_is_still_read_by_its_name(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.with(|w, _| {
        for name in ["As columns", "As a list"] {
            assert_eq!(w.find_all_by_label(name).len(), 1, "no {name}");
        }
    });
}

#[gpui_kit::test]
fn a_filter_is_pressed_until_it_is_pressed_again(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let pressed = |ui: &mut Ui| {
        ["public", "outside", "deleted"].map(|id| ui.find(&format!("filter-{id}")).unwrap().checked() == Some(true))
    };
    let label = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    assert_eq!(pressed(&mut ui), [false; 3]);
    assert_eq!(label(&mut ui, "filter-public"), "Public: 1");
    assert_eq!(label(&mut ui, "filter-outside"), "Outside your domains: at least 1,204");
    assert_eq!(label(&mut ui, "filter-deleted"), "Deleted accounts: 0");
    ui.click("filter-outside");
    assert_eq!(said(&mut ui), "Filter Some(1)");
    assert_eq!(pressed(&mut ui), [false, true, false]);
    // Only one at a time.
    ui.click("filter-deleted");
    assert_eq!(pressed(&mut ui), [false, false, true]);
    ui.click("filter-deleted");
    assert_eq!(said(&mut ui), "Filter None");
    assert_eq!(pressed(&mut ui), [false; 3]);
}

#[gpui_kit::test]
fn views_show_the_part_that_was_chosen(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let shown = |ui: &mut Ui| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::Tab);
            let of = |name: &str| all.iter().find(|t| t.label() == Some(name)).unwrap().selected();
            [of("Overview"), of("Backups"), of("Activity")]
        })
    };
    assert_eq!(shown(&mut ui), [Some(true), Some(false), Some(false)]);
    ui.click_role(Role::Tab, "Backups");
    assert_eq!(said(&mut ui), "Part 1");
    assert_eq!(shown(&mut ui), [Some(false), Some(true), Some(false)]);
}

#[gpui_kit::test]
fn the_button_of_a_row_shows_under_the_pointer_and_keeps_its_place(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let seen = |ui: &mut Ui| ui.find("row-more").is_some_and(|b| b.visible());
    ui.click("piece-row-0");
    assert!(!seen(&mut ui), "the line is neither chosen nor under the pointer");
    ui.with(|w, cx| w.hover("piece-row-3", cx));
    assert!(seen(&mut ui));
    let there = place(&mut ui, "row-more");
    ui.click("piece-row-3");
    ui.with(|w, cx| w.hover("piece-row-0", cx));
    assert!(seen(&mut ui), "a chosen line shows it, for the keyboard");
    assert_eq!(place(&mut ui, "row-more"), there);
}

#[gpui_kit::test]
fn a_row_says_what_it_shows_and_one_is_chosen(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    assert_eq!(ui.find("piece-row-1").unwrap().label(), Some("Orders, 1,204 rows"));
    let chosen = |ui: &mut Ui, i: usize| ui.find(&format!("piece-row-{i}")).unwrap().selected();
    // Chosen without the keyboard, as after a click somewhere else.
    assert_eq!((chosen(&mut ui, 0), chosen(&mut ui, 1)), (Some(false), Some(true)));
    let places = |ui: &mut Ui| [0, 1, 3].map(|i| place(ui, &format!("piece-row-{i}")));
    let before = places(&mut ui);
    ui.click("piece-row-0");
    assert_eq!((chosen(&mut ui, 0), chosen(&mut ui, 1)), (Some(true), Some(false)));
    assert_eq!(places(&mut ui), before, "choosing moves nothing");
}

#[gpui_kit::test]
fn a_long_name_pushes_nothing_away_also_when_the_text_is_large(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for large in [false, true] {
        if large {
            for _ in 0..8 {
                ui.press("cmd-=");
            }
            assert_eq!(ui.with(|_, cx| cx.theme().font_size), px(24.));
        }
        assert_eq!(ui.find("piece-row-2").unwrap().label(), Some(LONG));
        holds(&mut ui, "components", "piece-row-2");
        holds(&mut ui, "piece-row-3", "row-more");
        holds(&mut ui, "field-long", "piece-head");
        for button in ["piece-before", "piece-after", "piece-close"] {
            holds(&mut ui, "field-long", button);
        }
        holds(&mut ui, "field-id", "copy-field");
        holds(&mut ui, "Settings", "piece-change");
        holds(&mut ui, "note-warning", "note-help");
    }
}

#[gpui_kit::test]
fn a_page_header_has_its_tabs_left_its_search_in_the_middle_and_its_actions_right(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let whole = place(&mut ui, "piece-header-tabs");
    let tabs = place(&mut ui, "piece-tabs");
    let search = place(&mut ui, "piece-header-search");
    let action = place(&mut ui, "piece-header-export");
    assert!(tabs.right() <= search.left(), "{tabs:?} {search:?}");
    assert!(search.right() <= action.left(), "{search:?} {action:?}");
    let off = search.center().x - whole.center().x;
    assert!(off.abs() < px(2.), "the search is {off:?} off the middle");
    // Tabs stand on the line below the header.
    assert!(whole.bottom() - tabs.bottom() <= px(2.), "{tabs:?} in {whole:?}");
    ui.click_role(Role::Tab, "Queues");
    assert_eq!(said(&mut ui), "Tab 1");
}

#[gpui_kit::test]
fn a_field_tells_nothing_from_no_letters_and_what_is_open(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let label = |ui: &mut Ui, id| ui.find(id).unwrap().label().map(str::to_string);
    assert_eq!(label(&mut ui, "field-null").as_deref(), Some("CancelledAt: NULL"));
    assert_eq!(label(&mut ui, "field-empty").as_deref(), Some("Comment: empty text"));
    assert_eq!(ui.find("field-open").unwrap().expanded(), Some(true));
    assert_eq!(ui.find("field-id").unwrap().expanded(), None);
    let starts = |ui: &mut Ui, name: &str| {
        ui.with(|w, _| {
            let all = w.find_all_by_label(name);
            all.iter()
                .find(|e| e.role() == Some(Role::Label))
                .unwrap()
                .bounds()
                .left()
        })
    };
    let (whole, part) = (starts(&mut ui, "total"), starts(&mut ui, "currency"));
    assert!(part > whole + px(8.), "a part starts to the right of what holds it");
}

#[gpui_kit::test]
fn the_toolbar_turns_into_the_selection_and_nothing_below_moves(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let (bar, below) = (place(&mut ui, "piece-toolbar"), place(&mut ui, "Notes"));
    ui.click("select-two");
    assert_eq!(ui.find("selected").unwrap().label(), Some("2 files selected"));
    assert!(ui.find("piece-list").is_none_or(|b| !b.visible()));
    assert_eq!((place(&mut ui, "piece-toolbar"), place(&mut ui, "Notes")), (bar, below));
    ui.click("piece-move");
    assert_eq!(said(&mut ui), "Move");
    ui.click("clear-selection");
    assert_eq!(said(&mut ui), "Cleared");
    assert!(ui.find("selected").is_none() && ui.find("piece-list").is_some());
}

#[gpui_kit::test]
fn a_note_says_its_title_and_how_urgent_it_is(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let danger = ui.find("note-danger").unwrap();
    assert_eq!(danger.role(), Some(Role::Alert));
    let words = "These files cannot be restored. This bucket keeps nothing that is deleted.";
    assert_eq!(danger.label(), Some(words));
    assert_eq!(ui.find("note-quiet").unwrap().role(), Some(Role::Note));
}

#[gpui_kit::test]
fn a_question_starts_on_the_safe_answer_and_says_what_was_chosen(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let quiet = said(&mut ui);
    ui.click("ask-delete");
    assert_eq!(ui.find("confirm-cancel").unwrap().focused(), Some(true));
    ui.press("enter");
    assert!(ui.find("confirm-cancel").is_none());
    assert_eq!(said(&mut ui), quiet);
    ui.click("ask-delete");
    ui.click("confirm-ok");
    assert_eq!(said(&mut ui), "Deleted");
    ui.click("ask-name");
    ui.press("enter");
    assert_eq!(said(&mut ui), "Renamed");
    ui.click("ask-form");
    ui.press("backspace");
    ui.press("enter");
    assert!(ui.find("form-ok").is_some(), "nothing typed is not taken");
    ui.input("Copy");
    ui.press("enter");
    assert_eq!(said(&mut ui), "Copied to a table");
}

#[gpui_kit::test]
fn a_question_has_as_much_room_below_its_buttons_as_beside_them(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for (open, last) in [
        ("ask-delete", "confirm-ok"),
        ("ask-name", "prompt-ok"),
        ("ask-form", "form-ok"),
        ("ask-picture", "confirm-ok"),
        ("ask-three", "confirm-ok"),
    ] {
        ui.click(open);
        ui.settle();
        let button = place(&mut ui, last);
        let mut window = gpui_kit::VisualTestContext::from_window(ui.window, ui.cx);
        let around = window.debug_bounds("dialog-0").expect("the question");
        let (beside, below) = (around.right() - button.right(), around.bottom() - button.bottom());
        assert!(
            (beside - below).abs() <= px(1.),
            "{open}: {beside:?} beside, {below:?} below"
        );
        ui.press("escape");
    }
}

/// Two answers share the width of the question; three are as wide as their words need.
#[gpui_kit::test]
fn the_answers_fill_the_width_of_the_question(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for (open, back, on) in [
        ("ask-delete", "confirm-cancel", "confirm-ok"),
        ("ask-name", "prompt-cancel", "prompt-ok"),
        ("ask-form", "form-cancel", "form-ok"),
    ] {
        ui.click(open);
        ui.settle();
        let (back, on) = (place(&mut ui, back), place(&mut ui, on));
        let around = window_around(&mut ui);
        assert!(
            (back.size.width - on.size.width).abs() <= px(1.),
            "{open}: {back:?} {on:?}"
        );
        assert!((on.left() - back.right() - px(8.)).abs() <= px(1.), "{open}: the gap");
        let (left, right) = (back.left() - around.left(), around.right() - on.right());
        assert!(
            (left - right).abs() <= px(1.) && left < px(20.),
            "{open}: {left:?} {right:?}"
        );
        ui.press("escape");
    }
    ui.click("ask-three");
    ui.settle();
    let all = ["confirm-cancel", "confirm-other", "confirm-ok"].map(|id| place(&mut ui, id));
    let around = window_around(&mut ui);
    assert!(all.iter().all(|b| b.top() == all[0].top()), "in one line: {all:?}");
    let first = all.iter().map(|b| b.left()).min().unwrap();
    let last = all.iter().map(|b| b.right()).max().unwrap();
    assert!((first - around.left() - (around.right() - last)).abs() <= px(1.));
}

fn window_around(ui: &mut Ui) -> Bounds<Pixels> {
    let mut window = gpui_kit::VisualTestContext::from_window(ui.window, ui.cx);
    window.debug_bounds("dialog-0").expect("the question")
}

#[gpui_kit::test]
fn a_question_shows_a_large_picture_and_its_answers_stay_in_a_low_window(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("ask-picture");
    ui.settle();
    let picture = place(&mut ui, "confirm-picture");
    assert_eq!(picture.size.height, px(220.));
    let around = window_around(&mut ui);
    assert!(
        (picture.size.width - (around.size.width - px(32.))).abs() <= px(3.),
        "{picture:?} in {around:?}"
    );
    let said = ui.find("confirm-picture").unwrap().label().unwrap().to_string();
    assert_eq!(said, "harbour-at-dawn.mp4, 0:42 long");
    assert!(
        place(&mut ui, "confirm-warning").bottom() < picture.top(),
        "what is dangerous stands first"
    );
    ui.cx.simulate_window_resize(ui.window, size(px(1200.), px(420.)));
    ui.settle();
    let (around, go) = (window_around(&mut ui), place(&mut ui, "confirm-ok"));
    assert!(
        around.bottom() <= px(420.) && go.bottom() < around.bottom(),
        "{go:?} in {around:?}"
    );
    assert!(ui.find("confirm-ok").unwrap().visible() && ui.find("confirm-cancel").unwrap().visible());
}

#[gpui_kit::test]
fn an_offer_closes_the_question_and_does_what_it_says(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("ask-three");
    ui.settle();
    ui.click("confirm-offer");
    ui.settle();
    assert!(ui.find("confirm-ok").is_none());
    assert_eq!(said(&mut ui), "Rolled back");
    ui.click("ask-three");
    ui.settle();
    // It starts on the safe answer, not on the offer.
    ui.press("enter");
    ui.settle();
    assert!(ui.find("confirm-ok").is_none());
    assert_eq!(said(&mut ui), "Rolled back");
}

#[gpui_kit::test]
fn the_facts_stand_in_one_column_and_a_long_place_folds(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let names = [
        "copied-to",
        "near",
        "long",
        "tag-beta",
        "on-this-mac",
        "reaches",
        "counting",
        "undo",
    ];
    let left = place(&mut ui, "fact-near-value").left();
    for name in names {
        assert_eq!(place(&mut ui, &format!("fact-{name}-value")).left(), left, "{name}");
        holds(&mut ui, &format!("fact-{name}"), &format!("fact-{name}-value"));
        let (row, value) = (
            place(&mut ui, &format!("fact-{name}")),
            place(&mut ui, &format!("fact-{name}-value")),
        );
        assert!(value.bottom() <= row.bottom(), "{name} goes on below its line");
    }
    // A name of several lines starts beside its icon, not below it.
    let (bucket, value) = (place(&mut ui, "fact-long-bucket"), place(&mut ui, "fact-long-value"));
    assert_eq!(bucket.top(), value.top());
    assert!(bucket.right() <= value.right(), "the name goes on beside the column");
    let label = ui.find("fact-near").unwrap().label().unwrap().to_string();
    assert_eq!(label, "Near gs://northwind-media-assets/photos/");
    // Two steps are not folded, and five are.
    assert!(ui.find("fact-near-more").is_none());
    ui.click("fact-copied-to-more");
    ui.settle();
    assert!(ui.find("fact-copied-to-more").is_none(), "every folder is shown");
    // A web address is copied alone, without what it stands for.
    ui.click("fact-tag-beta-copy");
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("https://beta---checkout-api.example.run.app"));
    assert!(ui.shows("Copied the address"));
    ui.click("fact-copied-to-copy");
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(
        copied.as_deref(),
        Some("gs://northwind-media-assets/campaigns/2026/harbour/films/")
    );
}

#[gpui_kit::test]
fn facts_with_long_names_have_a_wider_column_for_them(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let (row, value) = (place(&mut ui, "fact-near"), place(&mut ui, "fact-near-value"));
    let (wide, wide_value) = (
        place(&mut ui, "fact-keeps-unread"),
        place(&mut ui, "fact-keeps-unread-value"),
    );
    assert!(wide_value.left() - wide.left() > value.left() - row.left());
}

#[gpui_kit::test]
fn small_pictures_stand_three_in_a_row_and_the_others_are_counted(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let tiles: Vec<_> = (0..9).map(|i| place(&mut ui, &format!("piece-grid-{i}"))).collect();
    let alike = |t: &Bounds<Pixels>| (t.size.width - tiles[0].size.width).abs() <= px(1.);
    assert!(tiles.iter().all(alike), "{tiles:?}");
    assert!(tiles[0].top() == tiles[2].top() && tiles[3].top() > tiles[0].bottom());
    holds(&mut ui, "piece-grid", "piece-grid-2");
    let label = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    assert!(label(&mut ui, "piece-grid").ends_with("and 15 more"));
    let list = label(&mut ui, "piece-names");
    assert!(list.starts_with("harbour-at-dawn.mp4 3.5 MB") && list.ends_with("and 16 more"));
}

#[gpui_kit::test]
fn one_gap_keeps_its_own_button_and_several_stand_in_one_bar(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let one = ui.find("gap-roles").unwrap();
    assert_eq!(one.role(), Some(Role::Status));
    assert_eq!(one.label(), Some("The roles could not be read."));
    assert!(ui.find("gap-all").is_some() && ui.find("gap-keys").is_none());
    ui.click("gap-roles-again");
    assert_eq!(said(&mut ui), "Read the roles again");
    // Two gaps say both sentences once, with one button that reads everything.
    let all = ui.find("gap-all").unwrap();
    let words = "The keys are from 14:05. The members of 2 groups could not be read.";
    assert_eq!((all.role(), all.label()), (Some(Role::Status), Some(words)));
    assert!(ui.find("gap-keys-again").is_none() && ui.find("gap-groups-again").is_none());
    ui.click("gap-all-again");
    assert_eq!(said(&mut ui), "Read everything again");
    // A bar that only tells has no button.
    let strip = ui.find("strip-filter").unwrap();
    assert_eq!(strip.label(), Some("Only what changed since Monday."));
}

#[gpui_kit::test]
fn the_line_below_a_list_says_what_it_lacks_and_how_old_it_is(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let lacks = ui.find("below-lacks").unwrap();
    assert_eq!(lacks.role(), Some(Role::Note));
    assert_eq!(
        lacks.label(),
        Some("Access that comes from a folder above is not in this list.")
    );
    let age = ui.find("read-at").unwrap();
    assert_eq!(
        (age.role(), age.label()),
        (Some(Role::Status), Some("Read 3 minutes ago"))
    );
    assert_eq!(
        ui.find("open-hint").unwrap().label(),
        Some("Enter or a double click shows the details")
    );
    // In one line: the age stands right of the words and never below them.
    let (lacks, age) = (place(&mut ui, "below-lacks"), place(&mut ui, "read-at"));
    assert!(
        age.left() >= lacks.right() && age.top() == lacks.top(),
        "{lacks:?} {age:?}"
    );
    let count = ui.find("tally-lines").unwrap();
    assert_eq!(
        (count.role(), count.label()),
        (Some(Role::Status), Some("At least 5,000 lines"))
    );
    assert_eq!(
        ui.find("tally-none").unwrap().label(),
        Some("No match in what was read")
    );
}

#[gpui_kit::test]
fn the_export_question_offers_what_the_tool_says(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("piece-rows");
    ui.until_text("Export invented rows");
    assert!(ui.shows("The 3 loaded rows") && ui.shows("All rows"));
    assert!(ui.find("format-csv").is_some() && ui.find("format-txt").is_some());
    ui.click("export-cancel");
    ui.until_faded();
    assert!(ui.find("export-start").is_none());
}

#[gpui_kit::test]
fn the_query_screen_formats_and_saves(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("piece-query");
    ui.click("format");
    assert!(ui.settings().queries.is_empty());
    ui.click("save-query");
    ui.until_text("Save the query");
    ui.input("Invented one");
    ui.press("enter");
    ui.until_text("Saved as “Invented one”");
    let saved = ui.settings().saved("sample", "northwind-sample")[0].clone();
    assert_eq!(saved.sql, "SELECT * from invented where id = 1");
    assert_eq!(saved.database, "invented");
}

#[gpui_kit::test]
fn the_kept_queries_are_listed_and_a_saved_one_opens(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    assert!(ui.shows("No queries yet"));
    ui.click("saved-Invented report");
    assert!(ui.shows("Opened: select * from invented"));
}

/// A public piece of `ui/` that the screen doesn't show is one that nobody finds or looks at.
#[test]
fn every_shared_piece_is_on_the_screen() {
    // Not drawn by itself, or drawn by another piece that is there.
    const BEHIND: &[&str] = &[
        "Later",          // part of `Confirm`, needs work that runs
        "takes_long",     // no drawing
        "told",           // no drawing: whether the shell says it already
        "loading",        // `turning` with a Cancel button
        "completions",    // no drawing: what the editor's own menu is given
        "asks_for_names", // no drawing: when the editor asks for offers
        "error_with",     // `error` with other words
        "Chosen",         // no drawing: which columns a grid shows
        "remedy_button",  // the button of `error` and `stale_bar`
        "fold_icon",      // the arrow of `Row` and `Field`
        "RowIcon",        // what `Row::icon` takes
        "cancel",         // the button of `Confirm`
        "SearchList",     // the list in a `layer`
        "heads",          // several of `Head`
        "table",          // what `Listing` is drawn with
        "table_of",       // the same, with rows of another height
        "dimmed",         // makes something else paler
        "layer",          // what Cmd+K and Cmd+O open, which need a whole list
        "Desk",           // the search, the list and the panel of a page: `frame` draws them
        "Width",          // what `Desk` remembers
        "frame",          // the whole page of a tool, with its keys: its parts are here
        "search",         // no drawing: writes into the search of a page
        "open_selected",  // no drawing: a key of a page
        "step",           // no drawing: a key of a page
        "close",          // no drawing: a key of a page
        "keep_to_list",   // no drawing: closes the panel
        "Sheet",          // no drawing: what is written into a file
        "About",          // no drawing: what the export question says about the rows
        "Form",           // a choice of the export question
        "Shelf",          // whose queries, see `sample_queries`
        "Sink",           // no drawing: the file while it is written
        "Source",         // what a tool says about its rows, see `sample_rows`
        "lacks",          // no drawing: the words in a file that is not complete
        "save",           // what the Export button does: it writes into Downloads
        "button",         // the Export button, which needs something to export
        "in_columns",     // no drawing: says how a list is shown
        "switch",         // `choice` for a page, which remembers it
        "draws",          // no drawing: says whether an icon that a drawing names is known
        "Cells",          // the rows of a `Grid`
        "Content",        // what a `RowPanel` is given
        "Entry",          // a line that a tool adds to the menus of a `Grid`
        "RowPanel",       // part of a `Grid`, opened on a row
        "part_text",      // no drawing: the text of one line of a `RowPanel`
    ];
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let screen = read("shell/components.rs");
    let words: Vec<&str> = screen.split(|c: char| !c.is_alphanumeric() && c != '_').collect();
    let mut found = 0;
    for file in [
        "controls",
        "details",
        "dialog",
        "fact_list",
        "facts",
        "files",
        "form",
        "note",
        "page",
        "prompt",
        "row",
        "split",
        "states",
        "table",
        "toolbar",
        "listing",
        "search_list",
        "desk",
        "turn",
        "diagram",
        "export",
        "rows_file",
        "query",
        "queries",
        "grid",
        "row_panel",
    ] {
        for line in read(&format!("ui/{file}.rs")).lines() {
            let after = |start: &str| line.strip_prefix(start);
            let Some(rest) = after("pub fn ").or_else(|| after("pub struct ")) else {
                continue;
            };
            let name = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap();
            found += 1;
            assert!(
                words.contains(&name) || BEHIND.contains(&name),
                "ui/{file}.rs: {name} is not on the Components screen"
            );
        }
    }
    assert!(found > 25, "only {found} pieces found");
}

#[gpui_kit::test]
fn a_tick_box_stays_while_several_are_selected(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    // The grid further down numbers its rows too, so each box is looked for in its own row.
    let boxed = |ui: &mut Ui, row: usize| {
        let id = gpui_kit::SharedString::from(format!("tick-{row}"));
        ui.with(|w, _| w.within(("piece-tick", row)).try_find(id))
    };
    let seen = |ui: &mut Ui, row: usize| boxed(ui, row).is_some_and(|b| b.visible());
    let tick = |ui: &mut Ui, row: usize| {
        ui.with(|w, cx| w.hover(("piece-tick", row), cx));
        ui.settle();
        assert!(boxed(ui, row).is_some(), "it comes up under the pointer");
        let id = gpui_kit::SharedString::from(format!("tick-{row}"));
        ui.with(|w, cx| w.within(("piece-tick", row)).click(id, cx));
        ui.settle();
    };
    tick(&mut ui, 0);
    ui.with(|w, cx| w.hover("piece-says", cx));
    ui.settle();
    assert!(!seen(&mut ui, 0), "one is where the keyboard is, and shows its number");
    tick(&mut ui, 1);
    ui.with(|w, cx| w.hover("piece-says", cx));
    ui.settle();
    assert!(seen(&mut ui, 0) && seen(&mut ui, 1) && !seen(&mut ui, 2));
}

#[gpui_kit::test]
fn the_keyboard_goes_through_the_facts_and_copies_them(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let copied = |ui: &mut Ui| ui.cx.read_from_clipboard().and_then(|c| c.text());
    ui.click("fact-0");
    ui.press("down");
    ui.press("cmd-c");
    assert_eq!(copied(&mut ui).as_deref(), Some("18359"), "the exact value");
    ui.press("down");
    ui.press("down");
    ui.press("down");
    ui.press("cmd-c");
    assert!(copied(&mut ui).unwrap().starts_with("request.time <"));
    // A text of several lines is copied with all of them.
    ui.press("down");
    ui.press("cmd-c");
    assert!(copied(&mut ui).unwrap().ends_with("\n  at pay (order.ts:41)"));
    // The last one is the end.
    ui.press("down");
    ui.press("down");
    ui.press("cmd-c");
    assert_eq!(copied(&mut ui).as_deref(), Some("checkout-api"));
    ui.press("up");
    ui.press("up");
    ui.press("up");
    ui.press("cmd-c");
    assert_eq!(copied(&mut ui).as_deref(), Some("Owner"));
    // A line can lead somewhere, with the keyboard and with the pointer. It can be copied all the same.
    assert_ne!(said(&mut ui), "Followed roles/owner");
    ui.press("enter");
    assert_eq!(said(&mut ui), "Followed roles/owner");
    ui.click_label("Copy: Role");
    ui.click_label("Show this role");
    let said = ui.find("fact-2").unwrap().label().unwrap().to_string();
    assert_eq!(said, "Public: Everybody on the internet. Also without signing in.");
}

#[gpui_kit::test]
fn a_fact_can_have_a_menu_and_a_long_text_has_all_the_width(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    // The name stands above a text of several lines, which starts where the names start.
    let (name, value) = (place(&mut ui, "fact-5-name"), place(&mut ui, "fact-5-value"));
    assert!(name.bottom() <= value.top(), "{name:?} above {value:?}");
    assert_eq!(value.left(), place(&mut ui, "fact-4-name").left());
    assert!(value.size.height > name.size.height * 2.5, "three lines: {value:?}");
    // A fact beside it has its value to the right of its name, as ever.
    assert!(place(&mut ui, "fact-6-value").left() > place(&mut ui, "fact-6-name").right());
    // A menu takes the place of the copy button, and says which entry of which fact was chosen.
    assert!(ui.find("copy-fact-6").is_none() && ui.find("fact-menu-5").is_none());
    // The last fact is below the edge of the example's box.
    let down = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-600.)));
    ui.with(|w, cx| w.scroll("facts", down, cx));
    ui.settle();
    ui.click("fact-6");
    ui.click("fact-menu-6");
    ui.settle();
    let entries = ["Show only", "Hide", "Copy"].map(|name| ui.shows(name));
    assert_eq!(entries, [true; 3]);
    ui.click_label("Hide");
    ui.settle();
    assert_eq!(said(&mut ui), "Hide of fact 6");
}

#[gpui_kit::test]
fn a_list_says_which_row_the_pointer_was_pressed_on(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let cell = ui.with(|w, _| {
        let cells = w.find_all_by_role(Role::Cell);
        cells.iter().find(|c| c.visible()).unwrap().bounds()
    });
    // Away from the name, which is followed with a click of its own.
    let at = gpui_kit::point(cell.right() - px(4.), cell.center().y);
    ui.with(|w, cx| w.drag(at, at, cx));
    ui.settle();
    let said = said(&mut ui);
    assert!(said.starts_with("Clicked "), "{said}");
}

#[gpui_kit::test]
fn a_chip_in_a_search_says_whether_it_or_its_cross_was_clicked(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    assert!(ui.find("chip-0").is_none());
    ui.click("write-chips");
    ui.settle();
    let label = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    assert_eq!(label(&mut ui, "chip-0"), "Errors and worse");
    assert_eq!(label(&mut ui, "chip-1"), "\"deadline\"");
    assert_eq!(label(&mut ui, "remove-chip-1"), "Remove \"deadline\"");
    holds(&mut ui, "chips", "chip-0");
    holds(&mut ui, "chip-0", "remove-chip-0");
    let (chip, line) = (place(&mut ui, "chip-0"), place(&mut ui, "chips"));
    assert!(
        chip.size.height <= line.size.height,
        "a chip is as high as a line of the text"
    );

    ui.click("remove-chip-1");
    assert_eq!(said(&mut ui), "Remove(16..24)");
    assert_eq!(
        label(&mut ui, "chip-1"),
        "\"deadline\"",
        "the owner decides what a click does"
    );
    ui.click("chip-0");
    assert_eq!(said(&mut ui), "Change(0..15)");
    ui.settle();
    assert!(ui.find("chip-1").is_some());
    assert!(ui.find("chip-0").is_none(), "an opened chip is text again");
}

#[gpui_kit::test]
fn an_offer_says_what_it_is_and_whether_it_was_taken_or_removed(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let list = ui.find("offers").unwrap();
    assert_eq!(list.role(), Some(Role::List));
    assert_eq!(list.label(), Some("Suggestions"));
    let label = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    assert_eq!(label(&mut ui, "offers-0"), "Recent search: severity>=ERROR");
    assert_eq!(label(&mut ui, "offers-2"), "Errors and worse: 12 of the lines read");
    for group in ["Recent", "Saved", "Filters"] {
        assert!(ui.labels_of(Role::Heading).contains(&group.to_string()), "{group}");
    }
    // The keys are on one row, and only a row that can be removed has the button for it.
    let on = |ui: &mut Ui, id: &str| ui.find(id).unwrap().selected();
    assert_eq!(on(&mut ui, "offers-1"), Some(true));
    assert_ne!(on(&mut ui, "offers-0"), Some(true));
    assert_eq!(
        label(&mut ui, "offers-remove-1"),
        "Remove the saved search Payment errors"
    );
    assert!(ui.find("offers-remove-0").is_none());
    holds(&mut ui, "offers", "offers-2");
    holds(&mut ui, "offers-1", "offers-remove-1");

    ui.click("offers-2");
    assert_eq!(said(&mut ui), "Take(2)");
    ui.click("offers-remove-1");
    assert_eq!(
        said(&mut ui),
        "Remove(1)",
        "the button removes, and does not take the row too"
    );
}

#[gpui_kit::test]
fn all_of_a_long_text_is_shown_copied_and_closed(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("ask-whole");
    ui.settle();
    assert!(ui.find("whole-text").is_some(), "the box");
    ui.click("whole-close");
    ui.settle();
    assert!(ui.find("whole-text").is_none());
}

#[gpui_kit::test]
fn missing_access_is_one_line_with_a_lock_and_the_places_in_the_details(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    assert_eq!(ui.find("piece-lock").unwrap().label(), Some("Inherited roles unknown"));
    assert!(ui.find("barred-copy").is_some() && ui.find("barred-again").is_some());
    ui.click("barred-again");
    assert_eq!(said(&mut ui), "Again");
    ui.click("piece-details");
    ui.until("the details", |w, _| w.try_find("unread-1").is_some());
    let second = ui.find("unread-1").unwrap().label().unwrap().to_string();
    assert!(second.starts_with("Organisation northwind.example"), "{second}");
}

#[gpui_kit::test]
fn a_card_says_what_when_and_where_and_its_note_is_put_away(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let body = ui
        .find("card")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default();
    assert_eq!(
        body,
        "Data. The rows of the table, read a page at a time. You want to see what is stored."
    );
    ui.click("card-strip-dismiss");
    assert_eq!(said(&mut ui), "Note put away");
}

#[gpui_kit::test]
fn the_mark_of_a_card_opens_it(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("card-looks/Data");
    ui.until_text("On screen now: 3 rows");
}

/// A day of the month before this one, so that no day is still to come.
fn earlier(day: u8) -> time::Date {
    let first = gcloud_ui::clock::now().date().replace_day(1).unwrap();
    first.previous_day().unwrap().replace_day(day).unwrap()
}

fn cell(day: time::Date) -> String {
    format!("time-day-{day}")
}

/// `Thu 10 Dec, 09:00 to 17:00`, as the card says it. Whole days are said without their hours.
fn chosen(from: time::Date, start: (u8, u8), to: time::Date, end: (u8, u8, u8)) -> String {
    let now = gcloud_ui::clock::now();
    let name = |day: time::Date| {
        let (week, month) = (day.weekday().to_string(), day.month().to_string());
        let year = match day.year() == now.year() {
            true => String::new(),
            false => format!(" {}", day.year()),
        };
        format!("{} {} {}{year}", &week[..3], day.day(), &month[..3])
    };
    let one = from == to;
    let time = |(h, m): (u8, u8)| format!("{h:02}:{m:02}");
    match (start == (0, 0) && end.0 == 23, one) {
        (true, true) => format!("{}, all day", name(from)),
        (true, false) => format!("{} to {}, all day", name(from), name(to)),
        (false, true) => format!("{}, {} to {}", name(from), time(start), time((end.0, end.1))),
        (false, false) => format!(
            "{} {} to {} {}",
            name(from),
            time(start),
            name(to),
            time((end.0, end.1))
        ),
    }
}

fn time_says(ui: &mut Ui) -> String {
    ui.find("time-says").unwrap().label().unwrap().to_string()
}

#[gpui_kit::test]
fn days_are_chosen_by_two_clicks_by_dragging_and_by_the_month(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("time-month-before");
    let (tenth, twelfth) = (earlier(10), earlier(12));
    ui.click(&cell(tenth));
    assert_eq!(time_says(&mut ui), chosen(tenth, (0, 0), tenth, (23, 59, 59)));
    ui.click(&cell(twelfth));
    assert_eq!(time_says(&mut ui), chosen(tenth, (0, 0), twelfth, (23, 59, 59)));
    assert_eq!(ui.find("time-length").unwrap().label().unwrap(), "3 days");

    // A drag, from the later day to the earlier one.
    let from = place(&mut ui, &cell(earlier(20))).center();
    let to = place(&mut ui, &cell(earlier(17))).center();
    ui.with(|w, cx| w.drag(from, to, cx));
    ui.settle();
    assert_eq!(
        time_says(&mut ui),
        chosen(earlier(17), (0, 0), earlier(20), (23, 59, 59))
    );

    ui.click("time-month");
    let last = earlier(1)
        .replace_day(earlier(1).month().length(earlier(1).year()))
        .unwrap();
    assert_eq!(time_says(&mut ui), chosen(earlier(1), (0, 0), last, (23, 59, 59)));
    ui.click("show-time");
    assert!(said(&mut ui).starts_with("Chose between:"), "{}", said(&mut ui));
    // Words that no longer say what is chosen are taken away.
    ui.click("time-type");
    ui.input("soon");
    ui.settle();
    ui.click("time-range-yesterday");
    assert!(ui.find("time-wrong").is_none());
    ui.click("time-type");
    ui.input("today");
    ui.settle();
    assert!(
        ui.find("time-wrong").is_none(),
        "nothing of the old words is left before the new"
    );
    ui.click("time-cancel");
    assert_eq!(said(&mut ui), "Nothing chosen");
}

#[gpui_kit::test]
fn the_hours_are_set_by_name_by_typing_and_by_the_arrows(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("time-month-before");
    let day = earlier(10);
    ui.click(&cell(day));
    ui.click("Working hours");
    assert_eq!(time_says(&mut ui), chosen(day, (9, 0), day, (17, 0, 0)));
    assert_eq!(ui.find("time-length").unwrap().label().unwrap(), "8 hours");

    ui.click("time-start");
    ui.press("up");
    ui.settle();
    assert_eq!(time_says(&mut ui), chosen(day, (9, 15), day, (17, 0, 0)));
    ui.click("time-end");
    ui.press("down");
    ui.press("cmd-a");
    ui.input("2pm");
    ui.press("enter");
    ui.settle();
    assert_eq!(time_says(&mut ui), chosen(day, (9, 15), day, (14, 0, 0)));
    ui.press("cmd-a");
    ui.input("half past");
    ui.press("enter");
    ui.settle();
    assert_eq!(
        ui.find("time-wrong").unwrap().label().unwrap(),
        "Type a time such as 14:00 or 2pm."
    );

    // Back to the whole day, and from it to the working hours.
    ui.click("time-all-day");
    assert_eq!(time_says(&mut ui), chosen(day, (0, 0), day, (23, 59, 59)));
    ui.click("time-all-day");
    assert_eq!(time_says(&mut ui), chosen(day, (9, 0), day, (17, 0, 0)));
}

#[gpui_kit::test]
fn the_arrows_move_over_the_days_and_old_days_are_noted(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    assert!(ui.find("time-old").is_none());
    ui.click("time-month-before");
    ui.click("time-month-before");
    let day = earlier(1).previous_day().unwrap().replace_day(10).unwrap();
    ui.click(&cell(day));
    assert!(ui.find("time-old").is_some(), "lines of that day may be gone");
    ui.click("time-range-today");
    assert!(ui.find("time-old").is_none());
    ui.click("time-month-before");
    let day = earlier(10);
    ui.click(&cell(day));
    ui.press("right");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    assert_eq!(time_says(&mut ui), chosen(day, (0, 0), earlier(18), (23, 59, 59)));
}

#[gpui_kit::test]
fn a_tree_of_lessons_steps_in_and_wraps_a_long_name(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let (root, folder) = (place(&mut ui, "story-tree"), place(&mut ui, "story-folder"));
    let (done, long) = (place(&mut ui, "story-leaf-done"), place(&mut ui, "story-leaf-long"));
    assert!(root.left() < folder.left() && folder.left() < done.left());
    // A long name takes a second line; nothing of it is cut or sticks out.
    assert!(long.size.height > done.size.height, "{done:?} {long:?}");
    assert_eq!(long.right(), done.right());
    ui.click("story-leaf-long");
    assert_eq!(said(&mut ui), "Opened the long lesson");
    assert_eq!(
        ui.find("story-part-now").unwrap().label(),
        Some("The part being read, reading now")
    );
}

#[gpui_kit::test]
fn a_comparison_says_what_changed_in_words_and_keeps_long_values_inside(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    for (id, said) in [
        ("compare-container-memory", "Memory Changed, from 512Mi to 1Gi"),
        ("compare-variable-new_basket", "NEW_BASKET Added, from  to on"),
    ] {
        assert_eq!(ui.find(id).unwrap().label(), Some(said));
        holds(&mut ui, "piece-compare", id);
    }
    holds(&mut ui, "piece-compare", "compare-variable-legacy_mode");
    assert!(ui.shows("12 other settings are the same."));
}

#[gpui_kit::test]
fn a_graph_says_in_words_what_its_bars_show(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let said = ui.find("piece-graph").unwrap().label().map(str::to_string);
    assert_eq!(
        said.as_deref(),
        Some("Requests: Latest 42 a second, highest 60 a second")
    );
    let from = ui.find("piece-graph-from").unwrap().label().map(str::to_string);
    assert_eq!(from.as_deref(), Some("1 hour ago"));
    let empty = ui.find("piece-graph-empty").unwrap().label().map(str::to_string);
    assert_eq!(empty.as_deref(), Some("Server errors: Nothing in this time"));
}

#[gpui_kit::test]
fn segments_over_the_whole_width_are_equal(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    let (bar, tabs) = ui.with(|w, _| {
        let bar = w.find("full-ways").bounds();
        let all = w.find_all_by_role(gpui_kit::Role::Tab);
        let ours = all.iter().filter(|t| bar.contains(&t.bounds().center()));
        (bar, ours.map(|t| t.bounds()).collect::<Vec<_>>())
    });
    assert_eq!(tabs.len(), 3);
    for tab in &tabs {
        assert!((tab.size.width - tabs[0].size.width).abs() < px(1.5), "{tabs:?}");
    }
    assert!(
        tabs[2].right() - tabs[0].left() > bar.size.width * 0.9,
        "{tabs:?} {bar:?}"
    );
}

#[gpui_kit::test]
fn the_box_of_a_line_in_a_list_can_be_ticked(cx: &mut TestAppContext) {
    let mut ui = components(cx);
    ui.click("pick-0");
    ui.settle();
    assert!(said(&mut ui).starts_with("Ticked "), "{}", said(&mut ui));
}
