//! The list of who has access as a file for a spreadsheet.

use super::access::{Grant, Known, Look, Roles, title};
use super::{LevelKind, Term};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub const HEADS: [&str; 10] = [
    "Account",
    "Kind",
    "Role",
    "Exact name of the role",
    "Given on",
    "Exact name of the level",
    "Outside your domains",
    "Condition",
    "Whole condition",
    "Exact name of the account",
];

/// One line for each role that was given. `missing` says why the list is not complete, and stands in
/// the last line.
pub fn csv(grants: &[&Grant], roles: &Roles, known: &Known, now: OffsetDateTime, missing: Option<&str>) -> String {
    table(&HEADS, grants.iter().map(|g| cells(g, roles, known, now)), missing)
}

/// Any list, with the names of its columns.
pub fn table(heads: &[&str], rows: impl IntoIterator<Item = Vec<String>>, missing: Option<&str>) -> String {
    let mut text = line(heads);
    text.extend(rows.into_iter().map(|row| line(&row)));
    text.extend(missing.map(|why| line(&[format!("Not complete: {why}")])));
    text
}

/// What the list says about one role.
pub fn cells(g: &Grant, roles: &Roles, known: &Known, now: OffsetDateTime) -> Vec<String> {
    let outside = match known.finds(Look::Outside, g) {
        Some(true) => "Yes",
        Some(false) => "No",
        None => "Not known",
    };
    let level = match g.level.kind {
        LevelKind::Project => format!("projects/{}", g.level.id),
        kind => format!("{}/{}", kind.path(), g.level.id),
    };
    let condition = g.condition.as_ref();
    vec![
        g.member.name.clone(),
        g.member.word().to_string(),
        title(&g.role, roles),
        g.role.clone(),
        g.level.label(),
        level,
        outside.to_string(),
        condition.map_or(String::new(), |c| match c.term(now) {
            Term::Until(t) => format!("Until {}", exact(t)),
            Term::Ended(t) => format!("Ended {}", exact(t)),
            Term::Other => c.name().to_string(),
        }),
        condition.map_or(String::new(), |c| match c.title.is_empty() {
            true => c.expression.clone(),
            false => format!("{}: {}", c.title, c.expression),
        }),
        g.member.raw.clone(),
    ]
}

/// A time that every program reads the same.
pub fn exact(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

pub fn line(cells: &[impl AsRef<str>]) -> String {
    let cells: Vec<String> = cells.iter().map(|c| cell(c.as_ref())).collect();
    cells.join(",") + "\n"
}

/// A cell of a CSV that no spreadsheet runs as a formula, also when the text came from a stranger.
pub fn cell(text: &str) -> String {
    // A number stays one, also below zero.
    let number = text.parse::<f64>().is_ok();
    let mut safe = String::with_capacity(text.len());
    // Where commas are decimal, a spreadsheet splits at semicolons, whatever the quotes say. It
    // drops a quote at the start of a cell, so what follows one still counts as the start.
    let mut starts = true;
    for c in text.chars() {
        if !number && starts && matches!(c, '=' | '+' | '-' | '@') {
            safe.push('\'');
        }
        starts = matches!(c, ';' | '\t' | '\n' | '\r') || (starts && (c.is_whitespace() || matches!(c, '"' | '\'')));
        safe.push(c);
    }
    let text = safe;
    match text.contains([',', ';', '\t', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Condition, Level, Member};
    use super::*;

    #[test]
    fn a_cell_never_becomes_a_formula() {
        assert_eq!(cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(cell("@sum"), "'@sum");
        assert_eq!(cell("-12.5"), "-12.5");
        assert_eq!(cell("a, b"), "\"a, b\"");
        assert_eq!(cell("plain"), "plain");
    }

    /// A spreadsheet can also start a new cell at these, as it does in countries with a decimal comma.
    #[test]
    fn a_formula_can_not_hide_behind_another_separator() {
        assert_eq!(cell("x;=1+1"), "\"x;'=1+1\"");
        assert_eq!(cell("x; @sum"), "\"x; '@sum\"");
        assert_eq!(cell("x\t+1"), "\"x\t'+1\"");
        assert_eq!(cell("x\n-1"), "\"x\n'-1\"");
        assert_eq!(cell(" =1"), " '=1");
        assert_eq!(cell("x;\"=1+1"), "\"x;\"\"'=1+1\"");
        assert_eq!(cell("x;\u{a0}'=1"), "\"x;\u{a0}''=1\"");
        assert_eq!(cell("a \"b-c\" d"), "\"a \"\"b-c\"\" d\"");
        assert_eq!(cell("Mozilla/5.0 (X11; Linux) a=b"), "\"Mozilla/5.0 (X11; Linux) a=b\"");
    }

    fn grant(member: &str, title: &str, expression: &str) -> Grant {
        Grant {
            member: Member::read(member),
            role: "roles/viewer".into(),
            level: Level::project("shop"),
            condition: (!expression.is_empty()).then(|| Condition {
                title: title.into(),
                expression: expression.into(),
                ..Default::default()
            }),
        }
    }

    fn file(g: &Grant, missing: Option<&str>) -> Vec<String> {
        let text = csv(
            &[g],
            &Roles::new(),
            &Known::default(),
            OffsetDateTime::UNIX_EPOCH,
            missing,
        );
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn words_of_strangers_are_text_in_every_column() {
        let lines = file(&grant("user:=1+1@evil.example", "=cmd()", "@sum == 1"), None);
        assert_eq!(lines.len(), 2);
        assert!(
            lines[1].starts_with("'=1+1@evil.example,Person,viewer,roles/viewer,"),
            "{}",
            lines[1]
        );
        assert!(lines[1].contains(",'=cmd(),'=cmd(): @sum == 1,"), "{}", lines[1]);
    }

    #[test]
    fn what_is_not_known_or_missing_is_written() {
        let until = "request.time < timestamp(\"2027-01-01T00:00:00Z\")";
        let lines = file(
            &grant("user:ada@example.com", "", until),
            Some("=The folder could not be read."),
        );
        assert!(
            lines[1].contains(",projects/shop,Not known,Until 2027-01-01T00:00:00Z,"),
            "{}",
            lines[1]
        );
        assert_eq!(lines[2], "Not complete: =The folder could not be read.");
    }
}
