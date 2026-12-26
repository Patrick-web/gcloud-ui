//! One way to call every Google API: login, retries, paging, typed errors, cancellation by drop.

use crate::auth::TokenSource;
use bytes::Bytes;
use cloud_core::{CloudError, ErrorKind};
use futures::Stream;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

pub use reqwest::Method;

const ATTEMPTS: u32 = 5;
/// A list that needs more pages than this is a loop in the server, not a list.
const MAX_PAGES: usize = 1000;

/// Where requests go. Google, or a test server on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Endpoint {
    /// Nothing means Google itself.
    base: Option<String>,
    /// The stand-in serves every host, so the host goes in front of the path. An emulator is one host.
    one_host: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointError(pub String);

impl std::fmt::Display for EndpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} is not a loopback address. A test endpoint has to be on this machine, so that logins cannot leave it.",
            self.0
        )
    }
}

impl std::error::Error for EndpointError {}

impl Endpoint {
    pub fn google() -> Self {
        Self {
            base: None,
            one_host: false,
        }
    }

    /// Accepts loopback addresses only. See docs/decisions/0004-endpoint-override.md.
    pub fn local(base: &str) -> Result<Self, EndpointError> {
        let refuse = || EndpointError(base.to_string());
        let url = url::Url::parse(base).map_err(|_| refuse())?;
        let loopback = match url.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            Some(url::Host::Domain(d)) => d == "localhost",
            None => false,
        };
        if !loopback || !matches!(url.scheme(), "http" | "https") {
            return Err(refuse());
        }
        Ok(Self {
            base: Some(base.trim_end_matches('/').to_string()),
            one_host: false,
        })
    }

    /// One of Google's own emulators, which serves a single service. Loopback only, as `local`.
    pub fn emulator(base: &str) -> Result<Self, EndpointError> {
        Self::local(base).map(|e| Self { one_host: true, ..e })
    }

    pub fn is_google(&self) -> bool {
        self.base.is_none()
    }

    pub(crate) fn url(&self, host: &str, path: &str) -> String {
        match &self.base {
            None => format!("https://{host}{path}"),
            Some(base) if self.one_host => format!("{base}{path}"),
            Some(base) => format!("{base}/{host}{path}"),
        }
    }

    /// Moves an absolute Google URL, such as an upload session, to this endpoint.
    pub fn rebase(&self, url: &str) -> String {
        match url.strip_prefix("https://").and_then(|r| r.split_once('/')) {
            Some((host, rest)) if self.base.is_some() => self.url(host, &format!("/{rest}")),
            _ => url.to_string(),
        }
    }
}

/// A call to one method of one service.
#[derive(Debug, Clone)]
pub struct Request {
    pub(crate) method: Method,
    pub(crate) host: String,
    /// Already percent-encoded.
    pub(crate) path: String,
    pub(crate) query: Vec<(String, String)>,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Body,
    pub(crate) project: Option<String>,
    pub(crate) repeatable: bool,
    pub(crate) timeout: Option<Duration>,
    pub(crate) as_stored: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) enum Body {
    #[default]
    None,
    Json(Value),
    Bytes(Bytes),
}

impl Request {
    pub fn new(method: Method, host: &str, path: impl Into<String>) -> Self {
        Self {
            repeatable: method == Method::GET,
            method,
            host: host.to_string(),
            path: path.into(),
            query: vec![],
            headers: vec![],
            body: Body::None,
            project: None,
            timeout: Some(Duration::from_secs(60)),
            as_stored: false,
        }
    }

    pub fn get(host: &str, path: impl Into<String>) -> Self {
        Self::new(Method::GET, host, path)
    }

    pub fn post(host: &str, path: impl Into<String>, body: Value) -> Self {
        Self::new(Method::POST, host, path).json(body)
    }

    pub fn json(mut self, body: Value) -> Self {
        self.body = Body::Json(body);
        self
    }

    pub fn bytes(mut self, body: Bytes) -> Self {
        self.body = Body::Bytes(body);
        self
    }

    pub fn query(mut self, key: &str, value: impl Into<String>) -> Self {
        self.query.push((key.to_string(), value.into()));
        self
    }

