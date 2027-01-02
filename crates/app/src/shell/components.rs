//! Every shared component in every state it can have, on one screen (Cmd+K, "Components").
//!
//! For whoever builds a tool: look here first. It is also what `tests/components.rs` tries out, and
//! that test fails when a public piece of `ui/` is missing here.

use super::sample_grid::{self, Sample};
use super::sample_queries;
use super::sample_query;
use super::sample_rows;
use crate::clock;
use crate::ui::access::{self, Report};
use crate::ui::cards;
use crate::ui::compare::{Comparison, Line};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{
    Filter, Offered, Taken, Tick, Tone, Touch, Way, badge, chip_search, filters, folder_tabs, full_segments,
    icon_button, line_icon, offer_list, open_chip, production, search_buttons, search_field, segments, tight_views,
    views, write_chips,
};
use crate::ui::course::{At, Stop};
use crate::ui::cover::cover;
use crate::ui::desk;
use crate::ui::details::{self, Field, Head, Value};
use crate::ui::diagram::diagram;
use crate::ui::dialog;
use crate::ui::fact_list::{FactLine, FactList, Followed, Picked};
use crate::ui::facts::{Fact, Facts};
use crate::ui::files::{FileLine, Look, Still, Stills, file_grid, file_list, file_picture};
use crate::ui::form::Form;
use crate::ui::graph::{Graph, Hue};
use crate::ui::grid::{Grid, GridEvent};
use crate::ui::header::Header;
use crate::ui::listing::{self, Act, Item, Listing, ListingEvent};
use crate::ui::note::Note;
use crate::ui::outline::{self, Node};
use crate::ui::page::{Page, Section, Setting};
use crate::ui::prompt::{self, Confirm};
use crate::ui::roles::roles;
use crate::ui::row::{Row, boxed_list, group_heading, group_name, tick_box};
use crate::ui::rows_file::{self, Exporter};
use crate::ui::search_list::page_head;
use crate::ui::split::{Span, Split};
use crate::ui::time_card::{Chose, TimeCard};
use crate::ui::tokens::{TextStyle as _, height, space, width};
use crate::ui::toolbar::{Selection, Toolbar};
use crate::ui::turn;
use crate::ui::{self, handler, notice, states};
use cloud_core::denied::{Sort, Unread};
use cloud_core::explain;
use cloud_core::learn::{Block, Cover};
use cloud_core::logging::read::Time;
use cloud_core::run::Change;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, Hsla, Image, ImageFormat, Rems, Role, ScrollHandle,
    SharedString, TestSupportExt as _, Window, div,
};
use time::{Duration, OffsetDateTime};

/// Longer than any place it is put in.
pub const LONG: &str = "a-name-that-somebody-made-far-too-long-for-any-place-in-which-it-could-ever-be-shown-by-a-list-or-a-panel-of-this-app-europe-west1-archive";

/// More folders than are shown at once.
const DEEP: &str = "gs://northwind-media-assets/campaigns/2026/harbour/films/";

/// A drawn sunrise, so that no photo has to be carried along.
const SUNRISE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="640">
<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#25406b"/>
<stop offset="0.6" stop-color="#e58a5c"/><stop offset="1" stop-color="#f6c98a"/></linearGradient></defs>
<rect width="1200" height="640" fill="url(#s)"/><circle cx="820" cy="400" r="70" fill="#fff1cf"/>
<rect y="430" width="1200" height="210" fill="#1d3557"/><path d="M180 430l60-150 20 150z" fill="#0f2138"/></svg>"##;

fn looks(cx: &App) -> Vec<Look> {
    let sunrise = Image::from_bytes(ImageFormat::Svg, SUNRISE.as_bytes().to_vec());
    let still = sunrise.to_image_data(cx.svg_renderer()).map(|image| {
        Look::Here(Still {
            image,
            length: Some("0:42".into()),
        })
    });
    vec![still.unwrap_or(Look::Icon), Look::Coming, Look::Icon]
}

fn film_files(n: usize) -> Vec<FileLine> {
    let line = |i: usize| FileLine {
        icon: IconName::Film,
        name: match i {
            0 => "harbour-at-dawn.mp4".into(),
            1 => LONG.into(),
            _ => format!("harbour-{i}.mp4").into(),
        },
        detail: "3.5 MB".into(),
    };
    (0..n).map(line).collect()
}

pub struct Components {
    focus: FocusHandle,
    search: Entity<InputState>,
    /// One for each header: two boxes on one state would trap the Tab key.
    finds: [Entity<InputState>; 2],
    field: Entity<InputState>,
    chips: Entity<TextareaState>,
    offers: ScrollHandle,
    way: usize,
    filter: Option<usize>,
    part: usize,
    tab: usize,
    row: usize,
    ticked: [bool; 3],
    selected: bool,
    on: bool,
    split: Split,
    time: Entity<TimeCard>,
    listing: Entity<Listing>,
    wrapped: Entity<Listing>,
    two_lines: Entity<Listing>,
    columns: Entity<Listing>,
    known: Entity<FactList>,
    grid: Entity<Grid<Sample>>,
    exporter: Entity<Exporter>,
    query: Entity<sample_query::Sample>,
    query_shown: bool,
    queries: Entity<sample_queries::Sample>,
    /// A picture that is there, one that is on its way, and a file without one.
    stills: Entity<Stills>,
    later: Entity<SharedString>,
    /// What the last click did, so that it can be seen, and tested, that each one works.
    said: SharedString,
}

/// One line of each sort.
fn some_facts(cx: &mut Context<FactList>) -> FactList {
    let line = |name: &str, value: &str| FactLine {
        name: name.into(),
        value: value.into(),
        ..FactLine::default()
    };
    let first = vec![
        line("Address", "gs://northwind-exports/orders.csv"),
        FactLine {
            exact: Some("18,359 bytes".into()),
            raw: Some("18359".into()),
            ..line("Size", "17.9 KB")
        },
    ];
    let second = vec![
        FactLine {
            tone: Some(Tone::Warning),
            note: Some("Also without signing in.".into()),
            ..line("Public", "Everybody on the internet")
        },
        FactLine {
            tone: Some(Tone::Danger),
            way: Some(("Show this role", "roles/owner".into())),
            ..line("Role", "Owner")
        },
        FactLine {
            code: true,
            ..line("Condition", "request.time < timestamp(\"2027-01-16T00:00:00Z\")")
        },
    ];
    let third = vec![
        FactLine {
            code: true,
            wide: true,
            ..line(
                "Message",
                "DeadlineExceeded: no answer after 30 s\n  at charge (payment.ts:88)\n  at pay (order.ts:41)",
            )
        },
        FactLine {
            code: true,
            note: Some("resource.labels.service_name".into()),
            menu: vec!["Show only", "Hide", "Copy"],
            ..line("Service name", "checkout-api")
        },
    ];
    let mut list = FactList::new(cx);
    let groups = vec![
        ("File".to_string(), first),
        ("To check".to_string(), second),
        ("A line of a log".to_string(), third),
    ];
    list.show(groups, "What is known, as an example", cx);
    list
}

