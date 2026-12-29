//! The chart above the lines: how many were read for each stretch of the time.

use super::page::Logs;
use super::state;
use crate::ui;
use crate::ui::controls::Tone;
use crate::ui::roles::{roles, stand_back};
use crate::ui::tokens::{TextStyle as _, height, space};
use cloud_core::logging::read::Time;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, MouseButton, MouseMoveEvent, TestSupportExt as _, div, pattern_slash, relative};

/// The lines of the hatching, and the room between them.
const HATCH: (f32, f32) = (1.5, 5.);

impl Logs {
    /// The pointer was let go: the stretches it went over are the time to look at.
    fn dragged(&mut self, cx: &mut Context<Self>) {
        let Some((a, b)) = self.drag.take() else { return };
        let chart = state::chart(&self.reading, self.zones(cx).clock());
        let (first, last) = (a.min(b), a.max(b));
        match (chart.bars.get(first), chart.bars.get(last)) {
            (Some(first), Some(last)) => self.look(Time::Between(first.from, last.to), cx),
            _ => cx.notify(),
        }
    }

    pub(super) fn render_chart(&self, cx: &mut Context<Self>) -> AnyElement {
        let chart = self
            .tally
            .chart
            .get_or_init(|| state::chart(&self.reading, self.zones(cx).clock()));
        let quiet = roles(cx).quiet;
        let (chosen, line) = (roles(cx).accent_soft, cx.theme().border);
        // From the bottom: errors and worse, warnings, the rest.
        let colours = [Tone::Danger.text(cx), Tone::Warning.text(cx), quiet];
        let over = self.drag.map(|(a, b)| a.min(b)..=a.max(b));
        let bars = chart.bars.iter().enumerate().map(|(i, bar)| {
            let all: usize = bar.found.iter().sum();
            let parts = bar.found.iter().zip(colours).rev().filter(|(n, _)| **n > 0);
            let parts = parts.map(|(n, colour)| div().w_full().h(relative(*n as f32 / all as f32)).bg(colour));
            let stack = v_flex()
                .w_full()
                .h(relative(all as f32 / chart.most as f32))
                .children(parts);
            div()
                .id(ui::id(format!("chart-bar-{i}")))
                .test_support()
                .aria_label(bar.said.clone())
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .justify_end()
                .px(space::XXS)
                .when(bar.unread, |d| d.bg(pattern_slash(stand_back(quiet), HATCH.0, HATCH.1)))
                .when(over.as_ref().is_some_and(|over| over.contains(&i)), |d| d.bg(chosen))
                .tooltip(ui::tip(bar.said.clone()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.drag = Some((i, i));
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                    let held = event.pressed_button == Some(MouseButton::Left);
                    if let Some((_, at)) = this.drag.as_mut().filter(|(_, at)| held && *at != i) {
                        *at = i;
                        cx.notify();
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.dragged(cx)))
                .child(stack)
        });
        let word = |id: &'static str, text: &str| {
            let said = div().id(id).test_support().aria_label(text.to_string());
            said.flex_none().child(text.to_string())
        };
        let unread = chart.unread.as_deref().map(|text| word("chart-unread", text));
        let middle = h_flex()
            .gap(space::MD)
            .child(word("chart-said", &chart.said))
            .children(unread);
        let ends = h_flex()
            .justify_between()
            .gap(space::MD)
            .text_body()
            .text_color(quiet)
            .child(word("chart-from", &chart.from))
            .child(middle)
            .child(word("chart-to", &chart.to));
        let bars = h_flex()
            .id("chart-bars")
            .h(height::CHART)
            .border_b_1()
            .border_color(line)
            // Let go beside the chart: nothing is chosen.
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .children(bars);
        v_flex()
            .id("logs-chart")
            .flex_none()
            .gap(space::XXS)
            .px(space::MD)
            .pb(space::XS)
            .child(bars)
            .child(ends)
            .into_any_element()
    }
}
