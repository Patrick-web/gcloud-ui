//! Two things that share a place, with a line between them that can be dragged.

use gpui_kit::component::resizable::{ResizablePanelGroup, ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Axis, Entity, Pixels, SharedString, Window};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// How large the side is, in the size of the text.
#[derive(Clone)]
pub struct Span {
    /// Until somebody drags the line.
    pub first: f32,
    pub range: Range<f32>,
    /// It never starts with more than this part of the window.
    pub share: f32,
    /// What is always left for the work beside it.
    pub rest: f32,
}

type Keep = Rc<dyn Fn(f32, &mut App)>;

/// Lives in the view that draws it, and remembers where the line was dragged to. Larger text makes
/// the side larger with it.
pub struct Split {
    id: SharedString,
    axis: Axis,
    /// The side stands after the work: on the right.
    after: bool,
    panes: Entity<ResizableState>,
    laid_out: Pixels,
    dragged: Rc<Cell<Option<f32>>>,
    keep: Keep,
}

impl Split {
    fn new(id: impl Into<SharedString>, axis: Axis, after: bool, cx: &mut App) -> Self {
        Self {
            id: id.into(),
            axis,
            after,
            panes: cx.new(|_| ResizableState::default()),
            laid_out: Pixels::ZERO,
            dragged: Rc::default(),
            keep: Rc::new(|_, _| {}),
        }
    }

    /// The side is on the left of the work.
    pub fn left(id: impl Into<SharedString>, cx: &mut App) -> Self {
        Self::new(id, Axis::Horizontal, false, cx)
    }

    /// The side is on the right of the work.
    pub fn right(id: impl Into<SharedString>, cx: &mut App) -> Self {
        Self::new(id, Axis::Horizontal, true, cx)
    }

    /// The side is above the work.
    pub fn top(id: impl Into<SharedString>, cx: &mut App) -> Self {
        Self::new(id, Axis::Vertical, false, cx)
    }

    /// Hears the new size, to have it again after a restart.
    pub fn keep(mut self, keep: impl Fn(f32, &mut App) + 'static) -> Self {
        self.keep = Rc::new(keep);
        self
    }

    pub fn show(
        &mut self,
        span: Span,
        side: impl IntoElement,
        work: impl IntoElement,
        window: &Window,
        cx: &mut App,
    ) -> AnyElement {
        let rem = window.rem_size();
        if self.laid_out != rem {
            // The toolkit keeps pixels, which would be too few for larger text.
            self.laid_out = rem;
            self.panes = cx.new(|_| ResizableState::default());
        }
        let level = self.axis == Axis::Horizontal;
        let room = match level {
            true => window.viewport_size().width / rem,
            false => window.viewport_size().height / rem,
        };
        let first = self.dragged.get().unwrap_or(span.first);
        let first = first.min(room * span.share).max(span.range.start);
        let side = resizable_panel()
            // What is above the work grows with the window, what is beside it doesn't.
            .when(level, |side| side.fixed())
            .size(rem * first)
            .size_range(rem * span.range.start..rem * span.range.end)
            .child(side);
        let work = resizable_panel().size_range(rem * span.rest..Pixels::MAX).child(work);
        let (place, dragged, keep) = (usize::from(self.after), self.dragged.clone(), self.keep.clone());
        let group: ResizablePanelGroup = match level {
            true => h_resizable(self.id.clone()),
            false => v_resizable(self.id.clone()),
        };
        group
            .with_state(&self.panes)
            .map(|group| match self.after {
                true => group.child(work).child(side),
                false => group.child(side).child(work),
            })
            .on_resize(move |panes, window, cx| {
                if let Some(size) = panes.read(cx).sizes().get(place).map(|size| *size / window.rem_size()) {
                    dragged.set(Some(size));
                    keep(size, cx);
                }
            })
            .into_any_element()
    }
}
