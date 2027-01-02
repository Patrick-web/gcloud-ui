//! Writing the rows of a result or a table to a file: the question, the progress, and the file itself.
//! The tool says what the rows are and how they are read, in `Source`.

use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::dialog::{self, Frame as _};
use crate::ui::disk::{self, Unfinished};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, notice};
use cloud_core::format::{count, plural};
use cloud_core::{CloudError, Remote};
use futures::future::BoxFuture;
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Role, SharedString, TestSupportExt as _, Window, div};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A form that the rows can be written in.
#[derive(Clone, Copy)]
pub struct Form {
    pub label: &'static str,
    pub extension: &'static str,
}

/// What the question says about the rows.
pub struct About {
    /// What the question says it writes, such as "Orders" or "2 rows of Orders".
    pub title: String,
    /// For the file's name.
    pub name: String,
    pub loaded: usize,
    /// The choice to read all of them, when there can be more than the loaded ones.
    pub every: Option<String>,
}

/// The rows that a tool offers to write.
pub trait Source: Clone + 'static {
    fn about(&self) -> About;
    /// Never empty.
    fn forms(&self) -> &'static [Form];
    /// Writes all of the file, in one of the forms, with all rows or only the loaded ones.
    fn write(self, every: bool, form: usize, cx: &App) -> Writing;
}

/// The writing itself. It runs away from the interface, and hands the file back when it is whole.
pub type Writing = Box<dyn FnOnce(Sink) -> BoxFuture<'static, Result<Sink, CloudError>> + Send>;

/// The file while it is written. Dropped before the end, it leaves nothing behind.
pub struct Sink {
    file: Unfinished,
    rows: Arc<AtomicUsize>,
}

impl Sink {
    pub fn text(&mut self, text: &str) -> Result<(), CloudError> {
        self.file.write(text)
    }

    /// So many more rows are in the file, for the count on screen.
    pub fn wrote(&mut self, rows: usize) {
        self.rows.fetch_add(rows, Ordering::Relaxed);
    }
}

/// One export at a time for each tab. It goes on while other tabs are looked at.
#[derive(Default)]
pub struct Exporter {
    work: Load<()>,
    written: Arc<AtomicUsize>,
    /// The last choice, for the next time.
    form: usize,
}

impl Exporter {
    pub fn is_busy(&self) -> bool {
        self.work.value.is_busy()
    }

    fn start<S: Source>(
        &mut self,
        source: S,
        every: bool,
        form: usize,
        target: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.written = Arc::default();
        let (rows, written) = (self.written.clone(), self.written.clone());
        let write = source.write(every, form, cx);
        let work = async move {
            let file = Unfinished::new(&target)?;
            let sink = write(Sink { file, rows }).await?;
            Ok((sink.file.finish(&target)?, written.load(Ordering::Relaxed)))
        };
        let handle = window.window_handle();
        let failed = cx.weak_entity();
        load::start_with(
            self,
            cx,
            |v| &mut v.work,
            work,
            move |_, (path, n): (PathBuf, usize), cx| {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                cx.defer(move |cx| {
                    handle
                        .update(cx, |_, window, cx| {
                            let text = format!("Exported {} to {name}", plural(n as i128, "row", "rows"));
                            notice::done_with(
                                text,
                                cloud_core::platform::REVEAL,
                                move |_, cx| cx.reveal_path(&path),
                                window,
                                cx,
                            );
                        })
                        .ok();
                });
            },
        );
        // Counts on screen, and tells a failure once.
        cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let going = failed.update(cx, |this, cx| {
                    cx.notify();
                    this.is_busy()
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
            failed
                .update(cx, |this, cx| {
                    let Some(e) = this.work.value.error() else { return };
                    let text = format!("The export stopped. {} Nothing was written.", e.explanation());
                    this.work.value = Remote::Idle;
                    cx.defer(move |cx| {
                        handle.update(cx, |_, window, cx| notice::failed(text, window, cx)).ok();
                    });
                })
                .ok();
        })
        .detach();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.work.cancel();
        cx.notify();
    }
}

impl Render for Exporter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.is_busy();
        let n = self.written.load(Ordering::Relaxed);
        let text = match n {
            0 => "Exporting…".to_string(),
            n => format!("Exporting, {} so far…", plural(n as i128, "row", "rows")),
        };
        div().when(busy, |d| {
            d.child(
                h_flex()
                    .gap(space::SM)
                    // First, because the count beside it grows.
                    .child(
                        Button::new("export-stop")
                            .xsmall()
                            .outline()
                            .label("Stop")
                            .accessibility_label("Stop the export")
                            .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
                    )
                    .child(
                        div()
                            .id("export-progress")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(text.clone())
                            .font_features(ui::tabular())
                            .child(text),
                    ),
            )
        })
    }
}

struct Question<S: Source> {
    source: S,
    every: bool,
    form: usize,
    name: Entity<InputState>,
    folder: Entity<InputState>,
    wrong: Option<String>,
    exporter: Entity<Exporter>,
}

