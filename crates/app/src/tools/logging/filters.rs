//! The panel beside the lines: how far back, how bad, from where, and what else the lines hold.

use super::page::Logs;
use super::state::{self, Counted, Counts, Memory, Source};
use crate::ui;
use crate::ui::controls::{Tone, icon_button, search_field, segments};
use crate::ui::desk;
use crate::ui::roles::roles;
use crate::ui::row::{Row, boxed_list, tick_box};
use crate::ui::tokens::{STRONG, TextStyle as _, space, width};
use cloud_core::logging::read::{Span, Time};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FocusHandle, Hsla, Role, SharedString, TestSupportExt as _, Window, div};
use std::rc::Rc;

const SAVED: &str = "Saved queries";
const TIME: &str = "Time range";
const SOURCE: &str = "Source";
const SEVERITY: &str = "Severity";

/// These are shown until they are folded; the others are folded until they are opened.
const OPEN: [&str; 3] = [TIME, SEVERITY, SOURCE];

/// The place of a line of the panel in the order of Tab, and whether the keyboard is at it.
fn reached(id: &SharedString, window: &mut Window, cx: &mut Context<Logs>) -> (FocusHandle, bool) {
    let key = ui::id(format!("keys-{id}"));
    let kept = window.use_keyed_state(key, cx, |_, cx| cx.focus_handle().tab_stop(true));
    let handle = kept.read(cx).clone();
    let on = handle.is_focused(window) && window.last_input_was_keyboard();
    (handle, on)
}

impl Logs {
    fn unfolded(&self, group: &str) -> bool {
        OPEN.contains(&group) != self.turned.contains(&group)
    }

