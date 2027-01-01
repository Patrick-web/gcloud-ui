//! What was copied in the app: cards with their source, and one of them opened to read, change,
//! compare and copy again.

use super::actions::ClosePage;
use super::actions::{CardNext, CardPrevious};
use crate::clock;
use crate::state::AppState;
use crate::tools::TOOLS;
use crate::ui::controls;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{icon_button, search_field, segments};
use crate::ui::page::Page;
use crate::ui::prompt::Confirm;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use crate::ui::{self, notice, states};
use cloud_core::copies::{Copy, DAYS, Kind, Origin, differing, laid_out, rows};
use cloud_core::format;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, IntoElement, Role, SharedString, Subscription, Task,
    TestSupportExt as _, Window, div, relative,
};
use std::collections::HashMap;
use std::rc::Rc;
use time::OffsetDateTime;

/// The start of a text on its card: a table as cells, JSON one value in a line.
fn peek(c: &Copy) -> AnyElement {
    let start = |line: &str| line.chars().take(PEEKED.1).collect::<String>();
    if c.kind() == Kind::Table {
        let rows = rows(&c.text, PEEKED.0).into_iter().map(|row| {
            h_flex()
                .w_full()
                .gap(space::SM)
                .children(row.into_iter().take(CELLS).map(|cell| {
                    // One line for each row, whatever the value holds.
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(start(&cell.replace('\n', " ")))
                }))
        });
        return v_flex().w_full().children(rows).into_any_element();
    }
    let text = laid_out(&c.text).unwrap_or_else(|| c.text.clone());
    let lines = text.lines().take(PEEKED.0);
    v_flex()
        .w_full()
        .children(lines.map(|line| div().w_full().truncate().child(start(line))))
        .into_any_element()
}

/// Goes to where a copy was made.
pub(super) type Go = Rc<dyn Fn(&Origin, &mut Window, &mut App)>;

/// The most lines of one side of a comparison.
const COMPARED: usize = 1_000;
/// The most lines and letters of the start of a text on its card.
const PEEKED: (usize, usize) = (5, 60);
/// The most cells of a row on a card.
const CELLS: usize = 3;

struct Open {
    id: u64,
    editor: Entity<EditorState>,
    /// The other one of a comparison.
    with: Option<u64>,
}

pub(super) struct Copies {
    focus: FocusHandle,
    find: Entity<InputState>,
    /// The place of a tool in the list of tools, or all of them.
    tool: Option<usize>,
    /// The card that the arrows are on, among those shown.
    marked: Option<usize>,
    open: Option<Open>,
    /// Texts that were changed and not copied, kept while the page is open.
    drafts: HashMap<u64, String>,
    go: Go,
    _subscriptions: [Subscription; 2],
    _ages: Task<()>,
}

impl Focusable for Copies {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn tool_name(id: &str) -> &'static str {
    TOOLS.iter().find(|t| t.id == id).map_or("", |t| t.name)
}

/// What it is and of what, such as "Value in checkout-api".
fn name_of(from: &Origin) -> String {
    match (from.what.as_str(), from.of.as_str()) {
        ("", "") => "Text".into(),
        (what, "") => what.into(),
        ("", of) => of.into(),
        (what, of) => format!("{what} in {of}"),
    }
}

/// Says so when going there changes the project.
fn open_label(from: &Origin, cx: &App) -> String {
    let tool = tool_name(&from.tool);
    let here = AppState::whereabouts(cx).project;
    match from.project.is_empty() || from.project == here {
        true => format!("Open {tool}"),
        false => format!("Open {tool} in {}", from.project),
    }
}

fn in_production(from: &Origin, cx: &App) -> bool {
    AppState::settings(cx).is_production(&from.project)
}

