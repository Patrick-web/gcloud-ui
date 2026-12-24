//! Writing rows to a file: the question, the progress, and the file itself.

use super::catalog::api;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::{self, notice};
use cloud_core::format::{count, plural};
use cloud_core::spanner::cell::{Field, for_export, row_for_export};
use cloud_core::spanner::export::{Format, Writer};
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::value::Type;
use cloud_core::{CloudError, ErrorKind, Remote};
use cloud_gcp::spanner::{Part, Query};
use cloud_gcp::{SpannerApi, mpsc};
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, PathPromptOptions, Role, SharedString, TestSupportExt as _, Window, div, rems};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const FORMATS: [Format; 4] = [Format::Csv, Format::Json, Format::JsonLines, Format::Insert];

/// What can be written.
#[derive(Clone)]
pub struct Rows {
    /// For the file's name, and for INSERT.
    pub name: String,
    pub database: String,
    pub fields: Vec<Field>,
    pub loaded: Vec<Vec<Value>>,
    /// Reads all of them, when there can be more than the loaded ones.
    pub every: Option<Query>,
    pub every_label: String,
    pub types: Types,
}

/// How a column is read, by name. The fields of an answer are only known once it arrives.
type ReadAs = BTreeMap<String, String>;

fn local(problem: impl std::fmt::Display) -> CloudError {
    CloudError::new(ErrorKind::Unexpected, problem.to_string())
}

/// The file while it is written. It gets its real name at the end, so half a file never looks
/// like a whole one, and a stopped export leaves nothing.
struct Unfinished {
    file: std::io::BufWriter<std::fs::File>,
    path: PathBuf,
    done: bool,
}

impl Unfinished {
    fn new(target: &Path) -> Result<Self, CloudError> {
        let mut path = target.as_os_str().to_owned();
        path.push(".part");
        let path = PathBuf::from(path);
        let file = std::fs::File::create(&path).map_err(|e| local(format!("{}: {e}", path.display())))?;
        Ok(Self {
            file: std::io::BufWriter::new(file),
            path,
            done: false,
        })
    }

    fn write(&mut self, text: &str) -> Result<(), CloudError> {
        self.file.write_all(text.as_bytes()).map_err(local)
    }

    fn finish(mut self, target: &Path) -> Result<PathBuf, CloudError> {
        self.file.flush().map_err(local)?;
        let target = free_name(target);
        std::fs::rename(&self.path, &target).map_err(local)?;
        self.done = true;
        Ok(target)
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if !self.done {
            std::fs::remove_file(&self.path).ok();
        }
    }
}

/// `Orders.csv`, or `Orders 2.csv` when that is taken. Nothing is ever written over.
fn free_name(wanted: &Path) -> PathBuf {
    if !wanted.exists() {
        return wanted.to_path_buf();
    }
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let end = wanted
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| wanted.with_file_name(format!("{stem} {n}{end}")))
        .find(|p| !p.exists())
        .expect("some number is free")
}

async fn write(
    api: Arc<dyn SpannerApi>,
    rows: Rows,
    all: bool,
    format: Format,
    target: PathBuf,
    written: Arc<AtomicUsize>,
) -> Result<(PathBuf, usize), CloudError> {
    let read_as: ReadAs = rows
        .fields
        .iter()
        .filter_map(|f| Some((f.name.clone(), f.read_as.clone()?)))
        .collect();
    let mut file = Unfinished::new(&target)?;
    let mut fields = rows.fields.clone();
    let mut writer = Writer::new(format, &for_export(&fields, format), &rows.name);
    let mut started = false;
    let mut n = 0;
    let mut add = |part: Vec<Vec<Value>>, fields: &[Field], writer: &mut Writer, file: &mut Unfinished| {
        for r in &part {
            file.write(&writer.row(&row_for_export(fields, r, &rows.types, format)))?;
        }
        n += part.len();
        written.store(n, Ordering::Relaxed);
        Ok::<_, CloudError>(())
    };
    if let Some(query) = rows.every.clone().filter(|_| all) {
        // Rows wait here only while the disk is slower than the network.
        let (out, mut parts) = mpsc::channel(8);
        let reading = api.query(&rows.database, query, out);
        let writing = async {
            while let Some(part) = parts.recv().await {
                match part {
                    Part::Fields(f) => {
                        fields = f
                            .into_iter()
                            .map(|(name, kind): (String, Type)| {
                                let mut f = Field::new(name, kind);
                                f.read_as = read_as.get(&f.name).cloned();
                                f
                            })
                            .collect();
                        writer = Writer::new(format, &for_export(&fields, format), &rows.name);
                        file.write(&writer.start())?;
                        started = true;
                    }
                    Part::Rows(part) => add(part, &fields, &mut writer, &mut file)?,
                }
            }
            Ok::<_, CloudError>(())
        };
        let (read, wrote) = futures::join!(reading, writing);
        wrote?;
        read?;
    } else {
        file.write(&writer.start())?;
        started = true;
        add(rows.loaded.clone(), &fields, &mut writer, &mut file)?;
    }
    if !started {
        file.write(&writer.start())?;
    }
    file.write(&writer.end())?;
    Ok((file.finish(&target)?, written.load(Ordering::Relaxed)))
}

/// One export at a time for each tab. It goes on while other tabs are looked at.
#[derive(Default)]
pub struct Exporter {
    work: Load<()>,
    written: Arc<AtomicUsize>,
    /// The last choice, for the next time.
    format: usize,
}

impl Exporter {
    pub fn is_busy(&self) -> bool {
        self.work.value.is_busy()
    }

