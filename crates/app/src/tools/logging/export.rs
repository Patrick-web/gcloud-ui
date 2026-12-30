//! Writing the lines to a file: the question, the reading of the rest, and the file itself.

use super::page::Logs;
use super::state;
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::dialog::{self, Frame as _};
use crate::ui::disk::{self, Unfinished};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, notice};
use cloud_core::CloudError;
use cloud_core::format::plural;
use cloud_core::logging::entry::Line;
use cloud_core::logging::read::{Page, Step};
use cloud_core::logging::share::{Format, file_name, guess, says_all, says_read};
use cloud_gcp::LoggingApi;
use futures::FutureExt as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{Disableable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyWindowHandle, App, Context, Role, TestSupportExt as _, WeakEntity, Window, div};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use time::OffsetDateTime;

/// So many reads go out at once. After them one a second, which is what Google allows.
const AT_ONCE: usize = 30;

struct Job {
    api: Arc<dyn LoggingApi>,
    project: String,
    format: Format,
    folder: PathBuf,
    /// The time of the reader's clock, for the name.
    at: OffsetDateTime,
    lines: Vec<Line>,
    /// The question for the lines that were not read yet.
    rest: Option<Step>,
    /// Why these lines are not all, when that is known before the first one is written.
    missing: Option<String>,
    stop: Arc<AtomicBool>,
    written: Arc<AtomicUsize>,
}

/// A file that was written.
#[derive(Clone)]
struct Done {
    path: PathBuf,
    lines: usize,
    missing: Option<String>,
    /// Reading the rest ended early: it was stopped, or Google refused.
    cut: bool,
}

impl Done {
    fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().to_string()
    }
}

/// One answer of Google, or why there is none. A stop does not wait for an answer that is late.
async fn read_or_stop(job: &Job, step: Step) -> Result<Page, String> {
    let read = job.api.lines(&job.project, step).fuse();
    futures::pin_mut!(read);
    loop {
        if job.stop.load(Ordering::Relaxed) {
            return Err("The export was stopped.".to_string());
        }
        let tick = cloud_gcp::pause(Duration::from_millis(50)).fuse();
        futures::pin_mut!(tick);
        futures::select! {
            answer = read => return answer.map_err(|e| format!("Reading stopped. {}", e.explanation())),
            _ = tick => {}
        }
    }
}

async fn write(job: Job) -> Result<Done, CloudError> {
    let name = |whole: bool| job.folder.join(file_name(&job.project, job.at, whole, job.format));
    let mut file = Unfinished::new(&name(true))?;
    file.write(&job.format.start())?;
    let mut n = 0;
    // A line that Google gives again on the next page, because new ones were written meanwhile, is written once.
    let mut before: HashSet<String> = HashSet::new();
    let mut add = |lines: &[Line], file: &mut Unfinished| {
        for line in lines.iter().filter(|l| !before.contains(&l.key)) {
            file.write(&job.format.line(line, n == 0))?;
            n += 1;
        }
        before = lines.iter().map(|l| l.key.clone()).collect();
        job.written.store(n, Ordering::Relaxed);
        Ok::<_, CloudError>(())
    };
    add(&job.lines, &mut file)?;
    let (mut missing, mut cut) = (job.missing.clone(), false);
    let (mut next, mut reads) = (job.rest.clone(), 0);
    while let Some(step) = next.take() {
        if reads >= AT_ONCE {
            cloud_gcp::pause(Duration::from_secs(1)).await;
        }
        reads += 1;
        match read_or_stop(&job, step.clone()).await {
            Ok(page) => {
                add(&page.lines, &mut file)?;
                next = page.next.map(|token| Step {
                    token: Some(token),
                    ..step
                });
            }
            Err(why) => (missing, cut) = (Some(why), true),
        }
    }
    file.write(&job.format.end(missing.as_deref()))?;
    let path = file.finish(&name(missing.is_none()))?;
    Ok(Done {
        path,
        lines: job.written.load(Ordering::Relaxed),
        missing,
        cut,
    })
}

/// What the question says about the lines of the page.
struct Facts {
    read: usize,
    /// There can be more than the lines read.
    more: bool,
    complete: bool,
    lacks: Option<String>,
    all: String,
}