fn source_of(from: &Origin) -> String {
    let parts = [tool_name(&from.tool), &from.project];
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Enough of a copy to tell it from the others: what it is, where from, when, and how it starts.
fn offered(c: &Copy) -> String {
    let first = c.text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
    let first: String = match first.char_indices().nth(40) {
        Some((at, _)) => format!("{}…", &first[..at]),
        None => first.to_string(),
    };
    let parts = [tool_name(&c.from.tool).to_string(), age(c)];
    let about = parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    format!("{}, {about}: {first}", name_of(&c.from))
}

fn age(c: &Copy) -> String {
    let at = OffsetDateTime::from_unix_timestamp(c.at).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let ago = format::ago(at, clock::now());
    match c.pinned {
        true => format!("{ago}, pinned"),
        false => ago,
    }
}

impl Copies {
    pub(super) fn new(go: Go, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // What grew too old while the app was open goes now.
        AppState::edit_copies(cx, |_| {});
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Search all copies"));
        let subscriptions = [
            cx.subscribe_in(&find, window, |this, _, event: &InputEvent, window, cx| {
                match event {
                    InputEvent::Change => this.marked = None,
                    InputEvent::PressEnter { .. } => {
                        if let Some(id) = this.shown(cx).get(this.marked.unwrap_or(0)).copied() {
                            this.show(id, window, cx);
                        }
                    }
                    _ => {}
                }
                cx.notify();
            }),
            cx.observe_global::<AppState>(|_, cx| cx.notify()),
        ];
        // After the page took the keyboard: one can type what is looked for at once.
        let search = find.clone();
        window.defer(cx, move |window, cx| search.focus_handle(cx).focus(window, cx));
        Self {
            focus: cx.focus_handle(),
            find,
            tool: None,
            marked: None,
            open: None,
            drafts: HashMap::new(),
            go,
            _subscriptions: subscriptions,
            _ages: clock::keep_counting(cx),
        }
    }

    fn show(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(copy) = AppState::copies(cx).get(id) else {
            return;
        };
        let (text, language) = (
            self.drafts.get(&id).unwrap_or(&copy.text).clone(),
            match copy.kind() {
                Kind::Json => "json",
                _ => "text",
            },
        );
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx).language(language).soft_wrap(true);
            state.set_value(text, window, cx);
            state
        });
        self.open = Some(Open { id, editor, with: None });
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The copies that the list shows, by the search and the tool.
    fn shown(&self, cx: &App) -> Vec<u64> {
        let words = self.find.read(cx).value().to_string();
        let tool = self.tool.map(|i| TOOLS[i].id);
        AppState::copies(cx)
            .find(tool, &words)
            .into_iter()
            .map(|c| c.id)
            .collect()
    }

    fn mark(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(last) = self.shown(cx).len().checked_sub(1) else {
            return;
        };
        self.marked = Some(match (self.marked, down) {
            (None, _) => 0,
            (Some(at), true) => (at + 1).min(last),
            (Some(at), false) => at.saturating_sub(1),
        });
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open.take() {
            let text = open.editor.read(cx).value().to_string();
            match AppState::copies(cx).get(open.id).is_some_and(|c| c.text != text) {
                true => self.drafts.insert(open.id, text),
                false => self.drafts.remove(&open.id),
            };
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = match AppState::copies(cx).all().len() {
            1 => "Delete the copy?".to_string(),
            n => format!("Delete all {} copies?", format::count(n as u64)),
        };
        Confirm::new(title, "Delete")
            .text("Pinned copies are deleted too. They can't be brought back.")
            .danger()
            .ask(|_, cx| AppState::edit_copies(cx, |c| c.clear()), window, cx);
    }

    fn card(&self, c: &Copy, marked: bool, cx: &mut Context<Self>) -> AnyElement {
        let (id, pinned) = (c.id, c.pinned);
        let name = name_of(&c.from);
        let muted = cx.theme().muted_foreground;
        let peek = peek(c);
        let go = (!c.from.tool.is_empty()).then(|| {
            let (go, from) = (self.go.clone(), c.from.clone());
            Button::new(ui::id(format!("source-{id}")))
                .ghost()
                .fitted()
                .label(open_label(&from, cx))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    go(&from, window, cx)
                })
        });
        let pin = icon_button(
            ui::id(format!("pin-{id}")),
            if pinned { IconName::PinOff } else { IconName::Pin },
            if pinned { "Unpin" } else { "Pin" },
        )
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            AppState::edit_copies(cx, |c| c.pin(id, !pinned))
        });
        let delete = icon_button(ui::id(format!("delete-{id}")), IconName::Trash, "Delete this copy").on_click(
            move |_, window, cx| {
                cx.stop_propagation();
                if !pinned {
                    return AppState::edit_copies(cx, |c| c.remove(id));
                }
                // It was kept on purpose, and it can not be brought back.
                Confirm::new("Delete the pinned copy?", "Delete")
                    .text("It can't be brought back.")
                    .danger()
                    .ask(move |_, cx| AppState::edit_copies(cx, |c| c.remove(id)), window, cx);
            },
        );
        let open = Button::new(ui::id(format!("open-{id}")))
            .ghost()
            .fitted()
            .label("Open")
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.show(id, window, cx)
            }));
        v_flex()
            .id(ui::id(format!("copy-{id}")))
            .test_support()
            .role(Role::Article)
            .aria_label(name.clone())
            .w(width::PANEL)
            .border_1()
            .border_color(match marked {
                true => cx.theme().ring,
                false => cx.theme().border,
            })
            .rounded(cx.theme().radius_lg)
            .bg(roles(cx).card)
            .cursor_pointer()
            .hover(|card| card.border_color(cx.theme().input))
            .on_click(cx.listener(move |this, _, window, cx| this.show(id, window, cx)))
            .child(
                v_flex()
                    .h(height::MAP)
                    .overflow_hidden()
                    .p(space::MD)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_code(cx)
                    .child(peek),
            )
            .child(
                v_flex()
                    .p(space::MD)
                    .gap(space::XS)
                    .child(div().w_full().truncate().text_label().child(name))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_body()
                            .text_color(muted)
                            .child(source_of(&c.from)),
                    )
                    .when(in_production(&c.from, cx), |meta| {
                        let mark = div().id(ui::id(format!("production-{id}"))).test_support();
                        let mark = mark.role(Role::Label).aria_label("Production project");
                        meta.child(h_flex().child(mark.child(controls::production(cx))))
                    })
                    .child(div().text_body().text_color(muted).child(age(c)))
                    .when(c.cut, |meta| {
                        meta.child(div().text_body().text_color(muted).child("Only the start was kept"))
                    })
                    .child(
                        h_flex()
                            .gap(space::XS)
                            .child(open)
                            .children(go)
                            .child(div().flex_1())
                            .child(pin)
                            .child(delete),
                    ),
            )
            .into_any_element()
    }

    fn list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let copies = AppState::copies(cx);
        let count = copies.all().len();
        if count == 0 {
            let text = format!("What you copy in the app is kept here for {DAYS} days.");
            return Page::new("copies", "Copies")
                .wide()
                .closes(&self.focus)
                .child(states::empty(IconName::Copy, "No copies yet", &text, cx))
                .into_any_element();
        }
        let words = self.find.read(cx).value().to_string();
        let tool = self.tool.map(|i| TOOLS[i].id);
        let found: Vec<Copy> = copies.find(tool, &words).into_iter().cloned().collect();
        let tools = std::iter::once((None, "All")).chain(TOOLS.iter().enumerate().map(|(i, t)| (Some(i), t.name)));
        let this = cx.weak_entity();
        let narrow = h_flex()
            .flex_wrap()
            .gap(space::MD)
            .child(
                div()
                    .id("copies-find")
                    .test_support()
                    .w(width::FIELD)
                    .child(search_field(&self.find, "Search all copies", cx)),
            )
            .child(segments("copies-of", tools, self.tool, move |tool, _, cx| {
                this.update(cx, |s, cx| {
                    s.tool = *tool;
                    s.marked = None;
                    cx.notify();
                })
                .ok();
            }));
        let nothing = found.is_empty();
        let cards: Vec<AnyElement> = found
            .iter()
            .enumerate()
            .map(|(i, c)| self.card(c, self.marked == Some(i), cx))
            .collect();
        let about = format!(
            "{}, kept on {HERE} for {DAYS} days. Pinned copies never expire. Text that looks like a password or a key is not kept. Up and Down choose a card, Enter opens it.",
            format::plural(count as u64, "copy", "copies"),
            HERE = cloud_core::platform::HERE
        );
        let clear = Button::new("copies-clear")
            .fitted()
            .outline()
            .label("Clear all")
            .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)));
        let page = Page::new("copies", "Copies")
            .about(about)
            .wide()
            .closes(&self.focus)
            .button(clear)
            .child(narrow)
            .when(nothing, |page| {
                page.child(states::empty(
                    IconName::SearchX,
                    "No copy matches",
                    "Try fewer letters.",
                    cx,
                ))
            })
            .child(h_flex().flex_wrap().items_start().gap(space::LG).children(cards));
        div()
            .size_full()
            .key_context("Cards")
            .on_action(cx.listener(|this, _: &CardNext, _, cx| this.mark(true, cx)))
            .on_action(cx.listener(|this, _: &CardPrevious, _, cx| this.mark(false, cx)))
            .child(page)
            .into_any_element()
    }

    /// One side of a comparison.
    fn side(&self, id: &'static str, copy: &Copy, text: &str, marks: &[bool], cx: &App) -> AnyElement {
        let lines = text
            .lines()
            .zip(marks)
            .take(COMPARED)
            .enumerate()
            .map(|(i, (line, differs))| {
                let line = SharedString::from(line.to_string());
                let row = div().w_full().min_h(height::LINE).px(space::SM).child(line.clone());
                match differs {
                    false => row.into_any_element(),
                    true => row
                        .id((id, i))
                        .test_support()
                        .role(Role::Label)
                        .aria_label(format!("Differs: {line}"))
                        .bg(roles(cx).warning_soft)
                        .into_any_element(),
                }
            });
        v_flex()
            .id(id)
            .test_support()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(space::MD)
            .child(
                div()
                    .pb(space::SM)
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(div().w_full().truncate().child(offered(copy))),
            )
            .child(v_flex().text_code(cx).children(lines))
            .into_any_element()
    }

    fn one(&mut self, copy: Copy, cx: &mut Context<Self>) -> AnyElement {
        let Some(open) = &self.open else {
            return div().into_any_element();
        };
        let editor = open.editor.clone();
        let other = open.with.and_then(|id| AppState::copies(cx).get(id)).cloned();
        let json = copy.kind() == Kind::Json;
        let others: Vec<(u64, String)> = AppState::copies(cx)
            .all()
            .iter()
            .filter(|c| c.id != copy.id)
            .map(|c| (c.id, offered(c)))
            .collect();
        let this = cx.weak_entity();
        let compare = (!others.is_empty() && other.is_none()).then(|| {
            Button::new("copy-compare")
                .fitted()
                .outline()
                .label("Compare with")
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for (id, name) in others.clone() {
                        let this = this.clone();
                        menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                            this.update(cx, |s, cx| {
                                if let Some(open) = &mut s.open {
                                    open.with = Some(id);
                                }
                                cx.notify();
                            })
                            .ok();
                        }));
                    }
                    menu.scrollable(true)
                })
        });
        let stop = other.is_some().then(|| {
            Button::new("copy-compare-end")
                .fitted()
                .outline()
                .label("Stop comparing")
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(open) = &mut this.open {
                        open.with = None;
                    }
                    cx.notify();
                }))
        });
        let lay = (json && other.is_none()).then(|| {
            let editor = editor.clone();
            Button::new("copy-lay")
                .fitted()
                .outline()
                .label("Lay out JSON")
                .on_click(move |_, window, cx| {
                    editor.update(cx, |editor, cx| match laid_out(&editor.value()) {
                        Some(text) => editor.set_value(text, window, cx),
                        None => notice::warn("This is not JSON", window, cx),
                    })
                })
        });
        let again = {
            let (editor, from) = (editor.clone(), copy.from.clone());
            Button::new("copy-again")
                .primary()
                .fitted()
                .label("Copy")
                .on_click(cx.listener(move |this, _, window, cx| {
                    let text = editor.read(cx).value().to_string();
                    ui::copy_from(from.clone(), &text, cx);
                    // What was changed is a new copy, and it is the one on screen now.
                    let newest = AppState::copies(cx)
                        .all()
                        .first()
                        .filter(|c| c.text == text)
                        .map(|c| c.id);
                    if let (Some(open), Some(id)) = (&mut this.open, newest) {
                        open.id = id;
                    }
                    notice::done("Copied", window, cx);
                }))
        };
        let source = (!copy.from.tool.is_empty()).then(|| {
            let (go, from) = (self.go.clone(), copy.from.clone());
            Button::new("source")
                .ghost()
                .fitted()
                .label(open_label(&from, cx))
                .on_click(move |_, window, cx| go(&from, window, cx))
        });
        let head = h_flex()
            .flex_none()
            .flex_wrap()
            .gap(space::SM)
            .p(space::MD)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("copy-back")
                    .ghost()
                    .fitted()
                    .icon(IconName::ArrowLeft)
                    .label("Copies")
                    .on_click(cx.listener(|this, _, window, cx| this.back(window, cx))),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w(width::FIELD)
                    .child(div().w_full().truncate().text_label().child(name_of(&copy.from)))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{}, {}", source_of(&copy.from), age(&copy))),
                    ),
            )
            .when(in_production(&copy.from, cx), |head| {
                head.child(controls::production(cx))
            })
            .children(source)
            .children(lay)
            .children(compare)
            .children(stop)
            .child(again);
        let body = match &other {
            Some(other) => {
                // JSON in one line each would differ as a whole.
                let text = |c: &Copy| laid_out(&c.text).unwrap_or_else(|| c.text.clone());
                let (left, right) = (text(&copy), text(other));
                let (first, second) = differing(&left, &right);
                h_flex()
                    .size_full()
                    .items_start()
                    .child(self.side("copy-left", &copy, &left, &first, cx))
                    .child(div().h_full().border_l_1().border_color(cx.theme().border))
                    .child(self.side("copy-right", other, &right, &second, cx))
                    .into_any_element()
            }
            None => div()
                .size_full()
                .child(
                    Editor::new(&editor)
                        .appearance(false)
                        .aria_label("The copied text")
                        .h(relative(1.)),
                )
                .into_any_element(),
        };
        let note = match (&other, copy.cut) {
            (Some(_), _) => "Lines that differ are marked",
            (None, true) => "Only the start of this text was kept",
            (None, false) => "A changed text that you copy is kept as a new copy",
        };
        v_flex()
            .id("copy-open")
            .test_support()
            .track_focus(&self.focus)
            .key_context("Page")
            .on_action(cx.listener(|this, _: &ClosePage, window, cx| this.back(window, cx)))
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .child(
                div()
                    .flex_none()
                    .px(space::MD)
                    .py(space::SM)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(note),
            )
            .into_any_element()
    }
}

impl Render for Copies {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let copy = self.open.as_ref().and_then(|o| AppState::copies(cx).get(o.id)).cloned();
        let shown = match copy {
            Some(copy) => self.one(copy, cx),
            None => self.list(cx),
        };
        div().size_full().child(shown)
    }
}
