//! Bringing back older versions and deleted files, and removing a version for good.

use super::catalog::api;
use super::deeds::Picked;
use super::jobs::{Verb, there_now};
use super::reads;
use super::transfers::Order;
use super::upload::file_line;
use super::versions::written;
use super::view::StorageView;
use crate::state::AppState;
use crate::ui::facts::Fact;
use crate::ui::files::Stills;
use crate::ui::prompt::Confirm;
use crate::ui::{self, notice};
use cloud_core::format::bytes;
use cloud_core::storage::place::{leaf, parent, together};
use cloud_core::storage::{Bucket, Object, words};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::StorageApi;
use cloud_gcp::storage::jobs::Work;
use cloud_gcp::storage::{At, Listing, Show};
use gpui_kit::{Context, Window};
use std::sync::Arc;

/// What comes back, and the live file that each one takes the place of.
type Plan = Vec<(Object, Option<Object>)>;

struct Found {
    at: At,
    what: String,
    /// One folder with all that is below it.
    folder: bool,
    plan: Plan,
    bucket: Option<Bucket>,
}

async fn plan(api: Arc<dyn StorageApi>, at: At, picked: Picked, bucket: Option<Bucket>) -> Result<Plan, CloudError> {
    if picked.deleted {
        let mut all = picked.files;
        for prefix in picked.folders {
            let below = Listing {
                prefix,
                deep: true,
                show: Show::SoftDeleted,
                ..Listing::default()
            };
            let found = reads::deleted(api.clone(), at.clone(), below, bucket.clone()).await?;
            all.extend(found.page.files);
        }
        return Ok(all.into_iter().map(|o| (o, None)).collect());
    }
    let mut all = vec![];
    for o in picked.files {
        let live = match api.object(&at, &o.name, None).await {
            Ok(live) => Some(live),
            Err(e) if e.kind == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        all.push((o, live));
    }
    Ok(all)
}

/// What happens to the file that is there now.
fn replaced(bucket: Option<&Bucket>) -> String {
    let Some(b) = bucket else {
        return "It takes the place of the live file.".into();
    };
    match (b.versioning.enabled, b.soft_delete_policy.retention_duration_seconds) {
        (true, _) => "It becomes the live file. The one that is live now stays as an older version.".into(),
        (false, 0) => words::after_replace(Some(b), 1),
        (false, _) => format!(
            "It takes the place of the live file. {}",
            match words::undo_version(b) {
                Some(undo) => format!(
                    "That one can be restored{}.",
                    undo.trim_start_matches("Can be restored")
                ),
                None => "This cannot be undone.".into(),
            }
        ),
    }
}

impl StorageView {
    pub(super) fn restore(&mut self, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        if picked.is_empty() || picked.files.iter().any(Object::is_live) {
            notice::warn("Select deleted files or an older version to restore", window, cx);
            return;
        }
        let again = picked.clone();
        if !self.may_change(move |v, w, cx| v.restore(again.clone(), w, cx), window, cx) {
            return;
        }
        let at = self.at(cx);
        let bucket = self.catalog.read(cx).bucket(&at.bucket).cloned();
        let what = picked.name();
        let folder = picked.folders.len() == 1 && picked.files.is_empty();
        let call = {
            let (api, at, bucket) = (api(cx), at.clone(), bucket.clone());
            AppState::cloud(cx).runtime.run(plan(api, at, picked, bucket))
        };
        self.planning = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.planning = None;
                match result {
                    Ok(plan) if plan.is_empty() => {
                        notice::warn("There is nothing left to restore", window, cx);
                    }
                    Ok(plan) => {
                        let found = Found {
                            at,
                            what,
                            folder,
                            plan,
                            bucket,
                        };
                        this.ask_restore(found, window, cx);
                    }
                    Err(e) => {
                        let text = format!("Nothing was restored. {}. {}", e.title(), e.explanation());
                        notice::failed(text, window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn ask_restore(&mut self, found: Found, window: &mut Window, cx: &mut Context<Self>) {
        let Found {
            at,
            what,
            folder,
            plan,
            bucket,
        } = found;
        let what = what.trim_end_matches('/').to_string();
        let zone = ui::local_offset();
        let place = |folder: &str| Fact::Place(format!("gs://{}/{folder}", at.bucket).into());
        let production = AppState::settings(cx).is_production(&self.project);
        let alone = plan.len() == 1 && !folder;
        let question = match &plan[..] {
            [(o, live)] if !folder => {
                let name = leaf(&o.name);
                let question = Confirm::new(format!("Restore {name}?"), "Restore")
                    .fact("In", place(parent(&o.name)))
                    .fact("Comes back", format!("The version from {}", written(o, zone)));
                let after = replaced(bucket.as_ref());
                let question = match live {
                    // As bad as replacing it with another file, so it asks the same.
                    Some(_) if words::is_final(bucket.as_ref()) => {
                        let question = question.danger().warning(after);
                        if production {
                            question.typed(name.to_string())
                        } else {
                            question
                        }
                    }
                    Some(_) => question.text(after),
                    None => question,
                };
                let now = there_now(live.iter(), zone).unwrap_or_else(|| "No file with this name".into());
                question.fact("There now", now)
            }
            _ => {
                let folder_of_all = together(plan.iter().map(|(o, _)| o.name.as_str()));
                let size = plan.iter().map(|(o, _)| o.size).sum();
                let lines = plan
                    .iter()
                    .take(Stills::most())
                    .map(|(o, _)| file_line(&o.name, folder_of_all, &o.content_type, o.size))
                    .collect();
                let title = match folder {
                    true => format!("Restore the folder {what}?"),
                    false => format!("Restore {what}?"),
                };
                Confirm::new(title, "Restore")
                    .fact("To", place(folder_of_all))
                    .fact(
                        "Holds",
                        format!("{}, under the old names", words::amount(plan.len(), size)),
                    )
                    .files(lines, plan.len())
            }
        };
        let view = cx.weak_entity();
        let done = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let work = plan
                .iter()
                .map(|(object, over)| Work::Restore {
                    at: at.clone(),
                    object: object.clone(),
                    over: over.as_ref().filter(|_| alone).map(|o| o.generation),
                })
                .collect();
            view.update(cx, |this, cx| {
                this.run_work(Verb::Restore, what.clone(), &at.bucket, work, cx)
            })
            .ok();
        };
        question.ask(done, window, cx);
    }

    fn run_work(&mut self, verb: Verb, what: String, bucket: &str, work: Vec<Work>, cx: &mut Context<Self>) {
        let order = Order {
            verb,
            what,
            buckets: vec![bucket.into()],
            becomes: vec![],
            folder: None,
            prepare: Box::new(move |_| Box::pin(async move { Ok(work) })),
        };
        self.transfers.update(cx, |t, cx| t.start(order, cx));
    }

    pub(super) fn delete_version(&mut self, picked: &Picked, window: &mut Window, cx: &mut Context<Self>) {
        let Some(o) = picked.one_file().filter(|o| !o.is_live()).cloned() else {
            return;
        };
        let again = picked.clone();
        if !self.may_change(move |v, w, cx| v.delete_version(&again, w, cx), window, cx) {
            return;
        }
        let at = self.at(cx);
        let bucket = self.catalog.read(cx).bucket(&at.bucket).cloned();
        let name = leaf(&o.name).to_string();
        let when = written(&o, ui::local_offset());
        let mut question = Confirm::new(format!("Delete an older version of {name}?"), "Delete")
            .danger()
            .fact("Version", format!("{when}, {}", bytes(o.size)))
            .fact(
                "In",
                Fact::Place(format!("gs://{}/{}", o.bucket, parent(&o.name)).into()),
            )
            .fact("Stays", "Every other version");
        let last = match &bucket {
            Some(b) => match words::undo_version(b) {
                Some(undo) => {
                    question = question.fact("Undo", undo);
                    None
                }
                None => Some("This cannot be undone."),
            },
            None => Some(words::UNKNOWN),
        };
        question = match (words::held(&o), last) {
            (Some(why), Some(last)) => question.text(last).warning(why),
            (Some(why), None) => question.warning(why),
            (None, Some(last)) => question.warning(last),
            (None, None) => question,
        };
        if AppState::settings(cx).is_production(&self.project) {
            question = question.typed(name.clone());
        }
        let view = cx.weak_entity();
        let done = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let work = vec![Work::Delete {
                at: at.clone(),
                object: o.clone(),
            }];
            let what = format!("the version of {name} from {when}");
            view.update(cx, |this, cx| this.run_work(Verb::Delete, what, &at.bucket, work, cx))
                .ok();
        };
        question.ask(done, window, cx);
    }
}
