//! Draws the picture of a schema: lines first, then the boxes that are in sight.

use crate::ui;
use crate::ui::roles::{roles, stand_back};
use crate::ui::tokens::STRONG;
use cloud_core::spanner::picture::{HEAD, Link, Node, Picture, ROW, Tie, WIDTH};
use cloud_core::spanner::schema::{Schema, Table};
use cloud_core::spanner::sight::{NAMES_ONLY, Sight};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, BorderStyle, Bounds, Font, Hsla, PathBuilder, Pixels, Point, ShapedLine, SharedString, Styled, TextAlign,
    TextRun, TransformationMatrix, TruncateFrom, Window, fill, outline, point, px, quad, size,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

/// At full size.
const NAME: f32 = 14.;
const SMALL: f32 = 12.;
const PAD: f32 = 12.;
const ICON: f32 = 14.;
/// A name is never smaller than this, however far away the picture is.
const LEAST_NAME: f32 = 11.;
/// A box narrower than this has no room for a name.
const LEAST_BOX: f32 = 44.;
/// The type gets no more of its line than this.
const TYPE: f32 = 0.45;

/// What is lit, when something is chosen.
#[derive(Default)]
pub struct Lit {
    pub links: HashSet<usize>,
    pub nodes: HashSet<usize>,
    /// The box with the strong border.
    pub node: Option<usize>,
    /// A table and the name of its column.
    pub rows: HashSet<(usize, String)>,
}

