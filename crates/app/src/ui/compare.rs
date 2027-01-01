//! What differs between two of a kind, setting by setting, each told apart by icon, word and colour.

use crate::ui;
use crate::ui::controls::{Tone, line_icon};
use crate::ui::details;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::run::Change;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, SharedString, TestSupportExt as _, Window, div, relative};

/// One setting that is not the same in both.
#[derive(Clone)]
pub struct Line {
    pub group: SharedString,
    pub name: SharedString,
    pub change: Change,
    /// Empty where there was none.
    pub before: SharedString,
    pub after: SharedString,
}

#[derive(IntoElement)]
pub struct Comparison {
    id: &'static str,
    names: [SharedString; 2],
    lines: Vec<Line>,
    /// How many are the same and left out.
    same: usize,
}

impl Comparison {
    pub fn new(id: &'static str, before: impl Into<SharedString>, after: impl Into<SharedString>) -> Self {
        Self {
            id,
            names: [before.into(), after.into()],
            lines: vec![],
            same: 0,
        }
    }

    pub fn lines(mut self, lines: Vec<Line>, same: usize) -> Self {
        self.lines = lines;
        self.same = same;
        self
    }
}

fn mark(change: Change) -> (IconName, Tone) {
    match change {
        Change::Added => (IconName::Plus, Tone::Good),
        Change::Removed => (IconName::Minus, Tone::Danger),
        _ => (IconName::ArrowRight, Tone::Warning),
    }
}

fn row(cells: [gpui_kit::AnyElement; 4]) -> gpui_kit::Div {
    let [name, before, after, change] = cells;
    h_flex()
        .w_full()
        .items_start()
        .gap(space::MD)
        .px(space::MD)
        .py(space::XS)
        .child(div().w(relative(0.24)).min_w_0().child(name))
        .child(div().flex_1().min_w_0().child(before))
        .child(div().flex_1().min_w_0().child(after))
        .child(div().w(relative(0.14)).min_w_0().child(change))
}

impl RenderOnce for Comparison {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = roles(cx).quiet;
        let line = cx.theme().border;
        let cell = |text: SharedString| div().child(text).into_any_element();
        let [before, after] = self.names.clone();
        let heads = row([cell("Setting".into()), cell(before), cell(after), cell("".into())])
            .border_b_1()
            .border_color(line)
            .text_color(quiet);
        let mut rows = vec![];
        let mut group = SharedString::default();
        for l in self.lines {
            if l.group != group {
                group = l.group.clone();
                let id = ui::id(format!("{}-group-{}", self.id, group.to_lowercase()));
                rows.push(details::group(id, group.clone(), cx).into_any_element());
            }
            let (icon, tone) = mark(l.change);
            let word = l.change.word();
            let change = h_flex()
                .gap(space::SM)
                .text_color(tone.text(cx))
                .child(line_icon(Icon::new(icon)))
                .child(word);
            let slug = format!("{}-{}", l.group, l.name).to_lowercase().replace(' ', "-");
            let said = format!("{} {word}, from {} to {}", l.name, l.before, l.after);
            let drawn = row([
                cell(l.name.clone()),
                cell(l.before.clone()),
                cell(l.after.clone()),
                change.into_any_element(),
            ])
            .id(ui::id(format!("compare-{slug}")))
            .test_support()
            .role(Role::ListItem)
            .aria_label(said)
            .border_b_1()
            .border_color(line);
            rows.push(drawn.into_any_element());
        }
        let same = match self.same {
            0 => "Nothing else is set.".to_string(),
            1 => "1 other setting is the same.".to_string(),
            n => format!("{n} other settings are the same."),
        };
        v_flex()
            .id(self.id)
            .test_support()
            .role(Role::List)
            .aria_label(format!("{} compared with {}", self.names[1], self.names[0]))
            .size_full()
            .overflow_y_scroll()
            .text_body()
            .child(heads)
            .children(rows)
            .child(
                div()
                    .id(ui::id(format!("{}-same", self.id)))
                    .test_support()
                    .role(Role::Status)
                    .aria_label(same.clone())
                    .px(space::MD)
                    .py(space::MD)
                    .text_color(quiet)
                    .child(same),
            )
    }
}
