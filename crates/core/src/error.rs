//! What can go wrong when talking to Google Cloud, in terms a person can act on.

use serde_json::Value;

/// The reason a request failed. Each has its own message and next step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    /// The gcloud command line tool could not be found.
    GcloudMissing,
    /// gcloud has no signed-in account.
    SignedOut,
    /// The login was refused even after asking gcloud for a new token.
    SessionExpired,
    PermissionDenied {
        permission: Option<String>,
        resource: Option<String>,
    },
    ApiDisabled {
        service: String,
        enable_url: Option<String>,
    },
    Quota {
        retry_after_secs: Option<u64>,
    },
    Offline,
    Timeout,
    NotFound,
    /// The request itself was wrong, for example a mistake in a query.
    Invalid,
    /// Something else changed the same thing at the same time.
    Conflict,
    /// A transaction ended by itself. Nothing of it was saved.
    Aborted,
    /// The name is taken.
    Exists,
    /// Google Cloud failed on its side.
    Server {
        status: u16,
    },
    /// The answer could not be understood, or a local file could not be used.
    Unexpected,
}

/// What the user can do about an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remedy {
    InstallGcloud,
    SignIn,
    EnableApi(String),
    Retry,
    /// Nothing to press: the text says what has to change.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudError {
    pub kind: ErrorKind,
    /// What Google Cloud said, for the details line. Never the headline.
    pub detail: String,
    /// The project the request was made for.
    pub project: Option<String>,
}

