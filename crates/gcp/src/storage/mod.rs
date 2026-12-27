//! Cloud Storage over its JSON API. Field names follow Google's own Go client.

pub mod jobs;

use crate::transport::{Method, Request, Transport};
use async_trait::async_trait;
use base64::Engine as _;
use bytes::Bytes;
use cloud_core::console::{encode, encode_keeping};
use cloud_core::iam::{Policy, everybody};
use cloud_core::storage::{Bucket, Object, Page};
use cloud_core::{CloudError, ErrorKind};
use futures::StreamExt as _;
use futures::stream::BoxStream;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const HOST: &str = "storage.googleapis.com";
/// The most that Cloud Storage puts in one page.
pub const PAGE: usize = 1000;

/// A bucket, and the project that asks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct At {
    pub project: String,
    pub bucket: String,
    /// The bucket lets the one who asks pay, so every request names the project.
    pub pays: bool,
}

impl At {
    /// Another bucket, asked for by the same project.
    pub fn other(&self, bucket: &str) -> Self {
        Self {
            bucket: bucket.into(),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    Live,
    /// Live and older versions.
    Versions,
    /// Deleted, and still kept for a while.
    SoftDeleted,
}

/// What to list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// Names start with this.
    pub prefix: String,
    /// Everything below, instead of one level with its folders.
    pub deep: bool,
    /// A pattern for the whole name.
    pub glob: Option<String>,
    pub show: Show,
}

/// How far a copy is.
#[derive(Debug, Clone, Default)]
pub struct Rewrite {
    pub written: u64,
    /// Continues the copy. Nothing when it is done.
    pub token: Option<String>,
    pub object: Option<Object>,
}

/// Where a copy goes.
#[derive(Debug, Clone, Default)]
pub struct Target {
    pub bucket: String,
    pub name: String,
    pub class: Option<String>,
    /// The live file that it may take the place of. Refused when another one has the name.
    pub over: Option<u64>,
}

/// What the server has of an upload.
#[derive(Debug, Clone)]
pub enum Sent {
    /// So many bytes from the start.
    Part(u64),
    All(Box<Object>),
}

#[async_trait]
pub trait StorageApi: Send + Sync {
    async fn buckets(&self, project: &str) -> Result<Vec<Bucket>, CloudError>;
    async fn bucket(&self, at: &At) -> Result<Bucket, CloudError>;
    /// Refused when the bucket is no longer at this `metageneration`.
    async fn patch_bucket(&self, at: &At, metageneration: u64, changes: Value) -> Result<Bucket, CloudError>;
    async fn policy(&self, at: &At) -> Result<Policy, CloudError>;

    async fn page(&self, at: &At, what: &Listing, token: Option<&str>) -> Result<Page, CloudError>;
    async fn object(&self, at: &At, name: &str, generation: Option<u64>) -> Result<Object, CloudError>;
    /// The file was opened to everybody by itself, in a bucket where each file has its own access.
    async fn is_public(&self, at: &At, o: &Object) -> Result<bool, CloudError>;
    async fn patch(&self, at: &At, o: &Object, changes: Value) -> Result<Object, CloudError>;
    /// Removes this version only. Without old versions in the bucket, that is the file.
    async fn delete(&self, at: &At, name: &str, generation: u64, live: bool) -> Result<(), CloudError>;
    /// Of a softly deleted file. `over` is the live file that it may take the place of.
    async fn restore(&self, at: &At, name: &str, generation: u64, over: Option<u64>) -> Result<Object, CloudError>;

    /// The bytes as they are stored, from `from` on, at most `most`.
    async fn read(
        &self,
        at: &At,
        o: &Object,
        from: u64,
        most: Option<u64>,
    ) -> Result<BoxStream<'static, Result<Bytes, CloudError>>, CloudError>;

    async fn rewrite(&self, at: &At, o: &Object, to: &Target, token: Option<&str>) -> Result<Rewrite, CloudError>;

    /// The address that takes the parts of a new file. It is refused when another live file has the
    /// name than `over`.
    async fn start_upload(
        &self,
        at: &At,
        name: &str,
        content_type: &str,
        size: u64,
        over: Option<u64>,
    ) -> Result<String, CloudError>;
    async fn send_part(&self, session: &str, from: u64, total: u64, part: Bytes) -> Result<Sent, CloudError>;
    /// Asks how much has arrived.
    async fn arrived(&self, session: &str, total: u64) -> Result<Sent, CloudError>;
    /// Tells Google to forget an unfinished upload.
    async fn give_up(&self, session: &str);

