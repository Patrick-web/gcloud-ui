//! Where every table stands in the picture of a schema, and how the lines run between them.
//!
//! What a table points at, or is stored inside of, stands to its left. Tables that belong together
//! stay together, and those without any link stand in a block at the end. The same schema always
//! gives the same picture. All lengths are those at full size.

use super::schema::{Schema, Table, TableKind};
use crate::format::plural;
use std::collections::HashMap;

pub const WIDTH: f32 = 260.;
pub const HEAD: f32 = 36.;
pub const ROW: f32 = 26.;
/// Between two columns of tables: room for the lines.
const ACROSS: f32 = 96.;
/// Between two tables above each other.
const DOWN: f32 = 32.;
/// Between groups that have nothing to do with each other.
const APART: f32 = 96.;
/// A column of tables is not cut into two below this height.
const TALL: f32 = 900.;
/// The picture is about this much wider than high, as a window is.
const SHAPE: f32 = 1.6;
/// Of a table without that many key and linked columns.
const LEAST_ROWS: usize = 8;

/// A table, with the columns that are shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub table: String,
    pub x: f32,
    pub y: f32,
    /// Places in `Table::columns`: the key, what is linked, and some more, in their own order.
    pub rows: Vec<usize>,
    /// How many columns are not shown.
    pub more: usize,
}

impl Node {
    fn of(table: &Table, schema: &Schema) -> Self {
        let linked = |name: &str| {
            schema.foreign_keys.iter().any(|k| {
                (k.from == table.name && k.columns.iter().any(|c| c == name))
                    || (k.to == table.name && k.to_columns.iter().any(|c| c == name))
            })
        };
        let must: Vec<bool> = (table.columns.iter())
            .map(|c| table.is_key(&c.name) || linked(&c.name))
            .collect();
        let mut free = LEAST_ROWS.saturating_sub(must.iter().filter(|m| **m).count());
        let mut rows = vec![];
        for (i, must) in must.into_iter().enumerate() {
            if must || free > 0 {
                free -= usize::from(!must);
                rows.push(i);
            }
        }
        Self {
            table: table.name.clone(),
            x: 0.,
            y: 0.,
            more: table.columns.len() - rows.len(),
            rows,
        }
    }

    pub fn height(&self) -> f32 {
        HEAD + (self.rows.len() + usize::from(self.more > 0)) as f32 * ROW
    }

    pub fn middle(&self) -> (f32, f32) {
        (self.x + WIDTH / 2., self.y + self.height() / 2.)
    }

    fn holds(&self, (x, y): (f32, f32)) -> bool {
        (self.x..self.x + WIDTH).contains(&x) && (self.y..self.y + self.height()).contains(&y)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tie {
    /// The rows are stored inside those of the parent.
    Inside,
    /// The place in `Schema::foreign_keys`.
    Key(usize),
}

/// From the table that points to the one it points at. It leaves and arrives flat, and goes up or
/// down once, at `turn`.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub tie: Tie,
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub turn: f32,
}

impl Link {
    /// How far a point is from the line.
    fn distance(&self, (x, y): (f32, f32)) -> f32 {
        let flat = |a: f32, b: f32, at: f32| {
            let nearest = x.clamp(a.min(b), a.max(b));
            (x - nearest).hypot(y - at)
        };
        let (low, high) = (self.start.1.min(self.end.1), self.start.1.max(self.end.1));
        flat(self.start.0, self.turn, self.start.1)
            .min(flat(self.turn, self.end.0, self.end.1))
            .min((x - self.turn).hypot(y - y.clamp(low, high)))
    }

