//! Nothing that a person reads or writes in Spanner ends up in a log, and rows never on disk.
mod support;

use fakecloud::{FakeCloud, PROD};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::sync::Mutex;
use support::{Ui, settings_for};

/// Every line that any part of the program logs, at the finest level.
struct Heard(Mutex<Vec<String>>);
static HEARD: Heard = Heard(Mutex::new(vec![]));

impl log::Log for Heard {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        let line = format!("{} {}", record.target(), record.args());
        self.0.lock().unwrap().push(line);
    }
    fn flush(&self) {}
}

#[gpui_kit::test]
fn queries_values_and_rows_are_not_logged_and_rows_are_not_kept(cx: &mut TestAppContext) {
    log::set_logger(&HEARD).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let mut settings = settings_for(PROD);
    let database = format!("projects/{PROD}/instances/commerce-main/databases/orders");
    settings.set_tool_state(PROD, "spanner", serde_json::json!({ "database": database }));
    let mut ui = Ui::start(settings, None, FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.press("cmd-t");
    ui.input("SELECT CONCAT('left', 'over') AS Marker, Email FROM Customers LIMIT 5");
    ui.press("cmd-enter");
    ui.until_label("leftover");
    ui.press("cmd-a");
    ui.input("SELECT broken_name FROM Customers");
    ui.press("cmd-enter");
    ui.until_label("Unrecognized name: broken_name");
    ui.settle();

    log::info!("the ear works");
    let heard = HEARD.0.lock().unwrap().clone();
    assert!(heard.iter().any(|l| l.contains("the ear works")));
    for word in ["leftover", "CONCAT", "broken_name", "@example", "Bearer", "fake-token"] {
        let found: Vec<_> = heard.iter().filter(|l| l.contains(word)).collect();
        assert!(found.is_empty(), "{word}: {found:?}");
    }
    let mut files = 0;
    for file in std::fs::read_dir(ui.dir.path()).unwrap() {
        let text = std::fs::read(file.unwrap().path()).unwrap();
        let text = String::from_utf8_lossy(&text);
        assert!(!text.contains("leftover") && !text.contains("Bearer"), "{text}");
        files += 1;
    }
    assert!(files > 0);
}
