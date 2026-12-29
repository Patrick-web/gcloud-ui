//! The schema of a database as a picture: its tables, and the lines between them. Only to look at.

use super::actions::{AddFilter, FullSize, LookFurther, NextTable, ShowAll, Stop, ZoomIn, ZoomOut};
use super::picture_draw::{self as draw, Drawing, Lit, Place};
use super::picture_find::TableFinder;
use crate::ui;
use crate::ui::actions::OpenCursor;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::icon_button;
use crate::ui::details::{Head, group};
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use cloud_core::format::plural;
use cloud_core::spanner::picture::{Picture, Tie, Way};
use cloud_core::spanner::schema::Schema;
use cloud_core::spanner::sight::Sight;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, PinchEvent, Pixels, Point, Role, ScrollEvent, SharedString, TestSupportExt as _,
    Window, canvas, div, relative,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// One press of + or −.
const STEP: f32 = 1.25;
/// One press of Shift and an arrow, as a part of what is in sight.
const FURTHER: f32 = 0.2;
/// A hand that moved less than this has clicked.
const STILL: f32 = 3.;
/// How near to a line the pointer has to be.
const REACH: f32 = 6.;
/// So many pixels of the wheel make the picture about 2.7 times as large.
const WHEEL: f32 = 240.;

/// With less room than this the map would hide too much of the picture.
const MAP_FROM: (f32, f32) = (520., 330.);

pub enum PictureEvent {
    /// The table by this name should open.
    Open(String),
}

/// Kept by name: places change when the schema does.
#[derive(Debug, Clone, PartialEq)]
enum Choice {
    Table(String),
    /// The table where the line starts, and its foreign key. Without one it is stored inside another table.
    Link(String, Option<String>),
}

/// A choice in the picture of this moment.
#[derive(Clone, Copy)]
enum Chosen {
    Node(usize),
    Link(usize),
}

pub struct PictureView {
    drawing: Option<Rc<Drawing>>,
    sight: Sight,
    /// Whether the picture had room once, and was put in its first place.
    started: bool,
    choice: Option<Choice>,
    /// The panel is about to take room: what was chosen must not go behind it.
    follow: bool,
    /// The line under the pointer.
    over: Option<usize>,
    /// Where the hand was last, and how far it has gone.
    drag: Option<(Point<Pixels>, f32)>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    map: Rc<Cell<Bounds<Pixels>>>,
    unit: f32,
    focus: FocusHandle,
}

impl EventEmitter<PictureEvent> for PictureView {}

