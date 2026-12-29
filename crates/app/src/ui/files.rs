//! The files that a question is about: a large picture of one, small ones of several, or a list.

use crate::ui;
use crate::ui::controls::line_icon;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, ObjectFit, Rems, RenderImage, Role, SharedString, Task, TestSupportExt as _, div, img,
};
use std::sync::Arc;

/// How many are shown by name or by picture. The others are counted.
const MOST_LINES: usize = 8;
const MOST_TILES: usize = 9;
const COLUMNS: u16 = 3;

/// The still picture of a file, and how long it plays.
#[derive(Clone)]
pub struct Still {
    pub image: Arc<RenderImage>,
    pub length: Option<SharedString>,
}

#[derive(Clone)]
pub enum Look {
    /// This kind has no picture, or it could not be made.
    Icon,
    Coming,
    Here(Still),
}

/// The pictures of the files of one question, in the same order. They are freed with it.
pub struct Stills {
    looks: Vec<Look>,
    /// Makes those that are still coming. It stops when the question closes.
    pub work: Option<Task<()>>,
}

impl Stills {
    pub fn new(looks: Vec<Look>, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            for look in this.looks.drain(..) {
                if let Look::Here(still) = look {
                    cx.drop_image(still.image, None);
                }
            }
        })
        .detach();
        Self { looks, work: None }
    }

    pub fn set(&mut self, at: usize, look: Look, cx: &mut Context<Self>) {
        if let Some(old) = self.looks.get_mut(at) {
            *old = look;
            cx.notify();
        }
    }

    pub fn all(&self) -> &[Look] {
        &self.looks
    }

    /// Whether there is anything to look at, now or soon.
    pub fn any(&self) -> bool {
        self.looks.iter().any(|l| !matches!(l, Look::Icon))
    }

    /// How many are worth making.
    pub const fn most() -> usize {
        MOST_TILES
    }
}

#[derive(Clone)]
pub struct FileLine {
    pub icon: IconName,
    pub name: SharedString,
    /// Such as its size.
    pub detail: SharedString,
}

/// `all` counts those that `files` leaves out too.
fn the_others(all: usize, shown: usize, cx: &App) -> Option<Div> {
    let more = all.saturating_sub(shown);
    (more > 0).then(|| div().text_color(roles(cx).quiet).child(format!("and {more} more")))
}

fn spoken(files: &[FileLine], all: usize) -> String {
    let mut said: Vec<String> = files
        .iter()
        .map(|f| format!("{} {}", f.name, f.detail).trim().to_string())
        .collect();
    if all > files.len() {
        said.push(format!("and {} more", all - files.len()));
    }
    said.join(", ")
}

/// Names and sizes below each other.
pub fn file_list(id: &'static str, files: &[FileLine], all: usize, cx: &App) -> impl IntoElement + use<> {
    let shown = &files[..files.len().min(MOST_LINES)];
    let (line, quiet) = (cx.theme().border, roles(cx).quiet);
    let rows = shown.iter().map(|f| {
        h_flex()
            .w_full()
            .min_h(height::row())
            .gap(space::SM)
            .border_t_1()
            .border_color(line)
            .child(line_icon(Icon::new(f.icon).text_color(quiet)))
            .child(div().flex_1().min_w_0().truncate().child(f.name.clone()))
            .child(
                div()
                    .flex_none()
                    .text_color(quiet)
                    .font_features(ui::tabular())
                    .child(f.detail.clone()),
            )
    });
    v_flex()
        .id(id)
        .test_support()
        .role(Role::List)
        .aria_label(spoken(shown, all))
        .w_full()
        .children(rows)
        .children(the_others(all, shown.len(), cx))
}

/// A small picture of each, three beside each other.
pub fn file_grid(
    id: &'static str,
    files: &[FileLine],
    all: usize,
    stills: &Stills,
    cx: &App,
) -> impl IntoElement + use<> {
    let shown = &files[..files.len().min(MOST_TILES)];
    let quiet = roles(cx).quiet;
    let tiles = shown.iter().enumerate().map(|(i, f)| {
        let look = stills.all().get(i).unwrap_or(&Look::Icon);
        v_flex()
            .min_w_0()
            .child(frame(ui::id(format!("{id}-{i}")), f, look, height::TILE, cx))
            .child(div().pt(space::XS).truncate().child(f.name.clone()))
            .child(div().text_color(quiet).text_small().child(f.detail.clone()))
    });
    v_flex()
        .id(id)
        .test_support()
        .role(Role::List)
        .aria_label(spoken(shown, all))
        .w_full()
        .gap(space::MD)
        .child(div().grid().grid_cols(COLUMNS).gap(space::MD).children(tiles))
        .children(the_others(all, shown.len(), cx))
}

/// The one file, as large as the question is wide.
pub fn file_picture(id: &'static str, file: &FileLine, look: &Look, cx: &App) -> impl IntoElement + use<> {
    frame(id.into(), file, look, height::PICTURE, cx)
}

fn frame(id: SharedString, file: &FileLine, look: &Look, high: Rems, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let inside = match look {
        Look::Icon => Icon::new(file.icon).text_color(roles(cx).quiet).into_any_element(),
        Look::Coming => Spinner::new().small().into_any_element(),
        Look::Here(still) => {
            let badge = still.length.clone().map(|length| {
                div()
                    .absolute()
                    .right(space::XS)
                    .bottom(space::XS)
                    .px(space::XS)
                    .rounded(theme.radius)
                    .bg(theme.popover)
                    .text_small()
                    .font_features(ui::tabular())
                    .child(length)
            });
            div()
                .absolute()
                .inset_0()
                .child(
                    img(still.image.clone())
                        .absolute()
                        .inset_0()
                        .size_full()
                        .rounded(theme.radius)
                        .object_fit(fit(&still.image, high)),
                )
                .children(badge)
                .into_any_element()
        }
    };
    let said = match look {
        Look::Here(still) => match &still.length {
            Some(length) => format!("{}, {length} long", file.name),
            None => file.name.to_string(),
        },
        Look::Coming => format!("The picture of {} is on its way", file.name),
        Look::Icon => format!("{} has no preview", file.name),
    };
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Image)
        .aria_label(said)
        .relative()
        .flex_none()
        .w_full()
        .h(high)
        .justify_center()
        .overflow_hidden()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .child(inside)
}

/// A wide picture fills the frame. A page or an upright photo is shown whole, and a small one is
/// not blown up.
fn fit(image: &RenderImage, high: Rems) -> ObjectFit {
    let size = image.size(0);
    let (w, h) = (size.width.0 as f32, size.height.0 as f32);
    if h < high.0 * 16. {
        ObjectFit::ScaleDown
    } else if w > h * 1.2 {
        ObjectFit::Cover
    } else {
        ObjectFit::Contain
    }
}
