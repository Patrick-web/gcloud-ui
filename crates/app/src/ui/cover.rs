//! The picture at the top of a course, painted on a sheet 400 wide and 220 high that scales to its
//! place. It has no words on it, and says in words what it shows.

use crate::ui::roles::roles;
use cloud_core::learn::Cover;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Hsla, PathBuilder, Pixels, Point, Rems, Role, TestSupportExt as _, Window,
    canvas, div, linear_color_stop, linear_gradient, point, px, quad, rems, size,
};

const WIDE: Rems = rems(22.);
const HIGH: Rems = rems(12.1);
const SHEET: f32 = 400.;

/// What the picture shows, in words.
pub fn words(cover: Cover) -> &'static str {
    match cover {
        Cover::Access => "A person, joined to a bucket and a database, and not to a server.",
        Cover::Copies => "Three copies of a database in three parts of a map, joined to each other.",
        Cover::Lines => "Many small squares, with a few that stand out.",
        Cover::Zero => "A computer joined to a cloud, and the cloud to a coin.",
        Cover::Files => "A file going into a bucket, which is shared with one person and not another.",
        Cover::Query => "Rows of a table with one column lit, joined to a magnifying glass.",
        Cover::Images => "Three packages, and the one in use joined to a server.",
        Cover::Timetable => "A clock that starts work on a server, and the way back to try again.",
    }
}

#[derive(Clone, Copy)]
struct Inks {
    accent: Hsla,
    quiet: Hsla,
    /// White in the dark and black in the light: the edges of the boxes.
    edge: Hsla,
    top: Hsla,
    bottom: Hsla,
}

pub fn cover(id: &'static str, kind: Cover, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let inks = Inks {
        accent: roles(cx).accent,
        quiet: roles(cx).quiet,
        edge: theme.foreground,
        top: theme.background.blend(theme.foreground.opacity(0.08)),
        bottom: theme.background,
    };
    let painted = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let pen = Pen { bounds, inks, window };
            match kind {
                Cover::Access => pen.access(),
                Cover::Copies => pen.copies(),
                Cover::Lines => pen.lines(),
                Cover::Zero => pen.zero(),
                Cover::Files => pen.files(),
                Cover::Query => pen.query(),
                Cover::Images => pen.images(),
                Cover::Timetable => pen.timetable(),
            }
        },
    )
    .size_full();
    div()
        .id(id)
        .test_support()
        .role(Role::Image)
        .aria_label(words(kind))
        .flex_none()
        .w(WIDE)
        .h(HIGH)
        .child(painted)
        .into_any_element()
}

#[derive(Clone, Copy)]
enum Glyph {
    Person,
    Bucket,
    Database,
    Server,
    Cloud,
    Laptop,
    Coin,
    File,
    Package,
    Clock,
    Search,
}

/// A step of a line: straight, or bent by one or two points.
#[derive(Clone, Copy)]
enum To {
    Move(f32, f32),
    Line(f32, f32),
    Bend((f32, f32), (f32, f32), (f32, f32)),
}

struct Pen<'a> {
    bounds: Bounds<Pixels>,
    inks: Inks,
    window: &'a mut Window,
}

