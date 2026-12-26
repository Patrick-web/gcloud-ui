//! Bringing back what a delete just took: exactly those files, from the strip or from the message.

use super::jobs::Verb;
use super::transfers::{Order, Transfers};
use crate::shell::questions;
use crate::ui::{self, notice};
use cloud_core::format::plural;
use cloud_core::storage::words::Kept;
use cloud_core::storage::{Bucket, Object};
use cloud_gcp::storage::At;
use cloud_gcp::storage::jobs::Work;
use gpui_kit::{App, Context, SharedString, Window};
use std::cell::RefCell;
use std::rc::Rc;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// The strip and the message hold the same one, so that it is used once.
pub struct Undo {
    /// "invoices", or "3 files".
    what: String,
    files: RefCell<Vec<(At, Object)>>,
    count: usize,
    kept: Kept,
    deleted: OffsetDateTime,
    /// Of the message that offers it.
    about: SharedString,
}

impl Undo {
    /// Nothing for files that are gone for good. `what` is said when it took all of them.
    pub fn of(
        files: &[(At, Object)],
        what: Option<&str>,
        bucket: Option<&Bucket>,
        deleted: OffsetDateTime,
        about: SharedString,
    ) -> Option<Rc<Self>> {
        let kept = Kept::of(bucket, deleted).filter(|_| !files.is_empty())?;
        let count = files.len();
        Some(Rc::new(Self {
            what: what.map_or_else(|| plural(count as i128, "file", "files"), str::to_string),
            files: RefCell::new(files.to_vec()),
            count,
            kept,
            deleted,
            about,
        }))
    }

    pub fn is_open(&self) -> bool {
        !self.files.borrow().is_empty() && !self.kept.is_over(OffsetDateTime::now_utc())
    }

    /// "Can be restored until 2 Jan 2027, 14:05".
    pub fn text(&self) -> String {
        self.kept.text(self.count, ui::local_offset())
    }

    fn work(&self) -> Vec<Work> {
        let deleted = self.deleted.format(&Rfc3339).unwrap_or_default();
        let files = self.files.take().into_iter();
        files
            .map(|(at, mut object)| {
                // By this the client knows where to look for it.
                match self.kept {
                    Kept::Versions => object.time_deleted = deleted.clone(),
                    Kept::Until(_) => object.soft_delete_time = deleted.clone(),
                }
                Work::Restore { at, object, over: None }
            })
            .collect()
    }
}

impl Transfers {
    /// Asks nothing: a name that exists again is left alone, and the strip asks about it.
    pub(super) fn undo(&mut self, undo: Rc<Undo>, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.weak_entity();
        let once_more = undo.clone();
        let again = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.undo(once_more.clone(), window, cx))
                .ok();
        };
        if !questions::may_change(self.project(), again, window, cx) {
            return;
        }
        let work = undo.work();
        let Some(Work::Restore { at, .. }) = work.first() else {
            return;
        };
        let bucket = at.bucket.clone();
        self.forget(&undo);
        let about = undo.about.clone();
        window.defer(cx, move |window, cx| notice::settled(about, window, cx));
        let order = Order {
            verb: Verb::Restore,
            what: undo.what.clone(),
            buckets: vec![bucket],
            becomes: vec![],
            folder: None,
            prepare: Box::new(move |_| Box::pin(async move { Ok(work) })),
        };
        self.start(order, cx);
    }
}