    pub fn header(mut self, key: &str, value: impl Into<String>) -> Self {
        self.headers.push((key.to_string(), value.into()));
        self
    }

    /// The project named in errors.
    pub fn project(mut self, project: &str) -> Self {
        self.project = Some(project.to_string());
        self
    }

    /// Says that sending this twice does the same as sending it once.
    pub fn repeatable(mut self) -> Self {
        self.repeatable = true;
        self
    }

    /// The bytes as they are kept, not unpacked on the way.
    pub fn as_stored(mut self) -> Self {
        self.as_stored = true;
        self.header("accept-encoding", "gzip")
    }

    pub fn timeout(mut self, longest: Duration) -> Self {
        self.timeout = Some(longest);
        self
    }

    /// For work that may take as long as it takes. Dropping the call still stops it.
    pub fn no_timeout(mut self) -> Self {
        self.timeout = None;
        self
    }
}

pub struct Transport {
    client: reqwest::Client,
    /// Leaves packed answers packed.
    plain: reqwest::Client,
    pub(crate) endpoint: Endpoint,
    auth: Arc<dyn TokenSource>,
    first_wait: Duration,
}

impl Transport {
    pub fn new(endpoint: Endpoint, auth: Arc<dyn TokenSource>) -> Self {
        let build = |unpack| {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .tcp_keepalive(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("gcloud-ui")
                .gzip(unpack)
                .build()
                .expect("build the HTTP client")
        };
        // Tests should not wait for real backoff.
        let first_wait = Duration::from_millis(if endpoint.is_google() { 500 } else { 20 });
        Self {
            client: build(true),
            plain: build(false),
            endpoint,
            auth,
            first_wait,
        }
    }

    /// How long to wait before the next attempt, longer each time.
    pub fn pause(&self, attempt: u32) -> Duration {
        self.first_wait * 2u32.pow(attempt.saturating_sub(1).min(6)) + jitter(self.first_wait)
    }

    /// Sends a request and returns the response once its status is a success.
    pub async fn send(&self, request: &Request) -> Result<reqwest::Response, CloudError> {
        let result = self.attempt_all(request).await;
        result.map_err(|e| match &request.project {
            Some(p) => e.for_project(p),
            None => e,
        })
    }

    async fn attempt_all(&self, request: &Request) -> Result<reqwest::Response, CloudError> {
        let mut token = self.auth.token().await?;
        let mut refreshed = false;
        let mut attempt = 1;
        loop {
            let (error, wait_hint) = match self.once(request, token.secret()).await {
                Ok(response) if response.status().is_success() || response.status().as_u16() == 308 => {
                    return Ok(response);
                }
                Ok(response) => {
                    let status = response.status().as_u16();
                    let retry_after = response
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok());
                    let body = response.text().await.unwrap_or_default();
                    let error = CloudError::from_response(status, retry_after, &body);
                    if status == 401 && !refreshed {
                        // A 401 was refused before anything ran, so repeating is always safe.
                        refreshed = true;
                        token = self.auth.refresh(&token).await?;
                        continue;
                    }
                    (error, retry_after.map(Duration::from_secs))
                }
                Err(e) => (connection_error(&e), None),
            };
            // A refusal for quota did not run either. Anything else may have.
            let safe = request.repeatable || matches!(error.kind, ErrorKind::Quota { .. });
            let worth_it = matches!(
                error.kind,
                ErrorKind::Quota { .. }
                    | ErrorKind::Offline
                    | ErrorKind::Timeout
                    | ErrorKind::Server {
                        status: 500 | 502 | 503
                    }
            );
            if !safe || !worth_it || attempt >= ATTEMPTS {
                return Err(error);
            }
            let wait = wait_hint.unwrap_or_else(|| self.pause(attempt));
            if wait > Duration::from_secs(20) {
                return Err(error);
            }
            tokio::time::sleep(wait).await;
            attempt += 1;
        }
    }