    fn start(
        &mut self,
        rows: Rows,
        all: bool,
        format: Format,
        target: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.written = Arc::default();
        let work = write(api(cx), rows, all, format, target, self.written.clone());
        let handle = window.window_handle();
        let failed = cx.weak_entity();
        load::start_with(
            self,
            cx,
            |v| &mut v.work,
            work,
            move |_, (path, n), cx| {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                cx.defer(move |cx| {
                    handle
                        .update(cx, |_, window, cx| {
                            let text = format!("Exported {} to {name}", plural(n as i128, "row", "rows"));
                            notice::done_with(text, "Show in Finder", move |_, cx| cx.reveal_path(&path), window, cx);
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
                    .gap_2()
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

struct Question {
    rows: Rows,
    all: bool,
    format: usize,
    name: Entity<InputState>,
    folder: Entity<InputState>,
    wrong: Option<String>,
    exporter: Entity<Exporter>,
}

pub fn ask(exporter: &Entity<Exporter>, rows: Rows, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let title: SharedString = format!("Export {}", rows.name).into();
    let stem: String = rows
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
    let folder = AppState::settings(cx)
        .download_folder
        .clone()
        .unwrap_or_else(|| "~/Downloads".to_string());
    let question = cx.new(|cx| Question {
        all: false,
        format: exporter.read(cx).format,
        name: cx.new(|cx| InputState::new(window, cx).default_value(stem)),
        folder: cx.new(|cx| InputState::new(window, cx).default_value(folder)),
        wrong: None,
        exporter: exporter.clone(),
        rows,
    });
    window.open_dialog(cx, move |dialog, window, _| {
        let enter = question.clone();
        dialog
            .title(title.clone())
            .on_ok(move |_, window, cx| {
                let question = enter.clone();
                window.defer(cx, move |window, cx| question.update(cx, |q, cx| q.start(window, cx)));
                // It closes itself, unless something is wrong.
                false
            })
            .w(rems(32.).to_pixels(window.rem_size()))
            .child(question.clone())
    });
}

impl Question {
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = PathBuf::from(self.folder.read(cx).value().trim());
        let folder = match folder.strip_prefix("~") {
            Ok(rest) => std::env::home_dir().unwrap_or_default().join(rest),
            Err(_) => folder,
        };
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
        let format = FORMATS[self.format];
        let target = free_name(&folder.join(format!("{name}.{}", format.extension())));
        let (rows, all, chosen) = (self.rows.clone(), self.all, self.format);
        self.exporter.update(cx, |e, cx| {
            e.format = chosen;
            e.start(rows, all, format, target, window, cx)
        });
        window.close_dialog(cx);
    }

    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        let folder = self.folder.clone();
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(p) = paths.first()
            {
                let text = p.to_string_lossy().to_string();
                folder.update_in(cx, |s, window, cx| s.set_value(text, window, cx)).ok();
            }
        })
        .detach();
    }
}

impl Render for Question {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loaded = format!("The {} loaded rows", count(self.rows.loaded.len() as i128));
        let view = cx.entity();
        let (scope, form) = (view.clone(), view);
        let label = |text: &'static str| div().text_sm().font_weight(gpui_kit::FontWeight::MEDIUM).child(text);
        v_flex()
            .gap_4()
            .pt_2()
            .pb_4()
            .when(self.rows.every.is_some(), |col| {
                col.child(
                    v_flex().gap_2().child(label("Rows")).child(
                        RadioGroup::vertical("export-rows")
                            .selected_index(Some(self.all as usize))
                            .child(Radio::new("export-loaded").label(loaded))
                            .child(Radio::new("export-every").label(self.rows.every_label.clone()))
                            .on_click(move |i, _, cx| {
                                let all = *i == 1;
                                scope.update(cx, |q, cx| {
                                    q.all = all;
                                    cx.notify();
                                })
                            }),
                    ),
                )
            })
            .child(
                v_flex().gap_2().child(label("Form")).child(
                    RadioGroup::horizontal("export-format")
                        .selected_index(Some(self.format))
                        .children(
                            FORMATS.map(|f| Radio::new(ui::id(format!("format-{}", f.extension()))).label(f.label())),
                        )
                        .on_click(move |i, _, cx| {
                            let format = *i;
                            form.update(cx, |q, cx| {
                                q.format = format;
                                cx.notify();
                            })
                        }),
                ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(label("File"))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.name).id("export-name").aria_label("Name of the file")),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(".{}", FORMATS[self.format].extension())),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.folder).id("export-folder").aria_label("Folder")),
                            )
                            .child(
                                Button::new("export-choose")
                                    .icon(IconName::FolderOpen)
                                    .label("Choose…")
                                    .on_click(cx.listener(|this, _, window, cx| this.choose_folder(window, cx))),
                            ),
                    ),
            )
            .children(self.wrong.clone().map(|w| {
                div()
                    .id("export-wrong")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(w.clone())
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(w)
            }))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("export-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("export-start")
                            .primary()
                            .label("Export")
                            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        let dir = tempfile::tempdir().unwrap();
        let wanted = dir.path().join("Orders.csv");
        assert_eq!(free_name(&wanted), wanted);
        std::fs::write(&wanted, "").unwrap();
        std::fs::write(dir.path().join("Orders 2.csv"), "").unwrap();
        assert_eq!(free_name(&wanted), dir.path().join("Orders 3.csv"));
    }

    #[test]
    fn half_a_file_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Orders.csv");
        let mut f = Unfinished::new(&target).unwrap();
        f.write("half").unwrap();
        drop(f);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        let mut f = Unfinished::new(&target).unwrap();
        f.write("whole").unwrap();
        f.finish(&target).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "whole");
    }
}
