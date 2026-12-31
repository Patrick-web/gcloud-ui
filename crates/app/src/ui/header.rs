//! The top of every page: its tabs or its name on the left, the search in the middle, what can be
//! done on the right.

use crate::ui::desk;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use crate::ui::toolbar::Selection;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Role, SharedString, TestSupportExt as _, Window, div};

enum Lead {
    Nothing,
    Tabs(AnyElement),
    Title {
        name: SharedString,
        count: (&'static str, Option<String>),
    },
}

#[derive(IntoElement)]
pub struct Header {
    id: SharedString,
    lead: Lead,
    search: Option<AnyElement>,
    right: Vec<AnyElement>,
    selection: Option<Selection>,
}

impl Header {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            lead: Lead::Nothing,
            search: None,
            right: vec![],
            selection: None,
        }
    }

    /// The parts of the page, as `controls::folder_tabs`.
    pub fn tabs(mut self, tabs: impl IntoElement) -> Self {
        self.lead = Lead::Tabs(tabs.into_any_element());
        self
    }

    /// The name of a page without tabs, and how much is on it. `count` has the id of the words.
    pub fn title(mut self, name: impl Into<SharedString>, count: (&'static str, Option<String>)) -> Self {
        self.lead = Lead::Title {
            name: name.into(),
            count,
        };
        self
    }

    pub fn search(mut self, search: impl IntoElement) -> Self {
        self.search = Some(search.into_any_element());
        self
    }

    /// The main action comes last.
    pub fn right(mut self, item: impl IntoElement) -> Self {
        self.right.push(item.into_any_element());
        self
    }

    /// While something is selected, the header shows what can be done with that instead.
    pub fn selection(mut self, selection: Option<Selection>) -> Self {
        self.selection = selection;
        self
    }
}

impl RenderOnce for Header {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        // The two sides take the same room, so that the search is in the middle of the page.
        let side = || h_flex().flex_1().flex_basis(gpui_kit::relative(0.));
        let lead = match self.lead {
            Lead::Nothing => side(),
            Lead::Tabs(tabs) => side().items_end().child(tabs),
            Lead::Title {
                name,
                count: (count, words),
            } => side().min_w_0().child(
                v_flex()
                    .min_w_0()
                    .child(
                        div()
                            .id(crate::ui::id(format!("{}-name", self.id)))
                            .test_support()
                            .role(Role::Heading)
                            .aria_label(name.clone())
                            .text_section()
                            .truncate()
                            .child(name),
                    )
                    .children(words.map(|words| desk::tally(count, words, cx))),
            ),
        };
        let bar = h_flex()
            .id(crate::ui::id(self.id.to_string()))
            .test_support()
            .role(Role::Toolbar)
            .w_full()
            .min_h(height::header())
            .flex_none()
            .items_stretch()
            .px(space::MD)
            .gap(space::MD)
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.tab_bar)
            .child(lead)
            .child(
                // It shares the room with the sides, so that it narrows before the name is cut.
                h_flex()
                    .flex_1()
                    .flex_basis(gpui_kit::relative(0.))
                    .max_w(width::TEXT * 0.8)
                    .min_w(width::FIELD * 0.7)
                    .children(self.search.map(|search| div().w_full().child(search))),
            )
            .child(
                side()
                    // Never a second line: in a small window the search gives way.
                    .justify_end()
                    .items_center()
                    .gap(space::SM)
                    .children(self.right),
            );
        let Some(selection) = self.selection else {
            return bar.into_any_element();
        };
        selection.over(bar, cx).into_any_element()
    }
}
