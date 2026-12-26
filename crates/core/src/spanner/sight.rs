//! Which part of a picture is in sight, and how large. All lengths are those at full size; a place
//! in the room is where it is on the screen, seen from the top left corner of the drawing.

use super::picture::{Node, Picture, WIDTH};

pub const LEAST: f32 = 0.1;
pub const MOST: f32 = 2.;
/// Below this size only the names of the tables can be read.
pub const NAMES_ONLY: f32 = 0.6;
/// A picture that doesn't fit readably opens at this size, on the table with the most links.
const START: f32 = 0.75;
/// Around the picture.
const MARGIN: f32 = 24.;
/// So much of the picture stays in sight, however far one goes.
const KEPT: f32 = 80.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    pub zoom: f32,
    /// The place of the picture in the top left corner.
    pub at: (f32, f32),
    pub room: (f32, f32),
}

impl Default for Sight {
    fn default() -> Self {
        Self {
            zoom: 1.,
            at: (0., 0.),
            room: (0., 0.),
        }
    }
}

impl Sight {
    /// Everything, or the table with the most links when everything would be too small to read.
    pub fn start(&mut self, picture: &Picture) {
        self.all(picture);
        if self.zoom < NAMES_ONLY {
            let mut links = vec![0; picture.nodes.len()];
            for l in &picture.links {
                links[l.from] += 1;
                links[l.to] += 1;
            }
            // The first of them, so that the same schema always opens the same.
            let most = (0..links.len()).rev().max_by_key(|&i| links[i]);
            if let Some(most) = most {
                self.read(&picture.nodes[most]);
                self.lean(most, picture);
            }
        }
    }

    /// Makes room on the side where the linked tables are. The table itself stays whole.
    fn lean(&mut self, node: usize, picture: &Picture) {
        let one = &picture.nodes[node];
        let (mut low, mut high) = (one.x, one.x + WIDTH);
        for l in picture.links_of(node) {
            let l = &picture.links[l];
            for n in [l.from, l.to].map(|i| &picture.nodes[i]) {
                (low, high) = (low.min(n.x), high.max(n.x + WIDTH));
            }
        }
        let (w, edge) = (self.seen().0, MARGIN / self.zoom);
        let (first, last) = (one.x + WIDTH + edge - w, one.x - edge);
        if first < last {
            self.at.0 = ((low + high - w) / 2.).clamp(first, last);
        }
    }

    /// The size at which everything fits.
    fn fits(&self, picture: &Picture) -> f32 {
        let fit = |room: f32, size: f32| (room - 2. * MARGIN) / size.max(1.);
        let zoom = fit(self.room.0, picture.width).min(fit(self.room.1, picture.height));
        zoom.clamp(0.001, 1.)
    }

    /// A table in the middle, large enough to read.
    pub fn read(&mut self, node: &Node) {
        if self.zoom < NAMES_ONLY {
            self.zoom = START;
            self.middle(node);
        } else {
            self.show(node);
        }
    }

    pub fn all(&mut self, picture: &Picture) {
        self.zoom = self.fits(picture);
        self.centre((picture.width / 2., picture.height / 2.));
    }

    pub fn centre(&mut self, (x, y): (f32, f32)) {
        let (w, h) = self.seen();
        self.at = (x - w / 2., y - h / 2.);
    }

    /// How much of the picture there is room for.
    pub fn seen(&self) -> (f32, f32) {
        (self.room.0 / self.zoom, self.room.1 / self.zoom)
    }

    /// The place of the picture at a place in the room.
    pub fn under(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.at.0 + x / self.zoom, self.at.1 + y / self.zoom)
    }

    /// What lies at this place of the room stays there.
    pub fn zoom_to(&mut self, zoom: f32, place: (f32, f32), picture: &Picture) {
        let fixed = self.under(place);
        self.zoom = zoom.clamp(LEAST.min(self.fits(picture)), MOST);
        self.at = (fixed.0 - place.0 / self.zoom, fixed.1 - place.1 / self.zoom);
        self.stay(picture);
    }

    /// Moves the picture by so much of the room.
    pub fn pan(&mut self, (x, y): (f32, f32), picture: &Picture) {
        self.at = (self.at.0 - x / self.zoom, self.at.1 - y / self.zoom);
        self.stay(picture);
    }

    pub fn stay(&mut self, picture: &Picture) {
        let kept = KEPT / self.zoom;
        let (w, h) = self.seen();
        let hold = |at: f32, seen: f32, size: f32| {
            let (low, high) = (kept - seen, size - kept);
            at.clamp(low.min(high), high.max(low))
        };
        self.at = (hold(self.at.0, w, picture.width), hold(self.at.1, h, picture.height));
    }

    /// Brings a table into sight, and moves nothing when it already is.
    pub fn show(&mut self, node: &Node) {
        if !self.contains(node) {
            self.middle(node);
        }
    }

    /// Whether the whole table is in sight.
    pub fn contains(&self, node: &Node) -> bool {
        let (w, h) = self.seen();
        let whole = |at: f32, seen: f32, from: f32, size: f32| from >= at && from + size <= at + seen;
        whole(self.at.0, w, node.x, WIDTH) && whole(self.at.1, h, node.y, node.height())
    }

    /// Of a table that is larger than the room, its beginning is what counts.
    fn middle(&mut self, node: &Node) {
        self.centre(node.middle());
        let edge = MARGIN / 2. / self.zoom;
        self.at = (self.at.0.min(node.x - edge), self.at.1.min(node.y - edge));
    }

    /// Whether any of this box is in sight.
    pub fn touches(&self, (left, top): (f32, f32), (right, bottom): (f32, f32)) -> bool {
        let (w, h) = self.seen();
        right >= self.at.0 && left <= self.at.0 + w && bottom >= self.at.1 && top <= self.at.1 + h
    }

    /// Whether all of the picture is in sight.
    pub fn holds(&self, picture: &Picture) -> bool {
        let (w, h) = self.seen();
        self.at.0 <= 0. && self.at.1 <= 0. && self.at.0 + w >= picture.width && self.at.1 + h >= picture.height
    }
}