    /// The service accounts of a project, by address.
    async fn accounts(&self, project: &str) -> Result<Vec<String>, CloudError>;
    async fn sign(&self, project: &str, account: &str, text: &str) -> Result<Vec<u8>, CloudError>;

    fn pause(&self, attempt: u32) -> Duration;
}

pub struct RestStorage(Arc<Transport>);

fn path(at: &At, rest: &str) -> String {
    format!("/storage/v1/b/{}{rest}", encode(&at.bucket))
}

fn for_object(name: &str) -> String {
    format!("/o/{}", encode(name))
}

trait Asked {
    fn at(self, at: &At) -> Self;
}

impl Asked for Request {
    fn at(self, at: &At) -> Self {
        let r = self.project(&at.project);
        if at.pays {
            r.query("userProject", &at.project)
        } else {
            r
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Raw {
    prefixes: Vec<String>,
    items: Vec<Object>,
    next_page_token: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Rewritten {
    done: bool,
    total_bytes_rewritten: Value,
    rewrite_token: Option<String>,
    resource: Option<Object>,
}

fn missing(what: &str) -> CloudError {
    CloudError::unexpected(format!("The answer has no {what}."))
}

impl RestStorage {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }

    /// Sessions are addresses at Google. Any other address would receive the login.
    fn session(&self, address: &str) -> Result<Request, CloudError> {
        let here = self.0.endpoint.url(HOST, "");
        let path = address
            .strip_prefix(&format!("https://{HOST}"))
            .or_else(|| address.strip_prefix(&here))
            .filter(|p| p.starts_with('/'));
        Ok(Request::new(
            Method::PUT,
            HOST,
            path.ok_or_else(|| missing("usable upload address"))?,
        ))
    }

    async fn sent(&self, request: Request) -> Result<Sent, CloudError> {
        let response = self.0.send(&request).await?;
        if response.status().as_u16() == 308 {
            let range = response.headers().get("range").and_then(|v| v.to_str().ok());
            let last = range.and_then(|r| r.rsplit('-').next()?.parse::<u64>().ok());
            return Ok(Sent::Part(last.map_or(0, |l| l + 1)));
        }
        let body = response
            .bytes()
            .await
            .map_err(|e| crate::transport::connection_error(&e))?;
        let object = serde_json::from_slice(&body).map_err(|_| missing("file"))?;
        Ok(Sent::All(Box::new(object)))
    }
}

#[async_trait]
impl StorageApi for RestStorage {
    async fn buckets(&self, project: &str) -> Result<Vec<Bucket>, CloudError> {
        let request = Request::get(HOST, "/storage/v1/b")
            .query("project", project)
            .query("maxResults", PAGE.to_string())
            .project(project);
        self.0.list(request, "items").await
    }

    async fn bucket(&self, at: &At) -> Result<Bucket, CloudError> {
        self.0.json(&Request::get(HOST, path(at, "")).at(at)).await
    }

    async fn patch_bucket(&self, at: &At, metageneration: u64, changes: Value) -> Result<Bucket, CloudError> {
        let request = Request::new(Method::PATCH, HOST, path(at, ""))
            .json(changes)
            .query("ifMetagenerationMatch", metageneration.to_string())
            .at(at);
        self.0.json(&request).await
    }

    async fn policy(&self, at: &At) -> Result<Policy, CloudError> {
        let request = Request::get(HOST, path(at, "/iam")).query("optionsRequestedPolicyVersion", "3");
        self.0.json(&request.at(at)).await
    }

    async fn page(&self, at: &At, what: &Listing, token: Option<&str>) -> Result<Page, CloudError> {
        let mut r = Request::get(HOST, path(at, "/o")).query("maxResults", PAGE.to_string());
        if !what.prefix.is_empty() {
            r = r.query("prefix", &what.prefix);
        }
        if !what.deep {
            r = r.query("delimiter", "/");
        }
        if let Some(glob) = &what.glob {
            r = r.query("matchGlob", glob);
        }
        match what.show {
            Show::Live => {}
            Show::Versions => r = r.query("versions", "true"),
            Show::SoftDeleted => r = r.query("softDeleted", "true"),
        }
        if let Some(t) = token {
            r = r.query("pageToken", t);
        }
        let raw: Raw = self.0.json(&r.at(at)).await?;
        Ok(Page {
            folders: raw.prefixes,
            files: raw.items,
            next: raw.next_page_token.filter(|t| !t.is_empty()),
        })
    }

    async fn object(&self, at: &At, name: &str, generation: Option<u64>) -> Result<Object, CloudError> {
        let mut r = Request::get(HOST, path(at, &for_object(name)));
        if let Some(g) = generation {
            r = r.query("generation", g.to_string());
        }
        self.0.json(&r.at(at)).await
    }

    async fn is_public(&self, at: &At, o: &Object) -> Result<bool, CloudError> {
        #[derive(Deserialize)]
        struct Entry {
            entity: String,
        }
        #[derive(Deserialize)]
        struct Full {
            #[serde(default)]
            acl: Vec<Entry>,
        }
        let r = Request::get(HOST, path(at, &for_object(&o.name)))
            .query("generation", o.generation.to_string())
            .query("projection", "full")
            .query("fields", "acl(entity)");
        let full: Full = self.0.json(&r.at(at)).await?;
        Ok(full.acl.iter().any(|a| everybody(&a.entity)))
    }

    async fn patch(&self, at: &At, o: &Object, changes: Value) -> Result<Object, CloudError> {
        let r = Request::new(Method::PATCH, HOST, path(at, &for_object(&o.name)))
            .json(changes)
            .query("ifGenerationMatch", o.generation.to_string())
            .query("ifMetagenerationMatch", o.metageneration.to_string());
        self.0.json(&r.at(at)).await
    }

    async fn delete(&self, at: &At, name: &str, generation: u64, live: bool) -> Result<(), CloudError> {
        let r = Request::new(Method::DELETE, HOST, path(at, &for_object(name)));
        let generation = generation.to_string();
        // Naming a generation removes that version for good. A live file is removed without it,
        // on the condition that it is still the same, so that a bucket with versions keeps it.
        let r = match live {
            true => r.query("ifGenerationMatch", generation),
            false => r.query("generation", generation),
        };
        match self.0.send(&r.repeatable().at(at)).await {
            Ok(_) => Ok(()),
            // A repeated request finds nothing, and that is what was asked for.
            Err(e) if e.kind == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    async fn restore(&self, at: &At, name: &str, generation: u64, over: Option<u64>) -> Result<Object, CloudError> {
        let r = Request::new(Method::POST, HOST, path(at, &format!("{}/restore", for_object(name))))
            .query("generation", generation.to_string())
            .query("ifGenerationMatch", over.unwrap_or(0).to_string());
        self.0.json(&r.at(at)).await
    }

    async fn read(
        &self,
        at: &At,
        o: &Object,
        from: u64,
        most: Option<u64>,
    ) -> Result<BoxStream<'static, Result<Bytes, CloudError>>, CloudError> {
        let mut r = Request::get(HOST, path(at, &for_object(&o.name)))
            .query("alt", "media")
            .query("generation", o.generation.to_string())
            .as_stored()
            .no_timeout();
        let end = most
            .map(|m| (from + m).saturating_sub(1).to_string())
            .unwrap_or_default();
        if (from > 0 || most.is_some()) && o.size > 0 {
            r = r.header("range", format!("bytes={from}-{end}"));
        }
        Ok(self.0.stream(&r.at(at)).await?.boxed())
    }

    async fn rewrite(&self, at: &At, o: &Object, to: &Target, token: Option<&str>) -> Result<Rewrite, CloudError> {
        let path = format!(
            "{}/rewriteTo/b/{}/o/{}",
            path(at, &for_object(&o.name)),
            encode(&to.bucket),
            encode(&to.name)
        );
        let body = match &to.class {
            Some(class) => {
                let mut kept = json!({"storageClass": class, "metadata": o.metadata});
                let fields = [
                    ("contentType", &o.content_type),
                    ("contentEncoding", &o.content_encoding),
                    ("contentDisposition", &o.content_disposition),
                    ("contentLanguage", &o.content_language),
                    ("cacheControl", &o.cache_control),
                    ("customTime", &o.custom_time),
                ];
                // A body replaces all metadata, so the rest goes along.
                for (key, value) in fields.into_iter().filter(|f| !f.1.is_empty()) {
                    kept[key] = json!(value);
                }
                kept
            }
            None => json!({}),
        };
        let mut r = Request::post(HOST, path, body)
            .query("sourceGeneration", o.generation.to_string())
            .query("ifGenerationMatch", to.over.unwrap_or(0).to_string())
            .timeout(Duration::from_secs(120))
            .at(at);
        if let Some(t) = token {
            r = r.query("rewriteToken", t);
        }
        let raw: Rewritten = self.0.json(&r).await?;
        let written = &raw.total_bytes_rewritten;
        Ok(Rewrite {
            written: written
                .as_str()
                .and_then(|s| s.parse().ok())
                .or(written.as_u64())
                .unwrap_or_default(),
            token: raw.rewrite_token.filter(|_| !raw.done),
            object: raw.resource,
        })
    }

    async fn start_upload(
        &self,
        at: &At,
        name: &str,
        content_type: &str,
        size: u64,
        over: Option<u64>,
    ) -> Result<String, CloudError> {
        let r = Request::post(
            HOST,
            format!("/upload/storage/v1/b/{}/o", encode(&at.bucket)),
            json!({"name": name, "contentType": content_type}),
        )
        .query("uploadType", "resumable")
        .header("x-upload-content-type", content_type)
        .header("x-upload-content-length", size.to_string())
        // An unused session does nothing, so asking twice is safe.
        .repeatable()
        .at(at)
        .query("ifGenerationMatch", over.unwrap_or(0).to_string());
        let response = self.0.send(&r).await?;
        let address = response.headers().get("location").and_then(|v| v.to_str().ok());
        let address = address.ok_or_else(|| missing("upload address"))?.to_string();
        self.session(&address)?;
        Ok(address)
    }

    async fn send_part(&self, session: &str, from: u64, total: u64, part: Bytes) -> Result<Sent, CloudError> {
        let range = match part.len() as u64 {
            0 => format!("bytes */{total}"),
            n => format!("bytes {from}-{}/{total}", from + n - 1),
        };
        let r = self.session(session)?.bytes(part).header("content-range", range);
        self.sent(r.timeout(Duration::from_secs(600))).await
    }

    async fn arrived(&self, session: &str, total: u64) -> Result<Sent, CloudError> {
        let r = self
            .session(session)?
            .header("content-range", format!("bytes */{total}"));
        self.sent(r.repeatable()).await
    }

    async fn give_up(&self, session: &str) {
        if let Ok(mut r) = self.session(session) {
            r.method = Method::DELETE;
            // Google forgets it by itself after a week. This only frees it sooner.
            self.0.send(&r).await.ok();
        }
    }

    async fn accounts(&self, project: &str) -> Result<Vec<String>, CloudError> {
        #[derive(Deserialize)]
        struct Account {
            email: String,
            #[serde(default)]
            disabled: bool,
        }
        let path = format!("/v1/projects/{}/serviceAccounts", encode(project));
        let r = Request::get("iam.googleapis.com", path)
            .query("pageSize", "100")
            .project(project);
        let all: Vec<Account> = self.0.list(r, "accounts").await?;
        Ok(all.into_iter().filter(|a| !a.disabled).map(|a| a.email).collect())
    }

    async fn sign(&self, project: &str, account: &str, text: &str) -> Result<Vec<u8>, CloudError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Signed {
            signed_blob: String,
        }
        let base64 = &base64::engine::general_purpose::STANDARD;
        let path = format!(
            "/v1/projects/-/serviceAccounts/{}:signBlob",
            encode_keeping(account, "@")
        );
        let r = Request::post(
            "iamcredentials.googleapis.com",
            path,
            json!({"payload": base64.encode(text)}),
        )
        .repeatable()
        .project(project);
        let signed: Signed = self.0.json(&r).await?;
        base64
            .decode(signed.signed_blob)
            .map_err(|_| missing("readable signature"))
    }

    fn pause(&self, attempt: u32) -> Duration {
        self.0.pause(attempt)
    }
}
