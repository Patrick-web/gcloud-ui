//! Services that keep their things by location: ask each one, and say which did not answer.

use crate::registry::Missed;
use crate::transport::{Request, Transport};
use cloud_core::CloudError;
use cloud_core::console::encode;
use futures::stream::{self, StreamExt};
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    location_id: String,
}

pub(crate) fn last(resource: &str) -> &str {
    resource.rsplit('/').next().unwrap_or(resource)
}

/// Asks every location of a service for `key`, and names the ones that did not answer.
pub(crate) async fn everywhere<T, F, Fut>(
    transport: &Transport,
    host: &str,
    version: &str,
    project: &str,
    read: F,
) -> Result<(Vec<(String, T)>, Vec<Missed>), CloudError>
where
    T: DeserializeOwned,
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<T>, CloudError>>,
{
    let path = format!("/{version}/projects/{}/locations", encode(project));
    let request = Request::get(host, path).project(project);
    let locations = transport.list::<Location>(request, "locations").await?;
    let found: Vec<_> = stream::iter(locations)
        .map(|at| {
            let path = format!("projects/{}/locations/{}", encode(project), encode(&at.location_id));
            let answer = read(path);
            async move { (at.location_id, answer.await) }
        })
        .buffer_unordered(8)
        .collect()
        .await;
    let asked = found.len();
    let (mut all, mut missed) = (vec![], vec![]);
    for (location, list) in found {
        match list {
            Ok(list) => all.extend(list.into_iter().map(|item| (location.clone(), item))),
            Err(error) => missed.push(Missed { location, error }),
        }
    }
    missed.sort_by(|a, b| a.location.cmp(&b.location));
    // When nothing could be read, that is a failure and not a list with a gap.
    match missed.first() {
        Some(first) if missed.len() == asked => Err(first.error.clone()),
        _ => Ok((all, missed)),
    }
}