    /// The two corners of a box around it.
    pub fn around(&self) -> ((f32, f32), (f32, f32)) {
        let (a, b, t) = (self.start, self.end, self.turn);
        ((a.0.min(b.0).min(t), a.1.min(b.1)), (a.0.max(b.0).max(t), a.1.max(b.1)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub width: f32,
    pub height: f32,
}

impl Picture {
    /// Tables only: a view has no links.
    pub fn of(schema: &Schema) -> Self {
        let tables: Vec<&Table> = (schema.tables.iter()).filter(|t| t.kind == TableKind::Table).collect();
        let at: HashMap<&str, usize> = tables.iter().enumerate().map(|(i, t)| (t.name.as_str(), i)).collect();
        let mut nodes: Vec<Node> = tables.iter().map(|t| Node::of(t, schema)).collect();

        let inside = tables.iter().enumerate().filter_map(|(from, t)| {
            let to = *at.get(t.parent.as_deref()?)?;
            Some((from, to, Tie::Inside))
        });
        let keys = schema.foreign_keys.iter().enumerate().filter_map(|(i, k)| {
            let ends = (at.get(k.from.as_str())?, at.get(k.to.as_str())?);
            Some((*ends.0, *ends.1, Tie::Key(i)))
        });
        // The stored-inside ones first: they decide the place when both can't be had.
        let ties: Vec<(usize, usize, Tie)> = inside.chain(keys).collect();

        let mut points = vec![vec![]; nodes.len()];
        for (from, to, _) in &ties {
            if from != to && !points[*from].contains(to) {
                points[*from].push(*to);
            }
        }
        let (width, height) = arrange(&mut nodes, &points);
        let links = ties
            .into_iter()
            .map(|(from, to, tie)| {
                let (a, b) = match &tie {
                    Tie::Inside => {
                        // The last part of the key that both have.
                        let shared = tables[to].key.last().map(|k| k.column.as_str());
                        (shared, shared)
                    }
                    Tie::Key(i) => {
                        let key = &schema.foreign_keys[*i];
                        let first = |c: &'_ Vec<String>| c.first().cloned();
                        let (a, b) = (first(&key.columns), first(&key.to_columns));
                        return link(&nodes, &tables, (from, to), (a.as_deref(), b.as_deref()), tie);
                    }
                };
                link(&nodes, &tables, (from, to), (a, b), tie)
            })
            .collect();
        Self {
            nodes,
            links,
            width,
            height,
        }
    }

    pub fn find(&self, table: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.table == table)
    }

    pub fn node_at(&self, point: (f32, f32)) -> Option<usize> {
        self.nodes.iter().position(|n| n.holds(point))
    }

    /// The nearest line, when it is no further than `reach`.
    pub fn link_at(&self, point: (f32, f32), reach: f32) -> Option<usize> {
        let far = self.links.iter().map(|l| l.distance(point)).enumerate();
        far.filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The lines of a table, both ways.
    pub fn links_of(&self, node: usize) -> impl Iterator<Item = usize> {
        let mine = move |l: &Link| l.from == node || l.to == node;
        self.links
            .iter()
            .enumerate()
            .filter(move |(_, l)| mine(l))
            .map(|(i, _)| i)
    }

    /// The table one comes to with an arrow key. What lies straight ahead is nearer than what
    /// lies to the side.
    pub fn beside(&self, node: usize, way: Way) -> Option<usize> {
        let (x, y) = self.nodes.get(node)?.middle();
        let cost = |n: &Node| {
            let (nx, ny) = n.middle();
            let (ahead, aside) = match way {
                Way::Left => (x - nx, ny - y),
                Way::Right => (nx - x, ny - y),
                Way::Up => (y - ny, nx - x),
                Way::Down => (ny - y, nx - x),
            };
            (ahead > 1.).then(|| ahead + aside.abs() * 2.)
        };
        let all = self.nodes.iter().enumerate();
        all.filter_map(|(i, n)| Some((i, cost(n)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// What a line means, and what a delete does along it.
    pub fn says(&self, link: usize, schema: &Schema) -> String {
        let link = &self.links[link];
        let (from, to) = (&self.nodes[link.from].table, &self.nodes[link.to].table);
        match link.tie {
            Tie::Inside => {
                let rule = schema.tables.iter().find(|t| t.name == *from);
                let rule = rule.and_then(|t| t.on_delete.as_deref());
                let then = match rule {
                    Some("CASCADE") => "Deleting that row deletes them too.",
                    _ => "That row can't be deleted while it has any.",
                };
                format!("Rows of {from} are stored inside their row of {to}. {then}")
            }
            Tie::Key(i) => {
                let key = &schema.foreign_keys[i];
                let (a, b) = (key.columns.join(" and "), key.to_columns.join(" and "));
                let then = match key.on_delete.as_str() {
                    "CASCADE" => format!(" Deleting a row of {to} deletes the rows that point at it."),
                    _ => String::new(),
                };
                format!("{a} of {from} must exist as {b} of {to}.{then}")
            }
        }
    }

    /// A table in one line, for a screen reader.
    pub fn words(&self, node: usize, schema: &Schema) -> String {
        let name = &self.nodes[node].table;
        let table = schema.tables.iter().find(|t| t.name == *name);
        let mut out = format!(
            "{name}, {}",
            plural(table.map_or(0, |t| t.columns.len()) as i64, "column", "columns")
        );
        if let Some(parent) = table.and_then(|t| t.parent.as_ref()) {
            out.push_str(&format!(", stored inside {parent}"));
        }
        out.push_str(&format!(
            ", {}",
            plural(self.links_of(node).count() as i64, "link", "links")
        ));
        out
    }

    /// The columns that a line joins, at its start and at its end.
    pub fn joins(&self, link: usize, schema: &Schema) -> (Vec<String>, Vec<String>) {
        let link = &self.links[link];
        match link.tie {
            Tie::Key(i) => {
                let key = &schema.foreign_keys[i];
                (key.columns.clone(), key.to_columns.clone())
            }
            Tie::Inside => {
                let parent = schema.tables.iter().find(|t| t.name == self.nodes[link.to].table);
                let key: Vec<String> = parent.iter().flat_map(|t| &t.key).map(|k| k.column.clone()).collect();
                (key.clone(), key)
            }
        }
    }
}

/// Which side a line leaves from depends on where the two tables stand.
fn link(
    nodes: &[Node],
    tables: &[&Table],
    (from, to): (usize, usize),
    (a, b): (Option<&str>, Option<&str>),
    tie: Tie,
) -> Link {
    let height = |i: usize, column: Option<&str>| {
        let (node, table) = (&nodes[i], tables[i]);
        let row = column.and_then(|name| node.rows.iter().position(|r| table.columns[*r].name == name));
        // Without a row it meets the name of the table.
        node.y + row.map_or(HEAD / 2., |r| HEAD + (r as f32 + 0.5) * ROW)
    };
    let (l, r) = (nodes[from].x, nodes[to].x);
    let (ys, ye) = (height(from, a), height(to, b));
    let (start, end, turn) = if l >= r + WIDTH {
        (l, r + WIDTH, r + WIDTH + ACROSS / 2.)
    } else if r >= l + WIDTH {
        (l + WIDTH, r, l + WIDTH + ACROSS / 2.)
    } else {
        // Above each other, or the same table: around the right side.
        let side = l.max(r) + WIDTH;
        (l + WIDTH, r + WIDTH, side + ACROSS / 4.)
    };
    Link {
        from,
        to,
        tie,
        start: (start, ys),
        end: (end, ye),
        turn,
    }
}

/// Gives every node its place, and says how large all of it is.
fn arrange(nodes: &mut [Node], points: &[Vec<usize>]) -> (f32, f32) {
    let mut near = points.to_vec();
    for (from, all) in points.iter().enumerate() {
        all.iter().for_each(|to| near[*to].push(from));
    }
    let steps = steps(points);
    let mut seen = vec![false; nodes.len()];
    let (mut groups, mut alone) = (vec![], vec![]);
    for first in 0..nodes.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        let mut group = vec![first];
        let mut next = 0;
        while let Some(i) = group.get(next).copied() {
            next += 1;
            for n in &near[i] {
                if !std::mem::replace(&mut seen[*n], true) {
                    group.push(*n);
                }
            }
        }
        match group.len() {
            1 => alone.push(first),
            _ => {
                group.sort_unstable();
                groups.push(group);
            }
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
    let mut sizes: Vec<_> = groups.iter().map(|g| place_group(nodes, g, &steps, &near)).collect();
    if !alone.is_empty() {
        sizes.push(place_alone(nodes, &alone));
        groups.push(alone);
    }

    // In rows, from the largest group on.
    let area: f32 = sizes.iter().map(|(w, h)| (w + APART) * (h + APART)).sum();
    let widest = sizes.iter().map(|s| s.0).fold(0., f32::max);
    let limit = (area * SHAPE).sqrt().max(widest);
    let (mut x, mut y, mut row, mut width) = (0_f32, 0_f32, 0_f32, 0_f32);
    for (group, (w, h)) in groups.iter().zip(sizes) {
        if x > 0. && x + w > limit {
            (x, y, row) = (0., y + row + APART, 0.);
        }
        for i in group {
            nodes[*i].x += x;
            nodes[*i].y += y;
        }
        width = width.max(x + w);
        row = row.max(h);
        x += w + APART;
    }
    (width, y + row)
}

/// How many tables one has to pass from the left. A circle is cut where it closes.
fn steps(points: &[Vec<usize>]) -> Vec<usize> {
    let mut out: Vec<Option<usize>> = vec![None; points.len()];
    let mut open = vec![false; points.len()];
    for first in 0..points.len() {
        // Not by calling itself: a chain can be as long as the schema.
        let mut path = vec![(first, 0)];
        while let Some((i, next)) = path.pop() {
            if out[i].is_some() {
                continue;
            }
            open[i] = true;
            match points[i].get(next) {
                Some(to) => {
                    path.push((i, next + 1));
                    if out[*to].is_none() && !open[*to] {
                        path.push((*to, 0));
                    }
                }
                None => {
                    let before = points[i].iter().filter_map(|to| out[*to]).max();
                    out[i] = Some(before.map_or(0, |b| b + 1));
                    open[i] = false;
                }
            }
        }
    }
    out.into_iter().map(Option::unwrap_or_default).collect()
}

/// Tables that hang together, column by column. Each stands near what it is linked to.
fn place_group(nodes: &mut [Node], group: &[usize], steps: &[usize], near: &[Vec<usize>]) -> (f32, f32) {
    let area: f32 = group
        .iter()
        .map(|i| (nodes[*i].height() + DOWN) * (WIDTH + ACROSS))
        .sum();
    let limit = (area / SHAPE).sqrt().max(TALL);
    let last = group.iter().map(|i| steps[*i]).max().unwrap_or(0);
    let mut columns: Vec<Vec<usize>> = vec![vec![]; last + 1];
    group.iter().for_each(|i| columns[steps[*i]].push(*i));

    let mut placed = vec![false; nodes.len()];
    // To the right, back, and to the right again: then both sides had their say.
    for sweep in 0..3 {
        let order: Vec<usize> = match sweep {
            1 => (0..columns.len()).rev().collect(),
            _ => (0..columns.len()).collect(),
        };
        for c in order {
            let wish = |i: usize| {
                let there: Vec<f32> = (near[i].iter())
                    .filter(|n| {
                        placed[**n]
                            && match sweep {
                                1 => steps[**n] > steps[i],
                                _ => steps[**n] < steps[i],
                            }
                    })
                    .map(|n| nodes[*n].middle().1)
                    .collect();
                match there.len() {
                    // Nothing on that side: where it stands already.
                    0 => nodes[i].y + if placed[i] { nodes[i].height() / 2. } else { 0. },
                    n => there.iter().sum::<f32>() / n as f32,
                }
            };
            let mut wishes: Vec<(usize, f32)> = columns[c].iter().map(|i| (*i, wish(*i))).collect();
            wishes.sort_by(|a, b| a.1.total_cmp(&b.1));
            stack(nodes, &wishes, limit);
            columns[c] = wishes.iter().map(|w| w.0).collect();
            columns[c].iter().for_each(|i| placed[*i] = true);
        }
    }

    // A high column was cut into several beside each other: only now is it known how many.
    let mut x = 0.;
    for column in &columns {
        let parts = column.iter().map(|i| nodes[*i].x as usize).max().unwrap_or(0);
        for i in column {
            nodes[*i].x = x + nodes[*i].x * (WIDTH + ACROSS);
        }
        x += (parts + 1) as f32 * (WIDTH + ACROSS);
    }
    let top = group.iter().map(|i| nodes[*i].y).fold(f32::MAX, f32::min);
    group.iter().for_each(|i| nodes[*i].y -= top);
    let bottom = group.iter().map(|i| nodes[*i].y + nodes[*i].height());
    (x - ACROSS, bottom.fold(0., f32::max))
}

/// Below each other, as near to their wishes as they fit. `x` becomes the part of the column.
fn stack(nodes: &mut [Node], wishes: &[(usize, f32)], limit: f32) {
    let mut parts: Vec<Vec<(usize, f32)>> = vec![vec![]];
    let mut high = 0.;
    for wish in wishes {
        let more = nodes[wish.0].height() + DOWN;
        if high > 0. && high + more > limit {
            parts.push(vec![]);
            high = 0.;
        }
        high += more;
        parts.last_mut().expect("there is always one").push(*wish);
    }
    for (part, list) in parts.iter().enumerate() {
        let mut free = f32::MIN;
        let mut off = 0.;
        for (i, wish) in list {
            let node = &mut nodes[*i];
            let top = wish - node.height() / 2.;
            node.x = part as f32;
            node.y = top.max(free);
            off += node.y - top;
            free = node.y + node.height() + DOWN;
        }
        // Pushed down only: half of it back up, so that they stand around their middle.
        let back = off / list.len().max(1) as f32;
        list.iter().for_each(|(i, _)| nodes[*i].y -= back);
    }
}

/// Tables without a link, in a block. The next one goes where the column is shortest.
fn place_alone(nodes: &mut [Node], alone: &[usize]) -> (f32, f32) {
    let across = WIDTH + DOWN;
    let area: f32 = alone.iter().map(|i| (nodes[*i].height() + DOWN) * across).sum();
    let count = ((area * SHAPE).sqrt() / across).round().clamp(1., alone.len() as f32) as usize;
    let mut ends = vec![0_f32; count];
    for i in alone {
        let shortest = (0..count).min_by(|a, b| ends[*a].total_cmp(&ends[*b])).unwrap_or(0);
        nodes[*i].x = shortest as f32 * across;
        nodes[*i].y = ends[shortest];
        ends[shortest] += nodes[*i].height() + DOWN;
    }
    (count as f32 * across - DOWN, ends.into_iter().fold(0., f32::max) - DOWN)
}

#[cfg(test)]
mod tests {
    use super::super::schema::{Column, ForeignKey, KeyPart};
    use super::super::value::Type;
    use super::*;

    fn table(name: &str, parent: Option<&str>, columns: usize) -> Table {
        let column = |i: usize| Column {
            name: if i == 0 { "Id".into() } else { format!("C{i}") },
            kind: Type::Int64,
            written: "INT64".into(),
            nullable: false,
            default: None,
            generated: None,
            options: vec![],
        };
        Table {
            name: name.into(),
            kind: TableKind::Table,
            parent: parent.map(str::to_string),
            on_delete: None,
            row_deletion: None,
            columns: (0..columns).map(column).collect(),
            key: vec![KeyPart {
                column: "Id".into(),
                descending: false,
            }],
            indexes: vec![],
            checks: vec![],
        }
    }

    fn key(from: &str, column: &str, to: &str) -> ForeignKey {
        ForeignKey {
            name: format!("FK_{from}_{to}"),
            from: from.into(),
            columns: vec![column.into()],
            to: to.into(),
            to_columns: vec!["Id".into()],
            on_delete: "NO ACTION".into(),
        }
    }

    fn shop() -> Schema {
        Schema {
            tables: vec![
                table("Customers", None, 4),
                table("Events", None, 3),
                table("Orders", None, 6),
                table("Lines", Some("Orders"), 3),
                table("Serials", Some("Lines"), 3),
                table("Payments", None, 20),
            ],
            foreign_keys: vec![key("Orders", "C1", "Customers"), key("Payments", "C15", "Orders")],
        }
    }

    /// Several hundred tables, of which some have many children.
    fn large(count: usize) -> Schema {
        let name = |i: usize| format!("T{i:04}");
        let mut out = Schema::default();
        for i in 0..count {
            let parent = (i % 3 == 1).then(|| name(i - 1));
            out.tables.push(table(&name(i), parent.as_deref(), 3 + i % 17));
            if i % 5 == 2 {
                out.foreign_keys.push(key(&name(i), "C1", &name(i / 7)));
            }
        }
        out
    }

    fn no_two_overlap(p: &Picture) {
        for (i, a) in p.nodes.iter().enumerate() {
            assert!(a.x >= 0. && a.y >= -0.01, "{}", a.table);
            assert!(a.x + WIDTH <= p.width + 0.1 && a.y + a.height() <= p.height + 0.1);
            for b in &p.nodes[i + 1..] {
                let apart = a.x + WIDTH < b.x || b.x + WIDTH < a.x || a.y + a.height() < b.y || b.y + b.height() < a.y;
                assert!(apart, "{} lies over {}", a.table, b.table);
            }
        }
    }

    #[test]
    fn what_a_table_belongs_to_stands_to_its_left() {
        let p = Picture::of(&shop());
        no_two_overlap(&p);
        let x = |name: &str| p.nodes[p.find(name).unwrap()].x;
        assert!(x("Customers") < x("Orders") && x("Orders") < x("Lines") && x("Lines") < x("Serials"));
        assert_eq!(x("Lines"), x("Payments"));
        assert_eq!(p.links.len(), 4);
        assert_eq!(p.links.iter().filter(|l| l.tie == Tie::Inside).count(), 2);
        for l in &p.links {
            assert!(l.start.0 > l.turn && l.turn > l.end.0, "straight from right to left");
        }
    }

    #[test]
    fn a_line_joins_the_two_columns_that_are_linked() {
        let p = Picture::of(&shop());
        let l = p.links.iter().find(|l| l.tie == Tie::Key(1)).unwrap();
        let (payments, orders) = (&p.nodes[l.from], &p.nodes[l.to]);
        // C15 is far down the list, and shown all the same.
        assert_eq!(payments.rows, [0, 1, 2, 3, 4, 5, 6, 15]);
        assert_eq!(payments.more, 12);
        assert_eq!(l.start, (payments.x, payments.y + HEAD + 7.5 * ROW));
        assert_eq!(l.end, (orders.x + WIDTH, orders.y + HEAD + 0.5 * ROW));
    }

    #[test]
    fn hundreds_of_tables_fit_without_lying_over_each_other() {
        let schema = large(600);
        let begin = std::time::Instant::now();
        let p = Picture::of(&schema);
        assert!(begin.elapsed().as_millis() < 500, "{:?}", begin.elapsed());
        assert_eq!(p.nodes.len(), 600);
        no_two_overlap(&p);
        let shape = p.width / p.height;
        assert!((0.6..4.).contains(&shape), "{} by {}", p.width, p.height);
        assert_eq!(p, Picture::of(&schema), "the same every time");
    }

    #[test]
    fn a_circle_and_a_table_that_points_at_itself_are_drawn() {
        let mut s = shop();
        s.foreign_keys.push(key("Customers", "C1", "Orders"));
        s.foreign_keys.push(key("Customers", "C2", "Customers"));
        s.foreign_keys.push(key("Customers", "C2", "Gone"));
        let p = Picture::of(&s);
        no_two_overlap(&p);
        assert_eq!(p.links.len(), 6, "nothing leads to a table that is not there");
        let own = p.links.iter().find(|l| l.from == l.to).unwrap();
        assert!(own.turn > own.start.0 && own.start.0 == own.end.0);
        assert_eq!(Picture::of(&Schema::default()), Picture::default());
    }

    #[test]
    fn a_point_finds_the_table_or_the_line_under_it() {
        let p = Picture::of(&shop());
        for (i, n) in p.nodes.iter().enumerate() {
            assert_eq!(p.node_at(n.middle()), Some(i));
        }
        for (i, l) in p.links.iter().enumerate() {
            let on = ((l.start.0 + l.turn) / 2., l.start.1 + 3.);
            assert_eq!(p.link_at(on, 6.), Some(i));
            assert_eq!(p.node_at(on), None);
        }
        assert_eq!(p.link_at((-50., -50.), 6.), None);
        let orders = p.find("Orders").unwrap();
        assert_eq!(p.links_of(orders).count(), 3);
        assert_eq!(p.links_of(p.find("Events").unwrap()).count(), 0);
    }

    #[test]
    fn the_arrows_reach_every_table() {
        for schema in [shop(), large(120)] {
            let p = Picture::of(&schema);
            let mut seen = vec![0];
            let mut next = 0;
            while let Some(i) = seen.get(next).copied() {
                next += 1;
                for way in [Way::Left, Way::Right, Way::Up, Way::Down] {
                    if let Some(to) = p.beside(i, way)
                        && !seen.contains(&to)
                    {
                        seen.push(to);
                    }
                }
            }
            assert_eq!(seen.len(), p.nodes.len());
        }
        let p = Picture::of(&shop());
        let orders = p.find("Orders").unwrap();
        assert_eq!(p.beside(orders, Way::Left), p.find("Customers"));
    }

    #[test]
    fn a_line_says_what_it_means_and_what_a_delete_does() {
        let mut schema = shop();
        let picture = Picture::of(&schema);
        let find = |from: &str| {
            let from = picture.find(from).unwrap();
            picture.links.iter().position(|l| l.from == from).unwrap()
        };
        let (inside, key) = (find("Lines"), find("Orders"));
        assert_eq!(
            picture.says(inside, &schema),
            "Rows of Lines are stored inside their row of Orders. That row can't be deleted while it has any."
        );
        assert_eq!(
            picture.says(key, &schema),
            "C1 of Orders must exist as Id of Customers."
        );
        assert_eq!(picture.joins(key, &schema), (vec!["C1".into()], vec!["Id".into()]));
        assert_eq!(picture.joins(inside, &schema), (vec!["Id".into()], vec!["Id".into()]));
        schema.tables[3].on_delete = Some("CASCADE".into());
        schema.foreign_keys[0].on_delete = "CASCADE".into();
        assert!(
            picture
                .says(inside, &schema)
                .ends_with("Deleting that row deletes them too.")
        );
        assert!(
            picture
                .says(key, &schema)
                .ends_with("Deleting a row of Customers deletes the rows that point at it.")
        );
        assert_eq!(
            picture.words(picture.find("Lines").unwrap(), &schema),
            "Lines, 3 columns, stored inside Orders, 2 links"
        );
    }
}
