//! Every version of one file that Google still has, newest first, and what can be done with each.

use super::actions::{CursorDown, CursorUp, OpenCursor};
use super::catalog::{Catalog, api};
use super::deeds::Deed;
use super::reads;
use crate::load::{self, Load};
use crate::ui::controls::Fitted as _;
use crate::ui::row::Row;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, handler, states};
use cloud_core::Remote;
use cloud_core::format::{bytes, date_time, plural};
use cloud_core::storage::Object;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, ScrollHandle, TestSupportExt as _, Window, div,
};
use time::UtcOffset;

pub enum VersionsEvent {
    /// Shows what is in it.
    Look(Object),
    Do(Deed, Object),
}

/// When it was written: the name of a version for a person.
pub fn written(o: &Object, zone: UtcOffset) -> String {
    date_time(&o.time_created, zone)
}

/// What became of it.
pub fn state(o: &Object, zone: UtcOffset) -> String {
    if o.is_live() {
        return "Live".into();
    }
    if !o.soft_delete_time.is_empty() {
        return format!("Deleted, kept until {}", date_time(&o.hard_delete_time, zone));
    }
    format!("Until {}", date_time(&o.time_deleted, zone))
}

pub struct Versions {
    catalog: Entity<Catalog>,
    object: Option<Object>,
    load: Load<Vec<Object>>,
    cursor: usize,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<VersionsEvent> for Versions {}

impl Versions {
    pub fn new(catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        Self {
            catalog,
            object: None,
            load: Load::default(),
            cursor: 0,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    /// Nothing is asked again while it is the same version of the same file.
    pub fn show(&mut self, object: Option<Object>, cx: &mut Context<Self>) {
        let key = |o: &Object| (o.bucket.clone(), o.name.clone(), o.generation);
        if self.object.as_ref().map(key) == object.as_ref().map(key) && !self.load.value.is_idle() {
            return;
        }
        let name = |o: &Object| (o.bucket.clone(), o.name.clone());
        if self.object.as_ref().map(name) != object.as_ref().map(name) {
            self.load = Load::default();
            self.cursor = 0;
        }
        self.object = object;
        self.reload(cx);
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(o) = self.object.clone() else {
            return;
        };
        let catalog = self.catalog.read(cx);
        let (api, at) = (api(cx), catalog.at(&o.bucket));
        let soft = catalog
            .bucket(&o.bucket)
            .is_none_or(|b| b.soft_delete_policy.retention_duration_seconds > 0);
        load::start(self, cx, |v| &mut v.load, async move {
            reads::versions(api, at, &o.name, soft).await
        });
    }

    pub fn is_busy(&self) -> bool {
        self.load.value.is_busy()
    }

    fn all(&self) -> &[Object] {
        self.load.get().map_or(&[], |v| v)
    }

    fn chosen(&self) -> Option<&Object> {
        self.all().get(self.cursor.min(self.all().len().saturating_sub(1)))
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.all().len().saturating_sub(1);
        self.cursor = self.cursor.min(last).saturating_add_signed(by).min(last);
        self.scroll.scroll_to_item(self.cursor);
        cx.notify();
    }

    fn look(&self, cx: &mut Context<Self>) {
        if let Some(o) = self.chosen().filter(|o| o.soft_delete_time.is_empty()) {
            cx.emit(VersionsEvent::Look(o.clone()));
        }
    }

    fn render_row(&self, i: usize, o: &Object, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let zone = ui::local_offset();
        let at_cursor = self.chosen().is_some_and(|c| c.generation == o.generation);
        let keyboard = at_cursor && self.focus.is_focused(window);
        let (when, size, state) = (written(o, zone), bytes(o.size), state(o, zone));

        let below = h_flex()
            .gap(space::XS)
            .when(o.is_live(), |r| {
                r.text_color(theme.success)
                    .child(Icon::new(IconName::CircleCheck).xsmall())
            })
            .child(state.clone());
        let spoken = format!("{when}, {size}, {state}");
        let when = div().font_features(ui::tabular()).child(when);
        Row::new(format!("version-{}", o.generation), when, spoken)
            .below(below)
            .end(size)
            .chosen(at_cursor)
            .keyboard(keyboard)
            .draw(cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cursor = i;
                this.focus.focus(window, cx);
                cx.notify();
            }))
    }

    fn render_deeds(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let o = self.chosen();
        let readable = o.is_some_and(|o| o.soft_delete_time.is_empty());
        let old = o.is_some_and(|o| !o.is_live());
        let deed = |id: &'static str, label: &'static str, on: bool, deed: Deed, cx: &mut Context<Self>| {
            Button::new(id)
                .fitted()
                .outline()
                .label(label)
                .disabled(!on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(o) = this.chosen() {
                        cx.emit(VersionsEvent::Do(deed, o.clone()));
                    }
                }))
        };
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap(space::SM)
            .p(space::MD)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("version-look")
                    .fitted()
                    .outline()
                    .label("Preview")
                    .accessibility_label("Preview this version")
                    .disabled(!readable)
                    .on_click(cx.listener(|this, _, _, cx| this.look(cx))),
            )
            .child(deed("version-download", "Download", readable, Deed::Download, cx))
            .child(deed("version-restore", "Restore…", old, Deed::Restore, cx))
            .child(deed(
                "version-delete",
                "Delete…",
                readable && old,
                Deed::DeleteVersion,
                cx,
            ))
    }
}

impl Focusable for Versions {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Versions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let again = handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        let frame = v_flex()
            .id("versions")
            .test_support()
            .key_context("Versions")
            .track_focus(&self.focus.clone().tab_stop(true))
            .size_full()
            .text_body()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| this.look(cx)));
        if self.load.get().is_none() {
            return match &self.load.value {
                Remote::Failed(e, _) => frame.child(states::error("versions-error", e, again, cx)),
                _ => frame.child(states::loading_rows("Loading the versions", 4)),
            };
        }
        let failed = match &self.load.value {
            Remote::Failed(e, _) => states::stale_bar("versions-stale", e, self.load.at, again, cx),
            _ => None,
        };
        let all = self.all().to_vec();
        let count = plural(all.len() as i128, "version", "versions");
        let muted = cx.theme().muted_foreground;
        let rows: Vec<_> = all
            .iter()
            .enumerate()
            .map(|(i, o)| self.render_row(i, o, window, cx))
            .collect();
        frame
            .children(failed)
            .child(
                div()
                    .flex_none()
                    .px(space::MD)
                    .pb(space::XS)
                    .text_color(muted)
                    .child(count),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("versions-list")
                            .test_support()
                            .role(Role::List)
                            .aria_label("Versions of this file")
                            .size_full()
                            .px(space::XS)
                            .track_scroll(&self.scroll)
                            .overflow_y_scroll()
                            .children(rows),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(self.render_deeds(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_says_what_became_of_it() {
        let at = |deleted: &str, soft: &str, hard: &str| Object {
            time_deleted: deleted.into(),
            soft_delete_time: soft.into(),
            hard_delete_time: hard.into(),
            ..Object::default()
        };
        let say = |o: Object| state(&o, UtcOffset::UTC);
        assert_eq!(say(at("", "", "")), "Live");
        assert_eq!(say(at("2026-11-21T20:07:16Z", "", "")), "Until 21 Nov 2026, 20:07");
        assert_eq!(
            say(at("", "2026-11-21T20:07:16Z", "2026-11-28T20:07:16Z")),
            "Deleted, kept until 28 Nov 2026, 20:07"
        );
    }
}
