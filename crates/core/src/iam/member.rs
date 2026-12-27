//! Who a role is given to, read from the way Google writes it.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Public,
    Person,
    Group,
    ServiceAccount,
    /// Made and kept by Google, to run its own services.
    Google,
    Domain,
    /// Somebody from outside Google Cloud, such as a build server.
    Workload,
    Deleted,
    /// The owners, editors or viewers of a project.
    Holders,
    /// Something that this app does not know yet.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Member {
    /// As Google writes it.
    pub raw: String,
    pub kind: Kind,
    /// For people: an address, or what stands in its place.
    pub name: String,
}

impl Member {
    pub fn read(raw: &str) -> Self {
        let (kind, name) = parts(raw);
        Self {
            raw: raw.to_string(),
            kind,
            name,
        }
    }

    /// The kind in words.
    pub fn word(&self) -> &'static str {
        match self.kind {
            Kind::Public => "Public",
            Kind::Person => "Person",
            Kind::Group => "Group",
            Kind::ServiceAccount => "Service account",
            Kind::Google => "Google's service account",
            Kind::Domain => "Everybody in the domain",
            Kind::Workload => "Workload identity",
            Kind::Deleted => "Deleted account",
            Kind::Holders if self.raw.starts_with("projectOwner:") => "Owners of the project",
            Kind::Holders if self.raw.starts_with("projectEditor:") => "Editors of the project",
            Kind::Holders => "Viewers of the project",
            Kind::Other => "Other",
        }
    }

    /// The project of a service account, by its name or its number.
    pub fn home(&self) -> Option<&str> {
        if self.kind != Kind::ServiceAccount {
            return None;
        }
        let (user, host) = self.name.split_once('@')?;
        if host == "developer.gserviceaccount.com" {
            return user.strip_suffix("-compute");
        }
        if host == "appspot.gserviceaccount.com" {
            return Some(user);
        }
        host.strip_suffix(".iam.gserviceaccount.com")
    }

    /// Not of these domains, and for a service account not of these projects (names or numbers).
    /// `None` when that can't be told.
    pub fn outside(&self, domains: &[String], projects: Option<&[String]>) -> Option<bool> {
        let own = |domain: &str| domains.iter().any(|d| d.eq_ignore_ascii_case(domain));
        match self.kind {
            Kind::Person | Kind::Group => self.name.rsplit_once('@').map(|(_, domain)| !own(domain)),
            Kind::Domain => Some(!own(&self.name)),
            Kind::ServiceAccount => match self.home() {
                Some(home) => projects.map(|all| !all.iter().any(|p| p == home)),
                None => None,
            },
            _ => Some(false),
        }
    }
}

fn parts(raw: &str) -> (Kind, String) {
    match raw {
        "allUsers" => return (Kind::Public, "Everybody on the internet".into()),
        "allAuthenticatedUsers" => return (Kind::Public, "Everybody with a Google account".into()),
        _ => {}
    }
    if let Some(gone) = raw.strip_prefix("deleted:") {
        let (_, name) = parts(gone);
        return (
            Kind::Deleted,
            name.split("?uid=").next().unwrap_or_default().to_string(),
        );
    }
    if let Some(rest) = raw
        .strip_prefix("principal://")
        .or_else(|| raw.strip_prefix("principalSet://"))
    {
        // The pool and what it lets in say who this is. The rest is the same for all of them.
        let name = rest
            .split_once("/workloadIdentityPools/")
            .map_or(rest, |(_, name)| name);
        return (Kind::Workload, name.to_string());
    }
    let (kind, name) = raw.split_once(':').unwrap_or(("", raw));
    let kind = match kind {
        "user" => Kind::Person,
        "group" => Kind::Group,
        "serviceAccount" if googles(name) => Kind::Google,
        // Kubernetes accounts: PROJECT.svc.id.goog[namespace/name].
        "serviceAccount" if name.contains(".svc.id.goog[") => Kind::Workload,
        "serviceAccount" => Kind::ServiceAccount,
        "domain" => Kind::Domain,
        "projectOwner" | "projectEditor" | "projectViewer" => Kind::Holders,
        _ => return (Kind::Other, raw.to_string()),
    };
    (kind, name.to_string())
}

