//! How a part of a page comes in. With less movement asked for, it is simply there.

use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, ElementId, IntoElement, ParentElement as _, Styled, div, ease_out_quint,
};

use crate::ui::tokens::space;

const ARRIVING: Duration = Duration::from_millis(280);

/// Fades in while it moves up into its place.
pub fn rise(id: impl Into<ElementId>, child: impl IntoElement) -> AnyElement {
    let holder = div().w_full().flex().justify_center().child(child);
    holder
        .with_animation(id, Animation::new(ARRIVING).with_easing(ease_out_quint()), |el, at| {
            el.opacity(at).pt(space::XL * (1. - at))
        })
        .into_any_element()
}

/// Fades in after `waits`, so that several follow each other. It keeps its place from the start.
pub fn after(id: impl Into<ElementId>, waits: Duration, child: impl IntoElement) -> AnyElement {
    let all = waits + ARRIVING;
    div()
        .child(child)
        .with_animation(id, Animation::new(all), move |el, at| {
            let own = (at * all.as_secs_f32() - waits.as_secs_f32()) / ARRIVING.as_secs_f32();
            el.opacity(ease_out_quint()(own.clamp(0., 1.)))
        })
        .into_any_element()
}

/// Like `after`, for a part that has a place of its own: the fade is on the part itself.
pub fn fade(id: impl Into<ElementId>, waits: Duration, part: impl IntoElement + Styled + 'static) -> AnyElement {
    let all = waits + ARRIVING;
    part.with_animation(id, Animation::new(all), move |el, at| {
        let own = (at * all.as_secs_f32() - waits.as_secs_f32()) / ARRIVING.as_secs_f32();
        el.opacity(ease_out_quint()(own.clamp(0., 1.)))
    })
    .into_any_element()
}
