//! A drawing beside a lesson: things, frames and tables on a board of equal cells, joined by lines
//! that are painted behind them.

use crate::ui::roles::{roles, stand_back};
use crate::ui::tokens::{TextStyle as _, height, space, width};
use cloud_core::learn::{COLUMNS, Drawing, Kind, Line, Place, Thing};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Hsla, PathBuilder, Pixels, Point, Rems, Role, SharedString, TestSupportExt as _, Window,
    canvas, div, point, px,
};

fn across(cells: u32) -> Rems {
    Rems(width::CELL.0 * cells as f32)
}

fn down(rows: u32) -> Rems {
    Rems(height::CELL.0 * rows as f32)
}

/// A drawing and the line under it. `shows` is what it shows, in words, for those who do not see
/// it. Until `revealed`, what would answer the part's question is a question mark.
pub fn diagram(id: SharedString, drawing: &'static Drawing, shows: &str, revealed: bool, cx: &App) -> AnyElement {
    let hidden = |t: &Thing| t.marks.kept_back && !revealed;
    let board = div()
        .relative()
        .flex_none()
        .w(across(COLUMNS))
        .h(down(drawing.rows()))
        .child(lines(drawing, cx))
        .children(drawing.things.iter().map(|t| thing(t, hidden(t), &id, cx)))
        .children(
            drawing
                .lines
                .iter()
                .filter(|l| !l.words.is_empty())
                .map(|l| words(drawing, l, cx)),
        );
    v_flex()
        .id(id)
        .test_support()
        .role(Role::Image)
        .aria_label(format!("{shows} {}", drawing.caption))
        .w_full()
        .flex_none()
        .items_center()
        .p(space::LG)
        .gap(space::SM)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius_lg)
        .child(board)
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .text_center()
                .child(drawing.caption.as_str()),
        )
        .into_any_element()
}

/// A part of the board, placed by its cells.
fn placed(at: Place) -> gpui_kit::Div {
    div()
        .absolute()
        .left(across(at.column))
        .top(down(at.row))
        .w(across(at.wide))
        .h(down(at.high))
}

fn thing(thing: &'static Thing, hidden: bool, drawing: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let marks = thing.marks;
    let edge = match marks.lit {
        true => roles(cx).accent,
        false => theme.border,
    };
    let shape = v_flex()
        .size_full()
        .border_1()
        .border_color(edge)
        .rounded(theme.radius)
        .when(marks.faded, |d| d.opacity(0.45));
    let inner = match &thing.kind {
        Kind::Node { icon, name } => {
            let icon = icon.as_deref().and_then(icon_of).filter(|_| !hidden);
            let tint = if marks.lit {
                roles(cx).accent
            } else {
                theme.muted_foreground
            };
            shape
                .items_center()
                .justify_center()
                .overflow_hidden()
                .bg(if marks.lit {
                    roles(cx).accent_soft
                } else {
                    roles(cx).card
                })
                .when(hidden, |d| d.border_dashed())
                .children(icon.map(|i| Icon::new(i).text_color(tint)))
                .child(div().w_full().text_small().text_center().child(match hidden {
                    true => "?",
                    false => name.as_str(),
                }))
        }
        Kind::Frame { name } => shape
            .rounded(theme.radius_lg)
            .when(marks.lit, |d| d.bg(roles(cx).accent_soft))
            .child(
                div()
                    .h(height::CELL)
                    .px(space::SM)
                    .flex()
                    .items_center()
                    .text_small()
                    .text_color(if marks.lit {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .child(name.as_str()),
            ),
        Kind::Table { rows } => shape
            .overflow_hidden()
            .bg(roles(cx).card)
            .children(rows.iter().enumerate().map(|(r, row)| {
                h_flex()
                    .flex_1()
                    .when(r > 0, |d| d.border_t_1().border_color(theme.border))
                    .children(row.iter().map(|(text, lit)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .px(space::SM)
                            .text_small()
                            .when(r == 0, |d| d.text_color(theme.muted_foreground))
                            .when(*lit, |d| d.bg(roles(cx).accent_soft))
                            .child(text.as_str())
                    }))
            })),
    };
    // A frame fills its cells. A thing leaves room for the lines that reach it.
    let gap = match thing.kind {
        Kind::Frame { .. } => (space::XXS, space::XXS),
        _ => (space::SM, space::XXS),
    };
    let cell = placed(thing.place).px(gap.0).py(gap.1).child(inner);
    match hidden {
        true => cell
            .id(crate::ui::id(format!("{drawing}-kept-back")))
            .test_support()
            .role(Role::Status)
            .aria_label("Not shown until you have answered")
            .into_any_element(),
        false => cell.into_any_element(),
    }
}

/// The words of a line, over its middle.
fn words(drawing: &'static Drawing, line: &'static Line, cx: &App) -> AnyElement {
    let middle = |p: Place| (p.column as f32 + p.wide as f32 / 2., p.row as f32 + p.high as f32 / 2.);
    let (from, to) = (
        middle(drawing.things[line.from].place),
        middle(drawing.things[line.to].place),
    );
    let (x, y) = ((from.0 + to.0) / 2., (from.1 + to.1) / 2.);
    div()
        .absolute()
        .left(Rems(width::CELL.0 * (x - 1.)))
        .top(Rems(height::CELL.0 * (y - 0.5)))
        .w(across(2))
        .h(height::CELL)
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .px(space::XS)
                .rounded(cx.theme().radius)
                .bg(cx.theme().background)
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(line.words.as_str()),
        )
        .into_any_element()
}