impl Components {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let listing = cx.new(|cx| {
            let mut listing = Listing::new("Backups", backup_heads(), window, cx).whole();
            listing.set_rows(backups(), cx);
            listing
        });
        cx.subscribe(&listing, |this, _, event, cx| match event {
            ListingEvent::Open { row } => this.say(format!("Opened {row}"), cx),
            ListingEvent::Clicked { row } => this.say(format!("Clicked {row}"), cx),
            ListingEvent::Act { row, act } => this.say(format!("{act} {row}"), cx),
            _ => {}
        })
        .detach();
        let time = cx.new(|cx| {
            let mut card = TimeCard::new(window, cx);
            let clock = (crate::clock::now(), time::UtcOffset::UTC);
            card.stand_at(Time::default(), clock, window, cx);
            card
        });
        cx.subscribe(&time, |this, _, chose: &Chose, cx| match chose {
            Chose::Time(time) => this.say(format!("Chose {}", time.key()), cx),
            Chose::Nothing => this.say("Nothing chosen", cx),
        })
        .detach();
        let wrapped = cx.new(|cx| {
            let heads = listing::heads_led(&["Source", "Message"]);
            let mut listing = Listing::new("Lines of a log", heads, window, cx).whole();
            listing.set_lines(height::WRAPPED_ROW, true, cx);
            listing.set_marks(vec!["timeout".into()], cx);
            listing.set_rows(long_lines(), cx);
            listing
        });
        let two_lines = cx.new(|cx| {
            let heads = listing::heads_led(&["Job", "State"]);
            let mut listing = Listing::new("Nightly jobs", heads, window, cx).whole();
            listing.set_lines(height::TWO_LINE_ROW, false, cx);
            listing.set_rows(described(), cx);
            listing.set_ticks(Some(Default::default()), cx);
            listing
        });
        cx.subscribe(&two_lines, |this, listing, event, cx| {
            if let ListingEvent::Tick { row } = event {
                this.say(format!("Ticked {row}"), cx);
                listing.update(cx, |l, cx| l.set_ticks(Some([row.clone()].into()), cx));
            }
        })
        .detach();
        let known = cx.new(some_facts);
        cx.subscribe(&known, |this, _, Followed(target), cx| {
            this.say(format!("Followed {target}"), cx)
        })
        .detach();
        cx.subscribe(&known, |this, _, Picked { fact, entry }, cx| {
            this.say(format!("{entry} of fact {fact}"), cx)
        })
        .detach();
        let grid = cx.new(|cx| {
            let mut grid = Grid::with(Sample, true, window, cx);
            grid.show((), sample_grid::rows(), false, cx);
            grid
        });
        cx.subscribe(&grid, |this, grid, event, cx| match event {
            GridEvent::Sort(sort) => grid.update(cx, |g, cx| {
                g.set_sort(sort.clone(), cx);
                g.sort_held(sort.clone(), cx)
            }),
            GridEvent::Asked(asked) => this.say(asked.clone(), cx),
            GridEvent::More => {}
        })
        .detach();
        Self {
            grid,
            exporter: cx.new(|_| Exporter::default()),
            query: cx.new(|cx| sample_query::Sample::new(window, cx)),
            query_shown: false,
            queries: cx.new(|cx| sample_queries::Sample::new(window, cx)),
            wrapped,
            two_lines,
            columns: cx.new(|cx| {
                let mut listing = Listing::new("Backups in a column", backup_heads(), window, cx);
                listing.show_as(Some(|row| row.item(1).clone()), cx);
                listing.set_rows(backups(), cx);
                listing
            }),
            focus: cx.focus_handle(),
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Search tables")),
            field: cx.new(|cx| InputState::new(window, cx).default_value("orders-copy")),
            offers: ScrollHandle::new(),
            chips: cx.new(|cx| {
                let field = TextareaState::new(window, cx).placeholder("Search the log");
                field.auto_grow(1, 6).submit_on_enter(true)
            }),
            stills: cx.new(|cx| Stills::new(looks(cx), cx)),
            later: cx.new(|_| "about 1,204 rows".into()),
            way: 0,
            filter: None,
            part: 0,
            tab: 0,
            finds: [0, 1].map(|_| cx.new(|cx| InputState::new(window, cx))),
            row: 1,
            ticked: [false; 3],
            selected: false,
            on: true,
            split: Split::right("piece-split", cx),
            known,
            time,
            listing,
            said: "Nothing was clicked yet".into(),
        }
    }

    fn say(&mut self, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.said = what.into();
        cx.notify();
    }

    /// A button that says that it was clicked.
    fn saying(&self, button: Button, what: &'static str, cx: &mut Context<Self>) -> Button {
        button.on_click(cx.listener(move |this, _, _, cx| this.say(what, cx)))
    }

    fn tokens(&self, cx: &App) -> Section {
        let accent = roles(cx).accent;
        let bar = move |wide: Rems, high: Rems| div().w(wide).h(high).flex_none().bg(accent);
        let scale = |name: &'static str, steps: &[(&'static str, Rems)], draw: &dyn Fn(Rems) -> Div| {
            specimen(name, cx).children(steps.iter().map(|(step, size)| {
                h_flex()
                    .gap(space::MD)
                    .child(div().w(space::XXL * 3.).text_small().child(*step))
                    .child(
                        div()
                            .w(space::XXL * 2.)
                            .text_small()
                            .font_features(ui::tabular())
                            .child(format!("{} px", size.0 * 16.)),
                    )
                    .child(draw(*size))
            }))
        };
        let swatch = |name: &'static str, colour: Hsla| {
            v_flex()
                .gap(space::XS)
                .child(
                    div()
                        .w(space::XXL * 3.)
                        .h(space::XXL)
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(colour),
                )
                .child(div().text_small().child(name))
        };
        let (t, r) = (cx.theme(), roles(cx));
        Section::new("Tokens")
            .about("What everything below is made of. A view names a token, and never writes a number or a colour.")
            .child(scale("space", &space::ALL, &|size| bar(size, space::MD)))
            .child(scale("height", &height::ALL, &|size| bar(space::XL, size)))
            .child(scale("width", &width::ALL, &|size| bar(size * 0.4, space::SM)))
            .child(
                specimen("Text", cx)
                    .child(div().text_title().child("text_title: Commerce main"))
                    .child(div().text_section().child("text_section: Backups"))
                    .child(div().text_heading().child("text_heading: Select what to delete"))
                    .child(div().text_label().child("text_label: Storage class"))
                    .child(div().text_body().child("text_body: 1,204 rows, all loaded"))
                    .child(div().text_small().child("text_small: TIMESTAMP"))
                    .child(div().text_code(cx).child("text_code: SELECT * FROM Orders")),
            )
            .child(
                specimen("Colours", cx).child(
                    h_flex()
                        .flex_wrap()
                        .gap(space::MD)
                        .child(swatch("background", t.background))
                        .child(swatch("card", r.card))
                        .child(swatch("popover", t.popover))
                        .child(swatch("hover", t.list_hover))
                        .child(swatch("chosen", t.list_active))
                        .child(swatch("foreground", t.foreground))
                        .child(swatch("muted text", t.muted_foreground))
                        .child(swatch("quiet", r.quiet))
                        .child(swatch("accent", r.accent))
                        .child(swatch("primary", t.primary))
                        .child(swatch("good", t.success))
                        .child(swatch("warning", t.warning))
                        .child(swatch("danger", t.danger))
                        .child(swatch("danger fill", r.danger_fill)),
                ),
            )
    }

    fn controls(&self, window: &Window, cx: &mut Context<Self>) -> Section {
        let view = cx.weak_entity();
        let narrow = view.clone();
        let main = self.saying(Button::new("main").fitted().primary().label("Upload"), "Upload", cx);
        let plain = self.saying(
            Button::new("plain").fitted().outline().label("Download"),
            "Download",
            cx,
        );
        let delete = self.saying(
            Button::new("deleting").fitted().danger().label("Delete 2 files"),
            "Delete",
            cx,
        );
        let icon = self.saying(icon_button("copying", IconName::Copy, "Copy the address"), "Copied", cx);
        Section::new("Controls")
            .about("One filled button on a screen, and it names what it does.")
            .child(
                specimen("Buttons", cx).child(
                    line()
                        .child(main)
                        .child(plain)
                        .child(delete)
                        .child(icon)
                        .child(
                            Button::new("off")
                                .fitted()
                                .outline()
                                .label("Switched off")
                                .disabled(true),
                        )
                        .child(Button::new("works").fitted().outline().label("Working").loading(true)),
                ),
            )
            .child(specimen("views", cx).child(views(
                "parts",
                ["Overview", "Backups", "Activity"].into_iter().enumerate(),
                self.part,
                cx.listener(|this, part: &usize, _, cx| {
                    this.part = *part;
                    this.say(format!("Part {part}"), cx);
                }),
            )))
            .child(specimen("tight_views", cx).child(tight_views(
                "tight-parts",
                ["Overview", "Backups", "Activity"].into_iter().enumerate(),
                self.part,
                cx.listener(|this, part: &usize, _, cx| {
                    this.part = *part;
                    this.say(format!("Part {part}"), cx);
                }),
            )))
            .child(
                specimen("chip_search, search_buttons, write_chips, open_chip", cx).child({
                    let (field, view) = (self.chips.clone(), view.clone());
                    let touched = move |touch: Touch, window: &mut Window, cx: &mut App| {
                        if let Touch::Change(at) = &touch {
                            open_chip(&field, at.clone(), window, cx);
                        }
                        view.update(cx, |this, cx| this.say(format!("{touch:?}"), cx)).ok();
                    };
                    let star = icon_button("chips-star", IconName::Star, "Save this search").xsmall();
                    let search = chip_search("chips", &self.chips, "Search with chips", touched, cx)
                        .addon(search_buttons([star]));
                    let field = self.chips.clone();
                    let write =
                        Button::new("write-chips")
                            .fitted()
                            .label("Write two chips")
                            .on_click(move |_, window, cx| {
                                let parts = vec![
                                    (0..15, "Errors and worse".to_string()),
                                    (16..24, "\"deadline\"".to_string()),
                                ];
                                write_chips(&field, "severity>=ERROR deadline ", parts, window, cx);
                            });
                    line().child(div().w(width::TEXT).child(search)).child(write)
                }),
            )
            .child(specimen("offer_list, Offered, Taken", cx).child({
                let row = |group, name: &'static str, said: &'static str| Offered {
                    group,
                    name: name.into(),
                    code: group != "Filters",
                    end: (group == "Filters").then(|| "12".into()),
                    said: said.into(),
                    remove: (group == "Saved").then(|| "Remove the saved search Payment errors".into()),
                };
                let rows = vec![
                    row("Recent", "severity>=ERROR", "Recent search: severity>=ERROR"),
                    row("Saved", "Payment errors", "Saved search: Payment errors"),
                    row("Filters", "Errors and worse", "Errors and worse: 12 of the lines read"),
                ];
                let view = view.clone();
                let taken = move |taken: Taken, _: &mut Window, cx: &mut App| {
                    view.update(cx, |this, cx| this.say(format!("{taken:?}"), cx)).ok();
                };
                let list = offer_list("offers", rows, Some(1), &self.offers, taken, window, cx);
                // The list hangs below its field. Here it hangs below an empty line.
                div()
                    .h(height::PICTURE)
                    .child(div().relative().w(width::TEXT).child(list))
            }))
            .child(specimen("segments with icons", cx).child(segments(
                "pictured",
                [
                    (false, Way::pictured("As columns", IconName::Columns3)),
                    (true, Way::pictured("As a list", IconName::List)),
                ],
                false,
                |_, _, _| {},
            )))
            .child(
                specimen("segments over the whole width", cx).child(div().w(width::TEXT).child(full_segments(
                    "full-ways",
                    ["5 min", "1 hour", "1 day"].into_iter().enumerate(),
                    1,
                    |_, _, _| {},
                ))),
            )
            .child(specimen("segments", cx).child(segments(
                "ways",
                ["Data", "Schema", "DDL"].into_iter().enumerate(),
                self.way,
                move |way, _, cx| {
                    view.update(cx, |this, cx| {
                        this.way = *way;
                        this.say(format!("Way {way}"), cx);
                    })
                    .ok();
                },
            )))
            .child(
                specimen("filters", cx).child(filters(
                    "filters",
                    "Worth a look",
                    [
                        ("Public", 1, false),
                        ("Outside your domains", 1204, true),
                        ("Deleted accounts", 0, false),
                    ]
                    .into_iter()
                    .zip(["filter-public", "filter-outside", "filter-deleted"])
                    .enumerate()
                    .map(|(value, ((name, found, least), id))| Filter {
                        value,
                        id,
                        name,
                        found,
                        least,
                    }),
                    self.filter,
                    move |filter, _, cx| {
                        narrow
                            .update(cx, |this, cx| {
                                this.filter = filter;
                                this.say(format!("Filter {filter:?}"), cx);
                            })
                            .ok();
                    },
                    cx,
                )),
            )
            .child(
                specimen("search_field", cx).child(div().max_w(width::TEXT).child(search_field(
                    &self.search,
                    "Search tables",
                    cx,
                ))),
            )
            .child(specimen("page_head", cx).child(page_head(
                "Tables",
                handler(cx, |this: &mut Self, _, cx| this.say("Back", cx)),
                cx,
            )))
            .child(
                specimen("line_icon", cx).child(
                    h_flex()
                        .items_start()
                        .gap(space::SM)
                        .max_w(width::TEXT)
                        .text_body()
                        .child(line_icon(IconName::Info))
                        .child(
                            "Stands beside the first line, also when the text goes on for several lines like this one.",
                        ),
                ),
            )
            .child(
                specimen("badge", cx).child(
                    line()
                        .child(production(cx))
                        .child(badge(Tone::Warning, "Public", cx))
                        .child(badge(Tone::Good, "Ready", cx))
                        .child(badge(Tone::Quiet, "Standard", cx)),
                ),
            )
    }

    fn rows(&self, cx: &mut Context<Self>) -> Section {
        let keyboard = self.row;
        let rows = [
            Row::new("piece-row-0", "Commerce", "Commerce, folder")
                .icon(IconName::Folder)
                .open(true)
                .end("3"),
            Row::new("piece-row-1", "Orders", "Orders, 1,204 rows")
                .icon(IconName::Table2)
                .depth(1)
                .end("1,204"),
            Row::new("piece-row-2", LONG, LONG)
                .icon(IconName::Table2)
                .depth(1)
                .end("18"),
            Row::new(
                "piece-row-3",
                "Orders of today",
                "Orders of today, saved 12 minutes ago",
            )
            .icon(IconName::FileCode)
            .below("SELECT * FROM Orders WHERE CreatedAt > CURRENT_DATE()")
            .button(icon_button("row-more", IconName::Ellipsis, "More about Orders of today").xsmall()),
        ];
        let rows: Vec<_> = rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                row.chosen(i == self.row)
                    .keyboard(i == keyboard)
                    .draw(cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.row = i;
                        this.say(format!("Row {i}"), cx);
                    }))
            })
            .collect();
        let ticks = self.ticked.iter().enumerate().map(|(i, on)| {
            let view = cx.entity();
            div()
                .id(("piece-tick", i))
                .test_support()
                .group("piece-tick")
                .size(height::row())
                .child(
                    Tick::new(
                        i,
                        format!("Select row {}", i + 1),
                        div().text_body().child((i + 1).to_string()),
                    )
                    .group("piece-tick")
                    .selected(*on, self.ticked.iter().filter(|t| **t).count() > 1)
                    .on_click(move |_, cx| {
                        view.update(cx, |this, cx| {
                            this.ticked[i] = !this.ticked[i];
                            cx.notify();
                        })
                    }),
                )
        });
        let ticks: Vec<_> = ticks.collect();
        let boxed = [("Error", true), ("Warning", false)].map(|(name, on)| {
            let spoken = format!("{name}, {}", if on { "ticked" } else { "not ticked" });
            let line = Row::new(ui::id(format!("piece-boxed-{name}")), name, spoken)
                .role(Role::CheckBox)
                .icon(tick_box(on, cx))
                .boxed()
                .chosen(on);
            line.draw(cx).into_any_element()
        });
        let folds = [("Time range", true), ("Source", false)].map(|(name, open)| {
            Row::new(ui::id(format!("piece-fold-{name}")), name, name)
                .fold_last(open)
                .draw(cx)
        });
        Section::new("Rows")
            .about("Click one: it is chosen, and the ring shows where the keyboard is.")
            .child(
                specimen("Row, group_name and group_heading", cx).child(
                    v_flex()
                        .w_full()
                        .max_w(width::TEXT)
                        .child(group_name("Yours", cx))
                        .child(group_heading("Tables", cx))
                        .children(rows),
                ),
            )
            .child(specimen("Tick", cx).child(h_flex().gap(space::LG).children(ticks)))
            .child(
                specimen("boxed_list with tick_box, and a group that folds", cx).child(
                    v_flex()
                        .w_full()
                        .max_w(width::TEXT)
                        .gap(space::SM)
                        .children(folds)
                        .child(boxed_list(boxed, cx)),
                ),
            )
    }

    fn details(&self, cx: &mut Context<Self>) -> Section {
        let step = |id, icon, name, cx: &mut Context<Self>| {
            icon_button(id, icon, name).on_click(cx.listener(move |this, _, _, cx| this.say(name, cx)))
        };
        let buttons = [
            step("piece-before", IconName::ChevronUp, "The row before", cx),
            step("piece-after", IconName::ChevronDown, "The next row", cx),
            step("piece-close", IconName::X, "Close the details", cx),
        ];
        let copy = icon_button("copy-field", IconName::Copy, "Copy: OrderId").xsmall();
        Section::new("Details")
            .about("One row or one file. A field without a value stays in its place.")
            .child(
                specimen("Head, group and Field", cx).child(
                    v_flex()
                        .w_full()
                        .max_w(width::PROMPT)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            buttons
                                .into_iter()
                                .fold(Head::new("piece-head", LONG).icon(IconName::Table2), Head::button),
                        )
                        .child(
                            Field::new("field-id", "OrderId", Value::text("8c1f2a90"))
                                .tip("8c1f2a90-44de-4b8c-9d1b-0a6c5e7f3b21")
                                .kind("STRING(36)")
                                .end(copy)
                                .chosen(true)
                                .keyboard(true)
                                .draw(cx),
                        )
                        .child(
                            Field::new("field-null", "CancelledAt", Value::Null)
                                .kind("TIMESTAMP")
                                .end(icon_button("copy-null", IconName::Copy, "Copy: CancelledAt").xsmall())
                                .draw(cx),
                        )
                        .child(
                            Field::new("field-empty", "Comment", Value::text(""))
                                .kind("STRING(MAX)")
                                .draw(cx),
                        )
                        .child(
                            Field::new("field-long", LONG, Value::text(LONG))
                                .note("Cut off at 140 letters")
                                .draw(cx),
                        )
                        .child(
                            Field::new("field-public", "Access", Value::text("Public"))
                                .tone(Tone::Warning)
                                .note("Everybody on the internet can open this file")
                                .draw(cx),
                        )
                        .child(details::group("piece-group", "Total", cx))
                        .child(
                            Field::new("field-open", "total", Value::text("2 parts"))
                                .open(true)
                                .draw(cx),
                        )
                        .child(
                            Field::new("field-part", "currency", Value::Code("\"EUR\"".into()))
                                .depth(1)
                                .draw(cx),
                        ),
                ),
            )
            .child(
                specimen("FactList and FactLine", cx).child(
                    div()
                        .w_full()
                        .max_w(width::PROMPT)
                        .h(space::XXL * 16.)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(self.known.clone()),
                ),
            )
    }

    fn toolbars(&self, cx: &mut Context<Self>) -> Section {
        let clear = handler(cx, |this: &mut Self, _, cx| {
            this.selected = false;
            this.say("Cleared", cx);
        });
        let act =
            |id, name, cx: &mut Context<Self>| self.saying(Button::new(id).fitted().outline().label(name), name, cx);
        let selection = Selection::new("2 files selected", clear)
            .actions([act("piece-copy", "Copy", cx), act("piece-move", "Move", cx)]);
        let select = Button::new("select-two")
            .fitted()
            .outline()
            .label("Select two")
            .on_click(cx.listener(|this, _, _, cx| {
                this.selected = true;
                this.say("Selected", cx);
            }));
        Section::new("Toolbar")
            .about("Something selected turns the bar into what can be done with it. Nothing below moves.")
            .child(
                specimen("header::Header", cx).child(
                    Header::new("piece-header-tabs")
                        .tabs(folder_tabs(
                            "piece-tabs",
                            ["Jobs", "Queues"].into_iter().enumerate(),
                            self.tab,
                            cx.listener(|this, tab: &usize, _, cx| {
                                this.tab = *tab;
                                this.say(format!("Tab {tab}"), cx);
                            }),
                        ))
                        .search(div().id("piece-header-search").test_support().child(search_field(
                            &self.finds[0],
                            "Find a job",
                            cx,
                        )))
                        .right(
                            div()
                                .id("piece-header-export")
                                .test_support()
                                .child(act("piece-export", "Export", cx)),
                        ),
                ),
            )
            .child(
                specimen("Toolbar", cx).child(
                    Toolbar::new("piece-toolbar")
                        .left(act("piece-list", "Files", cx))
                        .left(act("piece-access", "Access", cx))
                        .right(select)
                        .selection(self.selected.then_some(selection)),
                ),
            )
    }

    fn notes(&self, cx: &mut Context<Self>) -> Section {
        let help = self.saying(Button::new("note-help").fitted().label("Try again"), "Try again", cx);
        Section::new("Notes")
            .about("Beside the thing they are about. The words say it too, never the colour alone.")
            .child(
                specimen("Note", cx)
                    .child(Note::new(
                        "note-quiet",
                        Tone::Quiet,
                        "The version from 3 December 2026, 14:05",
                    ))
                    .child(
                        Note::new(
                            "note-warning",
                            Tone::Warning,
                            "Google Cloud had a problem. Showing what was loaded 4 minutes ago.",
                        )
                        .role(Role::Status)
                        .strip()
                        .button(help),
                    )
                    .child(
                        Note::new(
                            "note-danger",
                            Tone::Danger,
                            "This bucket keeps nothing that is deleted.",
                        )
                        .title("These files cannot be restored")
                        .role(Role::Alert),
                    )
                    .child(
                        Note::new(
                            "note-code",
                            Tone::Warning,
                            "CREATE INDEX OrdersByStatus ON Orders(Status)",
                        )
                        .title("An index could make this faster")
                        .code(),
                    ),
            )
    }

    fn access(&self, cx: &mut Context<Self>) -> Section {
        let again = handler(cx, |this: &mut Self, _, cx| this.say("Again", cx));
        let place = |sort, name: &str, id: &str| Unread {
            sort,
            name: name.into(),
            id: id.into(),
            permission: Some("resourcemanager.folders.getIamPolicy".into()),
            why: "You need resourcemanager.folders.getIamPolicy.".into(),
        };
        let report = Report {
            what: "who has access",
            places: vec![
                place(Sort::Folder, "Products", "folders/4188"),
                place(Sort::Organization, "northwind.example", "organizations/480011223344"),
            ],
        };
        let line = "Roles inherited from 1 folder and 1 organisation are not shown.";
        Section::new("Missing access")
            .about("One line says what is missing. Each place and permission is in the details.")
            .child(
                specimen("Some of it", cx)
                    .child(Note::new("piece-gap", Tone::Warning, line).button(report.details_button("piece-details")))
                    .child(access::mark("piece-lock", "Inherited roles unknown", cx)),
            )
            .child(
                specimen("All of it", cx).child(div().w_full().h(space::XXL * 10.).child(access::barred(
                    "piece-barred",
                    "You can't see who has access",
                    &report,
                    &again,
                    cx,
                ))),
            )
    }

    fn lessons(&self, cx: &mut Context<Self>) -> Section {
        let turn = cloud_core::learn::lessons()
            .iter()
            .flat_map(|l| &l.sections)
            .flat_map(|s| &s.blocks)
            .find_map(|b| match b {
                Block::Turn(turn) => Some(turn),
                Block::Prose(_) | Block::Diagram(_) => None,
            })
            .expect("a lesson asks something");
        let drawn = |lesson: &str| &cloud_core::learn::drawings(lesson)[0];
        let right = turn.choices.iter().position(|c| c.right);
        let opened = handler(cx, |this: &mut Self, _, cx| this.say("Opened the long lesson", cx));
        let long = "A lesson with a name so long that it has to go on to a second line";
        let leaf = |id: &'static str, name: &'static str, node, chosen| outline::leaf(id, name, name, node, chosen, cx);
        let lessons = vec![
            leaf("story-leaf-done", "A lesson that is done", Node::Done, false).into_any_element(),
            leaf("story-leaf-open", "The one that is open", Node::Number(2), true).into_any_element(),
            leaf("story-leaf-long", long, Node::Number(3), false)
                .on_click(move |_, window, cx| opened(window, cx))
                .into_any_element(),
        ];
        let level = outline::folder("story-folder", "A level", "A level", None, cx);
        let levels = vec![outline::branch(level, lessons, cx).into_any_element()];
        let count = Some("1 of 3 done".to_string());
        let root = outline::folder("story-tree", "A course", "A course, 1 of 3 lessons done", count, cx);
        let tree = v_flex()
            .w_full()
            .max_w(width::PANEL)
            .child(outline::branch(root, levels, cx));
        Section::new("Lessons")
            .about("The pictures of the courses, a lesson on the route, and a question inside a lesson.")
            .child(specimen("turn", cx).child(turn::turn(1, turn, None, |_, _, _| {}, cx)))
            .child(specimen("turn, answered", cx).child(turn::turn(2, turn, right, |_, _, _| {}, cx)))
            .child(specimen("diagram", cx).child(diagram(
                "piece-diagram".into(),
                drawn("iam/sam-cannot-open-a-file"),
                "Sam at a closed gate, outside a bucket that holds a file.",
                true,
                cx,
            )))
            .child(specimen("diagram, before the answer", cx).child(diagram(
                "piece-diagram-asked".into(),
                &cloud_core::learn::drawings("iam/sam-cannot-open-a-file")[2],
                "Two buckets, and what the role on one of them reaches.",
                false,
                cx,
            )))
            .child(specimen("diagram, a table", cx).child(diagram(
                "piece-diagram-table".into(),
                drawn("spanner/what-is-a-database"),
                "A small table with one row lit.",
                true,
                cx,
            )))
            .child(
                specimen("cover", cx).child(
                    h_flex()
                        .flex_wrap()
                        .gap(space::LG)
                        .child(cover("story-access", Cover::Access, cx))
                        .child(cover("story-copies", Cover::Copies, cx))
                        .child(cover("story-lines", Cover::Lines, cx))
                        .child(cover("story-zero", Cover::Zero, cx))
                        .child(cover("story-files", Cover::Files, cx))
                        .child(cover("story-query", Cover::Query, cx))
                        .child(cover("story-images", Cover::Images, cx))
                        .child(cover("story-timetable", Cover::Timetable, cx)),
                ),
            )
            .child(specimen("folder, leaf and branch", cx).child(tree))
            .child(
                specimen("part and lined", cx).child(
                    v_flex()
                        .w_full()
                        .max_w(width::PANEL)
                        .child(outline::lined(
                            outline::part("story-part-now", "The part being read", true, cx),
                            true,
                            cx,
                        ))
                        .child(outline::lined(
                            outline::part("story-part", "A part further down", false, cx),
                            false,
                            cx,
                        )),
                ),
            )
            .child(
                specimen("Stop", cx).child(
                    v_flex()
                        .w_full()
                        .max_w(width::TEXT)
                        .child(Stop::new("story-done", 1, "A lesson that is done", At::Done).note("2 min"))
                        .child(Stop::new("story-next", 2, "The one to go on with", At::Next).note("3 min"))
                        .child(
                            Stop::new("story-later", 3, "One for later", At::Later)
                                .note("3 min")
                                .last(true),
                        ),
                ),
            )
    }

    fn around(&self, cx: &mut Context<Self>) -> Section {
        let says = |what: &'static str| handler(cx, move |this: &mut Self, _, cx| this.say(what, cx));
        let (roles, all, log) = (
            says("Read the roles again"),
            says("Read everything again"),
            says("Read the log again"),
        );
        let signed_out = CloudError::new(ErrorKind::SignedOut, "no credentials");
        let one = [(
            "gap-roles",
            Some("The roles could not be read.".to_string()),
            "gap-roles-again",
            &roles,
        )];
        let two = [
            (
                "gap-keys",
                Some("The keys are from 14:05.".to_string()),
                "gap-keys-again",
                &all,
            ),
            ("gap-whole", None, "gap-whole-again", &all),
            (
                "gap-groups",
                Some("The members of 2 groups could not be read.".to_string()),
                "gap-groups-again",
                &all,
            ),
        ];
        let read = clock::now() - Duration::minutes(3);
        let lacks = (
            "below-lacks",
            "Access that comes from a folder above is not in this list.",
        );
        Section::new("Around a list")
            .about("What a list says about itself: what is missing or old in one bar, how much it has, and below it what it never has and when it was read.")
            .child(
                specimen("one_bar", cx)
                    .children(desk::one_bar(one, ("gap-all-of-one", "gap-all-of-one-again", &all), None))
                    .children(desk::one_bar(two, ("gap-all", "gap-all-again", &all), None)),
            )
            .child(specimen("missing_from, helps", cx).child(desk::missing_from(
                "gap-log",
                "The log could not be read: nobody is signed in.",
                ("gap-log-again", "Read the log again", &log),
                desk::helps("gap-log-help", [Some(&signed_out)], &log),
            )))
            .child(specimen("missing", cx).child(desk::missing(
                "gap-sizes",
                "The sizes could not be read.",
                ("gap-sizes-again", &all),
                None,
            )))
            .child(specimen("strip", cx).child(desk::strip(
                "strip-filter",
                Tone::Quiet,
                "Only what changed since Monday.",
            )))
            .child(
                specimen("tally, no_match", cx).child(
                    line()
                        .child(desk::tally("tally-lines", "At least 5,000 lines".into(), cx))
                        .child(desk::tally("tally-none", desk::no_match("No lines", true).into(), cx)),
                ),
            )
            .child(specimen("foot", cx).child(desk::foot(cx).child("3 nodes · Ready")))
            .child(specimen("below", cx).child(desk::below(lacks, read, Some(desk::OPENS), None, cx)))
    }

    fn tables(&self, cx: &mut Context<Self>) -> Section {
        Section::new("Tables")
            .about("Every column sorts and can be made wider. The names lead somewhere, and the arrow keys go through the lines.")
            .child(
                specimen("grid::Grid: any rows, with row_panel::RowPanel beside them on Space", cx).child(
                    div()
                        .id("piece-results")
                        .test_support()
                        .w_full()
                        .h(height::side_row() * 18.)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(self.grid.clone()),
                ),
            )
            .child(
                specimen("rows_file::ask with Exporter: rows to a file, as the tool writes them", cx)
                    .child(Button::new("piece-rows").fitted().label("Export invented rows…").on_click(cx.listener(
                        |this, _, window, cx| rows_file::ask(&this.exporter, sample_rows::Sample, window, cx),
                    )))
                    .child(self.exporter.clone()),
            )
            .child(
                specimen("query::Script, toolbar, format and save: the screen of a query", cx)
                    // The editor keeps Tab for itself, so it is only there when asked for.
                    .child(Button::new("piece-query").fitted().label("Show a query").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.query_shown = !this.query_shown;
                            cx.notify();
                        },
                    )))
                    .when(self.query_shown, |s| {
                        s.child(div().w_full().h(space::XXL * 8.).child(self.query.clone()))
                    }),
            )
            .child(
                specimen("queries::History, and queries::line for a saved one", cx)
                    .child(div().w_full().h(space::XXL * 8.).child(self.queries.clone())),
            )
            .child(specimen("Listing", cx).child(self.listing.clone()))
            .child(specimen("Listing: wrapped lines, marks and a tail", cx).child(self.wrapped.clone()))
            .child(specimen("Listing: a quiet second line", cx).child(self.two_lines.clone()))
            .child(specimen("Listing: as a column, the rest beside it", cx).child(
                div().h(height::side_row() * 6.).child(listing::side_by_side(
                    std::slice::from_ref(&self.columns),
                    states::empty(IconName::MousePointerClick, "Nothing chosen", "One click shows it here.", cx),
                    cx,
                )),
            ))
    }

    fn split(&mut self, window: &Window, cx: &mut Context<Self>) -> Section {
        let pane = |id: &'static str, says: &'static str| {
            div()
                .id(id)
                .test_support()
                .size_full()
                .p(space::MD)
                .text_body()
                .child(says)
        };
        let span = Span {
            first: 20.,
            range: 12.0..32.,
            share: 0.5,
            rest: 7.,
        };
        let (side, work) = (pane("split-side", "The side"), pane("split-work", "The work"));
        let split = self.split.show(span, side, work, window, cx);
        Section::new("Split")
            .about("Drag the line. The side keeps the size it was given, also when the text gets larger.")
            .child(
                specimen("Split", cx).child(
                    div()
                        .w_full()
                        .h(space::XXL * 4.)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(split),
                ),
            )
    }

    fn settings(&self, cx: &mut Context<Self>) -> Section {
        let switch = Switch::new("piece-switch")
            .checked(self.on)
            .accessibility_label("Keep the history")
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.on = *on;
                this.say(if *on { "On" } else { "Off" }, cx);
            }));
        Section::new("Settings")
            .about("Page, Section and Setting make up this very screen as well.")
            .child(Setting::new(
                "Keep the history",
                cloud_core::platform::on_mac(
                    "The last 200 queries of each database stay on this Mac.",
                    "The last 200 queries of each database stay on this computer.",
                ),
                switch,
            ))
            .child(Setting::new(
                LONG,
                "Without room, the control goes below the words.",
                Button::new("piece-change").fitted().outline().label("Change…"),
            ))
    }

    fn questions(&self, cx: &mut Context<Self>) -> Section {
        let weak = cx.weak_entity();
        let after = move |what: &'static str| {
            let view = weak.clone();
            move |_: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| this.say(what, cx)).ok();
            }
        };
        let (delete, name, form) = (after("Deleted"), after("Renamed"), after("Copied to a table"));
        let (picture, three) = (after("Deleted the film"), after("Ran all"));
        let (rest, rolled) = (after("Ran the rest"), after("Rolled back"));
        let stills = self.stills.clone();
        let ask = |id, label| Button::new(id).fitted().outline().label(label);
        let inside = dialog::body()
            .child(dialog::field(
                "Name",
                Input::new(&self.field).aria_label("Name of the copy"),
            ))
            .child(dialog::says(
                "says-good",
                Tone::Quiet,
                "Makes the table orders-copy with 1,204 rows.",
                cx,
            ))
            .child(dialog::says(
                "says-wrong",
                Tone::Danger,
                "A table with this name exists already.",
                cx,
            ))
            .child(dialog::code(
                "piece-code",
                "CREATE TABLE OrdersCopy (\n  OrderId STRING(36) NOT NULL,\n) PRIMARY KEY (OrderId)",
                space::XXL * 4.,
            ))
            .child(dialog::buttons(
                Button::new("piece-cancel").label("Cancel"),
                [Button::new("piece-go").primary().label("Copy the table").disabled(true)],
            ));
        Section::new("Questions")
            .about("The safe answer has the keyboard. The other one says what it does.")
            .child(
                specimen("Confirm, prompt and Form", cx).child(
                    line()
                        .child(ask("ask-delete", "Delete…").on_click(move |_, window, cx| {
                            Confirm::new("Delete 2 files?", "Delete")
                                .danger()
                                .warning("They cannot be restored.")
                                .text("gs://northwind-invoices-eu/2026/05/")
                                .ask(delete.clone(), window, cx)
                        }))
                        .child(ask("ask-name", "Rename…").on_click(move |_, window, cx| {
                            let done = name.clone();
                            let give = move |_, window: &mut Window, cx: &mut App| done(window, cx);
                            prompt::name(
                                "Rename the query",
                                "Name",
                                "Orders of today".into(),
                                "Rename",
                                give,
                                window,
                                cx,
                            )
                        }))
                        .child(ask("ask-form", "Copy the table…").on_click(move |_, window, cx| {
                            let done = form.clone();
                            Form::new("Copy the table", "Copy", |values, _| match values[0].is_empty() {
                                true => Err("Give the copy a name.".into()),
                                false => Ok(format!("Makes the table {}.", values[0])),
                            })
                            .text("Name", "OrdersCopy")
                            .ask(move |_, window, cx| done(window, cx), window, cx)
                        }))
                        .child(ask("ask-picture", "Delete a film…").on_click(move |_, window, cx| {
                            Confirm::new("Delete harbour-at-dawn.mp4?", "Delete")
                                .danger()
                                .warning("This cannot be undone: the bucket keeps no old versions.")
                                .files(film_files(1), 1)
                                .stills(stills.clone())
                                .fact("From", Fact::Place(DEEP.into()))
                                .fact("Size", "3.5 MB")
                                .typed("harbour-at-dawn.mp4")
                                .ask(picture.clone(), window, cx)
                        }))
                        .child(ask("ask-three", "Run again…").on_click(move |_, window, cx| {
                            Confirm::new("Run the 3 statements again?", "Run only the rest")
                                .text("The first one changed 12 rows, which are not saved yet.")
                                .fact("Not saved", "12 rows in Orders")
                                .offer("The first one can be taken back.", "Roll it back", rolled.clone())
                                .or("Run all on top", three.clone())
                                .ask(rest.clone(), window, cx)
                        }))
                        .child(ask("ask-whole", "Show all of a long text").on_click(|_, window, cx| {
                            let text = "rpc error: code = DeadlineExceeded while reading the berth forecast. ";
                            let hide: ui::Handler = std::rc::Rc::new(|window, cx| notice::done("Hidden", window, cx));
                            ui::whole::show("message", text.repeat(30), vec![("Hide", hide)], window, cx)
                        }))
                        .child(
                            ask("ask-notice", "Show a message")
                                .on_click(|_, window, cx| notice::done("Copied the address", window, cx)),
                        )
                        .child(
                            ask("ask-notice-action", "Show one with a button").on_click(|_, window, cx| {
                                let run = |window: &mut Window, cx: &mut App| notice::done("Ran it", window, cx);
                                notice::done_with("Exported 1,204 rows to orders.csv", "Show the file", run, window, cx)
                            }),
                        )
                        .child(ask("ask-notice-failed", "Show a failure").on_click(|_, window, cx| {
                            notice::failed(
                                "Couldn't download manifest-2024.csv: the connection was lost",
                                window,
                                cx,
                            )
                        }))
                        .child(ask("ask-notice-many", "Show five").on_click(|_, window, cx| {
                            notice::failed("Couldn't upload berth-forecast.bin: no permission", window, cx);
                            for name in ["Customers", "Orders", "Payments"] {
                                notice::done(format!("Copied the name {name}"), window, cx);
                            }
                            notice::warn("There is no statement to run", window, cx);
                        })),
                ),
            )
            .child(specimen("dialog: body, field, says, code and buttons", cx).child(inside.max_w(width::PROMPT)))
            .child(
                specimen("compare::Comparison", cx).child(
                    div().w_full().max_w(width::PROMPT).child(
                        Comparison::new("piece-compare", "checkout-api-00008", LONG).lines(
                            vec![
                                differing("Container", "Memory", Change::Changed, "512Mi", "1Gi"),
                                differing("Variable", "NEW_BASKET", Change::Added, "", "on"),
                                differing("Variable", "LEGACY_MODE", Change::Removed, LONG, ""),
                            ],
                            12,
                        ),
                    ),
                ),
            )
            .child(
                specimen("Facts: Text, Place, Address, Folder, Busy, Later and Status", cx).child(
                    div().w_full().max_w(width::PROMPT).child(
                        Facts::default()
                            .fact("Copied to", Fact::Place(DEEP.into()))
                            .fact("Near", Fact::Place("gs://northwind-media-assets/photos/".into()))
                            .fact("Long", Fact::Place(format!("gs://{LONG}/{LONG}/").into()))
                            .fact("Tag beta", Fact::Address {
                                of: "checkout-api-00007".into(),
                                address: "https://beta---checkout-api.example.run.app".into(),
                            })
                            .fact(cloud_core::platform::on_mac("On this Mac", "On this computer"), Fact::Folder("~/Downloads/northwind".into()))
                            .fact("Reaches", Fact::Later(self.later.clone()))
                            .fact("Counting", Fact::Busy("1,204 files so far".into()))
                            .fact("State", Fact::Status(IconName::CircleX, Tone::Danger, "Failed".into()))
                            .fact("Undo", "They can be restored for 7 days, from the bucket's page, by anybody who may write to it."),
                    ),
                ),
            )
            .child(specimen("Facts: wide, for the settings of a page", cx).child(
                Facts::default().wide().fact("Keeps unread", "7 days"),
            ))
            .child(self.files(cx))
    }

    /// The longer explanations: the "?", the card and the first-visit note.
    fn explanations(&self, cx: &mut Context<Self>) -> Div {
        let card = explain::card("looks", "Data").expect("the card of Data");
        let screen = cx.entity();
        let put_away = move |_: &mut Window, cx: &mut App| screen.update(cx, |this, cx| this.say("Note put away", cx));
        v_flex()
            .gap(space::MD)
            .child(specimen("cards::button", cx).child(cards::button(card, Some("3 rows".into()), cx)))
            .child(specimen("cards::body", cx).child(div().w(width::PANEL).child(cards::body(card, None, cx))))
            .child(specimen("cards::note", cx).child(cards::note(card, put_away, cx)))
    }

    /// The files that a question is about.
    fn files(&self, cx: &mut Context<Self>) -> Div {
        let stills = self.stills.read(cx);
        let narrow = || v_flex().w_full().max_w(width::PROMPT).gap(space::LG);
        let one = film_files(1).remove(0);
        let large = stills
            .all()
            .iter()
            .enumerate()
            .map(|(i, look)| file_picture(["piece-film", "piece-coming", "piece-no-picture"][i], &one, look, cx));
        v_flex()
            .w_full()
            .gap(space::XL)
            .child(specimen("file_picture: Still and Look", cx).child(narrow().children(large)))
            .child(specimen("file_grid with Stills", cx).child(narrow().child(file_grid(
                "piece-grid",
                &film_files(9),
                24,
                stills,
                cx,
            ))))
            .child(specimen("file_list of FileLine", cx).child(narrow().child(file_list(
                "piece-names",
                &film_files(9),
                24,
                cx,
            ))))
    }

    fn states(&self, window: &mut Window, cx: &mut Context<Self>) -> Section {
        let again = handler(cx, |this: &mut Self, _, cx| this.say("Again", cx));
        let refused = CloudError::new(ErrorKind::Server { status: 503 }, "backend error");
        let loaded = OffsetDateTime::now_utc() - Duration::minutes(4);
        let stage = |state: AnyElement| div().w_full().h(space::XXL * 8.).child(state);
        Section::new("States")
            .about("What a place shows when it has no data to show.")
            .child(specimen("turning", cx).child(states::turning("Loading tables", cx)))
            .child(specimen("loading_stoppable", cx).child(stage(
                states::loading_stoppable("Loading queues", again.clone(), window, cx).into_any_element(),
            )))
            .child(
                specimen("empty", cx).child(stage(
                    states::empty(
                        IconName::Database,
                        "No tables yet",
                        cloud_core::platform::on_mac(
                            "Create one with a CREATE TABLE statement in a new query (Cmd+T).",
                            "Create one with a CREATE TABLE statement in a new query (Ctrl+T).",
                        ),
                        cx,
                    )
                    .into_any_element(),
                )),
            )
            .child(specimen("nothing_yet", cx).child(stage(states::nothing_yet(
                IconName::Radio,
                "No topics in this project",
                "A topic carries messages to whoever subscribes to it.",
                "gcloud pubsub topics create orders".to_string(),
                cx,
            ))))
            .child(specimen("cancelled", cx).child(stage(states::cancelled(again.clone(), cx).into_any_element())))
            .child(specimen("error", cx).child(stage(
                states::error("piece-error", &refused, again.clone(), cx).into_any_element(),
            )))
            .child(specimen("stale_bar", cx).children(states::stale_bar("piece-stale", &refused, loaded, again, cx)))
            .child(
                specimen("graph::Graph", cx).child(
                    v_flex()
                        .w_full()
                        .max_w(width::PROMPT)
                        .gap(space::MD)
                        .child(
                            Graph::new("piece-graph", "Requests", "Latest 42 a second, highest 60 a second")
                                .bars(&[Some(20.), Some(60.), None, Some(42.)], |v| format!("{v} a second"))
                                .ends("1 hour ago", "Now"),
                        )
                        .child(
                            Graph::new("piece-graph-errors", "Failures", "Latest 2, highest 6")
                                .bars(&[Some(2.), Some(6.), Some(4.)], |v| format!("{v}"))
                                .hue(Hue::Red),
                        )
                        .child(
                            Graph::new("piece-graph-time", "Response time", "Latest 2, highest 6")
                                .bars(&[Some(2.), Some(6.), Some(4.)], |v| format!("{v}"))
                                .hue(Hue::Violet),
                        )
                        .child(
                            Graph::new("piece-graph-instances", "Instances", "Latest 2, highest 6")
                                .bars(&[Some(2.), Some(6.), Some(4.)], |v| format!("{v}"))
                                .hue(Hue::Blue),
                        )
                        .child(Graph::new("piece-graph-empty", "Server errors", "Nothing in this time")),
                ),
            )
    }
}

