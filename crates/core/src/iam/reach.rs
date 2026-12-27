//! One account on many projects: which of the roles there reach it, and how.

use super::access::{self, Grant, Reading};
use super::{Binding, Kind, Member, Policy};

/// How a role reaches the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Way {
    /// Given to the account itself.
    Itself,
    /// Given to an account with this address that was deleted. A new one does not have it.
    Deleted,
    /// Given to everybody in the domain of the account.
    Domain,
    /// Given to everybody with a Google account.
    Signed,
    /// Given to everybody on the internet.
    Everybody,
}

/// An account with a page of its own, also when it has no role anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub member: Member,
}

/// The way Google writes it, without what it adds when the account is deleted.
fn alive(raw: &str) -> (&str, bool) {
    match raw.strip_prefix("deleted:") {
        Some(rest) => (rest.split_once("?uid=").map_or(rest, |(before, _)| before), true),
        None => (raw, false),
    }
}

/// The address alone, for what has one.
fn address(raw: &str) -> &str {
    match raw.split_once(':') {
        Some(("user" | "group" | "serviceAccount", address)) => address,
        _ => raw,
    }
}

impl Who {
    /// `None` for what stands for many without a name: the public, a domain, the owners of a project.
    pub fn new(member: &Member) -> Option<Self> {
        let member = Member::read(alive(&member.raw).0);
        let many = matches!(member.kind, Kind::Public | Kind::Domain | Kind::Holders);
        (!many).then_some(Self { member })
    }

    /// The account that somebody typed: an address, or the way Google writes it.
    pub fn typed(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.contains(char::is_whitespace) {
            return None;
        }
        let read = Member::read(text);
        if read.kind != Kind::Other {
            return Self::new(&read);
        }
        let (user, host) = text.split_once('@')?;
        if user.is_empty() || !host.contains('.') || host.contains(['@', ':', '/']) || user.contains([':', '/']) {
            return None;
        }
        let kind = match host.ends_with("gserviceaccount.com") {
            true => "serviceAccount",
            // Nothing in an address says whether it is a person or a group.
            false => "user",
        };
        Self::new(&Member::read(&format!("{kind}:{text}")))
    }

    pub fn address(&self) -> &str {
        address(&self.member.raw)
    }

    /// Whether this is the same account, whatever its kind is called.
    pub fn is(&self, raw: &str) -> bool {
        address(alive(raw).0).eq_ignore_ascii_case(self.address())
    }

    pub fn way(&self, raw: &str) -> Option<Way> {
        if self.is(raw) {
            return Some(if alive(raw).1 { Way::Deleted } else { Way::Itself });
        }
        let kind = self.member.kind;
        match raw {
            "allUsers" => return Some(Way::Everybody),
            // Workloads from elsewhere have no Google account.
            "allAuthenticatedUsers" => return (kind != Kind::Workload).then_some(Way::Signed),
            _ => {}
        }
        // A domain is its people. Service accounts and the group itself are not in it.
        let domain = raw.strip_prefix("domain:")?;
        let (_, home) = self.address().rsplit_once('@')?;
        (kind == Kind::Person && home.eq_ignore_ascii_case(domain)).then_some(Way::Domain)
    }