impl PictureView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            drawing: None,
            sight: Sight::default(),
            started: false,
            choice: None,
            follow: false,
            over: None,
            drag: None,
            bounds: Rc::default(),
            map: Rc::default(),
            unit: 1.,
            focus: cx.focus_handle(),
        }
    }

    /// A newer schema keeps the place, the size, and the choice if that is still there.
    pub fn set(&mut self, schema: Arc<Schema>, cx: &mut Context<Self>) {
        if self.drawing.as_ref().is_some_and(|d| Arc::ptr_eq(&d.schema, &schema)) {
            return;
        }
        self.drawing = Some(Rc::new(Drawing::of(schema)));
        self.over = None;
        if self.chosen().is_none() {
            self.choice = None;
        }
        cx.notify();
    }

    pub fn is_empty(&self) -> bool {
        self.drawing.as_ref().is_none_or(|d| d.picture.nodes.is_empty())
    }

    fn chosen(&self) -> Option<Chosen> {
        let d = self.drawing.as_ref()?;
        match self.choice.as_ref()? {
            Choice::Table(name) => d.picture.find(name).map(Chosen::Node),
            Choice::Link(from, key) => {
                let from = d.picture.find(from)?;
                let same = |tie: &Tie| match *tie {
                    Tie::Inside => key.is_none(),
                    Tie::Key(i) => key.as_ref() == Some(&d.schema.foreign_keys[i].name),
                };
                let at = d.picture.links.iter().position(|l| l.from == from && same(&l.tie));
                at.map(Chosen::Link)
            }
        }
    }

    fn choose(&mut self, choice: Option<Choice>, cx: &mut Context<Self>) {
        self.follow = self.choice.is_none() && choice.is_some();
        self.choice = choice;
        cx.notify();
    }

    /// Chooses a table and brings it into sight.
    fn go(&mut self, table: String, cx: &mut Context<Self>) {
        let Some(d) = self.drawing.clone() else { return };
        if let Some(node) = d.picture.find(&table) {
            self.sight.show(&d.picture.nodes[node]);
            self.choose(Some(Choice::Table(table)), cx);
        }
    }

    fn choose_link(&mut self, link: usize, cx: &mut Context<Self>) {
        let Some(d) = self.drawing.clone() else { return };
        let link = &d.picture.links[link];
        let key = match link.tie {
            Tie::Inside => None,
            Tie::Key(i) => Some(d.schema.foreign_keys[i].name.clone()),
        };
        let from = d.picture.nodes[link.from].table.clone();
        self.choose(Some(Choice::Link(from, key)), cx);
    }

    fn next(&mut self, way: Way, cx: &mut Context<Self>) {
        let Some(d) = self.drawing.clone() else { return };
        let from = match self.chosen() {
            Some(Chosen::Node(n)) => n,
            Some(Chosen::Link(l)) => d.picture.links[l].from,
            None => {
                let place = self.place();
                let first = d.picture.nodes.iter().find(|n| place.shows(n));
                if let Some(first) = first.or(d.picture.nodes.first()) {
                    self.go(first.table.clone(), cx);
                }
                return;
            }
        };
        if let Some(next) = d.picture.beside(from, way) {
            self.go(d.picture.nodes[next].table.clone(), cx);
        }
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        if let Some(Choice::Table(t)) = &self.choice {
            cx.emit(PictureEvent::Open(t.clone()));
        }
    }

    fn look(&mut self, change: impl FnOnce(&mut Sight, &Picture), cx: &mut Context<Self>) {
        if let Some(d) = &self.drawing {
            change(&mut self.sight, &d.picture);
            cx.notify();
        }
    }

    fn zoom(&mut self, by: f32, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if let Some(at) = at.map(|p| self.in_room(p)) {
            return self.look(|s, p| s.zoom_to(s.zoom * by, at, p), cx);
        }
        let room = self.sight.room;
        let chosen = match self.chosen() {
            Some(Chosen::Node(n)) => Some(n),
            _ => None,
        };
        self.look(
            |s, p| {
                // Without a pointer the chosen table is what one looks at.
                let node = chosen.map(|n| &p.nodes[n]).filter(|n| s.contains(n));
                s.zoom_to(s.zoom * by, (room.0 / 2., room.1 / 2.), p);
                if let Some(node) = node {
                    s.show(node);
                }
            },
            cx,
        );
    }

    fn full_size(&mut self, cx: &mut Context<Self>) {
        let zoom = self.sight.zoom;
        self.zoom(1. / zoom, None, cx);
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.drawing else { return };
        let view = cx.entity().downgrade();
        let done = move |table: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                if let Some(d) = this.drawing.clone()
                    && let Some(node) = d.picture.find(&table)
                {
                    this.sight.read(&d.picture.nodes[node]);
                }
                this.go(table, cx);
                this.focus.focus(window, cx);
            })
            .ok();
        };
        TableFinder::open(d.schema.clone(), done, window, cx);
    }

    fn place(&self) -> Place {
        Place {
            origin: self.bounds.get().origin,
            sight: self.sight,
            unit: self.unit,
        }
    }

    fn in_room(&self, at: Point<Pixels>) -> (f32, f32) {
        let from = at - self.bounds.get().origin;
        (f32::from(from.x) / self.unit, f32::from(from.y) / self.unit)
    }

    /// The line at this place of the window. A table lies above every line.
    fn line_at(&self, at: Point<Pixels>) -> Option<usize> {
        let d = self.drawing.as_ref()?;
        let at = self.sight.under(self.in_room(at));
        match d.picture.node_at(at) {
            Some(_) => None,
            None => d.picture.link_at(at, REACH / self.sight.zoom),
        }
    }

    fn moved(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if e.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
        }
        if let Some((last, gone)) = self.drag {
            let by = e.position - last;
            let (x, y) = (f32::from(by.x), f32::from(by.y));
            self.drag = Some((e.position, gone + x.abs() + y.abs()));
            let unit = self.unit;
            self.look(|s, p| s.pan((x / unit, y / unit), p), cx);
            return;
        }
        let over = self.line_at(e.position);
        if over != self.over {
            self.over = over;
            cx.notify();
        }
    }

    /// Whether the hand has moved the picture instead of clicking.
    fn dragged(&self) -> bool {
        self.drag.is_some_and(|(_, gone)| gone > STILL)
    }

    fn released(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (dragged, held) = (self.dragged(), self.drag.take().is_some());
        cx.notify();
        let Some(d) = self.drawing.clone() else { return };
        // A click on a table is heard by the table.
        let on_table = d.picture.node_at(self.sight.under(self.in_room(at))).is_some();
        if dragged || !held || on_table {
            return;
        }
        match self.line_at(at) {
            Some(link) => self.choose_link(link, cx),
            None => self.choose(None, cx),
        }
    }

    fn wheel(&mut self, e: &ScrollEvent, window: &Window, cx: &mut Context<Self>) {
        let by = e.delta.pixel_delta(window.line_height());
        let (x, y) = (f32::from(by.x), f32::from(by.y));
        if e.modifiers.platform || e.modifiers.control {
            self.zoom((y / WHEEL).exp(), Some(e.position), cx);
        } else {
            let unit = self.unit;
            self.look(|s, p| s.pan((x / unit, y / unit), p), cx);
        }
        cx.stop_propagation();
    }

    fn on_map(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let map = self.map.get();
        self.look(
            |s, p| {
                let (start, scale) = draw::map_place(p, map);
                let from = at - start;
                s.centre((f32::from(from.x) / scale, f32::from(from.y) / scale));
                s.stay(p);
            },
            cx,
        );
    }

    /// What the last frame has learned about the room there is.
    fn measure(&mut self, d: &Drawing, window: &Window) {
        self.unit = f32::from(window.rem_size()) / 16.;
        let size = self.bounds.get().size;
        let room = (f32::from(size.width) / self.unit, f32::from(size.height) / self.unit);
        if room == self.sight.room || room.0 < 1. || room.1 < 1. {
            return;
        }
        let chosen = match self.chosen() {
            Some(Chosen::Node(n)) => Some(&d.picture.nodes[n]),
            _ => None,
        };
        // What was chosen and in sight stays in sight.
        let keep = chosen.filter(|n| self.sight.contains(n) || self.follow);
        self.follow = false;
        self.sight.room = room;
        if !self.started {
            self.started = true;
            self.sight.start(&d.picture);
        } else if let Some(node) = keep {
            self.sight.show(node);
        }
        self.sight.stay(&d.picture);
    }

    fn render_bar(&self, d: &Drawing, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let quiet = roles(cx).quiet;
        let (nodes, links) = (d.picture.nodes.len() as i64, d.picture.links.len() as i64);
        let count = format!(
            "{}, {}",
            plural(nodes, "table", "tables"),
            plural(links, "link", "links")
        );
        let kind = |tie, name: &'static str| h_flex().gap(space::SM).child(draw::sample(tie)).child(name);
        h_flex()
            .flex_wrap()
            .flex_none()
            .px(space::MD)
            .py(space::SM)
            .gap(space::SM)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("picture-find")
                    .fitted()
                    .outline()
                    .icon(IconName::Search)
                    .label("Find a table")
                    .tooltip_with_action("Find a table or a column", &AddFilter, Some("Spanner"))
                    .on_click(cx.listener(|this, _, window, cx| this.find(window, cx))),
            )
            .child(
                icon_button("picture-smaller", IconName::Minus, "Smaller")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(1. / STEP, None, cx))),
            )
            .child(
                Button::new("picture-size")
                    .fitted()
                    .ghost()
                    .label(format!("{:.0}%", self.sight.zoom * 100.))
                    .tooltip_with_action("Full size", &FullSize, Some("Picture"))
                    .on_click(cx.listener(|this, _, _, cx| this.full_size(cx))),
            )
            .child(
                icon_button("picture-larger", IconName::Plus, "Larger")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(STEP, None, cx))),
            )
            .child(
                Button::new("picture-all")
                    .fitted()
                    .outline()
                    .icon(IconName::Maximize2)
                    .label("Show everything")
                    .tooltip_with_action("Show everything", &ShowAll, Some("Picture"))
                    .on_click(cx.listener(|this, _, _, cx| this.look(Sight::all, cx))),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x(space::LG)
                    .text_body()
                    .text_color(quiet)
                    .child(kind(Tie::Inside, "Stored inside"))
                    .child(kind(Tie::Key(0), "Points at"))
                    .child(
                        div()
                            .id("picture-count")
                            .test_support()
                            .aria_label(count.clone())
                            .child(count),
                    ),
            )
    }

    fn render_picture(&self, d: &Rc<Drawing>, lit: &Rc<Lit>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let place = self.place();
        let origin = self.bounds.get().origin;
        let nodes = d.picture.nodes.iter().enumerate().filter(|(_, n)| place.shows(n));
        let boxes: Vec<_> = nodes
            .map(|(i, node)| {
                let (frame, (id, words)) = (place.frame(node), d.words[i].clone());
                let table = node.table.clone();
                div()
                    .id(id)
                    .test_support()
                    .role(Role::Button)
                    .aria_label(words)
                    .absolute()
                    .left(frame.origin.x - origin.x)
                    .top(frame.origin.y - origin.y)
                    .w(frame.size.width)
                    .h(frame.size.height)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        if this.dragged() {
                            return;
                        }
                        this.choose(Some(Choice::Table(table.clone())), cx);
                        if e.click_count() == 2 {
                            this.open(cx);
                        }
                    }))
            })
            .collect();
        let (cell, view) = (self.bounds.clone(), cx.entity_id());
        let (d, lit, over, sight, unit) = (d.clone(), lit.clone(), self.over, self.sight, self.unit);
        let started = self.started;
        let cursor = match (self.dragged(), self.over) {
            (true, _) => CursorStyle::ClosedHand,
            (_, Some(_)) => CursorStyle::PointingHand,
            _ => CursorStyle::OpenHand,
        };
        div()
            .id("picture")
            .test_support()
            .role(Role::Group)
            .aria_label("Picture of the schema. The arrow keys choose a table, Enter opens it.")
            .track_focus(&self.focus)
            .key_context("Picture")
            .relative()
            .size_full()
            .overflow_hidden()
            .cursor(cursor)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                    this.drag = Some((e.position, 0.));
                }),
            )
            .on_mouse_move(cx.listener(|this, e, _, cx| this.moved(e, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e: &gpui_kit::MouseUpEvent, _, cx| this.released(e.position, cx)),
            )
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| this.drag = None))
            .on_scroll(cx.listener(|this, e, window, cx| this.wheel(e, window, cx)))
            .on_pinch(cx.listener(|this, e: &PinchEvent, _, cx| {
                this.zoom(1. + e.delta, Some(e.position), cx);
                cx.stop_propagation();
            }))
            .child(
                canvas(
                    move |bounds, window, _| {
                        if cell.replace(bounds) != bounds {
                            window.on_next_frame(move |_, cx| cx.notify(view));
                        }
                    },
                    move |bounds, (), window, cx| {
                        if started {
                            let origin = bounds.origin;
                            draw::draw(&d, Place { origin, sight, unit }, &lit, over, window, cx);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(boxes)
    }

    /// Where one is, when not everything is in sight.
    fn render_map(&self, d: &Rc<Drawing>, lit: &Rc<Lit>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (wide, high) = self.sight.room;
        let small = wide < MAP_FROM.0 || high < MAP_FROM.1;
        if !self.started || small || self.sight.holds(&d.picture) {
            return None;
        }
        let (cell, sight, d, lit) = (self.map.clone(), self.sight, d.clone(), lit.clone());
        let map = div()
            .id("picture-map")
            .test_support()
            .role(Role::Image)
            .aria_label("Map of the whole schema. Click to go there.")
            .absolute()
            .right(space::MD)
            .bottom(space::MD)
            .w(width::MAP)
            .h(height::MAP)
            .p(space::XS)
            .occlude()
            .cursor_pointer()
            .bg(roles(cx).card)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| this.on_map(e.position, cx)),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    this.on_map(e.position, cx);
                }
            }))
            .child(
                canvas(
                    move |bounds, _, _| cell.set(bounds),
                    move |bounds, (), window, cx| draw::draw_map(&d, sight, bounds, &lit, window, cx),
                )
                .size_full(),
            );
        Some(map.into_any_element())
    }

    fn render_panel(&self, d: &Drawing, chosen: Chosen, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = icon_button("picture-close", IconName::X, "Close")
            .on_click(cx.listener(|this, _, _, cx| this.choose(None, cx)));
        let name = |n: usize| d.picture.nodes[n].table.clone();
        let (title, icon) = match chosen {
            Chosen::Node(n) => (name(n), IconName::Table2),
            Chosen::Link(l) => {
                let l = &d.picture.links[l];
                (format!("{} to {}", name(l.from), name(l.to)), IconName::Workflow)
            }
        };
        let to = |n: usize, cx: &mut Context<Self>| {
            let table = name(n);
            Button::new(ui::id(format!("go-{table}")))
                .fitted()
                .outline()
                .icon(IconName::Table2)
                .label(table.clone())
                .max_w_full()
                .on_click(cx.listener(move |this, _, _, cx| this.go(table.clone(), cx)))
        };
        let line = |l: usize| {
            let says = d.picture.says(l, &d.schema);
            div()
                .id(ui::id(format!("picture-link-{l}")))
                .test_support()
                .role(Role::Label)
                .aria_label(says.clone())
                .px(space::MD)
                .pt(space::MD)
                .text_body()
                .child(says)
        };
        let mut body = v_flex()
            .id("picture-panel-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pb(space::LG);
        match chosen {
            Chosen::Node(n) => {
                let open = Button::new("picture-open")
                    .fitted()
                    .outline()
                    .icon(IconName::Table2)
                    .label("Open table")
                    .on_click(cx.listener(|this, _, _, cx| this.open(cx)));
                body = body.child(h_flex().px(space::MD).pt(space::MD).child(open));
                let links: Vec<usize> = d.picture.links_of(n).collect();
                let title = match links.len() {
                    0 => "No links to other tables".to_string(),
                    many => plural(many as i64, "link", "links"),
                };
                body = body.child(group("picture-links", title, cx));
                for l in links {
                    let link = &d.picture.links[l];
                    let other = if link.from == n { link.to } else { link.from };
                    let go = h_flex().px(space::MD).pt(space::SM).child(to(other, cx));
                    body = body.child(line(l)).when(other != n, |b| b.child(go));
                }
            }
            Chosen::Link(l) => {
                let link = &d.picture.links[l];
                let mut both = vec![link.from, link.to];
                both.dedup();
                let both: Vec<_> = both.into_iter().map(|n| to(n, cx)).collect();
                let both = h_flex()
                    .flex_wrap()
                    .px(space::MD)
                    .pt(space::MD)
                    .gap(space::SM)
                    .children(both);
                body = body.child(line(l)).child(both);
            }
        }
        v_flex()
            .h_full()
            .w(width::PANEL)
            .max_w(relative(0.5))
            .flex_none()
            .border_l_1()
            .border_color(cx.theme().border)
            .child(Head::new("picture-chosen", title).icon(icon).button(close))
            .child(body)
    }

    /// The choice, for a screen reader.
    fn spoken(&self, d: &Drawing) -> SharedString {
        match self.chosen() {
            Some(Chosen::Node(n)) => d.words[n].1.clone(),
            Some(Chosen::Link(l)) => d.picture.says(l, &d.schema).into(),
            None => "Nothing chosen".into(),
        }
    }
}

