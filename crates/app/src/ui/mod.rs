//! Pieces that more than one screen uses.

pub mod actions;
pub mod controls;
mod deck;
pub mod desk;
pub mod details;
pub mod dialog;
pub mod disk;
pub mod export;
pub mod fact_list;
pub mod facts;
pub mod files;
pub mod form;
pub mod icons;
pub mod listing;
pub mod note;
pub mod notice;
pub mod page;
mod phosphor;
pub mod prompt;
pub mod roles;
pub mod row;
pub mod search_list;
pub mod split;
pub mod states;
pub mod table;
pub mod text;
pub mod tokens;
pub mod toolbar;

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

pub fn copy(text: impl Into<String>, cx: &mut App) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into()));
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
    let start = div().absolute().top(tokens::height::TOOLBAR).left(tokens::space::LG);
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
    let t = at.to_offset(offset);
    format!("{:02}:{:02}", t.hour(), t.minute())
}