pub fn ask<S: Source>(exporter: &Entity<Exporter>, source: S, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let about = source.about();
    let title: SharedString = format!("Export {}", about.title).into();
    let stem: String = about
        .name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let folder = disk::downloads(cx);
    let question = cx.new(|cx| Question {
        every: false,
        form: exporter.read(cx).form.min(source.forms().len() - 1),
        name: cx.new(|cx| InputState::new(window, cx).default_value(stem)),
        folder: cx.new(|cx| InputState::new(window, cx).default_value(folder)),
        wrong: None,
        exporter: exporter.clone(),
        source,
    });
    window.open_dialog(cx, move |dialog, window, cx| {
        let enter = question.clone();
        dialog
            .titled(title.clone(), width::DIALOG, window, cx)
            .on_ok(move |_, window, cx| {
                let question = enter.clone();
                window.defer(cx, move |window, cx| question.update(cx, |q, cx| q.start(window, cx)));
                // It closes itself, unless something is wrong.
                false
            })
            .child(question.clone())
            .answers(question.update(cx, |q, cx| q.answers(cx)), cx)
    });
}

impl<S: Source> Question<S> {
    fn answers(&self, cx: &mut Context<Self>) -> Div {
        dialog::buttons(
            dialog::cancel("export-cancel"),
            [Button::new("export-start")
                .primary()
                .label("Export")
                .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))],
        )
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = disk::whole_path(&self.folder.read(cx).value());
        let name = self.name.read(cx).value().trim().to_string();
        let wrong = if name.is_empty() || name.contains('/') {
            Some("Type a name for the file, without a slash".to_string())
        } else if !folder.is_dir() {
            Some(format!("There is no folder {}", folder.display()))
        } else {
            None
        };
        if wrong.is_some() {
            self.wrong = wrong;
            cx.notify();
            return;
        }
        let typed = PathBuf::from(self.folder.read(cx).value().trim());
        AppState::edit_settings(cx, |s| s.download_folder = Some(typed.to_string_lossy().into_owned()));
        let form = self.form;
        let extension = self.source.forms()[form].extension;
        let target = disk::free_name(&folder.join(format!("{name}.{extension}")));
        let (source, every) = (self.source.clone(), self.every);
        self.exporter.update(cx, |e, cx| {
            e.form = form;
            e.start(source, every, form, target, window, cx)
        });
        window.close_dialog(cx);
    }

    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = disk::pick(false, true, false, "Choose", cx);
        let folder = self.folder.clone();
        cx.spawn_in(window, async move |_, cx| {
            if let Some(paths) = answer.await
                && let Some(p) = paths.first()
            {
                let text = p.to_string_lossy().to_string();
                folder.update_in(cx, |s, window, cx| s.set_value(text, window, cx)).ok();
            }
        })
        .detach();
    }
}

impl<S: Source> Render for Question<S> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let about = self.source.about();
        let forms = self.source.forms();
        let loaded = format!("The {} loaded rows", count(about.loaded as i128));
        let view = cx.entity();
        let (scope, chosen) = (view.clone(), view);
        let label = |text: &'static str| div().text_label().child(text);
        v_flex()
            .gap(space::LG)
            .pt(space::SM)
            .when_some(about.every, |col, every| {
                col.child(
                    v_flex().gap(space::SM).child(label("Rows")).child(
                        RadioGroup::vertical("export-rows")
                            .selected_index(Some(self.every as usize))
                            .child(Radio::new("export-loaded").label(loaded))
                            .child(Radio::new("export-every").label(every))
                            .on_click(move |i, _, cx| {
                                let every = *i == 1;
                                scope.update(cx, |q, cx| {
                                    q.every = every;
                                    cx.notify();
                                })
                            }),
                    ),
                )
            })
            .child(
                v_flex().gap(space::SM).child(label("Form")).child(
                    RadioGroup::horizontal("export-format")
                        .selected_index(Some(self.form))
                        .children(
                            forms
                                .iter()
                                .map(|f| Radio::new(ui::id(format!("format-{}", f.extension))).label(f.label)),
                        )
                        .on_click(move |i, _, cx| {
                            let form = *i;
                            chosen.update(cx, |q, cx| {
                                q.form = form;
                                cx.notify();
                            })
                        }),
                ),
            )
            .child(
                v_flex()
                    .gap(space::SM)
                    .child(label("File"))
                    .child(
                        h_flex()
                            .gap(space::SM)
                            .child(
                                div().flex_1().child(
                                    Input::new(&self.name)
                                        .in_form()
                                        .id("export-name")
                                        .aria_label("Name of the file"),
                                ),
                            )
                            .child(
                                div()
                                    .text_body()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(".{}", forms[self.form].extension)),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(space::SM)
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.folder)
                                        .in_form()
                                        .id("export-folder")
                                        .aria_label("Folder"),
                                ),
                            )
                            .child(
                                Button::new("export-choose")
                                    .icon(IconName::FolderOpen)
                                    .label("Choose…")
                                    .on_click(cx.listener(|this, _, window, cx| this.choose_folder(window, cx))),
                            ),
                    ),
            )
            .children(
                self.wrong
                    .clone()
                    .map(|w| dialog::says("export-wrong", Tone::Danger, w, cx)),
            )
    }
}
