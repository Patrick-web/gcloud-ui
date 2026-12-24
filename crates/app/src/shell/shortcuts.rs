//! Every shortcut in one list.

use super::actions::SHORTCUTS;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Keystroke, Role, TestSupportExt as _, Window, div, px};

pub fn open(window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    window.open_dialog(cx, |dialog, _, cx| {
        let mut sections: Vec<&'static str> = vec![];
        for s in SHORTCUTS {
            if !sections.contains(&s.section) {
                sections.push(s.section);
            }
        }
        let muted = cx.theme().muted_foreground;
        dialog.title("Shortcuts").w(px(560.)).child(
            v_flex()
                .id("shortcuts")
                .test_support()
                .role(Role::Group)
                .aria_label("Shortcuts")
                .gap_5()
                .pb_4()
                .children(sections.into_iter().map(|section| {
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().text_color(muted).child(section))
                        .children(SHORTCUTS.iter().filter(|s| s.section == section).map(|s| {
                            h_flex()
                                .justify_between()
                                .child(s.what)
                                .children(Keystroke::parse(s.keys).ok().map(Kbd::new))
                        }))
                })),
        )
    });
}
