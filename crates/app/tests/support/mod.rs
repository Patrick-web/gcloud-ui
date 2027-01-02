//! The whole app in a test window, talking to a fake cloud over real HTTP.
#![allow(dead_code)]

use cloud_core::settings::Settings;
use cloud_gcp::{Cloud, Endpoint, FixedToken, Gcloud, TokenSource};
use fakecloud::FakeCloud;
use gcloud_ui::shell::Shell;
use gcloud_ui::state::AppState;
use gpui_kit::test::{ElementSnapshot, TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Entity, Role, TestAppContext, Window, point, px};
use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

/// Tests share this, except one that measures time: it waits until it has the computer to itself.
static MACHINE: RwLock<()> = RwLock::new(());

enum Turn {
    Shared(#[allow(unused)] RwLockReadGuard<'static, ()>),
    Alone(#[allow(unused)] RwLockWriteGuard<'static, ()>),
}

// Every test has its own thread, and gives its turn back when that ends.
thread_local!(static TURN: RefCell<Option<Turn>> = const { RefCell::new(None) });

/// To be called before the app is opened.
pub fn alone() {
    TURN.with_borrow_mut(|turn| {
        *turn = None;
        *turn = Some(Turn::Alone(MACHINE.write().unwrap_or_else(PoisonError::into_inner)));
    });
}

fn share() {
    TURN.with_borrow_mut(|turn| {
        turn.get_or_insert_with(|| Turn::Shared(MACHINE.read().unwrap_or_else(PoisonError::into_inner)));
    });
}

pub struct Ui<'a> {
    pub cx: &'a mut TestAppContext,
    pub fake: FakeCloud,
    pub dir: tempfile::TempDir,
    pub window: AnyWindowHandle,
    pub shell: Entity<Shell>,
}

pub fn settings_for(project: &str) -> Settings {
    // The first-visit explanations have tests of their own. Elsewhere they are already read.
    let read_cards = cloud_core::explain::CARDS.iter().map(|c| c.key()).collect();
    let mut s = Settings {
        read_cards,
        ..Settings::default()
    };
    s.visit(project);
    s
}

/// A made-up gcloud whose login state is the content of a file.
pub fn gcloud(dir: &Path, state: &str) -> PathBuf {
    let file = dir.join("login");
    std::fs::write(&file, state).unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-gcloud/gcloud");
    let path = dir.join("gcloud");
    let script = format!(
        "#!/bin/sh\nFAKE_GCLOUD_LOGIN_SECONDS=0 FAKE_GCLOUD_STATE='{}' exec '{}' \"$@\"\n",
        file.display(),
        real.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

impl<'a> Ui<'a> {
    /// Opens the app in one project and waits for nothing.
    pub fn open(project: &str, cx: &'a mut TestAppContext) -> Self {
        Self::start(settings_for(project), None, FakeCloud::start(), cx)
    }

    pub fn start(settings: Settings, gcloud: Option<PathBuf>, fake: FakeCloud, cx: &'a mut TestAppContext) -> Self {
        let dir = tempfile::tempdir().unwrap();
        gcloud_ui::store::save(dir.path(), &settings).unwrap();
        Self::start_in(dir, gcloud, fake, cx)
    }

    pub fn start_in(
        dir: tempfile::TempDir,
        gcloud: Option<PathBuf>,
        fake: FakeCloud,
        cx: &'a mut TestAppContext,
    ) -> Self {
        Self::start_after(dir, gcloud, fake, |_| {}, cx)
    }

    /// As `start_in`, with something done between the start of the app and the opening of its window.
    pub fn start_after(
        dir: tempfile::TempDir,
        gcloud: Option<PathBuf>,
        fake: FakeCloud,
        before: impl FnOnce(&mut App),
        cx: &'a mut TestAppContext,
    ) -> Self {
        share();
        cx.executor().allow_parking();
        let signed_in = gcloud.is_none();
        let auth: Arc<dyn TokenSource> = match gcloud {
            Some(path) => Arc::new(Gcloud::at(path)),
            None => Arc::new(FixedToken),
        };
        let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), auth);
        let path = dir.path().to_path_buf();
        cx.update(|cx| gcloud_ui::init(cloud, path, cx));
        cx.update(before);
        let opening = cx.update(gcloud_ui::open_main_window);
        let (window, shell) = cx.foreground_executor().block_test(opening).unwrap();
        let mut ui = Self {
            cx,
            fake,
            dir,
            window,
            shell,
        };
        // As when somebody opens the app: the window in front is this one.
        ui.with(|w, _| w.activate_window());
        // The account is asked for on a thread of its own, and the rail and the keys of a screen
        // come only with its answer. A test that doesn't wait loses the race on a busy computer.
        // With a stand-in for gcloud the test says itself what it waits for: some act before the
        // login is known, on purpose.
        if signed_in {
            ui.until("the sign-in to be checked", |w, _| w.try_find("checking").is_none());
        } else {
            ui.settle();
        }
        ui
    }

    /// Runs `f` on the window, after everything that is ready has been done and drawn.
    pub fn with<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.settle();
        let out = self
            .cx
            .update_window(self.window, |_, window, cx| f(window, cx))
            .unwrap();
        self.settle();
        out
    }

