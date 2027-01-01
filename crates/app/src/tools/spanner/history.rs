//! The queries that ran. It takes the place of the list in the side column until one goes back.

use super::Common;
use super::actions::*;
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{icon_button, search_field};
use crate::ui::prompt::Confirm;
use crate::ui::row::Row;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, states};
use cloud_core::format::{ago, duration_ms, parse_time, short_name};
use cloud_core::settings::HistoryEntry;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Role, ScrollStrategy, Subscription,
    TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use time::OffsetDateTime;

#[derive(Clone)]
pub enum QueryEvent {
    /// One that ran, or a saved one.
    Open {
        database: String,
        sql: String,
        saved_as: Option<String>,
    },
    /// Tabs with this query follow its name. `None` when it was deleted.
    Renamed { from: String, to: Option<String> },
    /// Back to the tables.
    Leave,
}

/// On one line, however it was written.
fn one_line(e: &HistoryEntry) -> String {
    e.sql.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Time and duration, which are never cut to make room for the rest.
fn when(e: &HistoryEntry) -> String {
    let when = parse_time(&e.at).map(|t| ago(t, OffsetDateTime::now_utc()));
    format!("{} · {}", when.unwrap_or_default(), duration_ms(e.elapsed_ms))
}

fn fits(e: &HistoryEntry, query: &str) -> bool {
    let all = format!("{} {} {}", e.sql, short_name(&e.database), e.outcome).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| all.contains(w))
}