impl CloudError {
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
            project: None,
        }
    }

    pub fn unexpected(detail: impl Into<String>) -> Self {
        Self::new(ErrorKind::Unexpected, detail)
    }

    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::new(ErrorKind::Invalid, detail)
    }

    pub fn for_project(mut self, project: &str) -> Self {
        self.project.get_or_insert_with(|| project.to_string());
        self
    }

    /// Reads the error body that Google APIs send, in both of its shapes.
    pub fn from_response(status: u16, retry_after_secs: Option<u64>, body: &str) -> Self {
        let json: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        // Streaming methods wrap the error in an array.
        let json = json.get(0).cloned().unwrap_or(json);
        let error = &json["error"];
        let detail = error["message"]
            .as_str()
            .or_else(|| json["message"].as_str())
            .map(str::to_string)
            .unwrap_or_else(|| plain_body(status, body));
        let rpc_status = error["status"].as_str().unwrap_or_default();
        let details = error["details"].as_array().cloned().unwrap_or_default();
        let info = details
            .iter()
            .find(|d| d["reason"].is_string() && d["@type"].as_str().is_some_and(|t| t.ends_with("ErrorInfo")));
        let reason = info
            .and_then(|i| i["reason"].as_str())
            .or_else(|| error["errors"][0]["reason"].as_str())
            .unwrap_or_default();

        let kind = match status {
            401 => ErrorKind::SessionExpired,
            403 if matches!(reason, "SERVICE_DISABLED" | "accessNotConfigured") => ErrorKind::ApiDisabled {
                service: info
                    .and_then(|i| i["metadata"]["service"].as_str())
                    .map(str::to_string)
                    .or_else(|| words(&detail).find(|w| w.ends_with(".googleapis.com")))
                    .unwrap_or_else(|| "This API".into()),
                enable_url: details
                    .iter()
                    .find_map(|d| d["links"][0]["url"].as_str())
                    .filter(|u| u.starts_with("https://console."))
                    .map(str::to_string),
            },
            429 => ErrorKind::Quota { retry_after_secs },
            403 if matches!(
                reason,
                "rateLimitExceeded" | "userRateLimitExceeded" | "RATE_LIMIT_EXCEEDED" | "quotaExceeded"
            ) =>
            {
                ErrorKind::Quota { retry_after_secs }
            }
            403 => ErrorKind::PermissionDenied {
                permission: info
                    .and_then(|i| i["metadata"]["permission"].as_str())
                    .map(str::to_string)
                    .or_else(|| words(&detail).find(|w| is_permission(w))),
                resource: info
                    .and_then(|i| i["metadata"]["resource"].as_str())
                    .map(str::to_string),
            },
            404 => ErrorKind::NotFound,
            409 if rpc_status == "ABORTED" => ErrorKind::Aborted,
            409 if rpc_status == "ALREADY_EXISTS" || reason == "duplicate" => ErrorKind::Exists,
            409 | 412 => ErrorKind::Conflict,
            408 | 504 => ErrorKind::Timeout,
            400..=499 => ErrorKind::Invalid,
            _ => ErrorKind::Server { status },
        };
        Self::new(kind, detail)
    }

    /// A short headline: what happened.
    pub fn title(&self) -> String {
        match &self.kind {
            ErrorKind::GcloudMissing => "gcloud is not installed".into(),
            ErrorKind::SignedOut => "You are not signed in to Google Cloud".into(),
            ErrorKind::SessionExpired => "Your Google Cloud session has expired".into(),
            ErrorKind::PermissionDenied { .. } => "You don't have access to this".into(),
            ErrorKind::ApiDisabled { service, .. } => format!("{} is switched off", api_name(service)),
            ErrorKind::Quota { .. } => "Google Cloud is limiting requests".into(),
            ErrorKind::Offline => "Can't reach Google Cloud".into(),
            ErrorKind::Timeout => "Google Cloud took too long to answer".into(),
            ErrorKind::NotFound => "This no longer exists".into(),
            ErrorKind::Invalid => "Google Cloud refused the request".into(),
            ErrorKind::Conflict => "This changed in the meantime".into(),
            ErrorKind::Aborted => "The transaction ended without saving".into(),
            ErrorKind::Exists => "This already exists".into(),
            ErrorKind::Server { .. } => "Google Cloud had a problem".into(),
            ErrorKind::Unexpected => "Something unexpected happened".into(),
        }
    }

    /// One or two sentences: why, and what to do.
    /// Whether a change that failed like this may have been made all the same: the answer was lost,
    /// or the service gave up without saying how far it got.
    pub fn may_have_happened(&self) -> bool {
        matches!(
            self.kind,
            ErrorKind::Offline | ErrorKind::Timeout | ErrorKind::Server { .. } | ErrorKind::Unexpected
        )
    }

    pub fn explanation(&self) -> String {
        let project = self.project.as_deref();
        let in_project = project.map(|p| format!(" in {p}")).unwrap_or_default();
        match &self.kind {
            ErrorKind::GcloudMissing => {
                "This app uses the login of the gcloud command line tool. Install it, then check again.".into()
            }
            ErrorKind::SignedOut => "Sign in with your browser, or run gcloud auth login in a terminal.".into(),
            ErrorKind::SessionExpired => "Sign in again to continue. What is already loaded stays here.".into(),
            ErrorKind::PermissionDenied {
                permission: Some(permission),
                ..
            } => format!(
                "Your account needs the permission {permission}{in_project}. Someone who manages access to the project can grant it."
            ),
            ErrorKind::PermissionDenied { .. } => format!(
                "Your account is missing a permission{in_project}. Someone who manages access to the project can grant it."
            ),
            ErrorKind::ApiDisabled { service, .. } => match project {
                Some(p) => format!("{service} has to be enabled for {p}. It takes a minute or two to start working."),
                None => format!("{service} has to be enabled for this project."),
            },
            ErrorKind::Quota {
                retry_after_secs: Some(s @ 1..),
            } => format!("Too many requests{in_project}. Try again in {s} seconds."),
            ErrorKind::Quota { .. } => format!("Too many requests{in_project}. Wait a moment, then try again."),
            ErrorKind::Offline => "Check your internet connection or VPN, then try again.".into(),
            ErrorKind::Timeout => "It may be busy. Try again, or ask for less at once.".into(),
            ErrorKind::NotFound => "It may have been deleted or renamed. Refresh to see what is there now.".into(),
            ErrorKind::Invalid => self.detail.clone(),
            ErrorKind::Aborted => {
                "Another change got in the way, or it was open for too long. Nothing was saved.".into()
            }
            ErrorKind::Exists => self.detail.clone(),
            ErrorKind::Conflict => "Refresh to see the current state, then try again.".into(),
            ErrorKind::Server { status } => {
                format!("Google Cloud answered with status {status}. Trying again usually helps.")
            }
            ErrorKind::Unexpected => self.detail.clone(),
        }
    }

    pub fn remedy(&self) -> Remedy {
        match &self.kind {
            ErrorKind::GcloudMissing => Remedy::InstallGcloud,
            ErrorKind::SignedOut | ErrorKind::SessionExpired => Remedy::SignIn,
            ErrorKind::ApiDisabled { service, enable_url } => {
                Remedy::EnableApi(enable_url.clone().unwrap_or_else(|| {
                    let project = self
                        .project
                        .as_deref()
                        .map(|p| format!("?project={p}"))
                        .unwrap_or_default();
                    format!("https://console.cloud.google.com/apis/library/{service}{project}")
                }))
            }
            ErrorKind::Invalid | ErrorKind::Exists => Remedy::None,
            _ => Remedy::Retry,
        }
    }

    /// True when the whole app is affected and not only this request.
    pub fn is_login(&self) -> bool {
        matches!(
            self.kind,
            ErrorKind::GcloudMissing | ErrorKind::SignedOut | ErrorKind::SessionExpired
        )
    }

    /// The server's own words, when they add something to the explanation.
    pub fn extra_detail(&self) -> Option<&str> {
        let shown = match &self.kind {
            ErrorKind::Invalid | ErrorKind::Unexpected | ErrorKind::Exists => true,
            // These say it in their own words.
            ErrorKind::PermissionDenied { permission, .. } => permission.is_some(),
            // "Connection refused (os error 61)" helps nobody.
            ErrorKind::ApiDisabled { .. } | ErrorKind::Offline => true,
            // What gcloud prints is for a terminal.
            ErrorKind::SignedOut | ErrorKind::SessionExpired | ErrorKind::GcloudMissing => true,
            _ => false,
        };
        (!shown && !self.detail.is_empty()).then_some(self.detail.as_str())
    }
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}. {}", self.title(), self.explanation())
    }
}

