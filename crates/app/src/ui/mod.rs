//! Pieces that more than one screen uses.

pub mod access;
pub mod actions;
pub mod browse;
pub mod cards;
pub mod columns;
pub mod compare;
pub mod controls;
pub mod course;
pub mod cover;
mod deck;
pub mod desk;
pub mod details;
pub mod diagram;
pub mod dialog;
pub mod disk;
pub mod doc_tabs;
pub mod entrance;
pub mod export;
pub mod fact_list;
pub mod facts;
pub mod files;
pub mod form;
pub mod graph;
pub mod grid;
pub mod header;
pub mod icons;
pub mod keys;
pub mod listing;
pub mod note;
pub mod notice;
pub mod outline;
pub mod page;
pub mod params;
pub mod passing;
mod phosphor;
pub mod prompt;
pub mod queries;
pub mod query;
pub mod roles;
pub mod row;
pub mod row_panel;
pub mod rows_file;
pub mod search_list;
pub mod selected;
pub mod split;
pub mod states;
pub mod table;
pub mod text;
pub mod time_card;
pub mod tokens;
pub mod toolbar;
pub mod turn;
pub mod who_can;
pub mod whole;

pub use passing::copy_secret;

use crate::state::AppState;
use cloud_core::copies::Origin;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyView, App, AppContext as _, ClickEvent, Context, Empty, Entity, IntoElement, ParentElement as _, Pixels, Point,
    SharedString, Styled as _, Window, anchored, deferred, div, px,
};
use std::rc::Rc;

pub type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A callback into a view that shared elements can hold.
pub fn handler<V: 'static>(cx: &Context<V>, run: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static) -> Handler {
    let view = cx.weak_entity();
    Rc::new(move |window, cx| {
        view.update(cx, |view, cx| run(view, window, cx)).ok();
    })
}

pub fn on_click(handler: &Handler) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let handler = handler.clone();
    move |_, window, cx| handler(window, cx)
}

/// The offset of this machine's clock, for showing times.
pub fn local_offset() -> time::UtcOffset {
    static OFFSET: std::sync::OnceLock<time::UtcOffset> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC))
}

/// Puts the text on the clipboard and keeps it for the Copies page. `what` names what it is, such as
/// "File path".
pub fn copy(what: impl Into<String>, text: impl Into<String>, cx: &mut App) {
    let (what, text) = (what.into(), text.into());
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()));
    // Afterwards: whoever copies may be in the middle of an update, and where it was is read from there.
    cx.defer(move |cx| {
        let from = AppState::whereabouts(cx);
        AppState::keep_copy(&text, Origin { what, ..from }, cx);
        if cloud_core::copies::is_secret(&text) {
            say_not_kept("it looks like a secret", cx);
        }
    });
}

/// Copies the value of a field or a column. One whose name says that it is secret is not kept.
pub fn copy_field(what: impl Into<String>, field: &str, text: impl Into<String>, cx: &mut App) {
    let text = text.into();
    if !cloud_core::copies::is_secret_name(field) {
        return copy(what, text, cx);
    }
    unkept(text, "it looks like a secret", cx);
}

/// Copies a value of a column: kept unless the column is private or its name says that it is secret.
pub fn copy_cell(what: impl Into<String>, field: &str, text: String, private: bool, cx: &mut App) {
    match private {
        true => copy_private(text, cx),
        false => copy_field(what, field, text, cx),
    }
}

/// Copies something that is read from the user's data and must never be saved, such as what a message holds.
/// It is on the clipboard only, and an earlier copy of the same text is forgotten.
pub fn copy_private(text: impl Into<String>, cx: &mut App) {
    unkept(text.into(), "what it holds is never saved", cx);
}

fn unkept(text: String, why: &'static str, cx: &mut App) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()));
    cx.defer(move |cx| {
        AppState::edit_copies(cx, |copies| copies.refuse(&text));
        say_not_kept(why, cx);
    });
}

fn say_not_kept(why: &str, cx: &mut App) {
    if let Some(window) = cx.active_window() {
        let said = format!("Copied, but not kept in Copies: {why}");
        window.update(cx, |_, window, cx| notice::done(said, window, cx)).ok();
    }
}

/// Copies a text again, from where it was first copied.
pub fn copy_from(from: Origin, text: &str, cx: &mut App) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.to_string()));
    AppState::keep_copy(text, from, cx);
}

/// "Copied the line as JSON" and "Copy the path" name what they copy.
pub fn copied_part(label: &str) -> String {
    let part = label
        .strip_prefix("Copied ")
        .or_else(|| label.strip_prefix("Copy "))
        .unwrap_or(label);
    let part = part
        .strip_prefix("a ")
        .or_else(|| part.strip_prefix("the "))
        .unwrap_or(part);
    cloud_core::format::sentence(part)
}

/// What a cell says in full. Nothing while a menu is open: the tip would lie over its first line.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| match window.context_stack().iter().any(|c| c.contains("PopupMenu")) {
        true => cx.new(|_| Empty).into(),
        false => Tooltip::new(text.clone()).build(window, cx),
    }
}

pub fn id(name: impl Into<String>) -> SharedString {
    SharedString::from(name.into())
}

/// Digits of equal width, so that numbers under each other line up.
pub fn tabular() -> gpui_kit::FontFeatures {
    gpui_kit::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// A menu that a key opened, at a place in the window.
pub fn popup(at: Point<Pixels>, menu: Entity<PopupMenu>) -> impl IntoElement {
    let menu = anchored().position(at).snap_to_window_with_margin(px(8.)).child(menu);
    deferred(menu).with_priority(1)
}

/// The same, for a menu that a key opened: below the title of the part it is about.
pub fn popup_here(menu: Entity<PopupMenu>) -> impl IntoElement {
    let menu = anchored().snap_to_window_with_margin(px(8.)).child(menu);
    let start = div().absolute().top(tokens::height::toolbar()).left(tokens::space::LG);
    start.child(deferred(menu).with_priority(1))
}

/// As high as wanted, or as the window leaves room for beside the search field, a note and a help
/// line. Otherwise the layer cuts the list, and the selected line with it.
pub fn list_height(wanted: f32, note: bool, window: &Window) -> gpui_kit::Rems {
    let window_height = window.viewport_size().height / window.rem_size();
    let beside = 9. + if note { 4.5 } else { 0. };
    gpui_kit::rems(wanted.min(window_height * 0.9 - beside).max(6.))
}

/// The time of day, for "read at".
pub fn clock(at: time::OffsetDateTime, offset: time::UtcOffset) -> String {
    cloud_core::format::clock(at.to_offset(offset), cloud_core::format::Upto::Minute)
}
