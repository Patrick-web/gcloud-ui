//! A list with a search on top: the projects, the databases, the buckets, and everything by name.
//!
//! The toolkit remembers the place of the selected line. Lines arrive while the list is open, and
//! Enter would then act on another one. This remembers what was selected, by its key.

use super::controls::icon_button;
use super::tokens::{TextStyle as _, space};
use crate::ui;
use gpui_kit::assets::IconName;
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::component::command::{Command, CommandState};
use gpui_kit::component::{ActiveTheme as _, IndexPath, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, DispatchPhase, Div, Entity, Pixels, Point, Role, ScrollEvent, SharedString, TestSupportExt as _, Window,
    canvas, div,
};
use std::cell::RefCell;
use std::rc::Rc;

/// A line, with a key that stays the same when other lines come and go.
pub type Keyed<T> = (SharedString, T);

/// Where a key stands: its group, then its line in it.
fn place(keys: &[Vec<SharedString>], key: &SharedString) -> Option<IndexPath> {
    keys.iter().enumerate().find_map(|(section, group)| {
        let row = group.iter().position(|k| k == key)?;
        Some(IndexPath::new(row).section(section))
    })
}

#[derive(Default)]
struct Kept {
    keys: Vec<Vec<SharedString>>,
    query: SharedString,
    /// What somebody selected. Nothing means the first line, whichever that is.
    chosen: Option<SharedString>,
    /// Selected as soon as it is there.
    start: Option<SharedString>,
    /// Where the pointer lies still. A line that slides under it is not a choice.
    rest: Option<Point<Pixels>>,
    /// How many arrow keys were pressed that the list has not answered yet. Until the next frame.
    by_key: usize,
}

impl Kept {
    fn target(&self) -> IndexPath {
        let chosen = self.chosen.as_ref().and_then(|key| place(&self.keys, key));
        chosen.unwrap_or_else(|| {
            let first = self.keys.iter().position(|group| !group.is_empty());
            IndexPath::new(0).section(first.unwrap_or(0))
        })
    }

    /// The list says that this line is selected now. True when that has to be taken back.
    fn selected(&mut self, index: IndexPath, pointer: Point<Pixels>) -> bool {
        let key = self.keys.get(index.section).and_then(|g| g.get(index.row)).cloned();
        if key == self.chosen || key.is_none() {
            return false;
        }
        let by_key = self.by_key > 0;
        self.by_key = self.by_key.saturating_sub(1);
        if !by_key && self.rest == Some(pointer) {
            return index != self.target();
        }
        (self.chosen, self.start) = (key, None);
        false
    }
}

pub struct SearchList<T> {
    state: Entity<CommandState>,
    rows: Vec<Vec<T>>,
    kept: Rc<RefCell<Kept>>,
}

