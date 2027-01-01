//! What could not be read, said briefly: one line, each missing permission once, and a message that
//! asks an admin for them.

use crate::format::plural;

/// What a place is. In the order they are counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Project,
    Folder,
    Organization,
    /// A service account, whose keys can be refused alone.
    Account,
}

impl Sort {
    pub fn word(self) -> &'static str {
        self.words().0
    }

    fn words(self) -> (&'static str, &'static str) {
        match self {
            Sort::Project => ("project", "projects"),
            Sort::Folder => ("folder", "folders"),
            Sort::Organization => ("organisation", "organisations"),
            Sort::Account => ("service account", "service accounts"),
        }
    }
}

/// One place that something could not be read on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub sort: Sort,
    pub name: String,
    /// As Google writes it, such as `folders/4188`.
    pub id: String,
    /// The permission that is missing, when that is why.
    pub permission: Option<String>,
    /// The reason in words.
    pub why: String,
}

/// "3 folders and 1 organisation".
pub fn counted(places: &[Unread]) -> String {
    let mut parts = vec![];
    for sort in [Sort::Project, Sort::Folder, Sort::Organization, Sort::Account] {
        let n = places.iter().filter(|p| p.sort == sort).count();
        if n > 0 {
            let (one, many) = sort.words();
            parts.push(plural(n as i128, one, many));
        }
    }
    let last = parts.pop().unwrap_or_default();
    match parts.is_empty() {
        true => last,
        false => format!("{} and {last}", parts.join(", ")),
    }
}

/// Each missing permission once, in the order they were met.
pub fn permissions(places: &[Unread]) -> Vec<&str> {
    let mut all: Vec<&str> = vec![];
    for p in places.iter().filter_map(|p| p.permission.as_deref()) {
        if !all.contains(&p) {
            all.push(p);
        }
    }
    all
}

/// A role of Google that gives all of these, with its title. `None` when no one role is known to.
pub fn role(permissions: &[&str]) -> Option<(&'static str, &'static str)> {
    let reads = |p: &&str| p.ends_with(".getIamPolicy") || p.starts_with("iam.");
    if permissions.is_empty() {
        None
    } else if permissions.iter().all(reads) {
        Some(("roles/iam.securityReviewer", "Security Reviewer"))
    } else if permissions.iter().all(|p| p.starts_with("artifactregistry.")) {
        Some(("roles/artifactregistry.reader", "Artifact Registry Reader"))
    } else if permissions.iter().all(|p| *p == "cloudscheduler.jobs.run") {
        Some(("roles/cloudscheduler.jobRunner", "Cloud Scheduler Job Runner"))
    } else if permissions.iter().all(|p| p.starts_with("cloudscheduler.")) {
        match permissions.iter().all(|p| p.ends_with(".list") || p.ends_with(".get")) {
            true => Some(("roles/cloudscheduler.viewer", "Cloud Scheduler Viewer")),
            false => Some(("roles/cloudscheduler.admin", "Cloud Scheduler Admin")),
        }
    } else if permissions.iter().all(|p| *p == "cloudtasks.tasks.run") {
        Some(("roles/cloudtasks.taskRunner", "Cloud Tasks Task Runner"))
    } else if permissions
        .iter()
        .all(|p| *p == "cloudtasks.queues.pause" || *p == "cloudtasks.queues.resume")
    {
        Some(("roles/cloudtasks.queueAdmin", "Cloud Tasks Queue Admin"))
    } else if permissions
        .iter()
        .all(|p| p.starts_with("cloudtasks.") && (p.ends_with(".list") || p.ends_with(".get")))
    {
        Some(("roles/cloudtasks.viewer", "Cloud Tasks Viewer"))
    } else if permissions.iter().all(|p| p.starts_with("secretmanager.")) {
        Some(secret_manager(permissions))
    } else if permissions.iter().all(|p| *p == "pubsub.subscriptions.consume") {
        Some(("roles/pubsub.subscriber", "Pub/Sub Subscriber"))
    } else if permissions.iter().all(|p| *p == "pubsub.topics.publish") {
        Some(("roles/pubsub.publisher", "Pub/Sub Publisher"))
    } else if permissions
        .iter()
        .all(|p| p.starts_with("pubsub.") && (p.ends_with(".list") || p.ends_with(".get")))
    {
        Some(("roles/pubsub.viewer", "Pub/Sub Viewer"))
    } else if permissions.iter().all(|p| *p == "logging.logEntries.list") {
        Some(("roles/logging.viewer", "Logs Viewer"))
    } else {
        None
    }
}