    async fn once(&self, request: &Request, token: &str) -> Result<reqwest::Response, reqwest::Error> {
        let url = self.endpoint.url(&request.host, &request.path);
        let client = if request.as_stored { &self.plain } else { &self.client };
        let mut builder = client.request(request.method.clone(), url).bearer_auth(token);
        if !request.query.is_empty() {
            builder = builder.query(&request.query);
        }
        for (k, v) in &request.headers {
            builder = builder.header(k, v);
        }
        if let Some(t) = request.timeout {
            builder = builder.timeout(t);
        }
        builder = match &request.body {
            Body::None if request.method != Method::GET => builder.header("content-length", "0"),
            Body::None => builder,
            Body::Json(v) => builder
                .header("content-type", "application/json")
                .body(serde_json::to_vec(v).unwrap_or_default()),
            Body::Bytes(b) => builder.body(b.clone()),
        };
        builder.send().await
    }

    pub async fn json<T: DeserializeOwned>(&self, request: &Request) -> Result<T, CloudError> {
        let response = self.send(request).await?;
        let body = response.bytes().await.map_err(|e| connection_error(&e))?;
        // Methods that return nothing may send an empty body.
        let body: &[u8] = if body.is_empty() { b"{}" } else { &body };
        serde_json::from_slice(body).map_err(|e| CloudError::unexpected(format!("The answer could not be read: {e}")))
    }

    /// Reads every page of a list. `key` is the field that holds the items.
    pub async fn list<T: DeserializeOwned>(&self, request: Request, key: &str) -> Result<Vec<T>, CloudError> {
        let mut items = vec![];
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut page_request = request.clone();
            if let Some(t) = token.take() {
                page_request = page_request.query("pageToken", t);
            }
            let mut page: Value = self.json(&page_request).await?;
            if let Value::Array(found) = page[key].take() {
                for item in found {
                    items.push(
                        serde_json::from_value(item)
                            .map_err(|e| CloudError::unexpected(format!("The answer could not be read: {e}")))?,
                    );
                }
            }
            match page["nextPageToken"].as_str() {
                Some(t) if !t.is_empty() => token = Some(t.to_string()),
                _ => return Ok(items),
            }
        }
        Err(CloudError::unexpected("The list did not end."))
    }

    /// The body as it arrives.
    pub async fn stream(
        &self,
        request: &Request,
    ) -> Result<impl Stream<Item = Result<Bytes, CloudError>> + Send + Unpin + use<>, CloudError> {
        use futures::StreamExt;
        let response = self.send(request).await?;
        Ok(response
            .bytes_stream()
            .map(|chunk| chunk.map_err(|e| connection_error(&e)))
            .boxed())
    }
}

pub(crate) fn connection_error(e: &reqwest::Error) -> CloudError {
    let kind = if e.is_timeout() {
        ErrorKind::Timeout
    } else {
        ErrorKind::Offline
    };
    // The full text contains the URL, which can hold signed parameters. The innermost cause does not.
    let mut detail = String::new();
    let mut cause = std::error::Error::source(e);
    while let Some(c) = cause {
        detail = c.to_string();
        cause = c.source();
    }
    CloudError::new(kind, detail)
}

fn jitter(max: Duration) -> Duration {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    max.mul_f64(f64::from(nanos % 1000) / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_endpoints_are_accepted() {
        for ok in ["http://127.0.0.1:8080", "http://localhost:1", "http://[::1]:9/"] {
            assert!(Endpoint::local(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://example.com",
            "https://spanner.googleapis.com",
            "http://127.0.0.1.evil.com",
            "http://localhost.evil.com",
            "http://user@10.0.0.1",
            "file:///etc",
            "nonsense",
        ] {
            assert!(Endpoint::local(bad).is_err(), "{bad}");
            assert!(Endpoint::emulator(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn urls_keep_the_google_host_as_a_path() {
        let local = Endpoint::local("http://127.0.0.1:1/").unwrap();
        assert_eq!(
            local.url("a.googleapis.com", "/v1/x"),
            "http://127.0.0.1:1/a.googleapis.com/v1/x"
        );
        assert_eq!(
            Endpoint::google().url("a.googleapis.com", "/v1/x"),
            "https://a.googleapis.com/v1/x"
        );
        assert_eq!(
            local.rebase("https://storage.googleapis.com/upload/x?id=1"),
            "http://127.0.0.1:1/storage.googleapis.com/upload/x?id=1"
        );
    }
}
