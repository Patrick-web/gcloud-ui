//! The way to what is on screen, at the top: the project, then the parts that the tool names.

use crate::tools::{PathPart, Switch};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::badge;
use crate::ui::roles::roles;
use crate::ui::text::{TEXT, measure, middle};
use crate::ui::tokens::{TextStyle as _, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Window, div};
use std::rc::Rc;

/// All in rems. What a part takes beside its name: the slash before it, its icon, its edges, the button with the arrows.
pub(super) const AROUND: f32 = 4.5;
/// The last part without its name: only when nothing else is left to give.
const ICON_ONLY: f32 = 4.;
/// Shorter than this, a name says nothing.
const LEAST: f32 = 4.;
/// Of the last one, before only its icon is left.
const LEAST_LAST: f32 = 3.;
/// The project is a safety sign: one has to be able to read which one it is.
const LEAST_PROJECT: f32 = 10.;

/// How wide each name may be, the project first. Nothing means that a part in the middle goes, and
/// that the last one shows only its icon. What is in the middle gives way first, the project last.
pub(super) fn share(wants: &[f32], room: f32) -> Vec<f32> {
    let mut out = wants.to_vec();
    let last = wants.len().saturating_sub(1);
    let over = |all: &[f32]| {
        let parts = all.iter().enumerate().map(|(i, w)| match (i, *w > 0.) {
            (0, _) => *w,
            (_, true) => w + AROUND,
            (i, false) if i == last => ICON_ONLY,
            _ => 0.,
        });
        parts.sum::<f32>() - room
    };
    let give = |out: &mut Vec<f32>, i: usize, least: f32| {
        let too_much = over(out).max(0.);
        out[i] = (out[i] - too_much).max(least.min(out[i]));
    };
    (1..last).for_each(|i| give(&mut out, i, LEAST));
    if last > 0 {
        give(&mut out, last, LEAST);
    }
    // A name of a few letters is worse than none. The last one gets what the others leave.
    for i in 1..last {
        if over(&out) > 0. {
            out[i] = 0.;
            out[last] = wants[last];
            give(&mut out, last, LEAST);
        }
    }
    // Which project and which database it is, both can be read as long as they fit at all.
    if last > 0 {
        give(&mut out, 0, LEAST_PROJECT);
        give(&mut out, last, LEAST_LAST);
        if over(&out) > 0. {
            (out[0], out[last]) = (wants[0], 0.);
        }
    }
    if !out.is_empty() {
        give(&mut out, 0, LEAST_PROJECT);
    }
    out
}

/// The button that stands for the parts that are folded away, with the slash before it.
pub(super) const MORE: f32 = 3.5;

/// How many of the first parts go into a menu, so that the names that stay are whole. The project
/// comes with its width, the parts with the widths of their names. The last part never goes.
pub(super) fn folded(project: f32, names: &[f32], room: f32) -> usize {
    let most = names.len().saturating_sub(1);
    let taken = |n: usize| {
        let more = if n > 0 { MORE } else { 0. };
        project + more + names[n..].iter().map(|w| w + AROUND).sum::<f32>()
    };
    (0..most).find(|n| taken(*n) <= room + 0.01).unwrap_or(most)
}

/// The parts that are folded away: where each leads, and where there are others of its kind.
pub(super) fn more(hidden: Vec<PathPart>, window: &mut Window, cx: &mut App) -> Div {
    let focus = window
        .use_keyed_state("path-more", cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let hidden: Rc<[_]> = hidden
        .into_iter()
        .map(|p| (p.spoken, p.open, p.switch.map(|s| (s.spoken, s.open))))
        .collect();
    let button = Button::new("path-more")
        .ghost()
        .fitted()
        .flex_none()
        .icon(IconName::Ellipsis)
        .track_focus(&focus)
        .accessibility_label("More of the path")
        .tooltip("More of the path")
        .dropdown_menu(move |menu, _, _| {
            hidden.iter().fold(menu, |menu, (name, open, switch)| {
                let open = open.clone();
                let menu = menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, window, cx| open(window, cx)));
                let Some((spoken, switch)) = switch.clone() else {
                    return menu;
                };
                let focus = focus.clone();
                menu.item(PopupMenuItem::new(spoken).on_click(move |_, window, cx| {
                    let (focus, switch) = (focus.clone(), switch.clone());
                    // After the menu has gone, or it takes the keyboard back from the list.
                    window.defer(cx, move |window, cx| switch(focus, window, cx));
                }))
            })
        });
    slashed(button, cx)
}

/// With the slash before it.
fn slashed(what: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .gap(space::XS)
        .child(
            div()
                .w(space::SM)
                .text_center()
                .text_body()
                .text_color(roles(cx).quiet)
                .child("/"),
        )
        .child(what)
}