fn icon_of(name: &str) -> Option<IconName> {
    Some(match name {
        "archive" => IconName::Archive,
        "ban" => IconName::Ban,
        "blocks" => IconName::Blocks,
        "bot" => IconName::Bot,
        "braces" => IconName::Braces,
        "building-2" => IconName::Building2,
        "calendar" => IconName::Calendar,
        "chart-column" => IconName::ChartColumn,
        "check" => IconName::Check,
        "clock" => IconName::Clock,
        "cog" => IconName::Cog,
        "credit-card" => IconName::CreditCard,
        "database" => IconName::Database,
        "eye" => IconName::Eye,
        "file" => IconName::File,
        "file-code" => IconName::FileCode,
        "file-text" => IconName::FileText,
        "folder" => IconName::Folder,
        "gauge" => IconName::Gauge,
        "globe" => IconName::Globe,
        "image" => IconName::Image,
        "inbox" => IconName::Inbox,
        "info" => IconName::Info,
        "key-round" => IconName::KeyRound,
        "link" => IconName::Link,
        "list" => IconName::List,
        "list-filter" => IconName::ListFilter,
        "lock" => IconName::Lock,
        "lock-open" => IconName::LockOpen,
        "monitor" => IconName::Monitor,
        "package" => IconName::Package,
        "pause" => IconName::Pause,
        "pencil" => IconName::Pencil,
        "refresh-cw" => IconName::RefreshCw,
        "save" => IconName::Save,
        "search" => IconName::Search,
        "server" => IconName::Server,
        "shield-check" => IconName::ShieldCheck,
        "table-2" => IconName::Table2,
        "trash" => IconName::Trash,
        "triangle-alert" => IconName::TriangleAlert,
        "undo-2" => IconName::Undo2,
        "user" => IconName::User,
        "users" => IconName::Users,
        "workflow" => IconName::Workflow,
        "x" => IconName::X,
        _ => return None,
    })
}

/// Every icon that a drawing names can be drawn.
pub fn draws(icon: &str) -> bool {
    icon_of(icon).is_some()
}

