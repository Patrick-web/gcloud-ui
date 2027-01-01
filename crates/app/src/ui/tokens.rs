//! The sizes and distances everything is built from. Views name what a distance is for, and never
//! write a number of their own.
//!
//! All are in rem, so that they follow Cmd + and Cmd -. That is also why the toolkit's own
//! `spacing_tokens` are not used: they are fixed pixels. One rem is 16 pixels at the normal size.
//! Corners come from the theme (`radius`, `radius_lg`), colours from the theme and `ui::roles`.

use gpui_kit::{App, FontWeight, Rems, Styled, rems};
use std::cell::Cell;

thread_local! {
    /// What the chosen density adds to the height of a row or a field, in pixels at the normal
    /// size. The interface is drawn on one thread.
    static EXTRA: Cell<u8> = const { Cell::new(0) };
}

/// Set from the settings, by the theme.
pub fn set_extra_height(pixels: u8) {
    EXTRA.set(pixels);
}

/// A standard height of a line of data or a field, as the chosen density draws it.
pub fn roomier(at_standard: Rems) -> Rems {
    Rems(at_standard.0 + pixels(EXTRA.get().into()).0)
}

const fn pixels(at_normal_size: f32) -> Rems {
    rems(at_normal_size / 16.)
}

/// Distances. The closer two things belong together, the smaller the step between them.
pub mod space {
    use super::{Rems, pixels};

    /// Between two lines of one thing, and other small corrections.
    pub const XXS: Rems = pixels(2.);
    /// Inside one control: a name and the line below it.
    pub const XS: Rems = pixels(4.);
    /// Between controls that belong together.
    pub const SM: Rems = pixels(8.);
    /// Within one group, and from the edge of a panel to what is in it.
    pub const MD: Rems = pixels(12.);
    /// Between groups.
    pub const LG: Rems = pixels(16.);
    /// Above and below what is in a line of a list: half of what the density adds on each side.
    pub fn line_pad(at_standard: Rems) -> Rems {
        Rems(at_standard.0 + (super::roomier(Rems(0.)).0 / 2.))
    }
    /// Between sections, and from the edge of a page to what is on it.
    pub const XL: Rems = pixels(24.);
    /// Around something that stands alone, such as "No tables yet".
    pub const XXL: Rems = pixels(32.);

    /// Above a chapter of a page that is read.
    pub const XXXL: Rems = pixels(48.);

    pub const ALL: [(&str, Rems); 8] = [
        ("XXS", XXS),
        ("XS", XS),
        ("SM", SM),
        ("MD", MD),
        ("LG", LG),
        ("XL", XL),
        ("XXL", XXL),
        ("XXXL", XXXL),
    ];
}

/// Heights of what repeats, so that the same thing is as high everywhere. The constants are the
/// standard density. What holds a line of data or a field is asked for by the function, which
/// follows the chosen density.
pub mod height {
    pub use super::roomier;
    use super::{Rems, pixels};

    pub fn side_row() -> Rems {
        roomier(SIDE_ROW)
    }
    pub fn row() -> Rems {
        roomier(ROW)
    }
    pub fn close_row() -> Rems {
        roomier(CLOSE_ROW)
    }
    pub fn wrapped_row() -> Rems {
        roomier(WRAPPED_ROW)
    }
    pub fn close_wrapped_row() -> Rems {
        roomier(CLOSE_WRAPPED_ROW)
    }
    pub fn tall_row() -> Rems {
        roomier(TALL_ROW)
    }
    pub fn toolbar() -> Rems {
        roomier(TOOLBAR)
    }
    /// The top of a page.
    pub fn header() -> Rems {
        roomier(HEADER)
    }
    /// A button or a field in a bar.
    pub fn field() -> Rems {
        roomier(pixels(24.))
    }
    /// A field of a dialog or a form.
    pub fn form_field() -> Rems {
        roomier(pixels(32.))
    }

    /// One line of `text_body`. What stands beside the first line of a text is as high.
    pub const LINE: Rems = pixels(22.);
    /// The node of a lesson in a tree, and the folder above it.
    pub const MARK: Rems = pixels(18.);
    /// A line in the side column.
    pub const SIDE_ROW: Rems = pixels(28.);
    /// A line of data.
    pub const ROW: Rems = pixels(32.);
    /// The same, closer to each other.
    pub const CLOSE_ROW: Rems = pixels(26.);
    /// A line of data with up to three lines of text, and the same closer to each other.
    pub const WRAPPED_ROW: Rems = pixels(76.);
    pub const CLOSE_WRAPPED_ROW: Rems = pixels(70.);
    /// A line with a second line below its name, or on a page with a list.
    pub const TALL_ROW: Rems = pixels(44.);
    pub const TOOLBAR: Rems = pixels(46.);
    /// A row of the board that a lesson's drawings stand on.
    pub const CELL: Rems = ROW;
    /// The bar at the top, and the rail's width.
    pub const TOP_BAR: Rems = pixels(48.);

    /// A row of a list whose cells have a quiet second line.
    pub const TWO_LINE_ROW: Rems = pixels(56.);
    /// The top of a page, with room for its name and the count below it.
    pub const HEADER: Rems = TWO_LINE_ROW;
    /// A chart above a list.
    pub const CHART: Rems = pixels(60.);
    /// The picture of one file among several.
    pub const TILE: Rems = pixels(92.);
    /// The small map of a large drawing.
    pub const MAP: Rems = pixels(112.);
    /// The picture of the one file that a question is about.
    pub const PICTURE: Rems = pixels(220.);