impl std::error::Error for CloudError {}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | ',' | '(' | ')' | '[' | ']'))
        .map(|w| w.trim_end_matches(['.', ':']).to_string())
}

/// Permissions look like `storage.buckets.list`.
fn is_permission(word: &str) -> bool {
    let parts: Vec<_> = word.split('.').collect();
    (3..=4).contains(&parts.len())
        && !word.contains("googleapis")
        && !word.contains('@')
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

fn api_name(service: &str) -> String {
    match service {
        "spanner.googleapis.com" => "The Spanner API".into(),
        "storage.googleapis.com" | "storage-component.googleapis.com" | "storage-api.googleapis.com" => {
            "The Cloud Storage API".into()
        }
        "cloudresourcemanager.googleapis.com" => "The Resource Manager API".into(),
        "iam.googleapis.com" => "The IAM API".into(),
        "policyanalyzer.googleapis.com" => "The Policy Analyzer API".into(),
        other => other.to_string(),
    }
}

/// Proxies and load balancers answer with HTML. That is noise to the reader.
fn plain_body(status: u16, body: &str) -> String {
    let body = body.trim();
    if body.is_empty() || body.starts_with('<') {
        format!("Status {status} without an explanation.")
    } else {
        body.chars().take(500).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_error_names_the_permission_and_project() {
        let body = r#"{"error":{"code":403,"message":"Caller is missing IAM permission spanner.instances.list on resource projects/locked.","status":"PERMISSION_DENIED",
          "details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"IAM_PERMISSION_DENIED","domain":"spanner.googleapis.com","metadata":{"permission":"spanner.instances.list","resource":"projects/locked"}}]}}"#;
        let e = CloudError::from_response(403, None, body).for_project("locked");
        assert!(
            matches!(&e.kind, ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "spanner.instances.list")
        );
        assert!(
            e.explanation().contains("spanner.instances.list in locked"),
            "{}",
            e.explanation()
        );
    }

    #[test]
    fn storage_permission_is_read_from_the_message() {
        let body = r#"{"error":{"code":403,"message":"ada@example.com does not have storage.buckets.list access to the Google Cloud project. Permission 'storage.buckets.list' denied on resource (or it may not exist).","errors":[{"message":"x","domain":"global","reason":"forbidden"}]}}"#;
        let e = CloudError::from_response(403, None, body);
        assert!(
            matches!(e.kind, ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "storage.buckets.list")
        );
    }

    #[test]
    fn disabled_api_is_named_with_a_link_that_enables_it() {
        let body = r#"{"error":{"code":403,"message":"Cloud Spanner API has not been used in project 1 before or it is disabled.","status":"PERMISSION_DENIED",
          "details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"SERVICE_DISABLED","metadata":{"service":"spanner.googleapis.com","consumer":"projects/1"}}]}}"#;
        let e = CloudError::from_response(403, None, body).for_project("sandbox");
        assert_eq!(e.title(), "The Spanner API is switched off");
        assert_eq!(
            e.remedy(),
            Remedy::EnableApi(
                "https://console.cloud.google.com/apis/library/spanner.googleapis.com?project=sandbox".into()
            )
        );
    }

    #[test]
    fn an_enable_link_to_another_site_is_not_followed() {
        let body = r#"{"error":{"message":"off","details":[{"@type":"x/ErrorInfo","reason":"SERVICE_DISABLED","metadata":{"service":"spanner.googleapis.com"}},{"links":[{"url":"javascript:alert(1)"}]}]}}"#;
        let e = CloudError::from_response(403, None, body);
        assert!(matches!(e.remedy(), Remedy::EnableApi(u) if u.starts_with("https://console.cloud.google.com/")));
    }

    #[test]
    fn each_kind_of_failure_has_its_own_words_and_action() {
        let kinds = [
            (
                429,
                ErrorKind::Quota {
                    retry_after_secs: Some(7),
                },
            ),
            (404, ErrorKind::NotFound),
            (504, ErrorKind::Timeout),
            (409, ErrorKind::Conflict),
            (500, ErrorKind::Server { status: 500 }),
            (401, ErrorKind::SessionExpired),
        ];
        let mut titles = std::collections::HashSet::new();
        for (status, kind) in kinds {
            let e = CloudError::from_response(status, Some(7), "{}");
            assert_eq!(e.kind, kind);
            assert!(titles.insert(e.title()), "same title twice: {}", e.title());
            assert_ne!(e.remedy(), Remedy::None);
        }
        let offline = CloudError::new(ErrorKind::Offline, "dns");
        assert!(titles.insert(offline.title()));
        assert!(
            CloudError::from_response(429, Some(7), "{}")
                .explanation()
                .contains("7 seconds")
        );
    }

    #[test]
    fn bigquery_says_quota_and_duplicate_in_its_own_words() {
        let reason = |status, reason: &str| {
            let body = format!(r#"{{"error":{{"message":"no","errors":[{{"reason":"{reason}"}}]}}}}"#);
            CloudError::from_response(status, None, &body).kind
        };
        assert_eq!(
            reason(403, "quotaExceeded"),
            ErrorKind::Quota { retry_after_secs: None }
        );
        assert_eq!(reason(409, "duplicate"), ErrorKind::Exists);
    }

    #[test]
    fn raw_bodies_never_become_the_headline() {
        let e = CloudError::from_response(502, None, "<html><body>Bad gateway</body></html>");
        assert!(!e.to_string().contains('<'));
        assert!(!e.detail.contains('<'));
        let e = CloudError::from_response(500, None, r#"{"error":{"message":"stack trace"}}"#);
        assert!(!e.title().contains("stack trace"));
        assert_eq!(e.extra_detail(), Some("stack trace"));
    }
}
