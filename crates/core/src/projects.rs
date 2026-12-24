//! Projects, and the order the switcher lists them in.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str, name: &str) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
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
        let all = [p("sample-prod-4481", "Harbor Production"), p("lab", "Lab")];
        for q in ["4481", "produc", "har prod", "HARBOR"] {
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
        assert!(is_valid_id("sample-prod"));
        assert!(is_valid_id("example.com:sample-prod"));
        for bad in [
            "",
            "short",
            "Harbor-prod",
            "1harbor",
            "harbor-",
            "a b c d e f",
            "../../etc",
        ] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }
}