impl Facts {
    fn of(page: &Logs, cx: &App) -> Self {
        let reading = &page.reading;
        let read = reading.lines().len();
        let more = reading.rest().is_some();
        let guessed = guess(reading.own().len(), reading.window(), reading.unread_before());
        Self {
            read,
            more,
            complete: reading.complete(),
            lacks: state::lacks(reading, page.zones(cx).clock()),
            all: says_all(reading.own().len(), !more, guessed),
        }
    }
}

/// The question, and the export that follows it. One for each page of logs, so that the form
/// chosen last is the one offered next.
pub struct Question {
    page: WeakEntity<Logs>,
    all: bool,
    format: usize,
    work: Load<()>,
    stop: Arc<AtomicBool>,
    written: Arc<AtomicUsize>,
    /// A file that is not complete, until the question is closed.
    ended: Option<Done>,
    /// The dialog is open.
    shown: bool,
}

impl Question {
    fn new(page: WeakEntity<Logs>) -> Self {
        Self {
            page,
            all: false,
            format: 0,
            work: Load::default(),
            stop: Arc::default(),
            written: Arc::default(),
            ended: None,
            shown: false,
        }
    }

    fn is_busy(&self) -> bool {
        self.work.value.is_busy()
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.ended.is_some() {
            return;
        }
        let (stop, written) = (Arc::<AtomicBool>::default(), Arc::<AtomicUsize>::default());
        (self.stop, self.written) = (stop.clone(), written.clone());
        let (all, format) = (self.all, Format::ALL[self.format]);
        let job = self.page.read_with(cx, |page, cx| {
            let reading = &page.reading;
            let rest = reading.rest().filter(|_| all);
            let (lines, missing) = match rest {
                Some(_) => (reading.own().to_vec(), None),
                None => (reading.lines().to_vec(), state::lacks(reading, page.zones(cx).clock())),
            };
            Job {
                api: AppState::cloud(cx).logging.clone(),
                project: page.project.clone(),
                format,
                folder: disk::whole_path(&disk::downloads(cx)),
                at: clock::now().to_offset(ui::local_offset()),
                lines,
                rest,
                missing,
                stop,
                written,
            }
        });
        let Ok(job) = job else { return };
        let handle = window.window_handle();
        load::start_with(
            self,
            cx,
            load::place(|q: &mut Self| &mut q.work),
            write(job),
            move |this, done, cx| this.tell(done, handle, cx),
        );
        // The count on screen follows the file.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let going = this.update(cx, |this, cx| {
                    cx.notify();
                    this.is_busy()
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// The file is there. A whole one is told in a note; one that ends early stays in the question.
    fn tell(&mut self, done: Done, handle: AnyWindowHandle, cx: &mut Context<Self>) {
        let count = plural(done.lines as i128, "line", "lines");
        let text = format!("Exported {count} to “{}”.", done.name());
        let stays = done.cut && self.shown;
        let close = self.shown && !stays;
        if stays {
            self.ended = Some(done.clone());
        }
        self.shown &= stays;
        cx.defer(move |cx| {
            handle
                .update(cx, |_, window, cx| {
                    if close && window.has_active_dialog(cx) {
                        window.close_dialog(cx);
                    }
                    match (&done.missing, stays) {
                        (_, true) => {}
                        (Some(why), _) => notice::warn(format!("{text} It is not complete. {why}"), window, cx),
                        (None, _) => {
                            let path = done.path.clone();
                            notice::done_with(
                                text,
                                cloud_core::platform::REVEAL,
                                move |_, cx| cx.reveal_path(&path),
                                window,
                                cx,
                            );
                        }
                    }
                })
                .ok();
        });
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = false;
        self.ended = None;
        window.close_dialog(cx);
        cx.notify();
    }

    fn render_choice(&self, facts: &Facts, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (scope, form) = (cx.entity(), cx.entity());
        let label = |text: &'static str| div().text_label().child(text);
        let read = format!("The {} read", plural(facts.read as i128, "line", "lines"));
        let all = self.all && facts.more;
        let says = match all {
            true => facts.all.clone(),
            false => match &facts.lacks {
                Some(why) if !facts.complete => format!(
                    "{} {why} The name of the file says that it is not complete.",
                    says_read(facts.read)
                ),
                _ => says_read(facts.read),
            },
        };
        v_flex()
            .gap(space::LG)
            .when(facts.more, |col| {
                col.child(
                    v_flex().gap(space::SM).child(label("Lines")).child(
                        RadioGroup::vertical("export-lines")
                            .selected_index(Some(all as usize))
                            .child(Radio::new("export-read").label(read))
                            .child(Radio::new("export-every").label("Everything that matches the search"))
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
                v_flex().gap(space::SM).child(label("Form")).child(
                    RadioGroup::horizontal("export-format")
                        .selected_index(Some(self.format))
                        .children(
                            Format::ALL.map(|f| Radio::new(ui::id(format!("format-{}", f.ending()))).label(f.label())),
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
            .child(dialog::says("export-says", Tone::Quiet, says, cx))
    }
}

impl Render for Question {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = dialog::body();
        if self.is_busy() {
            let stopping = self.stop.load(Ordering::Relaxed);
            let n = self.written.load(Ordering::Relaxed);
            let text = format!(
                "{} written so far. Reading older ones…",
                plural(n as i128, "line", "lines")
            );
            let stop = Button::new("export-stop")
                .label(if stopping { "Stopping…" } else { "Stop" })
                .disabled(stopping)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.stop.store(true, Ordering::Relaxed);
                    cx.notify();
                }));
            return body
                .child(
                    div()
                        .id("export-progress")
                        .test_support()
                        .role(Role::Status)
                        .aria_label(text.clone())
                        .font_features(ui::tabular())
                        .child(text),
                )
                .child(dialog::buttons(None::<Button>, [stop]));
        }
        if let Some(done) = &self.ended {
            let text = format!(
                "{} “{}” holds the {} that were read before, and its name says that it is not complete.",
                done.missing.clone().unwrap_or_default(),
                done.name(),
                plural(done.lines as i128, "line", "lines")
            );
            let close = Button::new("export-close")
                .label("Close")
                .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
            return body
                .child(dialog::says("export-ended", Tone::Warning, text, cx))
                .child(dialog::buttons(None::<Button>, [close]));
        }
        let Ok(facts) = self.page.read_with(cx, Facts::of) else {
            return body;
        };
        let failed = self.work.value.error().map(|e| {
            let text = format!(
                "The file could not be written. {} Nothing was written.",
                e.explanation()
            );
            dialog::says("export-failed", Tone::Danger, text, cx)
        });
        let cancel = Button::new("export-cancel")
            .label("Cancel")
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
        let start = Button::new("export-start")
            .primary()
            .label("Export")
            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)));
        body.child(self.render_choice(&facts, cx))
            .children(failed)
            .child(dialog::buttons(cancel, [start]))
    }
}

