//! Bringing back older versions and deleted files, and removing a version for good.

use super::catalog::api;
use super::deeds::Picked;
use super::jobs::{Verb, there_now};
use super::reads;
use super::transfers::Order;
use super::upload::some_names;
use super::versions::written;
use super::view::StorageView;
use crate::state::AppState;
use crate::ui::prompt::Confirm;
use crate::ui::{self, notice};
use cloud_core::format::plural;
use cloud_core::storage::place::leaf;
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
            words::after_version_delete(b)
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
        let names = some_names(plan.iter().map(|(o, _)| o.name.clone()));
        let zone = ui::local_offset();
        let production = AppState::settings(cx).is_production(&self.project);
        let alone = plan.len() == 1 && !folder;
        let question = match &plan[..] {
            [(o, live)] if !folder => {
                let name = leaf(&o.name);
                let question = Confirm::new(format!("Restore {name}?"), "Restore")
                    .text(format!("The version from {} comes back.", written(o, zone)));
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
                    None => question.text("Nothing is replaced: there is no live file with this name."),
                };
                there_now(live.iter(), zone).into_iter().fold(question, Confirm::text)
            }
            _ => Confirm::new(
                match folder {
                    true => format!("Restore the folder {what}?"),
                    false => format!("Restore {what}?"),
                },
                "Restore",
            )
            .text(format!(
                "{} back under the old names. A name that exists again is left alone, and you are asked about it.",
                match plan.len() {
                    1 => "1 file comes".to_string(),
                    n => format!("{} come", plural(n as i128, "file", "files")),
                }
            )),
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
        question.code(names).ask(done, window, cx);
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
        let after = match &bucket {
            Some(b) if b.soft_delete_policy.retention_duration_seconds > 0 => {
                format!("{} After that it is gone for good.", words::after_version_delete(b))
            }
            Some(_) => "It is gone for good. This cannot be undone.".into(),
            None => "The settings of this bucket are not known, so take it as final.".into(),
        };
        let mut question = Confirm::new(format!("Delete an older version of {name}?"), "Delete")
            .danger()
            .text(format!("The version from {when} is removed. Other versions stay."))
            .code(format!("{} #{}", o.gs(), o.generation));
        let is_final = bucket.is_none_or(|b| b.soft_delete_policy.retention_duration_seconds == 0);
        question = match (words::held(&o), is_final) {
            (Some(why), _) => question.text(after).warning(why),
            (None, true) => question.warning(after),
            (None, false) => question.text(after),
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