impl Lit {
    pub fn of(picture: &Picture, schema: &Schema, node: Option<usize>, links: impl IntoIterator<Item = usize>) -> Self {
        let mut out = Self {
            node,
            ..Self::default()
        };
        out.nodes.extend(node);
        for i in links {
            let link = &picture.links[i];
            let (from, to) = picture.joins(i, schema);
            out.links.insert(i);
            out.nodes.extend([link.from, link.to]);
            out.rows.extend(from.into_iter().map(|c| (link.from, c)));
            out.rows.extend(to.into_iter().map(|c| (link.to, c)));
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// The texts of a box, cut to its width once.
struct Texts {
    name: SharedString,
    rows: Vec<(SharedString, SharedString)>,
}

/// Everything that stays the same while one moves around.
pub struct Drawing {
    pub picture: Picture,
    pub schema: Arc<Schema>,
    /// Where the table of each box stands in the schema.
    tables: Vec<usize>,
    texts: RefCell<Vec<Option<Rc<Texts>>>>,
    /// The id of each box, and its words for a screen reader.
    pub words: Vec<(SharedString, SharedString)>,
}

impl Drawing {
    pub fn of(schema: Arc<Schema>) -> Self {
        let picture = Picture::of(&schema);
        let place = |n: &Node| schema.tables.iter().position(|t| t.name == n.table);
        let tables: Vec<usize> = picture.nodes.iter().filter_map(place).collect();
        Self {
            texts: RefCell::new(picture.nodes.iter().map(|_| None).collect()),
            words: (0..picture.nodes.len())
                .map(|i| {
                    let id = ui::id(format!("node-{}", picture.nodes[i].table));
                    (id, picture.words(i, &schema).into())
                })
                .collect(),
            tables,
            picture,
            schema,
        }
    }

    fn table(&self, node: usize) -> &Table {
        &self.schema.tables[self.tables[node]]
    }

    fn texts(&self, node: usize, pen: &Pen, window: &Window) -> Rc<Texts> {
        if let Some(t) = &self.texts.borrow()[node] {
            return t.clone();
        }
        let table = self.table(node);
        let room = WIDTH - 2. * PAD - ICON - PAD / 2.;
        let rows = self.picture.nodes[node].rows.iter().map(|&i| {
            let column = &table.columns[i];
            let kind = pen.cut(&column.written, SMALL, false, room * TYPE, window);
            let wide: f32 = pen.shape(kind.clone(), SMALL, false, pen.quiet, window).width().into();
            (pen.cut(&column.name, NAME, false, room - wide - PAD, window), kind)
        });
        let texts = Rc::new(Texts {
            name: pen.cut(&table.name, NAME, true, room, window),
            rows: rows.collect(),
        });
        self.texts.borrow_mut()[node] = Some(texts.clone());
        texts
    }
}

/// Where the picture stands in the window.
#[derive(Clone, Copy)]
pub struct Place {
    pub origin: Point<Pixels>,
    pub sight: Sight,
    /// The pixels of one unit at full size, which follow the size of the text.
    pub unit: f32,
}

impl Place {
    pub fn scale(&self) -> f32 {
        self.sight.zoom * self.unit
    }

    fn put(&self, (x, y): (f32, f32)) -> Point<Pixels> {
        let s = self.scale();
        self.origin + point(px((x - self.sight.at.0) * s), px((y - self.sight.at.1) * s))
    }

    pub fn frame(&self, node: &Node) -> Bounds<Pixels> {
        let s = self.scale();
        Bounds::new(self.put((node.x, node.y)), size(px(WIDTH * s), px(node.height() * s)))
    }

    pub fn shows(&self, node: &Node) -> bool {
        self.sight
            .touches((node.x, node.y), (node.x + WIDTH, node.y + node.height()))
    }
}

struct Pen {
    font: Font,
    text: Hsla,
    quiet: Hsla,
}

impl Pen {
    fn new(cx: &App) -> Self {
        Self {
            font: gpui_kit::font(cx.theme().font_family.clone()),
            text: cx.theme().foreground,
            quiet: roles(cx).quiet,
        }
    }

    fn run(&self, len: usize, strong: bool, color: Hsla) -> TextRun {
        let mut font = self.font.clone();
        if strong {
            font.weight = STRONG;
        }
        TextRun {
            len,
            font,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    fn shape(&self, text: SharedString, size: f32, strong: bool, color: Hsla, window: &Window) -> ShapedLine {
        let run = self.run(text.len(), strong, color);
        window.text_system().shape_line(text, px(size), &[run], None)
    }

    fn cut(&self, text: &str, size: f32, strong: bool, room: f32, window: &Window) -> SharedString {
        let text = SharedString::from(text.replace('\n', " "));
        let run = self.run(text.len(), strong, self.text);
        let mut wrapper = window.text_system().line_wrapper(run.font.clone(), px(size));
        wrapper.truncate_line(text, px(room), "…", &[run], TruncateFrom::End).0
    }
}

/// In steps, so that no letter is drawn anew for every hair of a zoom.
fn stepped(size: f32) -> f32 {
    (size * 2.).floor() / 2.
}

pub fn draw(d: &Drawing, place: Place, lit: &Lit, over: Option<usize>, window: &mut Window, cx: &mut App) {
    let pen = Pen::new(cx);
    // What is lit lies above the other lines.
    let is_lit = |i: usize| lit.links.contains(&i) || over == Some(i);
    for above in [false, true] {
        for (i, link) in d.picture.links.iter().enumerate() {
            let (from, to) = link.around();
            if is_lit(i) == above && place.sight.touches(from, to) {
                line(link, place, is_lit(i), !lit.is_empty() && !above, window, cx);
            }
        }
    }
    for (i, node) in d.picture.nodes.iter().enumerate() {
        if place.shows(node) {
            // A layer of its own: else the text of one box could lie above the next one.
            window.paint_layer(|window| boxed(d, i, &pen, place, lit, window, cx));
        }
    }
}

fn line(link: &Link, place: Place, lit: bool, pale: bool, window: &mut Window, cx: &App) {
    let s = place.scale();
    let colour = match (lit, pale) {
        (true, _) => roles(cx).accent,
        (_, true) => cx.theme().border,
        _ => roles(cx).quiet,
    };
    let inside = link.tie == Tie::Inside;
    // From far away there are many, so they are thinner, but not what is lit.
    let far = if lit {
        1.
    } else {
        (s / place.unit / NAMES_ONLY).clamp(0.5, 1.)
    };
    let wide = place.unit * far * if inside || lit { 2. } else { 1.25 };
    let (a, b) = (place.put(link.start), place.put(link.end));
    let turn = place.put((link.turn, link.start.1)).x;
    // The line ends where its arrow begins.
    let way = if link.end.0 >= link.turn { 1. } else { -1. };
    let head = (s * 9.).max(place.unit * 5.);
    let neck = point(b.x - px(head * way), b.y);
    let mut path = PathBuilder::stroke(px(wide));
    if !inside {
        path = path.dash_array(&[px(place.unit * 5.), px(place.unit * 4.)]);
    }
    path.move_to(a);
    path.line_to(point(turn, a.y));
    path.line_to(point(turn, b.y));
    path.line_to(neck);
    let mut arrow = PathBuilder::fill();
    arrow.move_to(b);
    arrow.line_to(neck + point(px(0.), px(head / 2.)));
    arrow.line_to(neck - point(px(0.), px(head / 2.)));
    arrow.close();
    for path in [path.build(), arrow.build()].into_iter().flatten() {
        window.paint_path(path, colour);
    }
}

fn boxed(d: &Drawing, i: usize, pen: &Pen, place: Place, lit: &Lit, window: &mut Window, cx: &mut App) {
    let (node, s, unit) = (&d.picture.nodes[i], place.scale(), place.unit);
    let frame = place.frame(node);
    let pale = !lit.is_empty() && !lit.nodes.contains(&i);
    let faded = |c: Hsla| if pale { stand_back(c) } else { c };
    let theme = cx.theme();
    let (border, wide) = match (lit.node == Some(i), lit.nodes.contains(&i)) {
        (true, _) => (roles(cx).accent, 2.),
        (_, true) => (roles(cx).accent, 1.),
        _ => (theme.border, 1.),
    };
    let (ground, muted, accent, soft) = (roles(cx).card, theme.muted, roles(cx).accent, roles(cx).accent_soft);
    let round = px(s * 6.);
    let near = place.sight.zoom >= NAMES_ONLY;
    let whole = quad(frame, round, ground, px(unit * wide), border, BorderStyle::Solid);
    window.paint_quad(whole);
    if !near {
        window.paint_quad(quad(frame, round, muted, px(unit * wide), border, BorderStyle::Solid));
        if frame.size.width >= px(LEAST_BOX * unit) {
            let letters = stepped((NAME * s).max(LEAST_NAME * unit));
            let room = f32::from(frame.size.width) - unit * 8.;
            let colour = faded(pen.text);
            let text = pen.cut(&d.table(i).name, letters, true, room, window);
            let text = pen.shape(text, letters, true, colour, window);
            let at = point(frame.center().x - text.width() / 2., frame.origin.y);
            text.paint(at, frame.size.height, TextAlign::Left, None, window, cx)
                .ok();
        }
        return;
    }
    let texts = d.texts(i, pen, window);
    let inner = px(unit * wide);
    let head = Bounds::new(frame.origin, size(frame.size.width, px(HEAD * s)));
    let head = head.inset(inner);
    let corners = gpui_kit::Corners {
        top_left: round,
        top_right: round,
        ..Default::default()
    };
    window.paint_quad(fill(head, muted).corner_radii(corners));
    let (name, small) = (stepped(NAME * s), stepped(SMALL * s));
    let left = frame.origin.x + px(PAD * s);
    let after_icon = left + px((ICON + PAD / 2.) * s);
    let right = frame.origin.x + frame.size.width - px(PAD * s);
    let icon = |icon: IconName, top: Pixels, tall: f32, colour: Hsla, window: &mut Window, cx: &App| {
        let at = point(left, top + px((tall - ICON) / 2. * s));
        let bounds = Bounds::new(at, size(px(ICON * s), px(ICON * s)));
        window
            .paint_svg(bounds, icon.path(), None, TransformationMatrix::default(), colour, cx)
            .ok();
    };
    icon(IconName::Table2, frame.origin.y, HEAD, faded(pen.quiet), window, cx);
    pen.shape(texts.name.clone(), name, true, faded(pen.text), window)
        .paint(
            point(after_icon, frame.origin.y),
            px(HEAD * s),
            TextAlign::Left,
            None,
            window,
            cx,
        )
        .ok();
    let table = d.table(i);
    for (n, (&column, (text, kind))) in node.rows.iter().zip(&texts.rows).enumerate() {
        let top = frame.origin.y + px((HEAD + n as f32 * ROW) * s);
        let column = &table.columns[column].name;
        if lit.rows.contains(&(i, column.clone())) {
            let row = Bounds::new(
                point(frame.origin.x + inner, top),
                size(frame.size.width - inner * 2., px(ROW * s) - inner),
            );
            window.paint_quad(fill(row, soft));
        }
        if table.is_key(column) {
            icon(IconName::KeyRound, top, ROW, faded(accent), window, cx);
        }
        let high = px(ROW * s);
        pen.shape(text.clone(), name, false, faded(pen.text), window)
            .paint(point(after_icon, top), high, TextAlign::Left, None, window, cx)
            .ok();
        let kind = pen.shape(kind.clone(), small, false, faded(pen.quiet), window);
        kind.paint(
            point(right - kind.width(), top),
            high,
            TextAlign::Left,
            None,
            window,
            cx,
        )
        .ok();
    }
    if node.more > 0 {
        let top = frame.origin.y + px((HEAD + node.rows.len() as f32 * ROW) * s);
        pen.shape(
            format!("{} more", node.more).into(),
            small,
            false,
            faded(pen.quiet),
            window,
        )
        .paint(point(after_icon, top), px(ROW * s), TextAlign::Left, None, window, cx)
        .ok();
    }
}

/// The whole picture, very small, and what part of it is in sight.
pub fn draw_map(d: &Drawing, sight: Sight, bounds: Bounds<Pixels>, lit: &Lit, window: &mut Window, cx: &App) {
    let (from, s) = map_place(&d.picture, bounds);
    let at = |x: f32, y: f32| from + point(px(x * s), px(y * s));
    let (quiet, accent) = (stand_back(roles(cx).quiet), roles(cx).accent);
    let (w, h) = sight.seen();
    let seen = Bounds::new(at(sight.at.0, sight.at.1), size(px(w * s), px(h * s))).intersect(&bounds);
    window.paint_quad(fill(seen, roles(cx).accent_soft));
    for (i, n) in d.picture.nodes.iter().enumerate() {
        let colour = if lit.nodes.contains(&i) { accent } else { quiet };
        let one = Bounds::new(at(n.x, n.y), size(px(WIDTH * s), px(n.height() * s)));
        window.paint_quad(fill(one, colour));
    }
    window.paint_quad(outline(seen, accent, BorderStyle::Solid));
}

/// Where the picture begins on the map, and its size there. It stands in the middle.
pub fn map_place(picture: &Picture, bounds: Bounds<Pixels>) -> (Point<Pixels>, f32) {
    let (w, h): (f32, f32) = (bounds.size.width.into(), bounds.size.height.into());
    let s = (w / picture.width.max(1.)).min(h / picture.height.max(1.));
    let half = point(px(picture.width * s / 2.), px(picture.height * s / 2.));
    (bounds.center() - half, s)
}

/// A piece of a line, for the words that explain the two kinds.
pub fn sample(tie: Tie) -> impl gpui_kit::IntoElement {
    use crate::ui::tokens::space;
    gpui_kit::canvas(
        |_, _, _| (),
        move |b, (), window, cx| {
            let unit = f32::from(window.rem_size()) / 16.;
            let mut path = PathBuilder::stroke(px(unit * if tie == Tie::Inside { 2. } else { 1.25 }));
            if tie != Tie::Inside {
                path = path.dash_array(&[px(unit * 5.), px(unit * 4.)]);
            }
            let y = b.center().y;
            path.move_to(point(b.left(), y));
            path.line_to(point(b.right(), y));
            if let Ok(path) = path.build() {
                window.paint_path(path, roles(cx).quiet);
            }
        },
    )
    .flex_none()
    .w(space::XL)
    .h(space::SM)
}