impl Logs {
    /// Asks what to write, or shows the export that is going on.
    pub(super) fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let page = cx.weak_entity();
        let question = self
            .export
            .get_or_insert_with(|| cx.new(|_| Question::new(page)))
            .clone();
        question.update(cx, |q, _| q.shown = true);
        window.open_dialog(cx, move |dialog, window, cx| {
            let (enter, closed) = (question.clone(), question.clone());
            dialog
                .titled("Export the lines", width::DIALOG, window, cx)
                .on_ok(move |_, window, cx| {
                    let question = enter.clone();
                    window.defer(cx, move |window, cx| question.update(cx, |q, cx| q.start(window, cx)));
                    false
                })
                // Closed with Escape or the cross. An export that is going on goes on.
                .on_close(move |_, _, cx| {
                    let question = closed.clone();
                    cx.defer(move |cx| {
                        question.update(cx, |q, _| {
                            q.shown = false;
                            q.ended = None;
                        })
                    });
                })
                .child(question.clone())
        });
    }

    pub(super) fn render_export(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let busy = self.export.as_ref().is_some_and(|q| q.read(cx).is_busy());
        Button::new("logs-export")
            .fitted()
            .outline()
            .icon(gpui_kit::assets::IconName::Download)
            .label(if busy { "Exporting…" } else { "Export" })
            .tooltip_with_action(
                "Write the lines to a file",
                &super::actions::ExportAs,
                Some(super::actions::KEYS),
            )
            .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)))
    }
}
