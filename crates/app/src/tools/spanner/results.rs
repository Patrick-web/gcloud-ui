//! What a query tab shows under its editor.

use super::export::{self, Rows};
use super::grid::zone;
use super::query_doc::QueryDoc;
use super::selected::selection;
use super::session::{Outcome, Phase};
use super::table_doc::zone_button;
use super::{plan_view, session};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, segments, views};
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use crate::ui::{self, handler, on_click, states};
use cloud_core::ErrorKind;
use cloud_core::format::{duration_ms, plural, short_name, shorten_middle};
use cloud_core::spanner::request::{explain, line_and_column};
use cloud_gcp::spanner::{Mode, Query};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Role, TestSupportExt as _, Window, div};

/// The statement on one line.
fn line(sql: &str) -> String {
    sql.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn status(o: &Outcome, clock: String) -> String {
    let rows = plural(o.held as i128, "row", "rows");
    let time = duration_ms(o.elapsed_ms());
    let from = short_name(&o.database);
    match &o.phase {
        Phase::Waiting => "Waiting".into(),
        Phase::Running if o.held > 0 => format!("Running · {rows} so far · {time}"),
        Phase::Running => match o.work.as_ref().and_then(|w| w.progress) {
            Some(p) => format!("Changing the schema · {p}% · {time}"),
            None if o.is_schema() => format!("Changing the schema · {time}"),
            None => format!("Running · {time}"),
        },
        Phase::Held => format!("First {rows} · {time} · from {from} · read {clock}"),
        Phase::Done if o.job.mode == Mode::Plan => format!("Plan, nothing ran · {time} · from {from}"),
        Phase::Done if o.is_schema() || o.changed.is_some() => {
            let mut words = o.words();
            words[..1].make_ascii_uppercase();
            format!("{words} · {time} · in {from} · {clock}")
        }
        Phase::Done if o.total > o.held => {
            let all = cloud_core::format::count(o.total as i128);
            format!("First {rows} of {all} · {time} · from {from} · read {clock}")
        }
        Phase::Done => format!("{rows} · {time} · from {from} · read {clock}"),
        Phase::Failed(_) | Phase::Stopped if o.held > 0 => {
            format!("{rows}, incomplete · {time} · from {from} · read {clock}")
        }
        Phase::Failed(_) => format!("Failed · {time} · in {from}"),
        Phase::Stopped => format!("Stopped · {time} · in {from}"),
        Phase::NotRun => "Not run".into(),
    }
}

impl QueryDoc {
    pub(super) fn render_results(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let o = session.current()?;
        let both = o.plan.is_some() && o.grid.is_some();
        let several = session.outcomes.len() > 1;
        let names: Vec<String> = session.outcomes.iter().map(Outcome::words).collect();
        let shown = session.shown;
        let (tabs, pages) = (self.session.clone(), cx.entity());
        let plan_shown = self.plan_shown;
        let head = (several || both).then(|| {
            h_flex()
                .px(space::MD)
                .pt(space::XS)
                .gap(space::SM)
                // Looking at another result doesn't take the keyboard away from the SQL.
                .capture_any_mouse_down(|_, window, _| window.prevent_default())
                .when(several, |h| {
                    let words = |(i, words): (usize, String)| {
                        let n = i + 1;
                        (i, (format!("{n} · {words}"), format!("Result {n}, {words}")))
                    };
                    let results = names.into_iter().enumerate().map(words);
                    h.child(views("results", results, shown, move |i, _, cx| {
                        tabs.update(cx, |s, cx| s.show(*i, cx))
                    }))
                })
                .child(div().flex_1())
                .when(both, |h| {
                    h.child(segments(
                        "result-pages",
                        [(false, "Rows"), (true, "Plan")],
                        plan_shown,
                        move |plan, _, cx| {
                            pages.update(cx, |this, cx| {
                                this.plan_shown = *plan;
                                cx.notify();
                            })
                        },
                    ))
                })
        });
        let grid = o.grid.as_ref().filter(|_| !(both && plan_shown));
        let selected = grid.and_then(|g| selection(g, &self.exporter, "query", &o.database, cx));
        let held = matches!(o.phase, Phase::Held);
        let body = self.render_outcome(window, cx);
        Some(
            v_flex()
                .size_full()
                .children(head)
                .child(div().flex_1().min_h_0().overflow_hidden().child(body))
                .child(match selected {
                    // What says that this is only a part stays in sight.
                    Some(s) if held => v_flex()
                        .flex_none()
                        .child(s.over(div().h(height::toolbar()), cx))
                        .child(self.render_status(window, cx))
                        .into_any_element(),
                    Some(s) => s.over(self.render_status(window, cx), cx).into_any_element(),
                    None => self.render_status(window, cx).into_any_element(),
                })
                .into_any_element(),
        )
    }

    fn render_outcome(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let Some(o) = session.current() else {
            return div().into_any_element();
        };
        let again = handler(cx, |this: &mut Self, window, cx| this.run_again(window, cx));
        if let Some(plan) = o.plan.as_ref().filter(|_| self.plan_shown || o.grid.is_none()) {
            return plan_view::draw(plan, cx).into_any_element();
        }
        let grid = session.grid().cloned();
        if grid.is_none() && o.is_running() {
            let stop = handler(cx, |this: &mut Self, _, cx| this.cancel(cx));
            return states::loading("Running", stop, window, cx).into_any_element();
        }
        // Changes before the statement that failed are in place, and must not run twice.
        let goes_on = session.stopped_at().is_some();
        let (again_label, kept) = match goes_on {
            true => (
                "Go on from here",
                " What ran before it is in place and does not run again.",
            ),
            false => ("Run again", ""),
        };
        let run_again = |id: &'static str| {
            Button::new(id)
                .fitted()
                .icon(IconName::RotateCw)
                .label(again_label)
                .on_click(on_click(&again))
        };
        if let Phase::Failed(e) = &o.phase
            && e.is_login()
            && o.signed_in_since
        {
            let text =
                format!("It did not run, because the login had ended. A change never runs again by itself.{kept}");
            return states::empty(IconName::CircleCheck, "You are signed in again", &text, cx)
                .child(run_again("run-after-login"))
                .into_any_element();
        }
        let old_rows = || {
            let sql = session.old_sql.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("These rows are from the run before: {}", shorten_middle(&sql, 80))
        };
        match (&o.phase, grid) {
            (Phase::Failed(e), Some(grid)) if o.is_incomplete() => bar(
                "Not all rows came",
                format!(
                    "{}. These are the {} that did.",
                    e.title(),
                    plural(o.held as i128, "row", "rows")
                ),
                run_again("run-again"),
            )
            .child(div().flex_1().min_h_0().child(grid))
            .into_any_element(),
            (Phase::Failed(e), _) if e.kind == ErrorKind::Invalid => self.render_mistake(o, cx),
            (Phase::Failed(e), Some(grid)) => bar(
                "It did not run",
                format!("{}. {}", e.title(), old_rows()),
                run_again("run-again"),
            )
            .child(div().flex_1().min_h_0().child(grid))
            .into_any_element(),
            (Phase::Failed(e), _) if goes_on => {
                states::error_with("query-error", e, again, (again_label, Some(kept.trim())), cx).into_any_element()
            }
            (Phase::Failed(e), _) => states::error("query-error", e, again, cx).into_any_element(),
            (Phase::Stopped, _) if o.is_schema() => states::empty(
                IconName::CircleStop,
                "No longer followed",
                "The schema change goes on at the server. It is listed under Operations, where it can be cancelled.",
                cx,
            )
            .into_any_element(),
            (Phase::Stopped, _) if o.job.how == session::How::Pieces => states::empty(
                IconName::CircleStop,
                "Stopped",
                "Pieces that were already saved stay. Some rows may be changed and others not.",
                cx,
            )
            .into_any_element(),
            (Phase::Stopped, _) if o.job.kind.is_change() => {
                states::empty(IconName::CircleStop, "Stopped", "The transaction was rolled back.", cx)
                    .into_any_element()
            }
            (Phase::Stopped, Some(grid)) => {
                let what = match o.grid.is_some() {
                    true => "These are the rows that came before you stopped it.".into(),
                    false => old_rows(),
                };
                bar("Stopped", what, run_again("run-again"))
                    .child(div().flex_1().min_h_0().child(grid))
                    .into_any_element()
            }
            (Phase::Stopped, None) => states::empty(IconName::CircleStop, "Stopped", "Nothing was read.", cx)
                .child(run_again("run-again"))
                .into_any_element(),
            (Phase::NotRun, _) => states::empty(
                IconName::CircleStop,
                "Not run",
                "A statement before it failed or was stopped.",
                cx,
            )
            .into_any_element(),
            (Phase::Done, _) if o.is_schema() => states::empty(
                IconName::CircleCheck,
                "The schema was changed",
                "The table list shows it as well.",
                cx,
            )
            .into_any_element(),
            (Phase::Done, _) if o.job.how == session::How::Pieces => {
                let rows = plural(o.changed.unwrap_or(0) as i128, "row was", "rows were");
                states::empty(
                    IconName::CircleCheck,
                    &format!("At least {rows} changed"),
                    "The change is saved. Spanner does not tell the exact number.",
                    cx,
                )
                .into_any_element()
            }
            (Phase::Done, _) if o.changed == Some(0) => states::empty(
                IconName::CircleCheck,
                "No rows changed",
                "No row fits the statement, so there is nothing to save.",
                cx,
            )
            .into_any_element(),
            (Phase::Done, Some(grid)) if o.held == 0 => {
                let names: Vec<String> = grid
                    .read(cx)
                    .cells(cx)
                    .data
                    .fields
                    .iter()
                    .map(|f| f.name.clone())
                    .collect();
                states::empty(
                    IconName::Table,
                    "No rows",
                    &format!("The query ran. Its columns are {}.", names.join(", ")),
                    cx,
                )
                .into_any_element()
            }
            (Phase::Done, None) => {
                states::empty(IconName::CircleCheck, "Done", "The statement returned no rows.", cx).into_any_element()
            }
            (_, Some(grid)) => div()
                .size_full()
                // Rows of the run before stay readable, but look old.
                .map(|place| states::dimmed(place, o.grid.is_none() || o.undone))
                .child(grid)
                .into_any_element(),
            (_, None) => div().into_any_element(),
        }
    }

    /// Google's words about the SQL, once, and the way to the place.
    fn render_mistake(&self, o: &Outcome, cx: &Context<Self>) -> AnyElement {
        let Phase::Failed(e) = &o.phase else {
            return div().into_any_element();
        };
        let (text, at) = explain(&e.detail, &o.job.sql);
        let all = self.sql(cx);
        // Lines are counted in the whole text, as the editor does. It may have changed since.
        let here = all.get(o.job.range.clone()) == Some(o.job.sql.as_str());
        let place = at
            .filter(|_| here)
            .map(|at| line_and_column(&all, o.job.range.start + at));
        v_flex()
            .size_full()
            .p(space::LG)
            .gap(space::SM)
            .items_start()
            .child(
                h_flex()
                    .gap(space::SM)
                    .text_heading()
                    .child(Icon::new(IconName::CircleX).small().text_color(cx.theme().danger))
                    .child("Spanner could not run this"),
            )
            .child(
                div()
                    .id("query-mistake")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(text.clone())
                    .max_w(width::SETTINGS)
                    .text_body()
                    .child(text),
            )
            .when(self.session.read(cx).holds_changes(), |d| {
                let text = "The changes before it are in the open transaction. Run the list again to choose: only the rest, or everything from the start.";
                d.child(
                    div()
                        .id("changes-in-place")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(text)
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(text),
                )
            })
            .children(place.map(|(line, column)| {
                Button::new("go-to-mistake")
                    .fitted()
                    .outline()
                    .icon(IconName::Crosshair)
                    .label(format!("Line {line}, column {column}"))
                    .on_click(cx.listener(|this, _, window, cx| this.go_to_mistake(window, cx)))
            }))
            .into_any_element()
    }

    fn render_status(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = cx.theme();
        let session = self.session.read(cx);
        let narrow = window.viewport_size().width / window.rem_size() < 76.;
        let o = session.current();
        let text = o
            .map(|o| status(o, ui::clock(o.at, zone(&self.common, cx).0)))
            .unwrap_or_default();
        let ran = o.map(|o| line(&o.job.sql)).unwrap_or_default();
        let held = o.is_some_and(|o| matches!(o.phase, Phase::Held));
        // The order was made here, so the smallest value of all may not be among them.
        let sorted = o
            .and_then(|o| o.grid.as_ref())
            .is_some_and(|g| g.read(cx).cells(cx).sort.is_some());
        let has_rows = o.is_some_and(|o| o.held > 0 && !o.is_running());
        let tip = ran.clone();
        let utc = self.common.prefs.read(cx).utc;
        h_flex()
            .flex_wrap()
            .px(space::MD)
            .py(space::XS)
            .gap(space::SM)
            .text_body()
            .text_color(theme.muted_foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("result-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .font_features(ui::tabular())
                    .tooltip({
                        let text = text.clone();
                        move |window, cx| Tooltip::new(text.clone()).build(window, cx)
                    })
                    .child(text),
            )
            .when(held && sorted, |f| {
                let text = "Only these rows are sorted. Add ORDER BY to sort all of them";
                let tip = move |window: &mut Window, cx: &mut App| Tooltip::new(text).build(window, cx);
                f.child(
                    h_flex()
                        .id("sorted-part")
                        .test_support()
                        .role(Role::Status)
                        .aria_label(text)
                        .gap(space::XS)
                        .text_color(theme.warning)
                        .tooltip(tip)
                        .child(Icon::new(IconName::TriangleAlert).small())
                        .child(if narrow { "Only these rows are sorted" } else { text }),
                )
            })
            .when(held, |f| {
                f.child(
                    Button::new("load-more")
                        .xsmall()
                        .outline()
                        .label("Load more")
                        .tooltip(format!(
                            "Reads another {} rows",
                            cloud_core::format::count(session::ROWS_AT_ONCE as i128)
                        ))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.session.update(cx, |s, cx| s.load_more(window, cx))),
                        ),
                )
            })
            .child(self.exporter.clone())
            .child(
                div()
                    .id("ran")
                    .test_support()
                    .role(Role::Label)
                    .aria_label(format!("Ran {ran}"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_code(cx)
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    // Beside the longer note there is no room for it.
                    .when(!narrow && !(held && sorted), |d| d.child(ran)),
            )
            .child(
                // They stay together at the end, also on a line of their own.
                h_flex()
                    .flex_none()
                    .ml_auto()
                    .gap(space::SM)
                    .child(
                        Button::new("export")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Download)
                            .label("Export")
                            .disabled(!has_rows || self.exporter.read(cx).is_busy())
                            .on_click(cx.listener(|this, _, window, cx| this.export(window, cx))),
                    )
                    .child(zone_button(&self.common, utc, window)),
            )
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let Some(o) = session.current() else { return };
        let Some(grid) = o.grid.as_ref() else { return };
        let cells = grid.read(cx).cells(cx);
        let rows = Rows {
            title: "query".into(),
            name: "query".into(),
            database: o.database.clone(),
            fields: cells.data.fields.clone(),
            loaded: cells.rows.clone(),
            every: matches!(o.phase, Phase::Held).then(|| Query {
                sql: o.job.sql.clone(),
                params: o.job.params.clone(),
                ..Default::default()
            }),
            every_label: "Every row of the query, which runs again".into(),
            types: cells.data.types.clone(),
        };
        export::ask(&self.exporter, rows, window, cx);
    }
}

/// A line above rows that are not the whole answer.
fn bar(title: &'static str, text: String, button: Button) -> gpui_kit::Div {
    let note = Note::new("result-bar", Tone::Warning, format!("{title}. {text}"));
    v_flex()
        .size_full()
        .child(note.role(Role::Status).strip().button(button))
}
