//! Table rows, page after page. The order always ends in the primary key and the next page
//! starts after the last row, so no row repeats or goes missing.

use super::filter::{Bound, Filter, conditions};
use super::schema::Table;
use super::sql::quote_part;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sort {
    pub column: String,
    pub descending: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub filters: Vec<Filter>,
    pub sort: Option<Sort>,
    /// In the order shown. Empty means all, as in the table.
    pub columns: Vec<String>,
    pub page_size: usize,
}

impl Default for View {
    fn default() -> Self {
        Self {
            filters: vec![],
            sort: None,
            columns: vec![],
            page_size: 100,
        }
    }
}

struct Part {
    column: String,
    descending: bool,
    nullable: bool,
}

/// The chosen order with the rest of the key behind it.
fn order(table: &Table, sort: Option<&Sort>) -> Vec<Part> {
    let part = |column: &str, descending| Part {
        column: column.to_string(),
        descending,
        nullable: table.column(column).is_none_or(|c| c.nullable),
    };
    let mut out: Vec<Part> = sort
        .filter(|s| table.column(&s.column).is_some_and(|c| c.kind.is_ordered()))
        .map(|s| part(&s.column, s.descending))
        .into_iter()
        .collect();
    for k in &table.key {
        if !out.iter().any(|p| p.column == k.column) {
            out.push(part(&k.column, k.descending));
        }
    }
    out
}

/// The columns that are read: the chosen ones, then what paging needs.
pub fn read_columns(table: &Table, view: &View) -> Vec<String> {
    let mut out: Vec<String> = if view.columns.is_empty() {
        table.columns.iter().map(|c| c.name.clone()).collect()
    } else {
        view.columns
            .iter()
            .filter(|c| table.column(c).is_some())
            .cloned()
            .collect()
    };
    for p in order(table, view.sort.as_ref()) {
        if !out.contains(&p.column) {
            out.push(p.column);
        }
    }
    out
}

/// True when the next page can start after the last row. A view has no key to continue from.
pub fn can_continue(table: &Table) -> bool {
    !table.key.is_empty()
}

/// The query for one page. `after` is the last row so far, in the order of `read_columns`.
pub fn query(table: &Table, view: &View, after: Option<&[Value]>) -> Result<Bound, Vec<(usize, String)>> {
    let columns = read_columns(table, view);
    let mut b = Bound::default();
    let mut parts = conditions(table, &view.filters, &mut b)?;
    let order = order(table, view.sort.as_ref());
    if let Some(row) = after {
        parts.push(after_row(table, &order, &columns, row, &mut b));
    }
    let list: Vec<String> = columns.iter().map(|c| quote_part(c)).collect();
    b.sql = format!("SELECT {}\nFROM {}", list.join(", "), table.sql_name());
    if !parts.is_empty() {
        b.sql.push_str(&format!("\nWHERE {}", parts.join("\n  AND ")));
    }
    if !order.is_empty() {
        let by: Vec<String> = order
            .iter()
            .map(|p| format!("{}{}", quote_part(&p.column), if p.descending { " DESC" } else { "" }))
            .collect();
        b.sql.push_str(&format!("\nORDER BY {}", by.join(", ")));
    }
    b.sql.push_str(&format!("\nLIMIT {}", view.page_size));
    Ok(b)
}

/// The query for every row, in the same order.
pub fn every(table: &Table, view: &View) -> Result<Bound, Vec<(usize, String)>> {
    let mut b = query(table, view, None)?;
    if let Some(at) = b.sql.rfind("\nLIMIT ") {
        b.sql.truncate(at);
    }
    Ok(b)
}

/// Everything that comes after a row in this order. In Spanner NULL comes first, or last when descending.
fn after_row(table: &Table, order: &[Part], columns: &[String], row: &[Value], b: &mut Bound) -> String {
    let mut ways = vec![];
    let mut same: Vec<String> = vec![];
    for p in order {
        let name = quote_part(&p.column);
        let kind = table
            .column(&p.column)
            .map(|c| c.kind.clone())
            .unwrap_or(super::value::Type::String);
        let v = columns
            .iter()
            .position(|c| *c == p.column)
            .and_then(|i| row.get(i))
            .cloned()
            .unwrap_or(Value::Null);
        let later = match (v.is_null(), p.descending) {
            (true, false) => Some(format!("{name} IS NOT NULL")),
            // Nothing comes after NULL when descending.
            (true, true) => None,
            (false, false) => Some(format!("{name} > {}", b.param(&kind, v.clone()))),
            (false, true) => {
                let less = format!("{name} < {}", b.param(&kind, v.clone()));
                Some(if p.nullable {
                    format!("({less} OR {name} IS NULL)")
                } else {
                    less
                })
            }
        };
        if let Some(later) = later {
            let mut way = same.clone();
            way.push(later);
            ways.push(if way.len() == 1 {
                way.remove(0)
            } else {
                format!("({})", way.join(" AND "))
            });
        }
        same.push(if v.is_null() {
            format!("{name} IS NULL")
        } else {
            format!("{name} = {}", b.param(&kind, v))
        });
    }
    match ways.len() {
        0 => "FALSE".into(),
        1 => ways.remove(0),
        _ => format!("({})", ways.join(" OR ")),
    }
}