fn backup_heads() -> Vec<listing::Head> {
    let mut heads = listing::heads_led(&["Backup", "Size", "State"]);
    heads[1].number = true;
    heads
}

fn long_lines() -> Vec<listing::Row> {
    let long = "Upstream timeout after 10 s while the checkout waited for the payment provider to \
                answer, so the order stays open and is tried again by the next run of the worker.";
    [
        ("checkout-api", long, Some("+3 lines")),
        ("shop-front", "GET /cart answered 200", None),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (source, message, more))| {
        let message = Item::text(message);
        listing::Row {
            id: format!("line-{i}"),
            items: vec![
                Item::text(source),
                match more {
                    Some(more) => message.tail(more),
                    None => message,
                },
            ],
            acts: vec![],
        }
    })
    .collect()
}

/// One row with a second line and one without.
fn described() -> Vec<listing::Row> {
    [("copy-orders", "Copies the orders of the day"), ("sweep-carts", "")]
        .into_iter()
        .map(|(name, what)| listing::Row {
            id: name.into(),
            items: vec![Item::text(name).below(what), Item::text("Running")],
            acts: vec![],
        })
        .collect()
}

fn backups() -> Vec<listing::Row> {
    [
        (
            "orders-daily",
            4.2,
            "4.2 GB",
            "Ready",
            IconName::CircleCheck,
            Tone::Good,
        ),
        (
            "orders-before-move",
            3.9,
            "3.9 GB",
            "Being made",
            IconName::Hourglass,
            Tone::Busy,
        ),
        (LONG, 12., "12 GB", "Failed", IconName::CircleX, Tone::Danger),
    ]
    .into_iter()
    .map(|(name, size, says, state, icon, tone)| listing::Row {
        id: name.into(),
        items: vec![
            Item::text(name.to_string()).icon(IconName::Archive).opens(),
            Item::number(size, says),
            Item::text(state).icon(icon).tone(tone),
        ],
        acts: vec![Act {
            id: "Delete",
            label: "Delete…",
            icon: IconName::Trash,
        }],
    })
    .collect()
}

