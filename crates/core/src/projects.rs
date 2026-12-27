//! Projects, and the order the switcher lists them in.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Google names some service accounts after it. Empty when it is not known.
    pub number: String,
    /// What it stands in: "folders/" or "organizations/" with a number. Empty when it stands alone, or
    /// when that is not known.
    pub parent: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Favourites,
    Recent,
    All,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Favourites => "Favourites",
            Section::Recent => "Recent",
            Section::All => "All projects",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub section: Section,
    pub project: Project,
}

/// Favourites first, then recent projects, then the rest by name. Each project appears once.
/// Favourites and recents show up even when the list has not loaded or failed.
pub fn arrange(all: &[Project], favourites: &[String], recents: &[String], query: &str) -> Vec<Listed> {
    let named = |id: &String| {
        all.iter().find(|p| &p.id == id).cloned().unwrap_or(Project {
            id: id.clone(),
            name: id.clone(),
            ..Project::default()
        })
    };
    let mut out: Vec<Listed> = Vec::new();
    let push = |section, project: Project, out: &mut Vec<Listed>| {
        if matches(&project, query) && !out.iter().any(|l| l.project.id == project.id) {
            out.push(Listed { section, project });
        }
    };
    for id in favourites {
        push(Section::Favourites, named(id), &mut out);
    }
    for id in recents {
        push(Section::Recent, named(id), &mut out);
    }
    let mut rest: Vec<_> = all.to_vec();
    rest.sort_by_key(|p| p.name.to_lowercase());
    for p in rest {
        push(Section::All, p, &mut out);
    }
    out
}

/// Every word of the query appears somewhere in the name or id.
pub fn matches(project: &Project, query: &str) -> bool {
    let hay = format!("{} {}", project.name, project.id).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}

/// Project ids are 6 to 30 lowercase letters, digits or hyphens, starting with a letter.
/// Older ids can carry a domain, as in `example.com:project`.
pub fn is_valid_id(id: &str) -> bool {
    let name = id.rsplit(':').next().unwrap_or(id);
    (6..=30).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Why a typed text cannot be a project id, when it looks like an attempt at one.
pub fn id_problem(text: &str) -> Option<String> {
    let text = text.trim();
    // With a space it is more likely a search by name.
    if text.len() < 6 || text.contains(char::is_whitespace) || is_valid_id(text) {
        return None;
    }
    let length = text.rsplit(':').next().unwrap_or(text).chars().count();
    Some(if length > 30 {
        format!("A project id has at most 30 characters. This one has {length}.")
    } else {
        "A project id has only lowercase letters, digits and hyphens, and starts with a letter.".into()
    })
}

/// True for names such as "Shop Production" or `shop-prod-1`.
pub fn looks_like_production(name: &str, id: &str) -> bool {
    [name, id]
        .iter()
        .flat_map(|t| t.split(|c: char| !c.is_alphanumeric()))
        .any(|w| matches!(w.to_lowercase().as_str(), "prod" | "prd" | "production"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str, name: &str) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
            ..Project::default()
        }
    }

    #[test]
    fn favourites_then_recent_then_the_rest() {
        let all = [p("a-1", "Zulu"), p("b-2", "Alpha"), p("c-3", "Mike"), p("d-4", "Bravo")];
        let got = arrange(&all, &["c-3".into()], &["a-1".into(), "c-3".into()], "");
        let ids: Vec<_> = got.iter().map(|l| (l.section, l.project.id.as_str())).collect();
        assert_eq!(
            ids,
            [
                (Section::Favourites, "c-3"),
                (Section::Recent, "a-1"),
                (Section::All, "b-2"),
                (Section::All, "d-4"),
            ]
        );
    }

    #[test]
    fn search_matches_any_part_of_name_or_id() {
        let all = [p("orders-prod-4481", "Orders Production"), p("lab", "Lab")];
        for q in ["4481", "produc", "ord prod", "ORDERS"] {
            assert_eq!(arrange(&all, &[], &[], q).len(), 1, "{q}");
        }
        assert!(arrange(&all, &[], &[], "nothing").is_empty());
    }

    #[test]
    fn known_projects_are_listed_without_the_full_list() {
        let got = arrange(&[], &["fav-project".into()], &["recent-project".into()], "");
        assert_eq!(got.len(), 2);
    }

    #[test]
    fn project_ids_are_checked() {
        assert!(is_valid_id("orders-prod"));
        assert!(is_valid_id("example.com:orders-prod"));
        for bad in [
            "",
            "short",
            "Orders-prod",
            "1orders",
            "orders-",
            "a b c d e f",
            "../../etc",
        ] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_production_name_is_recognised_as_a_word() {
        assert!(looks_like_production("Shop Production", "shop-1"));
        assert!(looks_like_production("Shop", "shop-prod-77"));
        assert!(!looks_like_production("Product catalogue", "products-dev"));
    }

    #[test]
    fn a_wrong_id_says_what_is_wrong() {
        assert!(
            id_problem("this-project-id-is-far-too-long-for-it")
                .unwrap()
                .contains("30 characters")
        );
        assert!(id_problem("My_Project").unwrap().contains("lowercase"));
        assert_eq!(id_problem("my-project"), None);
        assert_eq!(id_problem("shop"), None);
        assert_eq!(id_problem("zebra crossing"), None);
    }
}
