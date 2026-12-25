//! Reading a folder: several pages in one go, and buckets that say late who has to pay.

use super::state::Spot;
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
pub async fn deleted(api: Arc<dyn StorageApi>, at: At, spot: Spot, bucket: Option<Bucket>) -> Result<Read, CloudError> {
    const ALL: usize = 1000;
    let listing = |show| Listing { show, ..spot.listing() };
    let mut newest: BTreeMap<String, Object> = BTreeMap::new();
    let versions = pages(api.clone(), at.clone(), listing(Show::Versions), None, ALL).await?;
    let mut out = Read {
        page: Page {
            folders: versions.page.folders,
            ..Page::default()
        },
        pages: 1,
        pays: versions.pays,
    };
    let mut keep = |o: Object| match newest.get(&o.name) {
        Some(known) if known.is_live() || (!o.is_live() && known.generation >= o.generation) => {}
        _ => {
            newest.insert(o.name.clone(), o);
        }
    };
    versions.page.files.into_iter().for_each(&mut keep);
    if bucket.is_none_or(|b| b.soft_delete_policy.retention_duration_seconds > 0) {
        let at = At { pays: out.pays, ..at };
        let soft = pages(api, at, listing(Show::SoftDeleted), None, ALL).await?;
        soft.page.files.into_iter().for_each(&mut keep);
        out.page.folders.extend(soft.page.folders);
        out.page.folders.sort();
        out.page.folders.dedup();
    }
    out.page.files = newest.into_values().filter(|o| !o.is_live()).collect();
    Ok(out)
}