/// A piece with its name in the code above it.
fn differing(
    group: &'static str,
    name: &'static str,
    change: Change,
    before: &'static str,
    after: &'static str,
) -> Line {
    Line {
        group: group.into(),
        name: name.into(),
        change,
        before: before.into(),
        after: after.into(),
    }
}

fn specimen(name: &'static str, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap(space::SM)
        .child(div().text_code(cx).text_color(roles(cx).quiet).child(name))
}

fn line() -> Div {
    h_flex().w_full().flex_wrap().gap(space::SM)
}

impl Focusable for Components {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Components {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Page::new("components", "Components")
                .closes(&self.focus)
                .about("Every shared piece of the interface, in every state it can have. Try them: nothing here touches Google Cloud.")
                .button(
                    div()
                        .id("piece-says")
                        .test_support()
                        .role(Role::Status)
                        .aria_label(self.said.clone())
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.said.clone()),
                )
                .child(self.tokens(cx))
                .child(self.controls(window, cx))
                .child(self.rows(cx))
                .child(self.details(cx))
                .child(self.toolbars(cx))
                .child(self.notes(cx))
                .child(self.explanations(cx))
                .child(specimen("time_card::TimeCard", cx).child(div().w(width::LAYER).child(self.time.clone())))
                .child(self.access(cx))
                .child(self.around(cx))
                .child(self.lessons(cx))
                .child(self.tables(cx))
                .child(self.split(window, cx))
                .child(self.settings(cx))
                .child(self.questions(cx))
                .child(self.states(window, cx)),
        )
    }
}
