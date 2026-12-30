//! Commands for a terminal that take access away. The app only shows them: it never runs one.

use super::access::Grant;
use super::service::Key;
use super::{Condition, LevelKind};
use crate::shell::{alone, quoted};

pub fn key_off(project: &str, email: &str, key: &Key) -> Option<String> {
    Some(format!(
        "gcloud iam service-accounts keys disable {} --iam-account={} --project={}",
        alone(key.id())?,
        quoted(email)?,
        quoted(project)?
    ))
}

pub fn account_off(project: &str, email: &str) -> Option<String> {
    Some(format!(
        "gcloud iam service-accounts disable {} --project={}",
        alone(email)?,
        quoted(project)?
    ))
}

/// Takes one role from one account, on the level where it was given and under the same condition.
pub fn role_away(g: &Grant) -> Option<String> {
    let group = match g.level.kind {
        LevelKind::Project => "projects",
        LevelKind::Folder => "resource-manager folders",
        LevelKind::Organization => "organizations",
    };
    Some(format!(
        "gcloud {group} remove-iam-policy-binding {} {}",
        alone(&g.level.id)?,
        given(g)?
    ))
}

/// The same for a role that was given on the service account itself.
pub fn acting_away(project: &str, email: &str, g: &Grant) -> Option<String> {
    Some(format!(
        "gcloud iam service-accounts remove-iam-policy-binding {} --project={} {}",
        alone(email)?,
        quoted(project)?,
        given(g)?
    ))
}

/// Which role of whom, and under which condition.
fn given(g: &Grant) -> Option<String> {
    let condition = match &g.condition {
        Some(c) => quoted(&same(c)?)?,
        // Without it gcloud asks which one is meant when the role was also given under a condition.
        None => "None".into(),
    };
    Some(format!(
        "--member={} --role={} --condition={condition}",
        quoted(&g.member.raw)?,
        quoted(&g.role)?
    ))
}

/// A condition as gcloud reads it. A comma would start the next part, so another sign that the
/// condition does not have stands between the parts.
fn same(c: &Condition) -> Option<String> {
    let mut parts = vec![format!("expression={}", c.expression), format!("title={}", c.title)];
    if !c.description.is_empty() {
        parts.push(format!("description={}", c.description));
    }
    let between = ["::", ";;", "@@", "%%", "~~"]
        .into_iter()
        .find(|sign| !parts.iter().any(|p| p.contains(&sign[..1])))?;
    Some(format!("^{between}^{}", parts.join(between)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iam::{Level, Member};

    fn grant(member: &str, condition: Option<Condition>) -> Grant {
        Grant {
            member: Member::read(member),
            role: "roles/owner".into(),
            level: Level::project("northwind-prod-4481"),
            condition,
        }
    }

    /// What a real shell makes of the command.
    #[cfg(unix)]
    fn words(command: &str) -> Vec<String> {
        let script = format!("gcloud() {{ printf '%s\\0' \"$@\"; }}\n{command}");
        let run = std::process::Command::new("/bin/sh")
            .args(["-c", &script])
            .output()
            .unwrap();
        let text = String::from_utf8(run.stdout).unwrap();
        text.split_terminator('\0').map(String::from).collect()
    }

    #[test]
    fn commands_name_the_thing_and_the_place() {
        let key = Key {
            name: "projects/p/serviceAccounts/a@p.example/keys/7c1f".into(),
            ..Key::default()
        };
        assert_eq!(
            key_off("p", "a@p.example", &key).unwrap(),
            "gcloud iam service-accounts keys disable '7c1f' --iam-account='a@p.example' --project='p'"
        );
        assert_eq!(
            account_off("p", "a@p.example").unwrap(),
            "gcloud iam service-accounts disable 'a@p.example' --project='p'"
        );
        assert_eq!(
            role_away(&grant("user:a@b.example", None)).unwrap(),
            "gcloud projects remove-iam-policy-binding 'northwind-prod-4481' --member='user:a@b.example' \
             --role='roles/owner' --condition=None"
        );
        let mut above = grant("user:a@b.example", None);
        above.level.kind = LevelKind::Folder;
        assert!(
            role_away(&above)
                .unwrap()
                .starts_with("gcloud resource-manager folders remove")
        );
        above.level.kind = LevelKind::Organization;
        assert!(role_away(&above).unwrap().starts_with("gcloud organizations remove"));
    }

    #[test]
    fn a_role_on_an_account_is_taken_from_that_account() {
        assert_eq!(
            acting_away("p", "a@p.example", &grant("user:b@b.example", None)).unwrap(),
            "gcloud iam service-accounts remove-iam-policy-binding 'a@p.example' --project='p' \
             --member='user:b@b.example' --role='roles/owner' --condition=None"
        );
        assert_eq!(acting_away("p", "--flag", &grant("user:b@b.example", None)), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_can_never_become_a_command() {
        for bad in [
            "user:a'; touch /tmp/x; '@b.example",
            "user:$(id)@b.example",
            "user:`id`@b.example",
            "user:a\" && id #@b.example",
            "user:a\\'b --role=roles/viewer",
            "user:!! ~ * ? [a] {b,c}",
        ] {
            let found = words(&role_away(&grant(bad, None)).unwrap());
            assert_eq!(found.len(), 6, "{bad}: {found:?}");
            assert_eq!(found[3], format!("--member={bad}"));
        }
        for hidden in [
            "user:a\nid",
            "user:a\u{1b}[201~id",
            "user:a\u{202e}b",
            "user:a\u{200b}b",
            "",
        ] {
            assert!(role_away(&grant(hidden, None)).is_none(), "{hidden:?}");
        }
        assert_eq!(account_off("p", "--impersonate-service-account=x"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_role_under_a_condition_is_taken_away_with_that_condition() {
        let condition = Condition {
            title: "Holiday, cover".into(),
            description: "It's for Jonas: two weeks".into(),
            expression: "request.time < timestamp(\"2027-01-03T00:00:00Z\")".into(),
        };
        let found = words(&role_away(&grant("user:a@b.example", Some(condition))).unwrap());
        assert_eq!(
            found[5],
            "--condition=^;;^expression=request.time < timestamp(\"2027-01-03T00:00:00Z\");;title=Holiday, cover;;\
             description=It's for Jonas: two weeks"
        );
        // Without a sign that is free, no command is better than a wrong one.
        let full = Condition {
            title: ":;@%~".into(),
            ..Condition::default()
        };
        assert_eq!(role_away(&grant("user:a@b.example", Some(full))), None);
    }
}