/// The narrowest role of Secret Manager that gives all of these.
fn secret_manager(permissions: &[&str]) -> (&'static str, &'static str) {
    let all = |ok: &[&str]| permissions.iter().all(|p| ok.iter().any(|end| p.ends_with(end)));
    if all(&[".versions.access"]) {
        ("roles/secretmanager.secretAccessor", "Secret Manager Secret Accessor")
    } else if all(&["secrets.list", "secrets.get", "versions.list", "versions.get"]) {
        ("roles/secretmanager.viewer", "Secret Manager Viewer")
    } else if all(&[".versions.add"]) {
        (
            "roles/secretmanager.secretVersionAdder",
            "Secret Manager Secret Version Adder",
        )
    } else {
        ("roles/secretmanager.admin", "Secret Manager Admin")
    }
}

/// A ready message for an admin. `what` ends the sentence "I can't read …".
pub fn request(account: Option<&str>, what: &str, all: &[Unread]) -> String {
    // An admin can only help with a permission, so a place refused for another reason is left out.
    let mut places: Vec<&Unread> = all.iter().filter(|p| p.permission.is_some()).collect();
    if places.is_empty() {
        places = all.iter().collect();
    }
    let permissions = permissions(all);
    let top = places.iter().copied().max_by_key(|p| p.sort);
    let on = top.map_or_else(String::new, |p| format!(" on the {} {}", p.sort.words().0, p.name));
    let ask = match role(&permissions) {
        Some((id, title)) => format!("Hello, could you give me {id} ({title}){on}?"),
        None => format!("Hello, could you give me a role with the permissions below{on}?"),
    };
    let account = account.map_or_else(String::new, |a| format!("Account: {a}\n\n"));
    let places: Vec<String> = places.into_iter().map(listed).collect();
    let mut text = format!("{ask}\n\n{account}I can't read {what} on:\n{}", places.join("\n"));
    if !permissions.is_empty() {
        let lines: Vec<String> = permissions.iter().map(|p| format!("- {p}")).collect();
        text = format!("{text}\n\nMissing permissions:\n{}", lines.join("\n"));
    }
    text
}

fn listed(p: &Unread) -> String {
    format!("- The {} {} ({})", p.sort.words().0, p.name, p.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(sort: Sort, name: &str, permission: &str) -> Unread {
        Unread {
            sort,
            name: name.into(),
            id: format!("x/{name}"),
            permission: Some(permission.into()),
            why: format!("You need {permission}."),
        }
    }

    fn four() -> Vec<Unread> {
        let folder = |n| place(Sort::Folder, n, "resourcemanager.folders.getIamPolicy");
        let organization = place(
            Sort::Organization,
            "northwind.example",
            "resourcemanager.organizations.getIamPolicy",
        );
        vec![folder("payments"), folder("commerce"), folder("teams"), organization]
    }

    #[test]
    fn places_are_counted_by_what_they_are() {
        assert_eq!(counted(&four()), "3 folders and 1 organisation");
        assert_eq!(counted(&four()[..1]), "1 folder");
    }

    #[test]
    fn each_permission_is_named_once() {
        assert_eq!(
            permissions(&four()),
            [
                "resourcemanager.folders.getIamPolicy",
                "resourcemanager.organizations.getIamPolicy"
            ]
        );
    }

    #[test]
    fn the_request_has_the_account_the_places_the_permissions_and_the_role() {
        let text = request(Some("you@northwind.example"), "who has access", &four());
        assert!(text.starts_with(
            "Hello, could you give me roles/iam.securityReviewer (Security Reviewer) on the organisation northwind.example?"
        ));
        for part in [
            "Account: you@northwind.example",
            "I can't read who has access on:",
            "- The folder payments (x/payments)",
            "- resourcemanager.organizations.getIamPolicy",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert_eq!(text.matches("- resourcemanager.folders.getIamPolicy").count(), 1);
    }

    #[test]
    fn no_role_is_named_that_might_not_give_the_permission() {
        assert_eq!(role(&["logging.privateLogEntries.list"]), None);
        assert_eq!(role(&[]), None);
    }

    #[test]
    fn the_message_leaves_out_what_an_admin_can_not_give() {
        let mut places = four();
        let off = Unread {
            permission: None,
            why: "The service is switched off.".into(),
            ..place(Sort::Project, "fresh-start-731", "x")
        };
        places.push(off.clone());
        assert!(!request(None, "who has access", &places).contains("fresh-start-731"));
        assert!(request(None, "who has access", &[off]).contains("fresh-start-731"));
    }
}
