//! Reading a folder: several pages in one go, and buckets that say late who has to pay.

use cloud_core::storage::{Bucket, Object, Page};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::StorageApi;
use cloud_gcp::storage::{At, Listing, Show};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Read {
    pub page: Page,
    pub pages: usize,
    /// The bucket turned out to let the one who asks pay.
    pub pays: bool,
    /// Whether anything was deleted in the folders is not known.
    pub unsure: bool,
}

fn asks_for_a_payer(e: &CloudError) -> bool {
    e.kind == ErrorKind::Invalid && e.detail.to_lowercase().contains("requester pays")
}

/// Asks, and asks again as the one who pays when the bucket wants that. An address can be opened
/// before the list of buckets told it.
pub async fn paying<T, F>(at: At, ask: impl Fn(At) -> F) -> Result<T, CloudError>
where
    F: Future<Output = Result<T, CloudError>>,
{
    match ask(at.clone()).await {
        Err(e) if !at.pays && asks_for_a_payer(&e) => ask(At { pays: true, ..at }).await,
        other => other,
    }
}

/// Up to `most` pages from `token` on.
pub async fn pages(
    api: Arc<dyn StorageApi>,
    mut at: At,
    what: Listing,
    mut token: Option<String>,
    most: usize,
) -> Result<Read, CloudError> {
    let mut out = Read {
        page: Page::default(),
        pages: 0,
        pays: at.pays,
        unsure: false,
    };
    while out.pages < most {
        let page = match api.page(&at, &what, token.as_deref()).await {
            Err(e) if !at.pays && asks_for_a_payer(&e) => {
                (at.pays, out.pays) = (true, true);
                continue;
            }
            page => page?,
        };
        out.pages += 1;
        out.page.folders.extend(page.folders);
        out.page.files.extend(page.files);
        out.page.next = page.next.clone();
        match page.next {
            Some(next) if token.as_ref() == Some(&next) => {
                return Err(CloudError::unexpected("The list did not end."));
            }
            Some(next) => token = Some(next),
            None => break,
        }
    }
    Ok(out)
}

/// What was deleted in this folder and can still come back: the newest version of every name that is
/// no longer there. Old versions and soft delete are two ways to keep them.
///
/// A folder in a list of versions can be full of live files. Up to `CHECKED` pages below it are read
/// to know better; in a larger one the folders are `unsure`.
pub async fn deleted(
    api: Arc<dyn StorageApi>,
    at: At,
    below: Listing,
    bucket: Option<Bucket>,
) -> Result<Read, CloudError> {
    const CHECKED: usize = 5;
    const ALL: usize = 1000;
    let soft = bucket.is_none_or(|b| b.soft_delete_policy.retention_duration_seconds > 0);
    if below.deep {
        return Ok(gone(kept(api, at, below, soft, ALL).await?));
    }
    let deep = Listing {
        deep: true,
        ..below.clone()
    };
    let mut all = kept(api.clone(), at.clone(), deep, soft, CHECKED).await?;
    if all.page.next.is_none() {
        all = gone(all);
        let inside = |o: &Object| {
            let rest = o.name.strip_prefix(&below.prefix)?;
            Some(o.name[..below.prefix.len() + rest.find('/')? + 1].to_string())
        };
        all.page.folders = all.page.files.iter().filter_map(inside).collect();
        all.page.folders.dedup();
        all.page.files.retain(|o| inside(o).is_none());
        return Ok(all);
    }
    let at = At { pays: all.pays, ..at };
    let mut all = gone(kept(api, at, below, soft, ALL).await?);
    all.unsure = !all.page.folders.is_empty();
    Ok(all)
}

/// Every version, and with `soft` those that were deleted for good and are kept for a while.
async fn kept(api: Arc<dyn StorageApi>, at: At, below: Listing, soft: bool, most: usize) -> Result<Read, CloudError> {
    let listing = |show| Listing { show, ..below.clone() };
    let mut out = pages(api.clone(), at.clone(), listing(Show::Versions), None, most).await?;
    if soft && out.page.next.is_none() {
        let at = At { pays: out.pays, ..at };
        let more = pages(api, at, listing(Show::SoftDeleted), None, most).await?;
        out.page.files.extend(more.page.files);
        out.page.folders.extend(more.page.folders);
        out.page.folders.sort();
        out.page.folders.dedup();
        out.page.next = more.page.next;
    }
    out.pages = 1;
    Ok(out)
}

/// Keeps the newest version of the names that are not live any more.
fn gone(mut all: Read) -> Read {
    let mut newest: BTreeMap<String, Object> = BTreeMap::new();
    for o in all.page.files {
        match newest.get(&o.name) {
            Some(known) if known.is_live() || (!o.is_live() && known.generation >= o.generation) => {}
            _ => {
                newest.insert(o.name.clone(), o);
            }
        }
    }
    all.page.files = newest.into_values().filter(|o| !o.is_live()).collect();
    all
}

/// Every version of one file, newest first. With `soft` also the ones that were deleted for good and
/// are still kept for a while.
pub async fn versions(api: Arc<dyn StorageApi>, at: At, name: &str, soft: bool) -> Result<Vec<Object>, CloudError> {
    let mut all = vec![];
    for show in [Show::Versions, Show::SoftDeleted] {
        if show == Show::SoftDeleted && !soft {
            break;
        }
        let what = Listing {
            prefix: name.into(),
            show,
            ..Listing::default()
        };
        let mut token: Option<String> = None;
        loop {
            let ask = |at: At| {
                let (api, what, token) = (api.clone(), what.clone(), token.clone());
                async move { api.page(&at, &what, token.as_deref()).await }
            };
            let page = paying(at.clone(), ask).await?;
            let before = all.len();
            all.extend(page.files.into_iter().filter(|o| o.name == name));
            // The name itself comes before every longer one.
            token = page.next.filter(|_| all.len() > before);
            if token.is_none() {
                break;
            }
        }
    }
    all.sort_by_key(|o: &Object| std::cmp::Reverse(o.generation));
    Ok(all)
}