/// Counts what the filters leave.
pub fn count(table: &Table, view: &View) -> Result<Bound, Vec<(usize, String)>> {
    let mut b = Bound::default();
    let parts = conditions(table, &view.filters, &mut b)?;
    b.sql = format!("SELECT COUNT(*) AS total\nFROM {}", table.sql_name());
    if !parts.is_empty() {
        b.sql.push_str(&format!("\nWHERE {}", parts.join("\n  AND ")));
    }
    Ok(b)
}

/// The condition that finds exactly this row.
pub fn key_condition(table: &Table, columns: &[String], row: &[Value]) -> Option<String> {
    if table.key.is_empty() {
        return None;
    }
    let mut parts = vec![];
    for k in &table.key {
        let v = row.get(columns.iter().position(|c| *c == k.column)?)?;
        let name = quote_part(&k.column);
        parts.push(match v {
            Value::Null => format!("{name} IS NULL"),
            v => format!("{name} = {}", super::value::literal(&table.column(&k.column)?.kind, v)),
        });
    }
    Some(parts.join(" AND "))
}

#[cfg(test)]
mod tests {
    use super::super::filter::Op;
    use super::super::schema::tests::shop;
    use super::*;
    use serde_json::json;

    #[test]
    fn pages_follow_the_primary_key() {
        let s = shop();
        let t = s.table("Lines").unwrap();
        let first = query(t, &View::default(), None).unwrap();
        assert_eq!(
            first.sql,
            "SELECT Id, Line\nFROM Lines\nORDER BY Id, Line DESC\nLIMIT 100"
        );
        let next = query(t, &View::default(), Some(&[json!("7"), json!("2")])).unwrap();
        assert!(
            next.sql.contains("WHERE (Id > @p1 OR (Id = @p2 AND Line < @p3))"),
            "{}",
            next.sql
        );
        assert!(!next.sql.contains("OFFSET"));
    }

    #[test]
    fn a_sort_column_goes_first_and_the_key_breaks_ties() {
        let s = shop();
        let t = s.table("Orders").unwrap();
        let view = View {
            sort: Some(Sort {
                column: "CustomerId".into(),
                descending: true,
            }),
            columns: vec!["Status".into()],
            ..View::default()
        };
        assert_eq!(read_columns(t, &view), ["Status", "CustomerId", "Id"]);
        let q = query(t, &view, Some(&[json!("NEW"), json!("c1"), json!("5")])).unwrap();
        assert!(
            q.sql
                .contains("((CustomerId < @p1 OR CustomerId IS NULL) OR (CustomerId = @p2 AND Id > @p3))"),
            "{}",
            q.sql
        );
        assert!(q.sql.ends_with("ORDER BY CustomerId DESC, Id\nLIMIT 100"));
        // The last rows of a descending order have NULL.
        let q = query(t, &view, Some(&[json!("NEW"), Value::Null, json!("5")])).unwrap();
        assert!(q.sql.contains("WHERE (CustomerId IS NULL AND Id > @p1)"), "{}", q.sql);
    }

    #[test]
    fn a_null_in_an_ascending_order_comes_first() {
        let s = shop();
        let view = View {
            sort: Some(Sort {
                column: "CustomerId".into(),
                descending: false,
            }),
            columns: vec!["Id".into()],
            ..View::default()
        };
        let q = query(s.table("Orders").unwrap(), &view, Some(&[json!("5"), Value::Null])).unwrap();
        assert!(
            q.sql
                .contains("(CustomerId IS NOT NULL OR (CustomerId IS NULL AND Id > @p1))"),
            "{}",
            q.sql
        );
    }

    #[test]
    fn a_nested_column_cannot_be_the_order_and_a_view_cannot_be_continued() {
        let s = shop();
        let sort = Some(Sort {
            column: "Meta".into(),
            descending: false,
        });
        let q = query(
            s.table("Orders").unwrap(),
            &View {
                sort,
                ..View::default()
            },
            None,
        )
        .unwrap();
        assert!(q.sql.contains("ORDER BY Id\n"));
        assert!(!can_continue(s.table("OpenOrders").unwrap()));
    }

    #[test]
    fn filters_and_paging_share_their_parameters() {
        let s = shop();
        let view = View {
            filters: vec![Filter {
                column: "Status".into(),
                path: vec![],
                op: Op::Is,
                value: "NEW".into(),
                on: true,
            }],
            columns: vec!["Id".into()],
            ..View::default()
        };
        let t = s.table("Orders").unwrap();
        let q = query(t, &view, Some(&[json!("5")])).unwrap();
        assert!(q.sql.contains("WHERE Status = @p1\n  AND Id > @p2"), "{}", q.sql);
        assert_eq!(
            count(t, &view).unwrap().sql,
            "SELECT COUNT(*) AS total\nFROM Orders\nWHERE Status = @p1"
        );
    }

    #[test]
    fn a_row_is_found_by_its_key() {
        let s = shop();
        let columns = ["Line".to_string(), "Id".to_string()];
        let c = key_condition(s.table("Lines").unwrap(), &columns, &[json!("2"), json!("7")]);
        assert_eq!(c.as_deref(), Some("Id = 7 AND Line = 2"));
    }
}