    /// The roles on these levels that reach the account.
    pub fn reached(&self, readings: &[Reading]) -> Vec<(Grant, Way)> {
        // Only what matters is taken apart: a level can have thousands of others.
        let only = |b: &Binding| Binding {
            members: b.members.iter().filter(|m| self.way(m).is_some()).cloned().collect(),
            role: b.role.clone(),
            condition: b.condition.clone(),
        };
        let some = readings.iter().map(|r| Reading {
            level: r.level.clone(),
            policy: match &r.policy {
                Ok(p) => Ok(Policy {
                    bindings: p.bindings.iter().map(only).filter(|b| !b.members.is_empty()).collect(),
                }),
                Err(e) => Err(e.clone()),
            },
        });
        let grants = access::grants(&some.collect::<Vec<_>>());
        let ways = grants
            .into_iter()
            .filter_map(|g| self.way(&g.member.raw).map(|way| (g, way)));
        ways.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iam::Level;

    fn who(raw: &str) -> Who {
        Who::new(&Member::read(raw)).unwrap()
    }

    #[test]
    fn an_account_is_found_in_any_case_and_also_after_it_was_deleted() {
        let ines = who("user:ines@northwind.example");
        assert_eq!(ines.way("user:Ines@Northwind.example"), Some(Way::Itself));
        assert_eq!(
            ines.way("deleted:user:ines@northwind.example?uid=123"),
            Some(Way::Deleted)
        );
        assert_eq!(ines.way("user:ines@northwind.example.evil.example"), None);
        assert_eq!(ines.way("user:maines@northwind.example"), None);
        assert_eq!(who("deleted:user:ines@northwind.example?uid=123"), ines);
    }

    #[test]
    fn a_domain_reaches_its_people_only() {
        let domain = "domain:northwind.example";
        assert_eq!(who("user:ines@NORTHWIND.example").way(domain), Some(Way::Domain));
        assert_eq!(who("user:ines@sub.northwind.example").way(domain), None);
        assert_eq!(who("group:leads@northwind.example").way(domain), None);
        let robot = who("serviceAccount:ci@northwind-prod-4481.iam.gserviceaccount.com");
        assert_eq!(robot.way("domain:northwind-prod-4481.iam.gserviceaccount.com"), None);
    }

    #[test]
    fn public_access_reaches_everybody_with_an_account() {
        let pool = "principalSet://iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/ci/*";
        for raw in ["user:a@b.example", "serviceAccount:a@b.iam.gserviceaccount.com"] {
            assert_eq!(who(raw).way("allUsers"), Some(Way::Everybody));
            assert_eq!(who(raw).way("allAuthenticatedUsers"), Some(Way::Signed));
        }
        assert_eq!(who(pool).way("allUsers"), Some(Way::Everybody));
        assert_eq!(who(pool).way("allAuthenticatedUsers"), None);
        assert_eq!(who(pool).way(pool), Some(Way::Itself));
    }

    #[test]
    fn a_typed_address_is_understood_or_refused() {
        let raw = |text| Who::typed(text).map(|w| w.member.raw);
        assert_eq!(
            raw(" ines@northwind.example "),
            Some("user:ines@northwind.example".into())
        );
        assert_eq!(
            raw("ci@shop-1.iam.gserviceaccount.com"),
            Some("serviceAccount:ci@shop-1.iam.gserviceaccount.com".into())
        );
        assert_eq!(raw("group:all@x.example"), Some("group:all@x.example".into()));
        for not in [
            "",
            "ines",
            "ines@",
            "@x.example",
            "a b@x.example",
            "allUsers",
            "domain:x.example",
            "a@b@c.example",
        ] {
            assert_eq!(raw(not), None, "{not}");
        }
    }

    #[test]
    fn only_what_reaches_the_account_is_kept_with_its_condition() {
        let binding = |role: &str, members: &[&str]| Binding {
            role: role.into(),
            members: members.iter().map(|m| m.to_string()).collect(),
            condition: None,
        };
        let policy = Policy {
            bindings: vec![
                binding("roles/viewer", &["user:a@x.example", "user:b@x.example"]),
                binding("roles/browser", &["domain:x.example"]),
                binding("roles/owner", &["user:b@x.example"]),
            ],
        };
        let reading = Reading {
            level: Level::project("shop"),
            policy: Ok(policy),
        };
        let found = who("user:a@x.example").reached(&[reading]);
        let short: Vec<_> = found.iter().map(|(g, way)| (g.role.as_str(), *way)).collect();
        assert_eq!(short, [("roles/viewer", Way::Itself), ("roles/browser", Way::Domain)]);
    }
}