    pub fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx
            .update_window(self.window, |_, window, cx| window.render_frame(cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Waits for something that needs an answer from the server.
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&mut Window, &mut App) -> bool) {
        let started = Instant::now();
        loop {
            self.cx.executor().advance_clock(Duration::from_millis(20));
            if self.with(&mut done) {
                return;
            }
            if started.elapsed() > Duration::from_secs(10) {
                let seen = self.labels();
                panic!("waited for {what}; on screen: {seen:#?}");
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// Until the cloud was sent a request with this in it.
    pub fn until_asked(&mut self, part: &str) {
        let end = Instant::now() + Duration::from_secs(10);
        while !self.fake.requests().iter().any(|r| r.contains(part)) {
            assert!(Instant::now() < end, "nobody asked for {part}");
            self.settle();
        }
    }

    pub fn until_label(&mut self, label: &str) {
        self.until(label, |w, _| w.find_all_by_label(label).iter().any(|e| e.visible()));
    }

    /// Any visible element whose label contains `part`.
    pub fn until_text(&mut self, part: &str) {
        self.until(part, |w, _| shows(w, part));
    }

    pub fn until_gone(&mut self, part: &str) {
        self.until(&format!("{part} to go"), |w, _| !shows(w, part));
    }

    /// Until a dialog that was just closed has faded: it catches clicks until then.
    pub fn until_faded(&mut self) {
        for _ in 0..15 {
            self.cx.executor().advance_clock(Duration::from_millis(20));
            self.settle();
        }
    }

    pub fn shows(&mut self, part: &str) -> bool {
        self.with(|w, _| shows(w, part))
    }

    pub fn labels(&mut self) -> Vec<String> {
        self.with(|w, _| {
            w.elements()
                .iter()
                .filter(|e| e.visible())
                .filter_map(|e| Some(format!("{:?} {}", e.role()?, e.label()?)))
                .collect()
        })
    }

    pub fn labels_of(&mut self, role: Role) -> Vec<String> {
        self.with(|w, _| {
            w.find_all_by_role(role)
                .iter()
                .filter(|e| e.visible())
                .filter_map(|e| e.label().map(str::to_string))
                .collect()
        })
    }

    pub fn click(&mut self, id: &str) {
        let id = gpui_kit::SharedString::from(id.to_string());
        self.with(|w, cx| w.click(id, cx));
    }

    /// Clicks the first visible element with exactly this label.
    pub fn click_label(&mut self, label: &str) {
        self.until_label(label);
        self.with(|w, cx| {
            let all = w.find_all_by_label(label);
            let at = all.iter().find(|e| e.visible()).unwrap().bounds().center();
            w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
            w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
        });
    }

    /// Clicks the first visible element of a role with exactly this label.
    pub fn click_role(&mut self, role: Role, label: &str) {
        self.with(|w, cx| {
            let all = w.find_all_by_role(role);
            let found = all.iter().find(|e| e.visible() && e.label() == Some(label));
            let at = found.unwrap_or_else(|| panic!("no {role:?} {label}")).bounds().center();
            w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
            w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
        });
    }

    /// The width and the height of something, measured in the size of the text.
    pub fn in_text_sizes(&mut self, id: &str) -> (f32, f32) {
        self.settle();
        let size = self.find(id).unwrap_or_else(|| panic!("no {id}")).bounds().size;
        self.with(|w, _| (size.width / w.rem_size(), size.height / w.rem_size()))
    }

    /// Drags the line between two panes. It is where the side named `id` meets the other pane.
    pub fn drag_edge(&mut self, id: &str, edge: Edge, by: f32) {
        self.settle();
        let b = self.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
        let (from, by) = match edge {
            Edge::Left => (point(b.left(), b.center().y), point(px(by), px(0.))),
            Edge::Right => (point(b.right(), b.center().y), point(px(by), px(0.))),
            Edge::Bottom => (point(b.center().x, b.bottom()), point(px(0.), px(by))),
        };
        self.with(|w, cx| w.drag(from, from + by, cx));
        self.settle();
    }

    pub fn press(&mut self, key: &str) {
        self.with(|w, cx| w.press(key, cx));
    }

    pub fn input(&mut self, text: &str) {
        self.with(|w, cx| w.input(text, cx));
    }

    pub fn find(&mut self, id: &str) -> Option<ElementSnapshot> {
        let id = gpui_kit::SharedString::from(id.to_string());
        self.with(|w, _| w.try_find(id))
    }

    /// Whether this button or field has the keyboard.
    pub fn has_keyboard(&mut self, id: &str) -> bool {
        self.settle();
        self.find(id).is_some_and(|e| e.try_focused() == Ok(Some(true)))
    }

    /// Presses Tab (or Shift+Tab) until the button of this name has the keyboard.
    pub fn tab_to(&mut self, key: &str, name: &str) {
        for _ in 0..60 {
            self.press(key);
            // Also what stands around it counts as having the keyboard, so look for this one.
            let there = self.with(|w, _| {
                w.elements().iter().any(|e| {
                    e.role() == Some(Role::Button) && e.label() == Some(name) && e.try_focused() == Ok(Some(true))
                })
            });
            if there {
                return;
            }
        }
        panic!("{key} never reached {name}");
    }

    /// The role and the name of what has the keyboard, such as "Button Export".
    pub fn keyboard_on(&mut self) -> Option<String> {
        self.settle();
        self.with(|w, _| {
            let all = w.elements();
            let on = all.iter().find(|e| e.try_focused() == Ok(Some(true)))?;
            Some(format!("{:?} {}", on.role()?, on.label().unwrap_or_default()))
        })
    }

    pub fn project(&mut self) -> Option<String> {
        self.shell.read_with(self.cx, |s, _| s.state().project.clone())
    }

    pub fn settings(&mut self) -> Settings {
        self.cx.update(|cx| AppState::settings(cx).clone())
    }

    pub fn can_edit(&mut self, project: &str) -> bool {
        self.cx.update(|cx| AppState::can_edit(cx, project))
    }
}

pub fn shows(window: &Window, part: &str) -> bool {
    window
        .elements()
        .iter()
        .any(|e| e.visible() && e.label().is_some_and(|l| l.contains(part)))
}

#[derive(Clone, Copy)]
pub enum Edge {
    Left,
    Right,
    Bottom,
}