impl<T: Clone> SearchList<T> {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let kept = Kept {
            rest: Some(window.mouse_position()),
            ..Default::default()
        };
        Self {
            state: cx.new(|cx| CommandState::new(window, cx)),
            rows: vec![],
            kept: Rc::new(RefCell::new(kept)),
        }
    }

    /// Selects this line as soon as it is there, unless somebody chose another one by then.
    pub fn start_at(self, key: impl Into<SharedString>) -> Self {
        self.kept.borrow_mut().start = Some(key.into());
        self
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| state.focus(window, cx));
    }

    /// What stands in the search field.
    pub fn typed(&self, cx: &App) -> SharedString {
        self.state.read(cx).query(cx)
    }

    /// Other lines take the place of these: with this in the search field, and on this line.
    pub fn turn(&self, query: &str, line: Option<SharedString>, window: &mut Window, cx: &mut App) {
        {
            let mut kept = self.kept.borrow_mut();
            kept.query = query.to_string().into();
            kept.keys = vec![];
            (kept.chosen, kept.start) = (None, line);
        }
        self.state
            .update(cx, |state, cx| state.set_query(query.to_string(), window, cx));
        self.focus(window, cx);
    }

    pub fn at(&self, index: IndexPath) -> Option<T> {
        self.rows.get(index.section)?.get(index.row).cloned()
    }

    pub fn selected(&self, cx: &App) -> Option<T> {
        self.at(self.state.read(cx).selected_index()?)
    }

    /// The lines of each group, for what is typed. A new search starts at its best match. Otherwise
    /// what was selected stays so, and in sight, wherever it stands now.
    pub fn set(&mut self, query: &str, rows: Vec<Vec<Keyed<T>>>, window: &mut Window, cx: &mut App) {
        let mut keys = vec![];
        self.rows = rows
            .into_iter()
            .map(|group| {
                let (names, lines): (Vec<_>, Vec<_>) = group.into_iter().unzip();
                keys.push(names);
                lines
            })
            .collect();
        let mut kept = self.kept.borrow_mut();
        let typed = kept.query != query;
        if !typed && kept.keys == keys {
            return;
        }
        if typed {
            kept.query = query.to_string().into();
            (kept.chosen, kept.start) = (None, None);
        }
        if let Some(start) = kept.start.take_if(|key| place(&keys, key).is_some()) {
            kept.chosen = Some(start);
        }
        if kept.chosen.as_ref().is_some_and(|key| place(&keys, key).is_none()) {
            kept.chosen = None;
        }
        kept.keys = keys;
        kept.rest = Some(window.mouse_position());
        kept.by_key = 0;
        if kept.keys.iter().any(|group| !group.is_empty()) {
            self.state.select(self.kept.clone(), window, cx);
        }
    }

    /// The search field and the list. `framed` when it stands in a page and not in a layer.
    pub fn command(&self, words: &'static str, name: &'static str, framed: bool, cx: &App) -> Command {
        let (state, kept) = (self.state.clone(), self.kept.clone());
        Command::new(&self.state)
            .large()
            .bordered(framed)
            // It paints its own ground, which would else show its corners outside those of the layer.
            .rounded(cx.theme().radius_lg)
            .filterable(false)
            .placeholder(words)
            .aria_label(name)
            .on_select(move |index, window, cx| {
                // While somebody types, the lines still belong to the text before.
                let typing = state.read(cx).query(cx) != kept.borrow().query;
                if !typing && kept.borrow_mut().selected(index, window.mouse_position()) {
                    state.select(kept.clone(), window, cx);
                }
            })
    }

    /// Around the command: hears the arrow keys and the wheel before the list does.
    pub fn frame(&self, command: Command) -> Div {
        let arrow = |kept: &Rc<RefCell<Kept>>| {
            let kept = kept.clone();
            move |window: &Window| {
                let later = kept.clone();
                window.on_next_frame(move |_, _| later.borrow_mut().by_key = 0);
                let mut kept = kept.borrow_mut();
                kept.by_key += 1;
                // The list may scroll under the pointer now.
                kept.rest = Some(window.mouse_position());
            }
        };
        let (up, down, wheel) = (arrow(&self.kept), arrow(&self.kept), self.kept.clone());
        div()
            .w_full()
            .relative()
            .capture_action(move |_: &SelectUp, window, _| up(window))
            .capture_action(move |_: &SelectDown, window, _| down(window))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                            if phase == DispatchPhase::Capture {
                                wheel.borrow_mut().rest = None;
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
            .child(command)
    }
}

/// Above the search, on a page of a list: which one it is, and the way back.
pub fn page_head(name: &'static str, back: ui::Handler, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap(space::XS)
        .px(space::SM)
        .pt(space::SM)
        .child(
            icon_button("page-back", IconName::ArrowLeft, "Back to everything")
                .tooltip("Back to everything")
                .on_click(ui::on_click(&back)),
        )
        .child(
            div()
                .id("page-name")
                .test_support()
                .role(Role::Heading)
                .aria_label(name)
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(name),
        )
}

trait Select {
    /// Selects the target and scrolls to it. The list knows its lines only once it is drawn.
    fn select(&self, kept: Rc<RefCell<Kept>>, window: &mut Window, cx: &mut App);
}

impl Select for Entity<CommandState> {
    fn select(&self, kept: Rc<RefCell<Kept>>, window: &mut Window, cx: &mut App) {
        let state = self.clone();
        window.defer(cx, move |window, cx| {
            let target = kept.borrow().target();
            state.update(cx, |state, cx| {
                // Only a change scrolls, and the same line can stand elsewhere now.
                state.set_selected_index(None, window, cx);
                state.set_selected_index(Some(target), window, cx);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px};

    fn list(names: &[&'static str]) -> Kept {
        Kept {
            keys: vec![names.iter().map(|n| (*n).into()).collect()],
            rest: Some(point(px(5.), px(5.))),
            ..Default::default()
        }
    }

    #[test]
    fn a_line_that_slides_under_a_still_pointer_is_no_choice() {
        let mut l = list(&["a", "b", "c"]);
        assert!(l.selected(IndexPath::new(2), point(px(5.), px(5.))), "to be taken back");
        assert_eq!(l.target(), IndexPath::new(0));
        assert!(
            !l.selected(IndexPath::new(2), point(px(5.), px(6.))),
            "the pointer moved"
        );
        assert_eq!(l.target(), IndexPath::new(2));
        l.by_key = 2;
        assert!(!l.selected(IndexPath::new(2), point(px(5.), px(5.))), "two arrow keys");
        assert!(!l.selected(IndexPath::new(1), point(px(5.), px(5.))), "an arrow key");
        assert_eq!(l.target(), IndexPath::new(1));
    }

    #[test]
    fn what_was_chosen_is_found_again_by_its_key() {
        let mut l = list(&["a", "b"]);
        l.chosen = Some("b".into());
        l.keys = vec![vec!["new".into()], vec!["a".into(), "b".into()]];
        assert_eq!(l.target(), IndexPath::new(1).section(1));
        l.chosen = None;
        assert_eq!(l.target(), IndexPath::new(0), "nothing chosen: the first");
    }
}
