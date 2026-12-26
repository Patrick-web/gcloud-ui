//! Every shortcut in one list.

use super::actions::{SHORTCUTS, Shortcut};
use crate::tools::TOOLS;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Keystroke, Role, TestSupportExt as _, Window, div, rems};

/// Those of the tool in use come first, then the ones that work everywhere.
pub fn open(tool: usize, window: &mut Window, cx: &mut App) {
    crate::state::open_layer(window, cx, move |dialog, window, cx| {
        let here = TOOLS.get(tool).into_iter().flat_map(|t| t.shortcuts);
        let others = TOOLS.iter().enumerate().filter(|(i, _)| *i != tool);
        let others = others.flat_map(|(_, t)| t.shortcuts);
        let all: Vec<&'static Shortcut> = here.chain(SHORTCUTS).chain(others).collect();
        let mut sections: Vec<&'static str> = vec![];
        for s in &all {
            if !sections.contains(&s.section) {
                sections.push(s.section);
            }
        }
        let muted = cx.theme().muted_foreground;
        dialog
            .title("Shortcuts")
            .w(rems(35.).to_pixels(window.rem_size()))
            .child(
                v_flex()
                    .id("shortcuts")
                    .test_support()
                    .role(Role::Group)
                    .aria_label("Shortcuts")
                    .gap_5()
                    .pt_2()
                    .pb_4()
                    .children(sections.into_iter().map(|section| {
                        v_flex()
                            .id(crate::ui::id(format!("shortcuts-{section}")))
                            .test_support()
                            .gap_2()
                            .child(div().text_sm().text_color(muted).child(section))
                            .children(
                                all.iter()
                                    .filter(|s| s.section == section)
                                    .map(|s| h_flex().justify_between().child(s.what).children(keys(s.keys))),
                            )
                    })),
            )
    });
}

fn keys(keys: &'static str) -> Option<Kbd> {
    if keys == "escape" {
        // Its symbol is one that few people know.
        return Some(Kbd::label("esc"));
    }
    Keystroke::parse(keys).ok().map(Kbd::new)
}