impl Focusable for PictureView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PictureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(d) = self.drawing.clone() else {
            return div().into_any_element();
        };
        self.measure(&d, window);
        let chosen = self.chosen();
        let lit = Rc::new(match chosen {
            Some(Chosen::Node(n)) => Lit::of(&d.picture, &d.schema, Some(n), d.picture.links_of(n)),
            Some(Chosen::Link(l)) => Lit::of(&d.picture, &d.schema, None, [l]),
            None => Lit::default(),
        });
        let ring = cx.theme().ring;
        let shown = self.focus.is_focused(window) && window.last_input_was_keyboard();
        v_flex()
            .size_full()
            .on_action(cx.listener(|this, a: &NextTable, _, cx| this.next(a.0, cx)))
            .on_action(cx.listener(|this, a: &LookFurther, _, cx| {
                let (w, h) = this.sight.room;
                let by = match a.0 {
                    Way::Left => (w * FURTHER, 0.),
                    Way::Right => (-w * FURTHER, 0.),
                    Way::Up => (0., h * FURTHER),
                    Way::Down => (0., -h * FURTHER),
                };
                this.look(|s, p| s.pan(by, p), cx);
            }))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| this.open(cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(STEP, None, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(1. / STEP, None, cx)))
            .on_action(cx.listener(|this, _: &FullSize, _, cx| this.full_size(cx)))
            .on_action(cx.listener(|this, _: &ShowAll, _, cx| this.look(Sight::all, cx)))
            .on_action(cx.listener(|this, _: &Stop, _, cx| match this.choice {
                Some(_) => this.choose(None, cx),
                None => cx.propagate(),
            }))
            .child(self.render_bar(&d, cx))
            .child(
                div()
                    .id("picture-choice")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(self.spoken(&d)),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .border_1()
                            .border_color(if shown { ring } else { gpui_kit::transparent_black() })
                            .child(self.render_picture(&d, &lit, cx))
                            .children(self.render_map(&d, &lit, cx)),
                    )
                    .children(chosen.map(|c| self.render_panel(&d, c, cx))),
            )
            .into_any_element()
    }
}
