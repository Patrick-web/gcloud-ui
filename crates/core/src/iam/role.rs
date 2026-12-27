//! Who made a role, and whether it works.

use super::Role;

/// Who made a role, which its name tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker<'a> {
    Google,
    /// Somebody in this project.
    Project(&'a str),
    /// Somebody in the organisation with this number.
    Organization(&'a str),
}

impl<'a> Maker<'a> {
    /// `None` for what is no name of a role, such as an account or a key.
    pub fn read(name: &'a str) -> Option<Self> {
        let parts: Vec<&str> = name.split('/').collect();
        match parts.as_slice() {
            ["roles", role] if !role.is_empty() => Some(Self::Google),
            ["projects", id, "roles", role] if !role.is_empty() => Some(Self::Project(id)),
            ["organizations", id, "roles", role] if !role.is_empty() => Some(Self::Organization(id)),
            _ => None,
        }
    }
}

/// Whether whoever has a role gets what it allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Works,
    /// Not finished: what it allows can still change.
    Early,
    /// It works, but another role should be used.
    Deprecated,
    Off,
    Deleted,
}

impl Role {
    pub fn standing(&self) -> Standing {
        match self.stage.as_str() {
            _ if self.deleted => Standing::Deleted,
            "DISABLED" => Standing::Off,
            "DEPRECATED" => Standing::Deprecated,
            "ALPHA" | "BETA" | "EAP" => Standing::Early,
            _ => Standing::Works,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_role_tells_who_made_it() {
        assert_eq!(Maker::read("roles/iam.serviceAccountUser"), Some(Maker::Google));
        assert_eq!(
            Maker::read("projects/northwind-prod-4481/roles/deployHelper"),
            Some(Maker::Project("northwind-prod-4481"))
        );
        assert_eq!(
            Maker::read("organizations/480011223344/roles/releaseManager"),
            Some(Maker::Organization("480011223344"))
        );
    }

    #[test]
    fn an_account_or_a_key_is_no_role() {
        for other in [
            "",
            "roles/",
            "user:roles@northwind.example",
            "serviceAccount:a@b.iam.gserviceaccount.com",
            "projects/p/serviceAccounts/a@b/keys/1",
            "principalSet://iam.googleapis.com/projects/1/roles/x",
        ] {
            assert_eq!(Maker::read(other), None, "{other}");
        }
    }

    #[test]
    fn a_deleted_role_is_deleted_whatever_its_stage() {
        let role = |stage: &str, deleted| {
            let role = Role {
                stage: stage.into(),
                deleted,
                ..Role::default()
            };
            role.standing()
        };
        assert_eq!(role("GA", true), Standing::Deleted);
        assert_eq!(role("DISABLED", false), Standing::Off);
        assert_eq!(role("DEPRECATED", false), Standing::Deprecated);
        assert_eq!(role("BETA", false), Standing::Early);
        assert_eq!(role("GA", false), Standing::Works);
        assert_eq!(role("", false), Standing::Works);
    }
}