    pub const ALL: [(&str, Rems); 14] = [
        ("LINE", LINE),
        ("CLOSE_ROW", CLOSE_ROW),
        ("SIDE_ROW", SIDE_ROW),
        ("ROW", ROW),
        ("TALL_ROW", TALL_ROW),
        ("TOOLBAR", TOOLBAR),
        ("TOP_BAR", TOP_BAR),
        ("TWO_LINE_ROW", TWO_LINE_ROW),
        ("CHART", CHART),
        ("CLOSE_WRAPPED_ROW", CLOSE_WRAPPED_ROW),
        ("WRAPPED_ROW", WRAPPED_ROW),
        ("TILE", TILE),
        ("MAP", MAP),
        ("PICTURE", PICTURE),
    ];
}

/// Widths that follow the content: a line of text is hard to read when it is long.
pub mod width {
    use super::{Rems, pixels};

    /// The icon of the app, where it greets somebody.
    pub const LOGO: Rems = pixels(96.);
    /// A column of the board that a lesson's drawings stand on.
    pub const CELL: Rems = pixels(64.);
    /// The names of the facts in a question.
    pub const FACT: Rems = pixels(88.);
    /// The names of settings on a page, which are longer than those in a question.
    pub const FACT_WIDE: Rems = pixels(192.);
    /// The small map of a large drawing.
    pub const MAP: Rems = pixels(176.);
    /// A search field in a bar, or a small list to choose from.
    pub const FIELD: Rems = pixels(224.);
    /// What stands beside a drawing.
    pub const PANEL: Rems = pixels(304.);
    /// A few lines of explanation.
    pub const TEXT: Rems = pixels(384.);
    /// The least that the last of several columns is given: what was picked, in full.
    pub const DETAIL: Rems = pixels(420.);
    /// A question with one field.
    pub const PROMPT: Rems = pixels(416.);
    /// A question or a form.
    pub const DIALOG: Rems = pixels(544.);
    /// A list that lies over the page, such as Cmd+K.
    pub const LAYER: Rems = pixels(640.);
    /// A page of settings.
    pub const SETTINGS: Rems = pixels(760.);
    /// The page of a lesson drawn on a board.
    pub const BOARD: Rems = pixels(948.);
    /// A page with a list.
    pub const LIST: Rems = pixels(1240.);

    pub const ALL: [(&str, Rems); 14] = [
        ("CELL", CELL),
        ("FACT", FACT),
        ("FACT_WIDE", FACT_WIDE),
        ("MAP", MAP),
        ("FIELD", FIELD),
        ("PANEL", PANEL),
        ("TEXT", TEXT),
        ("PROMPT", PROMPT),
        ("DETAIL", DETAIL),
        ("DIALOG", DIALOG),
        ("LAYER", LAYER),
        ("SETTINGS", SETTINGS),
        ("BOARD", BOARD),
        ("LIST", LIST),
    ];
}

/// The weight of names and titles.
pub const STRONG: FontWeight = FontWeight::SEMIBOLD;

/// The few ways text looks. A size and a weight always go together.
pub trait TextStyle: Styled + Sized {
    /// The name of a page. One on each page.
    fn text_title(self) -> Self {
        self.text_size(pixels(24.))
            .line_height(pixels(32.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// The name of a section on a page.
    fn text_section(self) -> Self {
        self.text_size(pixels(18.))
            .line_height(pixels(26.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// What a page that is read is larger in, than the rest of the app: its name,
    fn text_lesson(self) -> Self {
        self.text_size(pixels(36.))
            .line_height(pixels(40.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// the name of a chapter of it,
    fn text_chapter(self) -> Self {
        self.text_size(pixels(24.))
            .line_height(pixels(32.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// and its words.
    fn text_reading(self) -> Self {
        self.text_size(pixels(16.)).line_height(pixels(28.))
    }

    /// The name of a panel, a group or a question.
    fn text_heading(self) -> Self {
        self.text_size(pixels(14.))
            .line_height(height::LINE)
            .font_weight(STRONG)
    }

    /// The name of a field.
    fn text_label(self) -> Self {
        self.text_size(pixels(14.))
            .line_height(height::LINE)
            .font_weight(FontWeight::MEDIUM)
    }

    /// Everything else.
    fn text_body(self) -> Self {
        self.text_size(pixels(14.)).line_height(height::LINE)
    }

    /// Types, units and second lines. Never for something one has to read.
    fn text_small(self) -> Self {
        self.text_size(pixels(12.)).line_height(pixels(18.))
    }

    /// SQL, addresses and values from a tree.
    fn text_code(self, cx: &App) -> Self {
        use gpui_kit::component::ActiveTheme as _;
        self.font_family(cx.theme().mono_font_family.clone())
            .text_size(pixels(12.))
            .line_height(pixels(18.))
    }
}

impl<T: Styled> TextStyle for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scale_grows_in_steps_that_can_be_seen_and_that_land_on_whole_pixels() {
        for (name, scale) in [
            ("space", &space::ALL[..]),
            ("height", &height::ALL),
            ("width", &width::ALL),
        ] {
            for pair in scale.windows(2) {
                assert!(pair[1].1.0 >= pair[0].1.0 + 2. / 16., "{name}: {pair:?}");
            }
            for (step, size) in scale {
                assert_eq!((size.0 * 16.) % 2., 0., "{name}::{step}");
            }
        }
    }
}
