//! The strip of open tabs that a tool with an explorer shows above its work.

use crate::ui;
use crate::ui::controls::Fitted as _;
use crate::ui::tokens::{TextStyle as _, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, App, ClickEvent, Context, Div, IntoElement, Pixels, Role, ScrollHandle, SharedString, Stateful,
    TestSupportExt as _, Window, canvas, div, px,
};
use std::cell::Cell;
use std::rc::Rc;

/// A longer name loses its end.
const TAB: Pixels = px(260.);

/// One tab, as the strip shows it.
pub struct StripTab {
    pub id: u64,
    pub name: String,
    /// The name with where it is, for a screen reader.
    pub spoken: String,
    pub icon: IconName,
    /// It is only looked at: the next one takes its place.
    pub preview: bool,
    /// It has changes that are not saved.
    pub unsaved: bool,
    /// Where it is, when two tabs would else look alike.
    pub place: Option<String>,
}

/// Where the strip was, to keep the open tab in sight.
#[derive(Default)]
pub struct StripState {
    pub scroll: ScrollHandle,
    /// How wide the strip and its open tab were, to notice when one of them changes.
    widths: Rc<Cell<(Pixels, Pixels)>>,
}

pub struct Strip<'a> {
    pub state: &'a StripState,
    pub tabs: Vec<StripTab>,
    pub active: usize,
    pub can_reopen: bool,
    /// What the entries of the menu show as their keys.
    pub close: Box<dyn Action>,
    pub reopen: Box<dyn Action>,
    pub new: Box<dyn Action>,
    /// The key context in which `new` is bound.
    pub context: &'static str,
    /// What a preview tab says when it is pointed at.
    pub preview_tip: &'static str,
}

/// What the strip asks of the view that holds the tabs.
pub trait Tabbed: Sized + 'static {
    fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>);
    fn close_tabs(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>);
    fn move_tab(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>);
    fn rename_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>);
    fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

fn mark(id: String, spoken: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    let spoken: SharedString = spoken.into();
    let text: SharedString = text.into();
    div()
        .id(ui::id(id))
        .role(Role::Label)
        .aria_label(spoken)
        .text_small()
        .child(text)
}

fn tab<V: Tabbed>(t: &StripTab, preview_tip: &'static str, cx: &mut Context<V>) -> Tab {
    let id = t.id;
    let icon = if t.unsaved { IconName::LockOpen } else { t.icon };
    Tab::new()
        .label(t.name.clone())
        .aria_label(t.spoken.clone())
        .prefix(div().pl(space::SM).child(Icon::new(icon).xsmall()))
        .suffix(
            h_flex()
                .pr(space::XS)
                .gap(space::XS)
                .when(t.unsaved, |s| {
                    let word = mark(format!("tab-unsaved-{id}"), "not saved", "not saved");
                    s.child(word.text_color(cx.theme().warning).test_support())
                })
                .when(t.preview, |s| {
                    // The font has no italics, so a word says it.
                    let word = mark(format!("tab-preview-{id}"), "preview", "preview");
                    let word = word.tooltip(move |window, cx| Tooltip::new(preview_tip).build(window, cx));
                    s.child(word.test_support())
                })
                .children(t.place.as_ref().map(|place| {
                    let text = format!("· {place}");
                    mark(format!("tab-place-{id}"), text.clone(), text).test_support()
                }))
                .child(
                    Button::new(("close-tab", id))
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .accessibility_label(format!("Close {}", t.name))
                        .on_click(cx.listener(move |view: &mut V, _, window, cx| {
                            cx.stop_propagation();
                            view.close_tabs(vec![id], window, cx)
                        })),
                ),
        )
}

pub fn strip<V: Tabbed>(strip: Strip, cx: &mut Context<V>) -> impl IntoElement + use<V> {
    let view = cx.entity();
    let many = strip.tabs.len() > 1;
    let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
    let children: Vec<Tab> = strip.tabs.iter().map(|t| tab(t, strip.preview_tip, cx)).collect();
    let keep_in_sight = keep_in_sight(strip.state, strip.active, cx.entity_id());
    let (menu_view, order_view) = (view.clone(), view.clone());
    let (close, reopen, can_reopen) = (strip.close, strip.reopen, strip.can_reopen);
    div()
        .id("doc-tabs")
        .test_support()
        .w_full()
        .relative()
        .child(
            TabBar::new("documents")
                .folder()
                .menu(many)
                .max_width(TAB)
                .track_scroll(&strip.state.scroll)
                .selected_index(strip.active)
                .children(children)
                .on_click(move |i, window, cx| view.update(cx, |v, cx| v.activate_tab(*i, window, cx)))
                .on_reorder(move |from, to, window, cx| order_view.update(cx, |v, cx| v.move_tab(from, to, window, cx)))
                .context_menu(move |i, menu, _, _| {
                    let Some(id) = ids.get(i).copied() else { return menu };
                    let run = |act: fn(&mut V, u64, Vec<u64>, &mut Window, &mut Context<V>)| {
                        let (view, ids) = (menu_view.clone(), ids.clone());
                        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                            view.update(cx, |v, cx| act(v, id, ids.clone(), window, cx))
                        }
                    };
                    let last = i + 1 == ids.len();
                    menu.item(PopupMenuItem::new("Rename…").on_click(run(|v, id, _, w, cx| v.rename_tab(id, w, cx))))
                        .separator()
                        .item(
                            PopupMenuItem::new("Close")
                                .action(close.boxed_clone())
                                .on_click(run(|v, id, _, w, cx| v.close_tabs(vec![id], w, cx))),
                        )
                        .item(
                            PopupMenuItem::new("Close the others")
                                .disabled(ids.len() < 2)
                                .on_click(run(|v, id, ids, w, cx| {
                                    v.close_tabs(ids.into_iter().filter(|t| *t != id).collect(), w, cx)
                                })),
                        )
                        .item(
                            PopupMenuItem::new("Close those to the right")
                                .disabled(last)
                                .on_click(run(|v, id, ids, w, cx| {
                                    let right = ids.into_iter().skip_while(|t| *t != id).skip(1);
                                    v.close_tabs(right.collect(), w, cx)
                                })),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new("Open the closed tab again")
                                .action(reopen.boxed_clone())
                                .disabled(!can_reopen)
                                .on_click(run(|v, _, _, w, cx| v.reopen_tab(w, cx))),
                        )
                })
                .suffix(
                    div().px(space::XS).child(
                        Button::new("new-query")
                            .ghost()
                            .fitted()
                            .icon(IconName::Plus)
                            .accessibility_label("New query")
                            .tooltip_with_action("New query", strip.new.as_ref(), Some(strip.context))
                            .on_click(cx.listener(|v: &mut V, _, window, cx| v.new_tab(window, cx))),
                    ),
                ),
        )
        .child(keep_in_sight)
}

/// Draws nothing. A smaller window, or a tab that gets wider, would else push the open tab out of view.
/// It stands behind the strip, so that it sees the widths of this very frame.
fn keep_in_sight(state: &StripState, open: usize, view: gpui_kit::EntityId) -> impl IntoElement + use<> {
    let (strip, seen) = (state.scroll.clone(), state.widths.clone());
    canvas(
        move |_, window, _| {
            let tab = strip.bounds_for_item(open).map(|b| b.size.width).unwrap_or_default();
            let now = (strip.bounds().size.width, tab);
            if seen.replace(now) != now {
                strip.scroll_to_item(open);
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        },
        |_, _, _, _| (),
    )
    .absolute()
    .size_0()
}