/// How wide the name of a part is, in rems.
pub(super) fn wide(text: &str, cx: &App) -> f32 {
    measure(&cx.theme().font_family, TEXT, cx)(text)
}

/// Cut in its middle: names of one kind differ at their ends.
pub(super) fn fit(text: &str, room: f32, cx: &App) -> String {
    let mut one = measure(&cx.theme().font_family, TEXT, cx);
    let mut buffer = [0; 4];
    middle(text, room, |c| one(c.encode_utf8(&mut buffer)))
}

/// One part, with the slash before it. `None` when there is no room for it at all.
pub(super) fn part(p: PathPart, room: f32, is_last: bool, window: &mut Window, cx: &mut App) -> Option<Div> {
    if room <= 0. && !is_last {
        return None;
    }
    let quiet = roles(cx).quiet;
    let cut = room > 0. && wide(&p.name, cx) > room;
    let open = p.open;
    let button = Button::new(p.id)
        .ghost()
        .fitted()
        .flex_none()
        .accessibility_label(p.spoken.clone())
        .when(cut || room <= 0., |b| b.tooltip(p.spoken))
        .child(
            h_flex()
                .gap(space::SM)
                .child(Icon::new(p.icon).small().text_color(quiet))
                .when(room > 0., |row| {
                    row.child(div().text_body().child(fit(&p.name, room + 0.1, cx)))
                })
                .children(p.mark.map(|(tone, text)| badge(tone, text, cx))),
        )
        .on_click(move |_, window, cx| open(window, cx));
    let pair = pair(button, p.switch, window, cx);
    Some(slashed(pair, cx))
}

/// A name, which goes there, and the button beside it, which opens the list of the others.
/// The keyboard comes back to that button after a choice, and after Escape.
pub(super) fn pair(name: Button, switch: Option<Switch>, window: &mut Window, cx: &mut App) -> Div {
    let switch = switch.map(|s| {
        let focus = window
            .use_keyed_state(s.id, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        Button::new(s.id)
            .ghost()
            .fitted()
            .flex_none()
            .icon(IconName::ChevronsUpDown)
            .track_focus(&focus)
            .accessibility_label(s.spoken)
            .tooltip(s.spoken)
            .on_click(move |_, window, cx| {
                // The list gives the keyboard back to what had it.
                focus.focus(window, cx);
                (s.open)(focus.clone(), window, cx);
            })
    });
    h_flex().min_w_0().flex_shrink(1.).child(name).children(switch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_room_every_name_is_whole() {
        assert_eq!(share(&[20., 8., 4.], 50.), [20., 8., 4.]);
        assert_eq!(share(&[20.], 50.), [20.]);
    }

    #[test]
    fn the_middle_gives_way_first_and_the_project_last() {
        let some = share(&[20., 8., 6.], 42.);
        assert_eq!((some[0], some[2]), (20., 6.));
        assert!(some[1] >= LEAST && some[1] < 8.);
        let less = share(&[20., 8., 6.], 31.);
        assert_eq!((less[0], less[1], less[2]), (20., 0., 6.));
        assert_eq!(share(&[20., 8., 6.], 25. + AROUND), [20., 0., 5.]);
        let least = share(&[20., 8., 6.], 14.);
        assert_eq!(least, [14. - ICON_ONLY, 0., 0.]);
        assert_eq!(share(&[20., 8., 6.], 1.)[0], LEAST_PROJECT);
        assert_eq!(share(&[6.], 1.), [6.], "a short name stays whole");
    }

    #[test]
    fn the_first_parts_fold_until_the_rest_is_whole() {
        let names = [8., 6., 10., 7.];
        assert_eq!(folded(10., &names, 100.), 0);
        assert_eq!(folded(10., &names, 10. + 31. + 4. * AROUND - 1.), 1);
        assert_eq!(folded(10., &names, 10. + MORE + 17. + 2. * AROUND), 2);
        assert_eq!(folded(10., &names, 1.), 3, "the last part stays");
        assert_eq!(folded(10., &[], 1.), 0);
    }

    #[test]
    fn the_last_name_stays_while_the_project_can_still_give() {
        let cut = share(&[20., 8., 6.], 20.);
        assert_eq!((cut[1], cut[2]), (0., LEAST));
        assert!((cut[0] - (20. - AROUND - LEAST)).abs() < 0.01 && cut[0] > LEAST_PROJECT);
    }

    #[test]
    fn regional_copies_stay_different_when_cut() {
        // In the least room a project gets, with letters as wide as they are on average.
        let cut = |r| {
            middle(
                &format!("harbour-booking-widget-integration-{r}"),
                LEAST_PROJECT,
                |_| 0.5,
            )
        };
        let [a, b] = ["eu-w1", "us-e4"].map(cut);
        assert_ne!(a, b);
        assert!(a.ends_with("eu-w1") && a.starts_with("harbour"), "{a}");
    }
}