impl Pen<'_> {
    fn unit(&self) -> Pixels {
        self.bounds.size.width / SHEET
    }

    fn at(&self, (x, y): (f32, f32)) -> Point<Pixels> {
        self.bounds.origin + point(self.unit() * x, self.unit() * y)
    }

    fn stroke(&mut self, steps: &[To], colour: Hsla, wide: f32, dashed: bool) {
        let mut path = PathBuilder::stroke(self.unit() * wide);
        if dashed {
            path = path.dash_array(&[self.unit() * 3., self.unit() * 6.]);
        }
        for step in steps {
            match *step {
                To::Move(x, y) => path.move_to(self.at((x, y))),
                To::Line(x, y) => path.line_to(self.at((x, y))),
                To::Bend(first, second, to) => path.cubic_bezier_to(self.at(to), self.at(first), self.at(second)),
            }
        }
        if let Ok(path) = path.build() {
            self.window.paint_path(path, colour);
        }
    }

    /// A box around `centre`, with corners of `radius`.
    fn boxed(&mut self, centre: (f32, f32), (w, h): (f32, f32), radius: f32, fill: Option<(Hsla, Hsla)>, edge: Hsla) {
        let unit = self.unit();
        let origin = self.at((centre.0 - w / 2., centre.1 - h / 2.));
        let background = match fill {
            Some((top, bottom)) => linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(bottom, 1.)),
            None => Hsla::transparent_black().into(),
        };
        self.window.paint_quad(quad(
            Bounds::new(origin, size(unit * w, unit * h)),
            unit * radius,
            background,
            px(1.),
            edge,
            BorderStyle::Solid,
        ));
    }

    /// One box with a drawing in it. A round one is a pill that stands upright.
    fn tile(&mut self, centre: (f32, f32), of: f32, glyph: Glyph, pill: bool, dim: bool) {
        let (w, h) = if pill { (of * 0.8, of * 1.2) } else { (of, of) };
        let radius = if pill { w / 2. } else { of * 0.28 };
        let inks = self.inks;
        let fade = if dim { 0.45 } else { 1. };
        self.boxed(
            centre,
            (w, h),
            radius,
            Some((inks.top.opacity(fade), inks.bottom.opacity(fade))),
            inks.edge.opacity(0.28 * fade),
        );
        let colour = if dim { inks.quiet.opacity(fade) } else { inks.accent };
        self.glyph(centre, of / 48., glyph, colour);
    }

    fn glyph(&mut self, (x, y): (f32, f32), k: f32, glyph: Glyph, colour: Hsla) {
        use To::{Bend, Line, Move};
        let p = |a: f32, b: f32| (x + a * k, y + b * k);
        let m = |a, b| {
            let (a, b) = p(a, b);
            Move(a, b)
        };
        let l = |a, b| {
            let (a, b) = p(a, b);
            Line(a, b)
        };
        let c = |a: (f32, f32), b: (f32, f32), to: (f32, f32)| Bend(p(a.0, a.1), p(b.0, b.1), p(to.0, to.1));
        let steps: Vec<To> = match glyph {
            Glyph::Person => vec![
                m(-5., -6.),
                c((-5., -12.7), (5., -12.7), (5., -6.)),
                c((5., 0.7), (-5., 0.7), (-5., -6.)),
                m(-11., 11.),
                c((-11., -3.), (11., -3.), (11., 11.)),
            ],
            Glyph::Bucket => vec![
                m(-11., -8.),
                l(11., -8.),
                l(8., 10.),
                l(-8., 10.),
                l(-11., -8.),
                c((-11., -13.), (11., -13.), (11., -8.)),
            ],
            Glyph::Database => vec![
                m(-10., -9.),
                c((-10., -15.), (10., -15.), (10., -9.)),
                l(10., 9.),
                c((10., 15.), (-10., 15.), (-10., 9.)),
                l(-10., -9.),
                c((-10., -3.), (10., -3.), (10., -9.)),
                m(-10., 0.),
                c((-10., 6.), (10., 6.), (10., 0.)),
            ],
            Glyph::Server => vec![
                m(-11., -10.),
                l(11., -10.),
                l(11., -2.),
                l(-11., -2.),
                l(-11., -10.),
                m(-11., 2.),
                l(11., 2.),
                l(11., 10.),
                l(-11., 10.),
                l(-11., 2.),
                m(-7., -6.),
                l(-5., -6.),
                m(-7., 6.),
                l(-5., 6.),
            ],
            Glyph::Cloud => vec![
                m(-7., 8.),
                c((-15., 8.), (-15., -3.), (-7., -3.)),
                c((-7., -12.), (6., -13.), (7., -4.)),
                c((15., -4.), (15., 8.), (7., 8.)),
                l(-7., 8.),
            ],
            Glyph::Laptop => vec![
                m(-9., -8.),
                l(9., -8.),
                l(9., 4.),
                l(-9., 4.),
                l(-9., -8.),
                m(-13., 9.),
                l(13., 9.),
            ],
            Glyph::Coin => vec![
                m(-11., 0.),
                c((-11., -14.6), (11., -14.6), (11., 0.)),
                c((11., 14.6), (-11., 14.6), (-11., 0.)),
                m(-4., 0.),
                c((-4., -5.3), (4., -5.3), (4., 0.)),
                c((4., 5.3), (-4., 5.3), (-4., 0.)),
            ],
            Glyph::File => vec![
                m(3., -11.),
                l(-8., -11.),
                l(-8., 11.),
                l(8., 11.),
                l(8., -6.),
                l(3., -11.),
                l(3., -6.),
                l(8., -6.),
                m(-4., 1.),
                l(4., 1.),
                m(-4., 6.),
                l(4., 6.),
            ],
            Glyph::Package => vec![
                m(0., -11.),
                l(10., -5.5),
                l(10., 5.5),
                l(0., 11.),
                l(-10., 5.5),
                l(-10., -5.5),
                l(0., -11.),
                m(-10., -5.5),
                l(0., 0.),
                l(10., -5.5),
                m(0., 0.),
                l(0., 11.),
            ],
            Glyph::Clock => vec![
                m(-11., 0.),
                c((-11., -14.6), (11., -14.6), (11., 0.)),
                c((11., 14.6), (-11., 14.6), (-11., 0.)),
                m(0., -6.),
                l(0., 0.),
                l(5., 3.),
            ],
            Glyph::Search => vec![
                m(-10., -2.),
                c((-10., -12.6), (6., -12.6), (6., -2.)),
                c((6., 8.6), (-10., 8.6), (-10., -2.)),
                m(3.5, 4.),
                l(10., 11.),
            ],
        };
        self.stroke(&steps, colour, 1.7 * k, false);
    }

    /// A joining line: a faint one, with dashes over it when it is in use.
    fn link(&mut self, steps: &[To], used: bool) {
        let inks = self.inks;
        let under = if used { inks.accent } else { inks.quiet };
        self.stroke(steps, under.opacity(0.25), 1., false);
        if used {
            self.stroke(steps, inks.accent, 1.4, true);
        }
    }

    fn access(mut self) {
        use To::{Bend, Line, Move};
        for (wide, high, strength) in [(82., 112., 0.13), (112., 154., 0.07)] {
            let edge = self.inks.edge.opacity(strength);
            self.boxed((120., 110.), (wide, high), wide / 2., None, edge);
        }
        self.link(&[Move(150., 100.), Bend((216., 92.), (220., 48.), (302., 48.))], true);
        self.link(&[Move(154., 110.), Line(302., 110.)], true);
        self.link(
            &[Move(150., 120.), Bend((216., 128.), (220., 172.), (302., 172.))],
            false,
        );
        self.tile((120., 110.), 64., Glyph::Person, true, false);
        self.tile((322., 48.), 44., Glyph::Bucket, true, false);
        self.tile((322., 110.), 44., Glyph::Database, true, false);
        self.tile((322., 172.), 44., Glyph::Server, true, true);
    }

    fn copies(mut self) {
        use To::{Bend, Move};
        const LAND: [(f32, f32, f32, f32); 6] = [
            (62., 62., 44., 26.),
            (96., 140., 20., 40.),
            (205., 56., 30., 20.),
            (212., 122., 26., 36.),
            (290., 70., 62., 34.),
            (334., 158., 24., 14.),
        ];
        let dot = self.inks.edge.opacity(0.22);
        for column in 0..44 {
            for row in 0..22 {
                let (x, y) = (12. + 9. * column as f32, 14. + 9. * row as f32);
                let on_land = LAND
                    .iter()
                    .any(|(a, b, w, h)| ((x - a) / w).powi(2) + ((y - b) / h).powi(2) < 1.);
                if on_land {
                    self.boxed((x, y), (2.4, 2.4), 1.2, Some((dot, dot)), dot.opacity(0.));
                }
            }
        }
        // Each is a quadratic bend, written as the cubic that draws the same line.
        for (from, over, to) in [
            ((74., 82.), (140., 14.), (200., 68.)),
            ((200., 68.), (262., 16.), (322., 90.)),
            ((74., 82.), (196., 214.), (322., 90.)),
        ] {
            let toward = |end: (f32, f32)| (end.0 + (over.0 - end.0) * 2. / 3., end.1 + (over.1 - end.1) * 2. / 3.);
            self.link(&[Move(from.0, from.1), Bend(toward(from), toward(to), to)], true);
        }
        for centre in [(74., 82.), (200., 68.), (322., 90.)] {
            self.tile(centre, 46., Glyph::Database, false, false);
        }
    }

    fn lines(mut self) {
        const SHADES: [f32; 4] = [0.07, 0.13, 0.2, 0.3];
        for i in 0..18_u8 {
            for k in 0..7_u8 {
                let (across, down) = (f32::from(i), f32::from(k));
                let away = (across - 11.).hypot((down - 3.) * 0.9);
                let strength = match away < 2.3 {
                    true => (1. - away * 0.3).max(0.35),
                    false => SHADES[(usize::from(i) * 7 + usize::from(k) * 5 + usize::from(i) * usize::from(k)) % 4],
                };
                let colour = self.inks.accent.opacity(strength);
                let centre = (46.5 + across * 18.4, 48.5 + down * 20.);
                self.boxed(centre, (13., 13.), 3.5, Some((colour, colour)), colour.opacity(0.));
            }
        }
    }

    fn zero(mut self) {
        use To::{Line, Move};
        for (wide, high, strength) in [(84., 116., 0.13), (114., 158., 0.07)] {
            let edge = self.inks.edge.opacity(strength);
            self.boxed((200., 110.), (wide, high), wide / 2., None, edge);
        }
        self.link(&[Move(96., 110.), Line(170., 110.)], true);
        self.link(&[Move(230., 110.), Line(310., 110.)], true);
        self.tile((70., 110.), 52., Glyph::Laptop, false, false);
        self.tile((200., 110.), 66., Glyph::Cloud, true, false);
        self.tile((330., 110.), 46., Glyph::Coin, true, false);
    }

    fn files(mut self) {
        use To::{Bend, Line, Move};
        self.link(&[Move(96., 110.), Line(170., 110.)], true);
        self.link(&[Move(230., 100.), Bend((268., 92.), (264., 56.), (300., 56.))], true);
        self.link(
            &[Move(230., 120.), Bend((268., 128.), (264., 164.), (300., 164.))],
            false,
        );
        self.tile((70., 110.), 52., Glyph::File, false, false);
        self.tile((200., 110.), 64., Glyph::Bucket, true, false);
        self.tile((324., 56.), 46., Glyph::Person, true, false);
        self.tile((324., 164.), 46., Glyph::Person, true, true);
    }

    fn query(mut self) {
        use To::{Line, Move};
        for row in 0..7_u8 {
            for column in 0..5_u8 {
                let lit = column == 4;
                let colour = match lit {
                    true => self.inks.accent.opacity(if row % 3 == 1 { 0.7 } else { 0.35 }),
                    false => self.inks.edge.opacity(if row == 0 { 0.2 } else { 0.09 }),
                };
                let centre = (46. + 36. * f32::from(column), 50. + 20. * f32::from(row));
                self.boxed(centre, (30., 13.), 3.5, Some((colour, colour)), colour.opacity(0.));
            }
        }
        self.link(&[Move(205., 110.), Line(300., 110.)], true);
        self.tile((326., 110.), 58., Glyph::Search, true, false);
    }

    fn images(mut self) {
        use To::{Bend, Line, Move};
        for (from, turn) in [(90., 130.), (310., 270.)] {
            self.link(
                &[Move(from, 88.), Bend((from, 140.), (turn, 166.), (174., 166.))],
                false,
            );
        }
        self.link(&[Move(200., 88.), Line(200., 136.)], true);
        self.tile((90., 58.), 48., Glyph::Package, false, true);
        self.tile((200., 58.), 48., Glyph::Package, false, false);
        self.tile((310., 58.), 48., Glyph::Package, false, true);
        self.tile((200., 166.), 52., Glyph::Server, false, false);
    }

    fn timetable(mut self) {
        use To::{Bend, Move};
        self.link(&[Move(112., 92.), Bend((170., 48.), (232., 48.), (292., 92.))], true);
        self.link(
            &[Move(292., 130.), Bend((232., 174.), (170., 174.), (112., 130.))],
            true,
        );
        self.tile((88., 110.), 60., Glyph::Clock, true, false);
        self.tile((316., 110.), 54., Glyph::Server, false, false);
    }
}