fn lines(drawing: &'static Drawing, cx: &App) -> impl IntoElement + use<> {
    let (accent, quiet) = (roles(cx).accent, roles(cx).quiet);
    let cut = cx.theme().danger;
    let rows = drawing.rows();
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for line in &drawing.lines {
                let colour = match () {
                    _ if line.marks.lit => accent,
                    _ if line.marks.faded => stand_back(quiet),
                    _ => quiet,
                };
                Pen { bounds, rows, window }.line(drawing, line, colour, cut);
            }
        },
    )
    .absolute()
    .size_full()
}

struct Pen<'a> {
    bounds: Bounds<Pixels>,
    rows: u32,
    window: &'a mut Window,
}

impl Pen<'_> {
    /// The middle of a place, and half its width and height as it is drawn.
    fn shape(&self, p: Place) -> (Point<f32>, f32, f32) {
        let wide = f32::from(self.bounds.size.width) / COLUMNS as f32;
        let high = f32::from(self.bounds.size.height) / self.rows as f32;
        let (w, h) = (p.wide as f32 * wide, p.high as f32 * high);
        let middle = point(p.column as f32 * wide + w / 2., p.row as f32 * high + h / 2.);
        let inset = f32::from(space::SM.to_pixels(self.window.rem_size()));
        (middle, w / 2. - inset, h / 2. - inset / 4.)
    }

    fn stroke(&mut self, points: &[Point<f32>], colour: Hsla, dashed: bool) {
        let at = |p: &Point<f32>| self.bounds.origin + point(px(p.x), px(p.y));
        let mut path = PathBuilder::stroke(px(1.5));
        if dashed {
            path = path.dash_array(&[px(3.), px(4.)]);
        }
        for pair in points.chunks(2) {
            if let [from, to] = pair {
                path.move_to(at(from));
                path.line_to(at(to));
            }
        }
        if let Ok(path) = path.build() {
            self.window.paint_path(path, colour);
        }
    }

    /// From the edge of one thing to the edge of the other.
    fn line(&mut self, drawing: &Drawing, line: &Line, colour: Hsla, cut: Hsla) {
        let (a, aw, ah) = self.shape(drawing.things[line.from].place);
        let (b, bw, bh) = self.shape(drawing.things[line.to].place);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let long = (dx * dx + dy * dy).sqrt();
        if long == 0. {
            return;
        }
        // How far along the way each edge is left.
        let leaves = |w: f32, h: f32| (w / dx.abs()).min(h / dy.abs());
        let on = |t: f32| point(a.x + dx * t, a.y + dy * t);
        let (from, to) = (on(leaves(aw, ah)), on(1. - leaves(bw, bh)));
        self.stroke(&[from, to], colour, line.marks.dashed);
        let (ux, uy) = (dx / long, dy / long);
        let head = |tip: Point<f32>, way: f32| {
            let back = point(tip.x - way * ux * 6., tip.y - way * uy * 6.);
            [
                point(back.x - uy * 4., back.y + ux * 4.),
                tip,
                point(back.x + uy * 4., back.y - ux * 4.),
                tip,
            ]
        };
        if line.marks.arrow || line.marks.both {
            self.stroke(&head(to, 1.), colour, false);
        }
        if line.marks.both {
            self.stroke(&head(from, -1.), colour, false);
        }
        if line.marks.cut {
            let m = point((from.x + to.x) / 2., (from.y + to.y) / 2.);
            let p = |x: f32, y: f32| point(m.x + x, m.y + y);
            self.stroke(&[p(-5., -5.), p(5., 5.), p(-5., 5.), p(5., -5.)], cut, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use cloud_core::learn::{Kind, drawings, lessons};

    #[test]
    fn every_icon_that_a_drawing_names_can_be_drawn() {
        for lesson in lessons() {
            for thing in drawings(&lesson.id).iter().flat_map(|d| &d.things) {
                if let Kind::Node { icon: Some(icon), .. } = &thing.kind {
                    assert!(super::draws(icon), "{}: no icon “{icon}”", lesson.id);
                }
            }
        }
    }
}
