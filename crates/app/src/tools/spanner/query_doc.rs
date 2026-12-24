//! A query tab: its own database, the editor, and what came back.

use super::actions::{Explain, FormatSql, Run, RunAll, Save, Stop};
use super::assist::Assist;
use super::export::Exporter;
use super::grid::{Grid, GridEvent};
use super::params::{ParamForm, ParamsChanged};
use super::picker::{Picked, Picker};
use super::session::{Job, Phase, Session, SessionEvent};
use super::{Common, DocEvent, read_as};
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::{self, notice, prompt};
use cloud_core::format::short_name;
use cloud_core::settings::SavedQuery;
use cloud_core::spanner::request::{Param, explain, word_at};
use cloud_core::spanner::sql::{classify, format, params, statement_at, statements};
use cloud_gcp::spanner::Mode;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::highlighter::{Diagnostic, DiagnosticSeverity};
use gpui_kit::component::input::{
    Editor, EditorState, InputEvent, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, RopeExt as _,
};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::resizable::{ResizableState, resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div, relative};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

pub struct QueryDoc {
    pub(super) common: Common,
    database: String,
    editor: Entity<EditorState>,
    assist: Rc<Assist>,
    params: Entity<ParamForm>,
    pub(super) session: Entity<Session>,
    pub(super) exporter: Entity<Exporter>,
    pub(super) plan_shown: bool,
    /// Around the statements that ran.
    ran: RangeDecorationCollection,
    /// The word that the shown error is about.
    mistake: Option<Range<usize>>,
    listened: HashSet<gpui_kit::EntityId>,
    grids: Vec<Subscription>,
    panes: Entity<ResizableState>,
    saved_as: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for QueryDoc {}

impl Focusable for QueryDoc {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl QueryDoc {
    pub fn new(
        common: Common,
        database: String,
        sql: String,
        known: Vec<Param>,
        saved_as: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut assist = None;
        let mut ran = None;
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("sql")
                .line_number(true)
                .placeholder("SELECT …")
                .default_value(sql.clone());
            assist = Some(Assist::install(common.catalog.clone(), &database, &mut state));
            ran = Some(state.create_range_decorations_collection(vec![], cx));
            state
        });
        let params = cx.new(|_| ParamForm::new(common.clone(), known));
        let session = cx.new(|_| Session::new(common.clone()));
        let exporter = cx.new(|_| Exporter::default());
        common.catalog.update(cx, |c, cx| c.need_schema(&database, cx));
        let subscriptions = vec![
            cx.subscribe_in(&editor, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.clear_mistake(cx);
                    this.follow(window, cx);
                    cx.emit(DocEvent::Changed);
                }
            }),
            cx.subscribe(&params, |_, _, _: &ParamsChanged, cx| cx.emit(DocEvent::Changed)),
            cx.observe_in(&common.catalog, window, |this, _, window, cx| this.follow(window, cx)),
            cx.observe_in(&session, window, |this, _, window, cx| {
                this.listen(window, cx);
                cx.notify();
            }),
            cx.subscribe(&session, |this, _, event: &SessionEvent, cx| {
                let SessionEvent::Failed(index) = event;
                this.mark_mistake(*index, cx);
            }),
            cx.observe(&exporter, |_, _, cx| cx.notify()),
            cx.observe(&common.prefs, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            common,
            database,
            editor,
            assist: assist.expect("made with the editor"),
            params,
            session,
            exporter,
            plan_shown: false,
            ran: ran.expect("made with the editor"),
            mistake: None,
            listened: HashSet::new(),
            grids: vec![],
            panes: cx.new(|_| ResizableState::default()),
            saved_as,
            _subscriptions: subscriptions,
        };
        this.follow(window, cx);
        this
    }

    pub fn database(&self) -> &str {
        &self.database
    }

    pub fn sql(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    pub fn params(&self, cx: &App) -> Vec<Param> {
        self.params.read(cx).filled()
    }

    pub fn set_saved_as(&mut self, name: Option<String>) {
        self.saved_as = name;
    }

    pub fn is_busy(&self, cx: &App) -> bool {
        self.session.read(cx).is_busy()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |s, cx| s.stop(cx));
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (sql, database) = (self.sql(cx), self.database.clone());
        self.params.update(cx, |p, cx| p.follow(&sql, &database, window, cx));
    }

    fn set_database(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.common.catalog.update(cx, |c, cx| c.need_schema(&name, cx));
        *self.assist.database.borrow_mut() = name.clone();
        self.database = name;
        self.follow(window, cx);
        cx.emit(DocEvent::Changed);
        cx.notify();
    }

    fn pick_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (project, catalog) = (self.common.project.to_string(), self.common.catalog.clone());
        let current = Some(self.database.clone());
        let view = cx.weak_entity();
        let done = move |picked, window: &mut Window, cx: &mut App| {
            if let Picked::Database(name) = picked {
                view.update(cx, |this, cx| this.set_database(name, window, cx)).ok();
            }
        };
        let picker = cx.new(|cx| Picker::new(project, catalog, current, true, done, window, cx));
        Picker::open(picker, window, cx);
    }

    // Running

    /// The selected statements, or the one at the cursor.
    fn chosen(&self, cx: &App) -> Vec<Range<usize>> {
        let editor = self.editor.read(cx);
        let sql = editor.value();
        let selected = editor.selected_range();
        match selected.is_empty() {
            true => statement_at(&sql, editor.cursor()).into_iter().collect(),
            false => statements(&sql[selected.clone()])
                .into_iter()
                .map(|r| r.start + selected.start..r.end + selected.start)
                .collect(),
        }
    }

    fn run(&mut self, all: bool, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let sql = self.sql(cx);
        let ranges = match all {
            true => statements(&sql),
            false => self.chosen(cx),
        };
        if ranges.is_empty() {
            notice::warn("There is no statement to run", window, cx);
            return;
        }
        let mut jobs = vec![];
        let names: Vec<String> = ranges.iter().flat_map(|r| params(&sql[r.clone()])).collect();
        let Some(values) = self.params.update(cx, |p, cx| p.values(&names, window, cx)) else {
            return;
        };
        for range in ranges {
            let text = sql[range.clone()].to_string();
            let used = params(&text);
            jobs.push(Job {
                kind: classify(&text),
                params: values.iter().filter(|v| used.contains(&v.0)).cloned().collect(),
                sql: text,
                range,
                mode,
            });
        }
        if mode != Mode::Plan && jobs.iter().any(|j| j.kind.is_change()) {
            let project = self.common.project.to_string();
            if !AppState::can_edit(cx, &project) {
                questions::switch_editing_on(project.clone(), project, window, cx);
                return;
            }
        }
        self.start(jobs, window, cx);
    }

    fn start(&mut self, jobs: Vec<Job>, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_mistake(cx);
        let colour = cx.theme().primary.opacity(0.08);
        let marks = jobs.iter().map(|j| {
            RangeDecoration::new(j.range.clone())
                .with_style(RangeDecorationStyle::Fill)
                .with_color(colour)
        });
        self.ran.set(marks.collect(), cx);
        self.plan_shown = jobs.iter().any(|j| j.mode != Mode::Run);
        let database = self.database.clone();
        self.session.update(cx, |s, cx| s.run(jobs, &database, window, cx));
    }

    /// The same statements with the same values, on the database they ran on.
    pub(super) fn run_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let jobs = session.outcomes.iter().map(|o| o.job.clone()).collect();
        let database = session.current().map(|o| o.database.clone()).unwrap_or_default();
        self.clear_mistake(cx);
        self.session.update(cx, |s, cx| s.run(jobs, &database, window, cx));
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let grid = self.session.read(cx).grid().cloned();
        if self.is_busy(cx) {
            self.cancel(cx);
        } else if !grid.is_some_and(|g| g.update(cx, |g, cx| g.close_panel(window, cx))) {
            cx.propagate();
        }
    }

    /// Hears what the grids of the results ask for.
    fn listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let grids: Vec<Entity<Grid>> = self
            .session
            .read(cx)
            .outcomes
            .iter()
            .filter_map(|o| o.grid.clone())
            .collect();
        if grids.is_empty() {
            self.grids.clear();
            self.listened.clear();
        }
        for grid in grids {
            if self.listened.insert(grid.entity_id()) {
                self.grids.push(cx.subscribe_in(&grid, window, Self::on_grid));
            }
        }
    }

    fn on_grid(&mut self, grid: &Entity<Grid>, event: &GridEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            GridEvent::Sort(sort) => grid.update(cx, |g, cx| g.sort_held(sort.clone(), cx)),
            GridEvent::ReadAs(column) => read_as::ask(&self.common, &self.database, column, grid, window, cx),
            // The rest belongs to the rows of one table.
            _ => {}
        }
    }

    // A mistake in the text

    fn mark_mistake(&mut self, index: usize, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let Some(o) = session.outcomes.get(index) else { return };
        let Phase::Failed(e) = &o.phase else { return };
        let (text, at) = explain(&e.detail, &o.job.sql);
        let (Some(at), start, sql) = (at, o.job.range.start, o.job.sql.clone()) else {
            return;
        };
        if self.sql(cx).get(o.job.range.clone()) != Some(sql.as_str()) {
            return;
        }
        let word = word_at(&sql, at);
        let word = word.start + start..word.end + start;
        self.mistake = Some(word.clone());
        self.editor.update(cx, |e, cx| {
            let rope = e.text();
            let place = rope.offset_to_position(word.start)..rope.offset_to_position(word.end);
            if let Some(marks) = e.diagnostics_mut() {
                marks.clear();
                marks.push(Diagnostic::new(place, text).with_severity(DiagnosticSeverity::Error));
            }
            cx.notify();
        });
    }

    fn clear_mistake(&mut self, cx: &mut Context<Self>) {
        if self.mistake.take().is_some() {
            self.editor.update(cx, |e, cx| {
                if let Some(marks) = e.diagnostics_mut() {
                    marks.clear();
                }
                cx.notify();
            });
        }
    }

    pub(super) fn go_to_mistake(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(word) = self.mistake.clone() {
            self.editor.update(cx, |e, cx| {
                e.focus(window, cx);
                e.set_selected_range(word, cx);
            });
        }
    }

    // The text

    fn format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let old = self.sql(cx);
        let new = format(&old);
        if new != old {
            self.editor.update(cx, |e, cx| e.replace_all(new, window, cx));
        }
    }

    /// Keeps the query under its name, or asks for one.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sql(cx).trim().is_empty() {
            notice::warn("There is nothing to save yet", window, cx);
            return;
        }
        if let Some(name) = self.saved_as.clone() {
            self.save_as(name, window, cx);
            return;
        }
        let view = cx.entity();
        let done = move |name: String, window: &mut Window, cx: &mut App| {
            let project = view.read(cx).common.project.clone();
            let taken = AppState::settings(cx)
                .saved_queries
                .get(&*project)
                .is_some_and(|l| l.iter().any(|q| q.name == name));
            if !taken {
                view.update(cx, |this, cx| this.save_as(name, window, cx));
                return;
            }
            let view = view.clone();
            questions::ask(window, cx, move |dialog, opening, _, _| {
                let (view, name, opening) = (view.clone(), name.clone(), opening.clone());
                dialog
                    .confirm()
                    .title(format!("Replace the saved query “{name}”?"))
                    .description("There is already a query with this name. Its text will be lost.")
                    .ok_text("Replace")
                    .on_ok(move |_, window, cx| {
                        if opening.unread(window) {
                            return false;
                        }
                        view.update(cx, |this, cx| this.save_as(name.clone(), window, cx));
                        true
                    })
            });
        };
        prompt::name("Save the query", "Name", String::new(), "Save", done, window, cx);
    }

    fn save_as(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let query = SavedQuery {
            name: name.clone(),
            sql: self.sql(cx),
            database: self.database.clone(),
        };
        let project = self.common.project.to_string();
        AppState::edit_settings(cx, |s| {
            let list = s.saved_queries.entry(project).or_default();
            match list.iter_mut().find(|q| q.name == name) {
                Some(old) => *old = query,
                None => list.push(query),
            }
        });
        self.saved_as = Some(name.clone());
        notice::done(format!("Saved as “{name}”"), window, cx);
        cx.emit(DocEvent::Saved(name));
    }

    fn render_toolbar(&self, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let name = short_name(&self.database).to_string();
        let view = cx.entity();
        let run = match self.is_busy(cx) {
            true => Button::new("stop")
                .small()
                .outline()
                .icon(IconName::Square)
                .label("Stop")
                .tooltip_with_action("Stop the query", &Stop, Some("Spanner"))
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
                .into_any_element(),
            false => DropdownButton::new("run-group")
                .small()
                .primary()
                .button(
                    Button::new("run")
                        .icon(IconName::Play)
                        .label("Run")
                        .tooltip_with_action("Run the statement at the cursor", &Run, Some("Query"))
                        .on_click(cx.listener(|this, _, window, cx| this.run(false, Mode::Run, window, cx))),
                )
                .menu_accessibility_label("More ways to run")
                .dropdown_menu(move |menu, _, _| {
                    let item = |label: &'static str, all: bool, mode: Mode| {
                        let view = view.clone();
                        PopupMenuItem::new(label)
                            .on_click(move |_, window, cx| view.update(cx, |this, cx| this.run(all, mode, window, cx)))
                    };
                    menu.item(item("Run every statement", true, Mode::Run).action(Box::new(RunAll)))
                        .separator()
                        .item(item("Show the plan, without running", false, Mode::Plan).action(Box::new(Explain)))
                        .item(item("Run and measure each step", false, Mode::Profile))
                })
                .into_any_element(),
        };
        h_flex()
            .px_3()
            .py_2()
            .gap_2()
            .child(run)
            .child(
                Button::new("query-database")
                    .small()
                    .ghost()
                    .icon(IconName::Database)
                    .label(name.clone())
                    .accessibility_label(format!("Runs in {name}"))
                    .tooltip("Choose where this query runs")
                    .dropdown_caret(true)
                    .on_click(cx.listener(|this, _, window, cx| this.pick_database(window, cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("format")
                    .small()
                    .ghost()
                    .icon(IconName::WandSparkles)
                    .when(!narrow, |b| b.label("Format"))
                    .accessibility_label("Format the SQL")
                    .tooltip_with_action("Format the SQL", &FormatSql, Some("Query"))
                    .on_click(cx.listener(|this, _, window, cx| this.format(window, cx))),
            )
            .child(
                Button::new("save-query")
                    .small()
                    .ghost()
                    .icon(IconName::Bookmark)
                    .when(!narrow, |b| b.label("Save"))
                    .accessibility_label("Save the query")
                    .tooltip_with_action("Save the query", &Save, Some("Query"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
    }
}

impl Render for QueryDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rem = window.rem_size();
        let narrow = window.viewport_size().width / rem < 76.;
        let results = self.render_results(window, cx);
        let form = (!self.params.read(cx).is_empty()).then(|| self.params.clone());
        let editor = v_flex()
            .size_full()
            .child(
                div().id(ui::id("editor")).flex_1().min_h_0().child(
                    Editor::new(&self.editor)
                        .appearance(false)
                        .aria_label("SQL")
                        .h(relative(1.)),
                ),
            )
            .children(form);
        v_flex()
            .key_context("Query")
            .size_full()
            .on_action(cx.listener(|this, _: &Run, window, cx| this.run(false, Mode::Run, window, cx)))
            .on_action(cx.listener(|this, _: &RunAll, window, cx| this.run(true, Mode::Run, window, cx)))
            .on_action(cx.listener(|this, _: &Explain, window, cx| this.run(false, Mode::Plan, window, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| this.stop(window, cx)))
            .on_action(cx.listener(|this, _: &FormatSql, window, cx| this.format(window, cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save(window, cx)))
            .child(self.render_toolbar(narrow, cx))
            .child(div().flex_1().min_h_0().map(|area| {
                match results {
                    None => area.child(editor),
                    Some(results) => area.child(
                        v_resizable("query-panes")
                            .with_state(&self.panes)
                            .child(
                                resizable_panel()
                                    .size(rem * 14.)
                                    .size_range(rem * 5.0..rem * 80.)
                                    .child(editor),
                            )
                            .child(resizable_panel().size_range(rem * 8.0..rem * 200.).child(results)),
                    ),
                }
            }))
    }
}
