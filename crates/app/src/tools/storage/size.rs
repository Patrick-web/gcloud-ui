//! How many files are below some folders, and how large they are together.

use super::catalog::{Catalog, api};
use crate::load::{self, Load};
use crate::ui::controls::Fitted as _;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, handler, states};
use cloud_core::Remote;
use cloud_core::format::date_time;
use cloud_core::storage::{Object, words};
use cloud_gcp::storage::Show;
use cloud_gcp::storage::jobs::{Meter, everything};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Role, Task, TestSupportExt as _, Window, div};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

/// What is counted: folders of one bucket, and files that are known already.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct What {
    pub bucket: String,
    pub folders: Vec<String>,
    pub files: Vec<Object>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sum {
    files: usize,
    bytes: u64,
    newest: String,
}

fn sum(all: &[Object]) -> Sum {
    let files = all.iter().filter(|o| !o.is_folder_marker());
    Sum {
        files: files.clone().count(),
        bytes: files.clone().map(|o| o.size).sum(),
        newest: files.map(|o| o.updated.clone()).max().unwrap_or_default(),
    }
}

pub struct Size {
    catalog: Entity<Catalog>,
    what: What,
    load: Load<Sum>,
    meter: Arc<Meter>,
    _tick: Option<Task<()>>,
}

impl Size {
    pub fn new(catalog: Entity<Catalog>) -> Self {
        Self {
            catalog,
            what: What::default(),
            load: Load::default(),
            meter: Arc::default(),
            _tick: None,
        }
    }

    /// Another choice stops counting the one before.
    pub fn show(&mut self, what: What, cx: &mut Context<Self>) {
        if self.what != what {
            self.what = what;
            self.stop(cx);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.load.value.is_busy()
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.load = Load::default();
        cx.notify();
    }

    pub fn start(&mut self, cx: &mut Context<Self>) {
        let meter = Arc::new(Meter::default());
        self.meter = meter.clone();
        let (api, at, what) = (api(cx), self.catalog.read(cx).at(&self.what.bucket), self.what.clone());
        self.load = Load::default();
        load::start(self, cx, |v| &mut v.load, async move {
            let mut all = what.files;
            for folder in &what.folders {
                all.extend(everything(api.as_ref(), &at, folder, Show::Live, &meter).await?);
            }
            Ok(sum(&all))
        });
        self._tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let keep = this.update(cx, |this, cx| {
                    cx.notify();
                    this.is_busy()
                });
                if !keep.unwrap_or(false) {
                    return;
                }
            }
        }));
    }
}

impl Render for Size {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: &'static str| Button::new(id).fitted().outline().label(label);
        let frame = v_flex().id("size").size_full();
        match &self.load.value {
            Remote::Failed(e, _) => {
                let again = handler(cx, |this: &mut Self, _, cx| this.start(cx));
                frame.child(states::error("size-error", e, again, cx))
            }
            value if value.is_busy() => {
                let (files, bytes) = (self.meter.files.load(Relaxed), self.meter.bytes.load(Relaxed));
                let text = format!("{} so far", words::amount(files as usize, bytes));
                frame.child(
                    states::empty(IconName::Hourglass, "Counting…", &text, cx)
                        .child(button("stop-counting", "Stop").on_click(cx.listener(|this, _, _, cx| this.stop(cx)))),
                )
            }
            _ => match self.load.get() {
                Some(s) => {
                    let text = words::amount(s.files, s.bytes);
                    let newest = match s.newest.is_empty() {
                        true => String::new(),
                        false => format!("The newest is from {}. ", date_time(&s.newest, ui::local_offset())),
                    };
                    let muted = cx.theme().muted_foreground;
                    frame.items_center().justify_center().gap(space::SM).p(space::LG).child(
                        v_flex()
                            .id("folder-size")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(text.clone())
                            .items_center()
                            .gap(space::XS)
                            .child(div().text_section().font_features(ui::tabular()).child(text))
                            .child(
                                div()
                                    .text_body()
                                    .text_center()
                                    .text_color(muted)
                                    .child(format!("{newest}Older versions are not counted.")),
                            )
                            .child(
                                div().pt(space::SM).child(
                                    button("count-size", "Count again")
                                        .on_click(cx.listener(|this, _, _, cx| this.start(cx))),
                                ),
                            ),
                    )
                }
                None => frame.child(
                    states::empty(
                        IconName::Ruler,
                        "How large is this?",
                        "Counting goes through every file below. Large folders take a while.",
                        cx,
                    )
                    .child(
                        button("count-size", "Count the size")
                            .icon(IconName::Sigma)
                            .on_click(cx.listener(|this, _, _, cx| this.start(cx))),
                    ),
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_file_that_stands_for_a_folder_is_not_counted() {
        let file = |name: &str, size, updated: &str| Object {
            name: name.into(),
            size,
            updated: updated.into(),
            ..Object::default()
        };
        let all = [
            file("a/", 0, "2026-12-24T00:00:00Z"),
            file("a/1", 5, "2026-01-02T00:00:00Z"),
            file("a/2", 7, "2025-01-02T00:00:00Z"),
        ];
        let s = sum(&all);
        assert_eq!((s.files, s.bytes, s.newest.as_str()), (2, 12, "2026-01-02T00:00:00Z"));
    }
}