#[cfg(test)]
mod tests {
    use super::super::schema::tests::shop;
    use super::*;

    fn picture() -> Picture {
        Picture::of(&shop())
    }

    fn sight(room: (f32, f32)) -> Sight {
        Sight {
            room,
            ..Sight::default()
        }
    }

    #[test]
    fn a_small_picture_opens_whole_and_never_larger_than_full_size() {
        let p = picture();
        let mut s = sight((10_000., 10_000.));
        s.start(&p);
        assert_eq!(s.zoom, 1.);
        assert!(s.holds(&p));
    }

    #[test]
    fn a_picture_that_would_be_too_small_opens_readable_on_the_table_with_most_links() {
        let p = picture();
        let mut s = sight((p.width * 0.3, p.height * 0.3));
        s.start(&p);
        assert!(s.zoom >= NAMES_ONLY && !s.holds(&p));
        let links = |i: usize| p.links_of(i).count();
        let most = (0..p.nodes.len()).map(links).max().unwrap();
        let shown = |i: &usize| {
            s.contains(&p.nodes[*i]) || s.touches((p.nodes[*i].x, p.nodes[*i].y), (p.nodes[*i].x, p.nodes[*i].y))
        };
        assert!((0..p.nodes.len()).filter(shown).any(|i| links(i) == most));
        s.all(&p);
        assert!(s.holds(&p) && s.zoom < NAMES_ONLY);
    }

    #[test]
    fn what_lies_under_the_pointer_stays_there() {
        let p = picture();
        let mut s = sight((800., 600.));
        s.start(&p);
        let before = s.under((300., 200.));
        s.zoom_to(1.7, (300., 200.), &p);
        let after = s.under((300., 200.));
        assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
        s.zoom_to(99., (0., 0.), &p);
        assert_eq!(s.zoom, MOST);
        s.zoom_to(0., (0., 0.), &p);
        assert_eq!(s.zoom, LEAST);
    }

    #[test]
    fn the_picture_cannot_be_lost() {
        let p = picture();
        for by in [(1e6, 1e6), (-1e6, -1e6), (1e6, -1e6)] {
            let mut s = sight((800., 600.));
            s.start(&p);
            s.pan(by, &p);
            assert!(s.touches((0., 0.), (p.width, p.height)), "{by:?}");
        }
    }

    #[test]
    fn a_table_is_brought_into_sight_only_when_it_is_not() {
        let p = picture();
        let mut s = sight((400., 400.));
        s.centre(p.nodes[0].middle());
        let before = s;
        s.show(&p.nodes[0]);
        assert_eq!(s, before);
        s.at = (1e5, 1e5);
        s.show(&p.nodes[0]);
        let (x, y) = p.nodes[0].middle();
        assert!(s.touches((x, y), (x, y)));
    }

    #[test]
    fn everything_fits_however_much_it_is() {
        let p = Picture {
            width: 90_000.,
            height: 60_000.,
            ..picture()
        };
        let mut s = sight((800., 600.));
        s.all(&p);
        assert!(s.holds(&p) && s.zoom < LEAST);
        let all = s.zoom;
        s.zoom_to(0., (0., 0.), &p);
        assert_eq!(s.zoom, all, "nothing is smaller than everything");
    }

    #[test]
    fn a_found_table_can_be_read_and_begins_in_sight() {
        let p = picture();
        let mut s = sight((800., 600.));
        s.zoom = 0.2;
        s.read(&p.nodes[1]);
        assert!(s.zoom >= NAMES_ONLY && s.contains(&p.nodes[1]));
        let mut s = sight((100., 60.));
        s.read(&p.nodes[1]);
        assert_eq!(s.zoom, 1.);
        assert!(s.at.0 < p.nodes[1].x && s.at.1 < p.nodes[1].y);
        assert!(s.at.0 + 100. > p.nodes[1].x && s.at.1 + 60. > p.nodes[1].y);
    }

    #[test]
    fn a_large_picture_opens_with_room_for_the_linked_tables() {
        let mut p = picture();
        p.links.truncate(1);
        let (from, to) = (p.links[0].from, p.links[0].to);
        (p.width, p.height) = (90_000., 60_000.);
        for (one, other) in [(from, to), (to, from)] {
            p.nodes[one].x = 40_000.;
            p.nodes[other].x = 40_000. + WIDTH + 96.;
            let mut s = sight((800., 600.));
            s.start(&p);
            let (w, _) = s.seen();
            let (left, right) = (40_000. - s.at.0, s.at.0 + w - (40_000. + 2. * WIDTH + 96.));
            assert!((left - right).abs() < 1., "{left} and {right}");
        }
    }
}
