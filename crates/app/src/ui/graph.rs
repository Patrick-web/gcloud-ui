//! One number over a stretch of time, as bars, with what it comes to said in words.

use crate::ui;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, ElementId, Hsla, SharedString, TestSupportExt as _, Window, div, relative};

/// What the bars count. Graphs that stand together each have their own colour; the title says
/// which is which, so the colour never stands alone.
#[derive(Debug, Clone, Copy, Default)]
pub enum Hue {
    #[default]
    Green,
    Blue,
    Violet,
    /// For a number that is bad to see.
    Red,
}

impl Hue {
    fn fill(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Hue::Green => theme.success,
            Hue::Blue => theme.blue,
            Hue::Violet => theme.info,
            Hue::Red => theme.danger,
        }
    }
}

#[derive(IntoElement)]
pub struct Graph {
    id: &'static str,
    title: &'static str,
    said: SharedString,
    /// Each bar with what its tooltip says.
    bars: Vec<(f64, String)>,
    hue: Hue,
    ends: (SharedString, SharedString),
}

impl Graph {
    /// A graph with words and no bars: nothing was there, or it could not be read.
    pub fn new(id: &'static str, title: &'static str, said: impl Into<SharedString>) -> Self {
        Self {
            id,
            title,
            said: said.into(),
            bars: vec![],
            hue: Hue::default(),
            ends: Default::default(),
        }
    }

    /// The oldest first. `None` is a stretch with nothing in it.
    pub fn bars(mut self, values: &[Option<f64>], show: impl Fn(f64) -> String) -> Self {
        self.bars = values
            .iter()
            .map(|v| (v.unwrap_or(0.), v.map_or_else(|| "Nothing".into(), &show)))
            .collect();
        self
    }

    pub fn hue(mut self, hue: Hue) -> Self {
        self.hue = hue;
        self
    }

    /// What stands below the first and the last bar.
    pub fn ends(mut self, from: impl Into<SharedString>, to: impl Into<SharedString>) -> Self {
        self.ends = (from.into(), to.into());
        self
    }
}

impl RenderOnce for Graph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = roles(cx).quiet;
        let colour = self.hue.fill(cx);
        let most = self.bars.iter().map(|b| b.0).fold(0., f64::max);
        let id = self.id;
        let bars = self.bars.into_iter().enumerate().map(|(i, (value, said))| {
            let high = if most > 0. { (value / most) as f32 } else { 0. };
            div()
                .id(ui::id(format!("{id}-bar-{i}")))
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .justify_end()
                .px(space::XXS)
                .tooltip(ui::tip(said))
                .child(div().w_full().h(relative(high)).bg(colour))
        });
        let head = h_flex()
            .justify_between()
            .flex_wrap()
            .gap(space::SM)
            .child(div().text_body().child(self.title))
            .child(div().text_body().text_color(quiet).child(self.said.clone()));
        let (from, to) = self.ends;
        let end = |side: &str, words: SharedString| {
            let end = div().id(ui::id(format!("{id}-{side}"))).test_support();
            end.aria_label(words.clone()).child(words)
        };
        let ends = h_flex()
            .justify_between()
            .gap(space::MD)
            .text_body()
            .text_color(quiet)
            .child(end("from", from))
            .child(end("to", to));
        v_flex()
            .id(ElementId::from(id))
            .test_support()
            .aria_label(format!("{}: {}", self.title, self.said))
            .min_w_0()
            .gap(space::XXS)
            .child(head)
            .child(
                h_flex()
                    .h(height::CHART)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .children(bars),
            )
            .child(ends)
    }
}
