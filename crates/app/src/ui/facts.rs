//! What a question is about, one line for each fact: a quiet name and what it is.

use crate::ui;
use crate::ui::controls::Tone;
use crate::ui::controls::{icon_button, line_icon};
use crate::ui::roles::roles;
use crate::ui::text::ends;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, FontWeight, Role, SharedString, TestSupportExt as _, Window, div};

/// Letters of a folder that are shown. A longer name loses its middle.
const LONGEST: f32 = 28.;
/// More steps than this fold into "…".
const STEPS: usize = 3;

#[derive(Clone)]
pub enum Fact {
    Text(SharedString),
    /// A gs:// address, to be read in parts and copied whole.
    Place(SharedString),
    /// A web address with what it stands for, and a button that copies the address alone.
    Address {
        of: SharedString,
        address: SharedString,
    },
    /// A status: icon, word and colour together.
    Status(IconName, Tone, SharedString),
    /// A folder on this Mac.
    Folder(SharedString),
    /// Still being worked out, and what is known so far.
    Busy(SharedString),
    /// Not known yet when the question opens.
    Later(Entity<SharedString>),
}

impl<T: Into<SharedString>> From<T> for Fact {
    fn from(text: T) -> Self {
        Self::Text(text.into())
    }
}

/// The names stand in one column and the facts in another.
#[derive(IntoElement, Default, Clone)]
pub struct Facts {
    lines: Vec<(SharedString, Fact)>,
    wide: bool,
    explain: Option<fn(&str) -> Option<&'static str>>,
}

impl Facts {
    pub fn fact(mut self, name: impl Into<SharedString>, fact: impl Into<Fact>) -> Self {
        self.lines.push((name.into(), fact.into()));
        self
    }

    /// Above those that are there already.
    pub fn first(mut self, name: impl Into<SharedString>, fact: impl Into<Fact>) -> Self {
        self.lines.insert(0, (name.into(), fact.into()));
        self
    }

    /// A name that `explain` knows says what it means when it is pointed at.
    pub fn explained(mut self, explain: fn(&str) -> Option<&'static str>) -> Self {
        self.explain = Some(explain);
        self
    }

    /// For the settings on a page, whose names are long.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

impl RenderOnce for Facts {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = roles(cx).quiet;
        let names = if self.wide { width::FACT_WIDE } else { width::FACT };
        let explain = self.explain;
        let rows = self.lines.into_iter().map(move |(name, fact)| {
            let id = ui::id(format!("fact-{}", name.to_lowercase().replace(' ', "-")));
            let (said, shown) = match fact {
                Fact::Text(text) => (text.clone(), div().child(text).into_any_element()),
                Fact::Later(line) => {
                    let text = line.read(cx).clone();
                    (text.clone(), div().child(text).into_any_element())
                }
                Fact::Status(icon, tone, text) => {
                    let row = h_flex()
                        .gap(space::SM)
                        .text_color(tone.text(cx))
                        .child(line_icon(Icon::new(icon)))
                        .child(text.clone());
                    (text, row.into_any_element())
                }
                Fact::Busy(text) => {
                    let row = h_flex()
                        .gap(space::SM)
                        .text_color(quiet)
                        .child(h_flex().flex_none().h(height::LINE).child(Spinner::new().small()))
                        .child(text.clone());
                    (text, row.into_any_element())
                }
                Fact::Folder(folder) => (folder.clone(), on_this_mac(folder, cx).into_any_element()),
                Fact::Place(address) => (address.clone(), place(&id, address, window, cx).into_any_element()),
                Fact::Address { of, address } => {
                    let said: SharedString = format!("{of} · {address}").into();
                    let shown = with_address(&id, &name, said.clone(), address);
                    (said, shown.into_any_element())
                }
            };
            h_flex()
                .id(id.clone())
                .test_support()
                .role(Role::Paragraph)
                .aria_label(format!("{name} {said}"))
                .w_full()
                .items_start()
                .gap(space::MD)
                .child(
                    div()
                        .id(ui::id(format!("{id}-name")))
                        .test_support()
                        .flex_none()
                        .w(names)
                        .text_color(quiet)
                        .when_some(explain.and_then(|e| e(&name)), |named, help| {
                            named.aria_description(help).tooltip(ui::tip(help))
                        })
                        .child(name),
                )
                .child(
                    div()
                        .id(ui::id(format!("{id}-value")))
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .child(shown),
                )
        });
        v_flex().w_full().gap(space::SM).text_body().children(rows)
    }
}

fn with_address(id: &SharedString, name: &str, said: SharedString, address: SharedString) -> impl IntoElement {
    let copy = icon_button(ui::id(format!("{id}-copy")), IconName::Copy, format!("Copy: {name}"));
    h_flex()
        .items_start()
        .gap(space::SM)
        .child(div().min_w_0().child(said))
        .child(copy.xsmall().on_click(move |_, window, cx| {
            ui::copy("Address", address.to_string(), cx);
            ui::notice::done("Copied the address", window, cx);
        }))
}

fn on_this_mac(folder: SharedString, cx: &App) -> impl IntoElement {
    let icon = Icon::new(IconName::Folder).text_color(roles(cx).quiet);
    h_flex()
        .items_start()
        .gap(space::SM)
        .child(line_icon(icon))
        .child(div().min_w_0().child(folder))
}

/// The bucket, and the last folder. What lies between is one press away.
fn place(id: &SharedString, address: SharedString, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let open = window.use_keyed_state(ui::id(format!("{id}-open")), cx, |_, _| false);
    let all = *open.read(cx);
    let quiet = roles(cx).quiet;
    let steps: Vec<&str> = parts(&address);
    let folds = steps.len() > STEPS && !all;
    let short = |step: &str| match all {
        true => step.to_string(),
        false => ends(step, LONGEST, 0.6, |_| 1.),
    };
    let slash = || div().text_color(quiet).child("/");
    // One piece, or a long name would leave its icon alone on a line.
    let bucket = h_flex()
        .max_w_full()
        .min_w_0()
        .items_start()
        .gap(space::SM)
        .child(line_icon(Icon::new(IconName::Archive).text_color(quiet)))
        .children(steps.first().map(|bucket| {
            div()
                .id(ui::id(format!("{id}-bucket")))
                .test_support()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .child(bucket.to_string())
        }));
    let mut row = h_flex().flex_wrap().gap_x(space::SM).child(bucket);
    if folds {
        row = row.child(slash()).child(
            Button::new(ui::id(format!("{id}-more")))
                .xsmall()
                .ghost()
                .label("…")
                .accessibility_label("Show every folder")
                .on_click(move |_, _, cx| {
                    open.update(cx, |open, cx| {
                        *open = true;
                        cx.notify();
                    })
                }),
        );
    }
    let rest = steps.iter().skip(if folds { steps.len() - 1 } else { 1 });
    for step in rest {
        row = row.child(slash()).child(div().min_w_0().child(short(step)));
    }
    row.child(
        icon_button(ui::id(format!("{id}-copy")), IconName::Copy, "Copy the address")
            .xsmall()
            .on_click(move |_, _, cx| ui::copy("Address", address.to_string(), cx)),
    )
}

fn parts(address: &str) -> Vec<&str> {
    let path = address.strip_prefix("gs://").unwrap_or(address);
    path.split('/').filter(|p| !p.is_empty()).collect()
}