    /// The name of a group, which folds it and opens it again.
    fn fold(&self, name: &'static str, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let id = ui::id(format!("fold-{name}"));
        let (keys, on) = reached(&id, window, cx);
        let mut heading = Row::new(id, div().font_weight(STRONG).child(name), name)
            .role(Role::Button)
            .keyboard(on)
            .fold_last(self.unfolded(name));
        if name == SAVED {
            heading = heading.icon(IconName::Layers);
        }
        heading
            .draw(cx)
            // Air between one group and the next.
            .mt(space::SM)
            .track_focus(&keys)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                match this.turned.iter().position(|g| *g == name) {
                    Some(at) => drop(this.turned.remove(at)),
                    None => this.turned.push(name),
                }
                cx.notify();
            }))
    }

    /// One tick box. A click writes the search.
    fn tick(
        &self,
        group: &'static str,
        row: Counted,
        mark: Option<Hsla>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let icon = tick_box(row.on, cx);
        // The colour of a severity stands in a column of its own, as a key to the lines.
        let name = match mark {
            Some(colour) => h_flex()
                .gap(space::SM)
                .child(div().w(width::CELL).child(row.label.clone()))
                .child(div().size(space::MD).rounded(space::XXS).bg(colour)),
            None => div().truncate().child(row.label.clone()),
        };
        let id = ui::id(format!("filter-{group}-{}", row.label));
        // No line of a source under a search is not the same as zero lines.
        let found = row.counted.then(|| cloud_core::format::count(row.found as i128));
        let (keys, on) = reached(&id, window, cx);
        let mut line = Row::new(id, name, row.said)
            .keyboard(on)
            .icon(icon)
            .boxed()
            .tab_through()
            .role(Role::CheckBox)
            .chosen(row.on)
            .end(div().children(found));
        if let Some((hidden, search)) = row.hide {
            let (icon, says) = match hidden {
                true => (IconName::Eye, format!("Show {} again", row.label)),
                false => (IconName::EyeOff, format!("Hide {}", row.label)),
            };
            let hide = icon_button(ui::id(format!("hide-{}", row.label)), icon, says).xsmall();
            line = line.button(hide.on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.to_list(window, cx);
                this.write(search.clone(), window, cx);
            })));
        }
        let write = row.write;
        line.draw(cx)
            .track_focus(&keys)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.to_list(window, cx);
                this.write(write.clone(), window, cx);
            }))
            .into_any_element()
    }

    fn counted(&self, cx: &mut Context<Self>) -> Rc<Vec<Counts>> {
        let search = self.desk.query(cx);
        let mut kept = self.tally.counts.borrow_mut();
        match kept.as_ref().filter(|(of, _)| *of == search) {
            Some((_, groups)) => groups.clone(),
            None => {
                let groups = Rc::new(state::counts(
                    self.reading.lines(),
                    &self.sources,
                    &self.values,
                    &search,
                ));
                *kept = Some((search, groups.clone()));
                groups
            }
        }
    }

    fn render_saved(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let saved = Memory::read(&self.project, cx).saved;
        if saved.is_empty() {
            let none = "Press the star in the search field to keep a search.";
            let said = div().id("no-saved").test_support().aria_label(none);
            let quiet = roles(cx).quiet;
            return vec![
                said.px(space::SM)
                    .py(space::XS)
                    .text_color(quiet)
                    .child(none)
                    .into_any_element(),
            ];
        }
        let row = |(name, search): (String, String)| {
            let id = ui::id(format!("saved-{name}"));
            let (keys, on) = reached(&id, window, cx);
            let said = format!("Saved search {name}");
            let line = Row::new(id, div().truncate().child(name.clone()), said)
                .role(Role::Button)
                .keyboard(on)
                .chosen(self.desk.query(cx) == search);
            line.draw(cx)
                .track_focus(&keys)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.to_list(window, cx);
                    this.write(Some(search.clone()), window, cx);
                }))
                .into_any_element()
        };
        saved.into_iter().map(row).collect()
    }

    /// The time that is shown, which opens the others, and the way back.
    fn render_times(&self, cx: &mut Context<Self>) -> Div {
        let clock = self.zones(cx).clock();
        let back = self.back.last().map(|before| {
            let says = format!("Back to the time before: {}", before.label(clock));
            icon_button("time-back", IconName::Undo2, says).on_click(cx.listener(|this, _, window, cx| {
                this.to_list(window, cx);
                this.look_back(cx);
            }))
        });
        h_flex()
            .w_full()
            .gap(space::XS)
            .child(div().flex_1().min_w_0().child(self.render_other_time(cx)))
            .children(back)
    }

    /// The six times, two to a row.
    pub(super) fn render_spans(&self, cx: &mut Context<Self>) -> Div {
        let time = self.reading.ask().time;
        let page = cx.weak_entity();
        let look = move |span: &Option<Span>, window: &mut Window, cx: &mut gpui_kit::App| {
            let Some(span) = *span else { return };
            page.update(cx, |this, cx| {
                this.typing_time = false;
                this.to_list(window, cx);
                this.look(Time::Span(span), cx);
            })
            .ok();
        };
        // Two to a row: three are wider than the card needs.
        let rows = ["logs-time", "logs-time-hours", "logs-time-days"]
            .into_iter()
            .enumerate();
        let rows: Vec<_> = rows
            .map(|(row, id)| {
                let spans = Span::ALL.into_iter().skip(row * 2).take(2);
                let choices = spans.map(|s| (Some(s), s.label()));
                segments(id, choices, time.span(), look.clone())
            })
            .collect();
        v_flex().items_start().gap(space::XS).children(rows)
    }

    /// The sources, with a search of their names.
    fn render_sources(&self, group: &Counts, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let find = self.find_source.clone();
        let typed = find.read(cx).value();
        let shown: Vec<_> = state::named(&self.sources, &typed)
            .into_iter()
            .map(Source::label)
            .collect();
        let field = search_field(&find, "Search the sources", cx).id("find-source");
        let field = div().pb(space::SM).child(field);
        let mut all = vec![field.into_any_element()];
        let rows = group.rows.iter().filter(|r| shown.contains(&r.label)).cloned();
        let rows: Vec<_> = rows.map(|row| self.tick(SOURCE, row, None, window, cx)).collect();
        if !rows.is_empty() {
            all.push(boxed_list(rows, cx).into_any_element());
        }
        if shown.is_empty() {
            let none = "No source has this in its name.";
            let said = div().id("no-source").test_support().aria_label(none);
            let quiet = roles(cx).quiet;
            all.push(
                said.px(space::SM)
                    .py(space::XS)
                    .text_color(quiet)
                    .child(none)
                    .into_any_element(),
            );
        }
        all
    }

    fn render_group(&self, group: &Counts, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if group.name == SOURCE {
            return self.render_sources(group, window, cx);
        }
        let marks = [
            Tone::Danger.text(cx),
            Tone::Warning.text(cx),
            Tone::Good.text(cx),
            roles(cx).quiet,
        ];
        let mark = |label: &str| {
            let at = ["Error", "Warning", "Info", "Debug"].iter().position(|l| *l == label);
            at.filter(|_| group.name == SEVERITY).map(|at| marks[at])
        };
        let rows = group.rows.iter().cloned();
        let rows: Vec<_> = rows
            .map(|row| {
                let mark = mark(&row.label);
                self.tick(group.name, row, mark, window, cx)
            })
            .collect();
        match rows.is_empty() {
            true => vec![],
            false => vec![boxed_list(rows, cx).into_any_element()],
        }
    }

    /// The panel of filters, unless it is hidden or an open line has its place.
    pub(super) fn render_filters(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        // In a small window an open line takes their place: the message stays readable.
        let room = window.viewport_size().width >= window.rem_size() * (<Self as desk::Page>::BOTH + 20.);
        let wanted = !Memory::read(&self.project, cx).hide_filters;
        self.crowded.set(wanted && desk::Page::is_open(self) && !room);
        if !wanted || self.crowded.get() {
            return None;
        }
        let mut column = v_flex()
            .id("logs-filters")
            .test_support()
            .role(Role::Group)
            .aria_label("Filters")
            .flex_none()
            .w(width::FIELD)
            .h_full()
            .p(space::MD)
            .border_r_1()
            .border_color(cx.theme().border)
            .text_body()
            .gap(space::XS)
            .overflow_y_scroll()
            .child(self.fold(SAVED, window, cx));
        if self.unfolded(SAVED) {
            column = column.children(self.render_saved(window, cx));
        }
        column = column.child(self.fold(TIME, window, cx));
        if self.unfolded(TIME) {
            column = column.child(self.render_times(cx));
        }
        for group in self.counted(cx).iter() {
            column = column.child(self.fold(group.name, window, cx));
            if self.unfolded(group.name) {
                column = column.children(self.render_group(group, window, cx));
            }
        }
        Some(column.into_any_element())
    }

    /// Shows the panel, or hides it.
    pub(super) fn render_filters_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hidden = Memory::read(&self.project, cx).hide_filters || self.crowded.get();
        let says = if hidden { "Show the filters" } else { "Hide the filters" };
        icon_button("logs-filters-button", IconName::PanelLeft, says)
            .on_click(cx.listener(|this, _, window, cx| this.toggle_filters(window, cx)))
    }
}
