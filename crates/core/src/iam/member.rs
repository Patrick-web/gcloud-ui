//! Who a role is given to, read from the way Google writes it.

use super::Level;
use crate::projects::Project;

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

    /// What one pastes elsewhere: the address alone, or as Google writes it when there is none.
    pub fn address(&self) -> &str {
        match self.kind {
            Kind::Person | Kind::Group | Kind::ServiceAccount | Kind::Google | Kind::Domain => self
                .raw
                .split_once(':')
                .map_or(self.raw.as_str(), |(_, address)| address),
            _ => &self.raw,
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

    /// The project that it belongs to, by its name or its number.
    pub fn home(&self) -> Option<&str> {
        match self.kind {
            Kind::Holders => return Some(&self.name),
            Kind::Workload => {
                return match self.name.split_once(".svc.id.goog[") {
                    Some((project, _)) => Some(project),
                    None => pool(&self.raw).map(|(project, _)| project),
                };
            }
            Kind::Google => {
                let (user, _) = self.name.split_once('@')?;
                let number = user.strip_prefix("service-").unwrap_or(user);
                return is_number(number).then_some(number);
            }
            Kind::ServiceAccount => {}
            _ => return None,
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

    /// Not of these domains, and for what belongs to a project not of the own ones.
    /// `None` when that can't be told. Public access is not meant here: it has a filter of its own.
    pub fn outside(&self, domains: Option<&[String]>, projects: Option<&Homes>) -> Option<bool> {
        let strange = |domain: &str| domains.map(|all| !all.iter().any(|d| d.eq_ignore_ascii_case(domain)));
        match self.kind {
            Kind::Person | Kind::Group => strange(self.name.rsplit_once('@')?.1),
            Kind::Domain => strange(&self.name),
            Kind::Deleted => {
                let gone = self.raw.strip_prefix("deleted:")?;
                let before = gone.split_once("?uid=").map_or(gone, |(before, _)| before);
                Self::read(before).outside(domains, projects)
            }
            Kind::Public => Some(false),
            // Google's own, for all of its customers.
            Kind::Google if self.home().is_none() => Some(false),
            Kind::Google | Kind::ServiceAccount | Kind::Workload | Kind::Holders => {
                let home = self.home()?;
                projects?.own(home).map(|own| !own)
            }
            Kind::Other => None,
        }
    }
}

/// Which projects are the own ones, by name and by number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Homes {
    own: Vec<String>,
    /// Can be opened, which says little: anybody can give somebody a role in a project of theirs.
    open: Vec<String>,
}

impl Homes {
    /// The own ones are `project`, and those that stand in a folder or an organisation above it.
    pub fn new(project: &str, above: &[Level], all: &[Project]) -> Self {
        let above: Vec<String> = above.iter().map(|l| format!("{}/{}", l.kind.path(), l.id)).collect();
        let (own, open): (Vec<_>, Vec<_>) = all.iter().partition(|p| p.id == project || above.contains(&p.parent));
        let names = |all: Vec<&Project>| {
            let names = all.into_iter().flat_map(|p| [p.id.clone(), p.number.clone()]);
            names.filter(|n| !n.is_empty()).collect::<Vec<_>>()
        };
        let mut own = names(own);
        if !own.iter().any(|p| p == project) {
            own.push(project.to_string());
        }
        Self { own, open: names(open) }
    }

    /// `None` when it can be opened, but nothing says whose it is.
    fn own(&self, home: &str) -> Option<bool> {
        let among = |all: &[String]| all.iter().any(|p| is_project(p, home));
        match among(&self.own) {
            true => Some(true),
            false if among(&self.open) => None,
            false => Some(false),
        }
    }
}

/// The id of the project with this name in an address, or with this number. What is not among these is
/// given back as Google itself would find it.
pub fn project_of(home: &str, all: &[Project]) -> String {
    let found = all.iter().find(|p| is_project(&p.id, home) || p.number == home);
    match (found, home.split_once('.')) {
        (Some(p), _) => p.id.clone(),
        (None, Some((name, domain))) => format!("{domain}:{name}"),
        (None, None) => home.to_string(),
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// "example.com:shop" is written "shop.example.com" in the address of a service account.
fn is_project(project: &str, home: &str) -> bool {
    let turned = || project.split_once(':').map(|(domain, name)| format!("{name}.{domain}"));
    project == home || turned().is_some_and(|p| p == home)
}

/// The number of the project that a pool stands in, and the pool with what it lets in.
fn pool(raw: &str) -> Option<(&str, &str)> {
    let (_, rest) = raw.split_once("://iam.googleapis.com/projects/")?;
    let (project, _) = rest.split_once('/')?;
    let (_, name) = rest.split_once("/workloadIdentityPools/")?;
    is_number(project).then_some((project, name))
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
        // The pool, what it lets in and the project say who this is. A stranger can give a pool in
        // another project the same name.
        let name = pool(raw).map(|(project, name)| format!("{name} (project {project})"));
        return (Kind::Workload, name.unwrap_or_else(|| rest.to_string()));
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
    if matches!(
        host,
        "cloudservices.gserviceaccount.com" | "cloudbuild.gserviceaccount.com"
    ) {
        return is_number(user);
    }
    let Some(place) = host.strip_suffix(".iam.gserviceaccount.com") else {
        return host == "system.gserviceaccount.com";
    };
    let numbered = user.strip_prefix("service-").is_some_and(is_number);
    // Google keeps "google" and names that start with "gcp-sa-" for itself.
    place.ends_with(".google.com") || numbered && (place.starts_with("gcp-sa-") || PLACES.contains(&place))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iam::LevelKind;

    fn kind(raw: &str) -> Kind {
        Member::read(raw).kind
    }

    #[test]
    fn the_address_of_an_account_is_ready_to_paste() {
        for (raw, address) in [
            ("user:mara@northwind.example", "mara@northwind.example"),
            ("domain:northwind.example", "northwind.example"),
            ("allUsers", "allUsers"),
            ("deleted:user:a@b.example?uid=1", "deleted:user:a@b.example?uid=1"),
            ("futureKind:robots/7", "futureKind:robots/7"),
        ] {
            assert_eq!(Member::read(raw).address(), address);
        }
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
                "pool/attribute.repository/a/b (project 1)",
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

    fn project(id: &str, number: &str, parent: &str) -> Project {
        Project {
            id: id.into(),
            number: number.into(),
            parent: parent.into(),
            ..Project::default()
        }
    }

    #[test]
    fn a_project_that_can_be_opened_is_not_an_own_one_for_that() {
        let level = |kind, id: &str| Level {
            kind,
            id: id.into(),
            name: None,
        };
        let above = [level(LevelKind::Folder, "7"), level(LevelKind::Organization, "4")];
        let all = [
            project("shop", "1", "folders/7"),
            project("beside", "2", "folders/7"),
            project("higher", "3", "organizations/4"),
            project("elsewhere", "5", "folders/9"),
            project("alone", "6", ""),
            // The number of a folder is not that of an organisation.
            project("mixed", "8", "organizations/7"),
        ];
        let sa = |home: &str| Member::read(&format!("serviceAccount:x@{home}.iam.gserviceaccount.com"));
        let told = |homes: &Homes| {
            let names = ["shop", "beside", "higher", "elsewhere", "alone", "mixed", "strange"];
            names.map(|p| sa(p).outside(None, Some(homes)))
        };
        let (own, open, strange) = (Some(false), None, Some(true));
        assert_eq!(
            told(&Homes::new("shop", &above, &all)),
            [own, own, own, open, open, open, strange]
        );
        // Also by its number.
        let build = Member::read("serviceAccount:6@cloudbuild.gserviceaccount.com");
        assert_eq!(build.outside(None, Some(&Homes::new("shop", &above, &all))), open);
        // While nothing is known of what is above, only the project itself is an own one.
        assert_eq!(
            told(&Homes::new("shop", &[], &all)),
            [own, open, open, open, open, open, strange]
        );
        assert_eq!(told(&Homes::new("alone", &[], &all))[4], own);
        // A project that is not in the list, such as one whose name was typed.
        assert_eq!(told(&Homes::new("strange", &[], &all))[6], own);
    }

    #[test]
    fn outside_is_told_by_domain_and_by_project() {
        let domains = ["example.com".to_string()];
        let projects = Homes::new("p", &[], &[project("p", "17", "")]);
        let outside = |raw: &str| Member::read(raw).outside(Some(&domains), Some(&projects));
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
        // Somebody can work as each of these, in a project that may be a stranger's.
        for (own, strange) in [
            (
                "serviceAccount:17@cloudbuild.gserviceaccount.com",
                "serviceAccount:18@cloudbuild.gserviceaccount.com",
            ),
            (
                "serviceAccount:17@cloudservices.gserviceaccount.com",
                "serviceAccount:18@cloudservices.gserviceaccount.com",
            ),
            (
                "serviceAccount:service-17@gcp-sa-spanner.iam.gserviceaccount.com",
                "serviceAccount:service-18@gcp-sa-spanner.iam.gserviceaccount.com",
            ),
            (
                "serviceAccount:p.svc.id.goog[shop/web]",
                "serviceAccount:q.svc.id.goog[shop/web]",
            ),
            (
                "principal://iam.googleapis.com/projects/17/locations/global/workloadIdentityPools/pool/subject/a",
                "principal://iam.googleapis.com/projects/18/locations/global/workloadIdentityPools/pool/subject/a",
            ),
            ("projectOwner:p", "projectOwner:q"),
            ("deleted:user:a@example.com?uid=1", "deleted:user:a@other.example?uid=1"),
        ] {
            assert_eq!((outside(own), outside(strange)), (Some(false), Some(true)), "{own}");
            let by_project = !own.starts_with("deleted:");
            assert_eq!(
                Member::read(own).outside(Some(&domains), None).is_none(),
                by_project,
                "{own}"
            );
        }
        // A company of its own can have a name in front of its projects.
        let named = Homes::new("example.com:shop", &[], &[]);
        for raw in [
            "serviceAccount:x@shop.example.com.iam.gserviceaccount.com",
            "serviceAccount:example.com:shop.svc.id.goog[a/b]",
        ] {
            assert_eq!(
                Member::read(raw).outside(Some(&domains), Some(&named)),
                Some(false),
                "{raw}"
            );
        }
        // Google's own, with no project behind them.
        assert_eq!(
            outside("serviceAccount:cloud-logs@system.gserviceaccount.com"),
            Some(false)
        );
        // What is not understood is not called harmless.
        for raw in [
            "futureKind:robots/7",
            "user:no-address",
            "principalSet://iam.googleapis.com/locations/global/workforcePools/staff/group/admins",
        ] {
            assert_eq!(outside(raw), None, "{raw}");
        }
        // Without the list of projects nobody can say.
        let sa = Member::read("serviceAccount:x@q.iam.gserviceaccount.com");
        assert_eq!(sa.outside(Some(&domains), None), None);
        let nobody_signed_in = |raw: &str| Member::read(raw).outside(None, Some(&projects));
        assert_eq!(nobody_signed_in("user:a@example.com"), None);
        assert_eq!(nobody_signed_in("domain:example.com"), None);
        assert_eq!(outside("serviceAccount:x@strange.example"), None);
    }
}
