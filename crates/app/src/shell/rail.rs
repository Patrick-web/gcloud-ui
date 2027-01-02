//! The tools, at the left. Only icons, until the pointer or the keyboard is there: then it widens
//! over the page, which stays where it is.

use super::actions::*;
use super::state::Screen;
use super::view::Shell;
use crate::state::AppState;
use crate::tools::TOOLS;
use crate::ui;
use crate::ui::tokens::{TextStyle as _, height, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Keystroke, Rems, Role, TestSupportExt as _, Window, div, rems};

/// Room for the longest name and its shortcut.
const WIDE: Rems = rems(15.5);

struct Line {
    id: String,
    name: &'static str,
    icon: IconName,
    keys: Option<Keystroke>,
    selected: bool,
}

fn line(l: Line, open: bool, cx: &mut Context<Shell>) -> Button {
    let accent = cx.theme().link;
    let keys = l.keys.map(Kbd::new);
    Button::new(ui::id(l.id.clone()))
        .ghost()
        .selected(l.selected)
        .w_full()
        .flex_none()
        .h(height::row())
        .px(space::SM)
        .accessibility_label(l.name)
        .aria_selected(l.selected)
        .child(
            h_flex()
                .w_full()
                .gap(space::MD)
                .child(Icon::new(l.icon).flex_none().when(l.selected, |i| i.text_color(accent)))
                .when(open, |row| {
                    row.child(
                        div()
                            .id(ui::id(format!("{}-name", l.id)))
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .child(l.name),
                    )
                    .children(keys)
                }),
        )
}

impl Shell {
    /// Lies over the page, so the page leaves room for the narrow one.
    pub(super) fn render_rail(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = self.rail_open || (self.rail.contains_focused(window, cx) && window.last_input_was_keyboard());
        let page = self.page_name();
        let tools = TOOLS.iter().enumerate().map(|(i, tool)| {
            let l = Line {
                id: format!("tool-{}", tool.id),
                name: tool.name,
                icon: tool.icon,
                // There are nine number keys. A tool after them has none.
                keys: Keystroke::parse(crate::ui::keys::native("cmd-1"))
                    .ok()
                    .filter(|_| i < 9)
                    .map(|k| Keystroke {
                        key: (i + 1).to_string(),
                        ..k
                    }),
                selected: i == self.state.tool && page.is_none(),
            };
            line(l, open, cx).on_click(cx.listener(move |this, _, window, cx| this.select_tool(i, window, cx)))
        });
        let tools: Vec<_> = tools.collect();
        let copies = Line {
            id: "rail-copies".into(),
            name: "Copies",
            icon: IconName::Copy,
            keys: None,
            selected: page == Some("copies"),
        };
        let learn = Line {
            id: "rail-learn".into(),
            name: "Learn",
            icon: IconName::BookOpen,
            keys: None,
            selected: page == Some("learn"),
        };
        let learn = line(learn, open, cx).on_click(|_, window, cx| window.dispatch_action(Box::new(OpenLearn), cx));
        let settings = Line {
            id: "rail-settings".into(),
            name: "Settings",
            icon: IconName::Settings,
            keys: Keystroke::parse(crate::ui::keys::native("cmd-,")).ok(),
            selected: page == Some("settings"),
        };
        let settings =
            line(settings, open, cx).on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx));
        let theme = cx.theme();
        v_flex()
            .id("rail")
            .test_support()
            .role(Role::Navigation)
            .aria_label("Tools")
            .track_focus(&self.rail)
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(if open { WIDE } else { height::TOP_BAR })
            .p(space::SM)
            .gap(space::XS)
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .when(open, |rail| rail.shadow_lg())
            .occlude()
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.rail_open = *over;
                cx.notify();
            }))
            // In a small window with large text the tools scroll, and what is below them stays.
            .child(
                v_flex()
                    .id("rail-tools")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(space::XS)
                    .children(tools),
            )
            // Only when there is something to show there.
            .children(
                (!AppState::copies(cx).all().is_empty()).then_some(copies).map(|l| {
                    line(l, open, cx).on_click(|_, window, cx| window.dispatch_action(Box::new(OpenCopies), cx))
                }),
            )
            .child(learn)
            .child(settings)
    }

    pub(super) fn has_rail(&self) -> bool {
        self.screen() == Screen::Tool
    }
}