pub struct History {
    common: Common,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    lines: Vec<HistoryEntry>,
    cursor: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<QueryEvent> for History {}

impl History {
    pub fn new(common: Common, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a query"));
        let subscriptions = vec![
            cx.observe_global::<AppState>(|this: &mut Self, cx| this.arrange(cx)),
            cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.cursor = None;
                    this.arrange(cx);
                }
            }),
        ];
        Self {
            common,
            search,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            lines: vec![],
            cursor: None,
            _subscriptions: subscriptions,
        }
    }

    /// Escape first clears the search. False when there was nothing to clear.
    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let some = !self.search.read(cx).value().is_empty();
        if some {
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
            self.arrange(cx);
        }
        some
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search.update(cx, |s, cx| {
            s.focus(window, cx);
            let all = 0..s.value().len();
            s.set_selected_range(all, cx);
        });
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().to_string();
        let all = AppState::settings(cx).history.get(&*self.common.project);
        let lines: Vec<_> = all.into_iter().flatten().filter(|e| fits(e, &query)).cloned().collect();
        if lines != self.lines {
            let at = self.cursor.and_then(|c| self.lines.get(c)).cloned();
            self.cursor = at.and_then(|a| lines.iter().position(|l| *l == a));
            self.lines = lines;
        }
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.lines.len() as isize - 1;
        if last < 0 {
            return;
        }
        let next = match self.cursor {
            Some(c) => (c as isize + by).clamp(0, last),
            None if by > 0 => 0,
            None => last,
        };
        self.cursor = Some(next as usize);
        self.scroll.scroll_to_item(next as usize, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(line) = self.lines.get(index) else { return };
        cx.emit(QueryEvent::Open {
            database: line.database.clone(),
            sql: line.sql.clone(),
            saved_as: None,
        });
    }

    fn delete(&mut self, entry: &HistoryEntry, cx: &mut Context<Self>) {
        let project = self.common.project.to_string();
        AppState::edit_settings(cx, |s| {
            if let Some(list) = s.history.get_mut(&project) {
                list.retain(|e| e != entry);
            }
        });
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.common.project.to_string();
        Confirm::new("Delete the whole history?", "Delete")
            .text(format!(
                "Every query that ran in {project} is taken off this list. Saved queries stay."
            ))
            .danger()
            .ask(
                move |_, cx| {
                    AppState::edit_settings(cx, |s| {
                        s.history.remove(&project);
                    })
                },
                window,
                cx,
            );
    }

    fn render_line(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let line = self.lines[index].clone();
        let at_cursor = self.cursor == Some(index);
        let has_keyboard = self.focus.contains_focused(window, cx);
        let (failed, when, sql) = (!line.ok, when(&line), one_line(&line));
        let details = format!("{} · {}", line.outcome, short_name(&line.database));
        let spoken = format!("{sql}, {}", format!("{details} · {when}").replace(" · ", ", "));
        // What the button of this line calls it.
        let name: String = sql.chars().take(80).collect();
        let view = cx.entity();
        let (copied, deletes) = (line.sql.clone(), line);
        let title = div().truncate().text_code(cx).child(sql);
        let below = h_flex()
            .w_full()
            .gap(space::XS)
            .when(failed, |l| {
                l.child(Icon::new(IconName::CircleX).xsmall().text_color(cx.theme().danger))
            })
            .child(div().flex_1().min_w_0().truncate().child(details))
            .child(
                div()
                    .id(ui::id(format!("query-when-{index}")))
                    .test_support()
                    .role(Role::Label)
                    .aria_label(when.clone())
                    .flex_none()
                    .child(when),
            );
        Row::new(format!("query-{index}"), title, spoken)
            .below(below)
            .chosen(at_cursor)
            .keyboard(at_cursor && has_keyboard)
            .button(
                icon_button(("delete-query", index), IconName::Trash, format!("Delete {name}"))
                    .xsmall()
                    .tooltip("Delete")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.delete(&deletes, cx)
                    })),
            )
            .draw(cx)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.cursor = Some(index);
                this.open(index, cx);
            }))
            .context_menu(move |menu, _, _| {
                let (view, sql) = (view.clone(), copied.clone());
                menu.item(
                    PopupMenuItem::new("Open in a new tab")
                        .icon(IconName::SquareTerminal)
                        .on_click(move |_, _, cx| view.update(cx, |this, cx| this.open(index, cx))),
                )
                .item(
                    PopupMenuItem::new("Copy the SQL")
                        .icon(IconName::Copy)
                        .on_click(move |_, _, cx| ui::copy("Query", sql.clone(), cx)),
                )
            })
    }
}

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let settings = AppState::settings(cx);
        let off = !settings.keep_history;
        let has_any = settings
            .history
            .get(&*self.common.project)
            .is_some_and(|l| !l.is_empty());
        let nothing = self.lines.is_empty().then(|| match has_any {
            true => states::empty(
                IconName::SearchX,
                "No query matches",
                "The search looks in the text, the name and the database.",
                cx,
            ),
            false if off => states::empty(
                IconName::ListClock,
                "History is switched off",
                cloud_core::platform::on_mac(
                    "Settings (Cmd+,) switches it on again.",
                    "Settings (Ctrl+,) switches it on again.",
                ),
                cx,
            ),
            false => states::empty(
                IconName::ListClock,
                "No queries yet",
                "Every query you run is listed here.",
                cx,
            ),
        });
        let empty = nothing.is_some();
        let list = uniform_list(
            "queries",
            self.lines.len(),
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                range.map(|i| this.render_line(i, window, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full()
        .px(space::XS);
        v_flex()
            .id("history")
            .test_support()
            .role(Role::Group)
            .aria_label("Queries that ran")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| {
                let index = this.cursor.or((!this.lines.is_empty()).then_some(0));
                if let Some(i) = index {
                    this.open(i, cx);
                }
            }))
            .child(
                h_flex()
                    .p(space::SM)
                    .gap(space::XS)
                    .child(
                        icon_button("leave-history", IconName::ArrowLeft, "Back to the tables")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(QueryEvent::Leave))),
                    )
                    .child(div().flex_1().text_heading().child("History"))
                    .when(!empty, |row| {
                        row.child(
                            Button::new("clear-history")
                                .ghost()
                                .fitted()
                                .icon(IconName::Trash)
                                .accessibility_label("Delete the whole history")
                                .tooltip("Delete the whole history")
                                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx))),
                        )
                    }),
            )
            .child(
                div()
                    .px(space::MD)
                    .pb(space::SM)
                    .child(search_field(&self.search, "Find a query", cx).id("find-query")),
            )
            .when(off && !empty, |v| {
                v.child(
                    div()
                        .px(space::MD)
                        .pb(space::SM)
                        .text_small()
                        .text_color(muted)
                        .child("History is switched off. These are older."),
                )
            })
            .child(match nothing {
                Some(n) => div().flex_1().min_h_0().child(n).into_any_element(),
                None => div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(Scrollbar::vertical(&self.scroll))
                    .into_any_element(),
            })
    }
}