/// Only names that nobody else can make. A stranger can call an account "service-1" in a project
/// of their own, so a place that is not listed here counts as an ordinary service account.
fn googles(address: &str) -> bool {
    const PLACES: [&str; 12] = [
        "compute-system",
        "container-engine-robot",
        "containerregistry",
        "gs-project-accounts",
        "serverless-robot-prod",
        "gcf-admin-robot",
        "dataflow-service-producer-prod",
        "dataproc-accounts",
        "cloudcomposer-accounts",
        "cloud-redis",
        "cloud-filer",
        "service-networking",
    ];
    let Some((user, host)) = address.split_once('@') else {
        return false;
    };
    let number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if matches!(
        host,
        "cloudservices.gserviceaccount.com" | "cloudbuild.gserviceaccount.com"
    ) {
        return number(user);
    }
    let Some(place) = host.strip_suffix(".iam.gserviceaccount.com") else {
        return host == "system.gserviceaccount.com";
    };
    let numbered = user.strip_prefix("service-").is_some_and(number);
    // Google keeps "google" and names that start with "gcp-sa-" for itself.
    place.ends_with(".google.com") || numbered && (place.starts_with("gcp-sa-") || PLACES.contains(&place))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(raw: &str) -> Kind {
        Member::read(raw).kind
    }

    #[test]
    fn every_kind_of_member_has_its_word() {
        for (raw, word, name) in [
            ("allUsers", "Public", "Everybody on the internet"),
            ("allAuthenticatedUsers", "Public", "Everybody with a Google account"),
            ("user:a@example.com", "Person", "a@example.com"),
            ("group:g@example.com", "Group", "g@example.com"),
            ("domain:example.com", "Everybody in the domain", "example.com"),
            (
                "serviceAccount:x@p.iam.gserviceaccount.com",
                "Service account",
                "x@p.iam.gserviceaccount.com",
            ),
            ("projectEditor:p", "Editors of the project", "p"),
            ("deleted:user:a@example.com?uid=1", "Deleted account", "a@example.com"),
            (
                "deleted:serviceAccount:x@p.iam.gserviceaccount.com?uid=1",
                "Deleted account",
                "x@p.iam.gserviceaccount.com",
            ),
            (
                "serviceAccount:p.svc.id.goog[shop/web]",
                "Workload identity",
                "p.svc.id.goog[shop/web]",
            ),
            (
                "principalSet://iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/pool/attribute.repository/a/b",
                "Workload identity",
                "pool/attribute.repository/a/b",
            ),
            ("futureKind:robots/7", "Other", "futureKind:robots/7"),
            ("strange", "Other", "strange"),
        ] {
            let m = Member::read(raw);
            assert_eq!((m.word(), m.name.as_str(), m.raw.as_str()), (word, name, raw));
        }
    }

    #[test]
    fn a_stranger_can_not_pass_as_google() {
        assert_eq!(
            kind("serviceAccount:service-1@compute-system.iam.gserviceaccount.com"),
            Kind::Google
        );
        assert_eq!(
            kind("serviceAccount:service-1@gcp-sa-spanner.iam.gserviceaccount.com"),
            Kind::Google
        );
        assert_eq!(kind("serviceAccount:1@cloudservices.gserviceaccount.com"), Kind::Google);
        for raw in [
            "serviceAccount:service-1@my-own-project.iam.gserviceaccount.com",
            "serviceAccount:helper@compute-system.iam.gserviceaccount.com",
            "serviceAccount:service-x@gcp-sa-spanner.iam.gserviceaccount.com",
            "serviceAccount:service-1@compute-system.example.com",
        ] {
            assert_eq!(kind(raw), Kind::ServiceAccount, "{raw}");
        }
    }

    #[test]
    fn outside_is_told_by_domain_and_by_project() {
        let domains = ["example.com".to_string()];
        let projects = ["p".to_string(), "17".to_string()];
        let outside = |raw: &str| Member::read(raw).outside(&domains, Some(&projects));
        assert_eq!(outside("user:a@Example.com"), Some(false));
        assert_eq!(outside("user:a@example.com.evil.example"), Some(true));
        assert_eq!(outside("group:g@sub.example.com"), Some(true));
        assert_eq!(outside("domain:other.example"), Some(true));
        assert_eq!(outside("serviceAccount:x@p.iam.gserviceaccount.com"), Some(false));
        assert_eq!(outside("serviceAccount:x@q.iam.gserviceaccount.com"), Some(true));
        assert_eq!(
            outside("serviceAccount:17-compute@developer.gserviceaccount.com"),
            Some(false)
        );
        assert_eq!(
            outside("serviceAccount:18-compute@developer.gserviceaccount.com"),
            Some(true)
        );
        // Without the list of projects nobody can say.
        let sa = Member::read("serviceAccount:x@q.iam.gserviceaccount.com");
        assert_eq!(sa.outside(&domains, None), None);
        assert_eq!(outside("serviceAccount:x@strange.example"), None);
    }
}
