//! A query tab: its own database, the editor, and what came back.

use super::actions::{Commit, Explain, FormatSql, RollBack, Run, RunAll, Save, Stop, SwapPane};
use super::assist::Assist;
use super::export::Exporter;
use super::grid::{Grid, GridEvent};
use super::params::{ParamForm, ParamsChanged};
use super::picker::{Offers, Picked, Picker};
use super::session::{How, Job, Phase, Session, SessionEvent};
use super::transaction::{self, Why};
use super::{Common, DocEvent, read_as};
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::prompt::{self, Confirm, Later};
use crate::ui::roles::roles;
use crate::ui::split::{Span, Split};
use crate::ui::tokens::space;
use crate::ui::{self, notice};
use cloud_core::format::{plural, short_name};
use cloud_core::settings::SavedQuery;
use cloud_core::spanner::request::{Param, explain, word_at};
use cloud_core::spanner::sql::{Kind, Reach, Verb, classify, count_reached, format, params, statement_at, statements};
use cloud_gcp::spanner::{Mode, Query, read_all};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::highlighter::{Diagnostic, DiagnosticSeverity};
use gpui_kit::component::input::{
    Editor, EditorState, InputEvent, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, RopeExt as _,
};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, App, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Subscription,
    TestSupportExt as _, Window, div, relative,
};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

const BUSY_SAVING: &str = "The transaction is being saved. This takes a moment.";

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
    split: Split,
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
        let session = cx.new(|cx| Session::new(common.clone(), cx));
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
            cx.subscribe(&session, |this, _, event: &SessionEvent, cx| match event {
                SessionEvent::Failed(index) => this.mark_mistake(*index, cx),
                SessionEvent::Transaction => {
                    cx.emit(DocEvent::Changed);
                    // The title bar tells of it, also when this tab is not on screen.
                    cx.refresh_windows();
                }
                SessionEvent::Saved(database) => cx.emit(DocEvent::Written(database.clone())),
                SessionEvent::SchemaChanged(database) => {
                    this.common.catalog.update(cx, |c, cx| c.load_schema(database, cx));
                }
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
            split: Split::top("query-panes", cx),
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

    /// What would be lost by closing this tab.
    pub fn unsaved(&self, cx: &App) -> Option<String> {
        let open = self.session.read(cx).open.as_ref()?;
        Some(open.summary())
    }

    pub fn is_saving(&self, cx: &App) -> bool {
        self.session.read(cx).open.as_ref().is_some_and(|o| o.committing)
    }

    fn choose_database(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(changes) = self.unsaved(cx).filter(|_| name != self.database) else {
            self.set_database(name, window, cx);
            return;
        };
        if self.is_saving(cx) {
            notice::warn(BUSY_SAVING, window, cx);
            return;
        }
        let view = cx.entity();
        let to = short_name(&name).to_string();
        Confirm::new(format!("Roll back and switch to {to}?"), "Roll back and switch")
            .text(format!(
                "The open transaction holds {changes} that are not saved. Switching the database undoes them."
            ))
            .cancel("Keep it open")
            .danger()
            .ask(
                move |window, cx| {
                    view.update(cx, |this, cx| {
                        this.session.update(cx, |s, cx| s.roll_back(Why::Asked, cx));
                        this.set_database(name.clone(), window, cx);
                    })
                },
                window,
                cx,
            );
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
                // The picker is still closing, and a question may follow.
                let view = view.clone();
                window.defer(cx, move |window, cx| {
                    view.update(cx, |this, cx| this.choose_database(name, window, cx)).ok();
                });
            }
        };
        let picker = cx.new(|cx| Picker::new(project, catalog, current, &Offers::Databases(None), done, window, cx));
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

    fn run(&mut self, all: bool, mode: Mode, how: How, window: &mut Window, cx: &mut Context<Self>) {
        let sql = self.sql(cx);
        let ranges = match all {
            true => statements(&sql),
            false => self.chosen(cx),
        };
        if ranges.is_empty() {
            notice::warn("There is no statement to run", window, cx);
            return;
        }
        let names: Vec<String> = ranges.iter().flat_map(|r| params(&sql[r.clone()])).collect();
        let Some(values) = self.params.update(cx, |p, cx| p.values(&names, window, cx)) else {
            return;
        };
        let jobs = ranges.into_iter().map(|range| {
            let text = sql[range.clone()].to_string();
            let used = params(&text);
            Job {
                kind: classify(&text),
                params: values.iter().filter(|v| used.contains(&v.0)).cloned().collect(),
                sql: text,
                range,
                mode,
                how,
            }
        });
        self.submit(jobs.collect(), window, cx);
    }

    /// True when the project may be changed. Otherwise asks to switch editing on, and then does `again`.
    /// `runs` are the statements that run then without another question.
    fn may_change(
        &self,
        runs: &[Job],
        again: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let view = cx.weak_entity();
        let again = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| again(this, window, cx)).ok();
        };
        let runs: Vec<_> = runs.iter().map(|j| j.sql.trim().to_string()).collect();
        match runs.is_empty() {
            true => questions::may_change(&self.common.project, again, window, cx),
            false => questions::may_run(&self.common.project, runs, again, window, cx),
        }
    }

    /// Everything that runs comes through here: nothing changes without its question or transaction.
    pub(super) fn submit(&mut self, jobs: Vec<Job>, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let open = session.open.is_some();
        if open && (session.is_busy() || self.is_saving(cx)) {
            notice::warn("Wait until the statement before it is done, or stop it", window, cx);
            return;
        }
        let schema = jobs.iter().filter(|j| matches!(j.kind, Kind::Ddl { .. })).count();
        let planning = jobs.iter().any(|j| j.mode == Mode::Plan);
        if schema > 0 && planning {
            notice::warn("A schema change has no plan", window, cx);
            return;
        }
        if schema > 0 && schema < jobs.len() {
            let text = "A schema change cannot run together with other statements. Select one kind and run that.";
            notice::warn(text, window, cx);
            return;
        }
        if !planning && jobs.iter().any(|j| j.kind.is_change()) {
            let again = jobs.clone();
            // The others have a question of their own.
            let asks = schema > 0 || jobs.iter().any(|j| j.how == How::Pieces);
            let runs = if asks { &[] } else { &jobs[..] };
            if !self.may_change(runs, move |this, w, cx| this.submit(again.clone(), w, cx), window, cx) {
                return;
            }
        }
        let alone = schema > 0 || jobs.iter().any(|j| j.how == How::Pieces);
        if alone && open {
            notice::warn("Commit or roll back the open transaction first", window, cx);
        } else if schema > 0 {
            self.ask_schema(jobs, window, cx);
        } else if alone {
            self.ask_pieces(jobs, window, cx);
        } else if !planning && jobs.len() > 1 && self.repeats(&jobs, cx) {
            self.ask_repeat(jobs, window, cx);
        } else {
            self.start(jobs, window, cx);
        }
    }

    /// Some of these changes are in the open transaction already.
    fn repeats(&self, jobs: &[Job], cx: &App) -> bool {
        let session = self.session.read(cx);
        let changes = jobs.iter().any(|j| j.kind.is_change());
        let stopped = changes && session.holds_changes() && session.stopped_at().is_some();
        let open = session.open.as_ref();
        open.is_some_and(|o| stopped || o.not_yet(jobs).len() < jobs.len())
    }

    /// A list that is run again would make its first changes twice. One statement on its own is
    /// repeated without a question: then it is clearly meant.
    fn ask_repeat(&mut self, jobs: Vec<Job>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.session.read(cx).open else {
            return;
        };
        let rest = open.not_yet(&jobs);
        let twice = plural((jobs.len() - rest.len()) as i128, "change", "changes");
        let fresh = rest.len() == jobs.len();
        let ask = match fresh {
            false => Confirm::new("Some of this is in the open transaction already", "").text(format!(
                "{twice} of this list worked before and would be made a second time."
            )),
            true => Confirm::new("The open transaction holds changes of the list that stopped", "").text(format!(
                "It holds {}. These statements would come on top of them.",
                open.summary()
            )),
        };
        let (view, all) = (cx.entity(), jobs);
        let anew = {
            let view = view.clone();
            move |window: &mut Window, cx: &mut App| {
                let jobs = all.clone();
                view.update(cx, |this, cx| {
                    this.session.update(cx, |s, cx| s.roll_back(Why::Asked, cx));
                    this.start(jobs, window, cx);
                });
            }
        };
        let every = "Roll back and run everything";
        if rest.is_empty() {
            ask.action(every).ask(anew, window, cx);
        } else {
            let on = if fresh {
                "Run on top of them"
            } else {
                "Run only the rest"
            };
            ask.action(on).or(every, anew).ask(
                move |window, cx| view.update(cx, |this, cx| this.start(rest.clone(), window, cx)),
                window,
                cx,
            );
        }
    }

    fn is_production(&self, cx: &App) -> bool {
        AppState::settings(cx).is_production(&self.common.project)
    }

    /// Shows the statements first. They run as one piece of work on the server.
    fn ask_schema(&mut self, jobs: Vec<Job>, window: &mut Window, cx: &mut Context<Self>) {
        let sql = jobs.iter().map(|j| j.sql.trim()).collect::<Vec<_>>().join(";\n\n");
        let drops: Vec<String> = jobs
            .iter()
            .filter_map(|j| match &j.kind {
                Kind::Ddl { drops } => drops.clone(),
                _ => None,
            })
            .collect();
        let range = jobs.first().map_or(0, |j| j.range.start)..jobs.last().map_or(0, |j| j.range.end);
        let job = Job {
            sql: sql.clone(),
            range,
            kind: Kind::Ddl {
                drops: drops.first().cloned(),
            },
            params: vec![],
            mode: Mode::Run,
            how: How::Normal,
        };
        let place = short_name(&self.database).to_string();
        let mut ask = Confirm::new(format!("Change the schema of {place}?"), "Change the schema")
            .text("These statements run one after the other. A schema change cannot be rolled back.")
            .code(sql);
        if !drops.is_empty() {
            ask = ask
                .warning(format!("{} will be gone, with everything in it.", drops.join(", ")))
                .danger();
            if self.is_production(cx) {
                ask = ask.typed(drops.join(", "));
            }
        }
        let view = cx.entity();
        ask.ask(
            move |window, cx| view.update(cx, |this, cx| this.start(vec![job.clone()], window, cx)),
            window,
            cx,
        );
    }

    /// Explains what is given up by leaving the transaction out.
    fn ask_pieces(&mut self, jobs: Vec<Job>, window: &mut Window, cx: &mut Context<Self>) {
        let one = match jobs.as_slice() {
            [job] => match &job.kind {
                Kind::Dml { verb, table, reach, .. } if *verb != Verb::Insert => {
                    Some((*verb, table.clone(), *reach == Reach::Everything, job.clone()))
                }
                _ => None,
            },
            _ => None,
        };
        let Some((verb, table, everything, job)) = one else {
            notice::warn("Only one UPDATE or DELETE at a time can run in pieces", window, cx);
            return;
        };
        let mut ask = Confirm::new(
            format!("Run this {} in pieces, without a transaction?", verb.word()),
            "Run in pieces",
        );
        // The gravest point has the mark, and is not said twice.
        let preview = if everything {
            ask = ask.warning(transaction::reaches_all(verb, &table));
            "There is no preview and it cannot be rolled back."
        } else {
            ask = ask.warning("This cannot be rolled back.");
            "There is no preview."
        };
        if let Some(later) = self.count_first(&job, window, cx) {
            ask = ask.later(later);
        }
        ask = ask
        .text("Spanner splits the work and saves each piece at once. That suits very many rows, more than one transaction can hold.")
        .text(format!("{preview} If it stops half way, some rows are changed and others are not. A row can be reached more than once, so the statement must give the same result when it is repeated."))
        .text("Spanner only tells the least number of rows that it changed.")
        .code(job.sql)
        .danger();
        if verb == Verb::Delete && self.is_production(cx) {
            ask = ask.typed(table);
        }
        let view = cx.entity();
        ask.ask(
            move |window, cx| view.update(cx, |this, cx| this.start(jobs.clone(), window, cx)),
            window,
            cx,
        );
    }

    /// How many rows it reaches now. Nothing shows them afterwards, so it is said before.
    fn count_first(&self, job: &Job, window: &mut Window, cx: &mut Context<Self>) -> Option<Later> {
        let query = Query {
            sql: count_reached(&job.sql)?,
            params: job.params.clone(),
            ..Default::default()
        };
        let (api, database) = (super::catalog::api(cx), self.database.clone());
        let call = AppState::cloud(cx)
            .runtime
            .run(async move { read_all(api.as_ref(), &database, query, 1).await });
        let line = cx.new(|_| SharedString::from("Counting the rows that it reaches…"));
        let shown = line.downgrade();
        let work = window.spawn(cx, async move |cx| {
            let text = match call
                .await
                .map(|a| a.rows.first()?.first()?.as_str()?.parse::<i64>().ok())
            {
                Ok(Some(n)) => format!("It reaches {} as things are now.", plural(n, "row", "rows")),
                Ok(None) => "The rows that it reaches could not be counted.".into(),
                Err(e) => format!("The rows that it reaches could not be counted. {}.", e.title()),
            };
            shown.update(cx, |line, _| *line = text.into()).ok();
            cx.update(|window, _| window.refresh()).ok();
        });
        Some(Later {
            line,
            work: Rc::new(work),
        })
    }

    // The transaction

    pub(super) fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let Some(open) = session.open.as_ref().filter(|o| !o.committing) else {
            return;
        };
        if session.is_busy() {
            notice::warn("Wait until the statement is done, or stop it", window, cx);
            return;
        }
        let (tables, summary) = (open.deletes_from(), open.summary());
        // Often no question follows, so Commit is pressed once more.
        if !self.may_change(&[], |_, _, _| {}, window, cx) {
            return;
        }
        if tables.is_empty() || !self.is_production(cx) {
            self.session.update(cx, |s, cx| s.commit(cx));
            self.write_on(window, cx);
            return;
        }
        let deleted = tables.join(", ");
        let session = self.session.clone();
        Confirm::new(format!("Delete from {deleted} in production?"), "Commit")
            .warning("After the commit this cannot be undone.")
            .text(format!("The transaction changes {summary}."))
            .typed(deleted)
            .danger()
            .ask(move |_, cx| session.update(cx, |s, cx| s.commit(cx)), window, cx);
    }

    pub(super) fn roll_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abandon(cx);
        self.write_on(window, cx);
    }

    /// Ends whatever goes on, for a tool that closes.
    pub(super) fn abandon(&mut self, cx: &mut Context<Self>) {
        if self.is_busy(cx) {
            self.cancel(cx);
        }
        self.session.update(cx, |s, cx| s.roll_back(Why::Asked, cx));
    }

    /// The button that ended the transaction is gone, and the next thing is most often another statement.
    fn write_on(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |e, cx| e.focus(window, cx));
    }

    fn start(&mut self, jobs: Vec<Job>, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_mistake(cx);
        // The list of offers would lie over the rows.
        self.editor.update(cx, |e, cx| e.dismiss_lsp_overlays(cx));
        let colour = roles(cx).accent_soft;
        let text = self.sql(cx);
        // Only where they still stand, after the text was changed.
        let there = jobs
            .iter()
            .filter(|j| j.how == How::Normal && text.get(j.range.clone()) == Some(&*j.sql));
        let marks = there.map(|j| {
            RangeDecoration::new(j.range.clone())
                .with_style(RangeDecorationStyle::Fill)
                .with_color(colour)
        });
        self.ran.set(marks.collect(), cx);
        self.plan_shown = jobs.iter().any(|j| j.mode != Mode::Run);
        let database = self.database.clone();
        self.session.update(cx, |s, cx| s.run(jobs, &database, window, cx));
    }

    /// The same statements with the same values, on the database that is shown beside Run.
    pub(super) fn run_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if let Some(from) = session.stopped_at() {
            self.go_on(from, window, cx);
            return;
        }
        let jobs = session.outcomes.iter().map(|o| Job {
            kind: classify(&o.job.sql),
            ..o.job.clone()
        });
        self.submit(jobs.collect(), window, cx);
    }

    /// The rest of a list of which some changes are in place already.
    fn go_on(&mut self, from: usize, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.is_busy() || self.is_saving(cx) {
            notice::warn("Wait until the statement before it is done, or stop it", window, cx);
            return;
        }
        let rest: Vec<Job> = session.outcomes.iter().skip(from).map(|o| o.job.clone()).collect();
        let changes = rest.iter().any(|j| j.kind.is_change());
        if changes && !self.may_change(&rest, move |this, w, cx| this.go_on(from, w, cx), window, cx) {
            return;
        }
        self.clear_mistake(cx);
        self.session.update(cx, |s, cx| s.go_on(from, window, cx));
    }

    /// From the SQL to the rows, and back.
    fn swap_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let writing =
            self.editor.focus_handle(cx).contains_focused(window, cx) || self.params.read(cx).has_keyboard(window, cx);
        match writing {
            true => self.enter_rows(window, cx),
            false => self.write_on(window, cx),
        }
    }

    /// The rows of the result, or the SQL when there are none.
    pub(super) fn enter_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.session.read(cx).grid().cloned() {
            Some(grid) => grid.update(cx, |g, cx| g.enter(window, cx)),
            None => self.write_on(window, cx),
        }
    }

    /// Runs again what failed because nobody was signed in. A change waits for the person who wrote it.
    pub fn resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = &self.session.read(cx).outcomes;
        let missed = all.iter().any(|o| matches!(&o.phase, Phase::Failed(e) if e.is_login()));
        if missed && !all.iter().any(|o| o.job.kind.is_change()) && !self.is_busy(cx) {
            self.run_again(window, cx);
        }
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
                // While something waits to be saved, Commit is the main thing.
                .map(|b| match self.session.read(cx).open.is_some() {
                    true => b.outline(),
                    false => b.primary(),
                })
                .button(
                    Button::new("run")
                        .icon(IconName::Play)
                        .label("Run")
                        .tooltip_with_action("Run the statement at the cursor", &Run, Some("Query"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.run(false, Mode::Run, How::Normal, window, cx)),
                        ),
                )
                .menu_accessibility_label("More ways to run")
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                    let item = |label: &'static str, all: bool, mode: Mode, how: How| {
                        let view = view.clone();
                        PopupMenuItem::new(label).on_click(move |_, window, cx| {
                            view.update(cx, |this, cx| this.run(all, mode, how, window, cx))
                        })
                    };
                    menu.item(item("Run every statement", true, Mode::Run, How::Normal).action(Box::new(RunAll)))
                        .separator()
                        .item(
                            item("Show the plan, without running", false, Mode::Plan, How::Normal)
                                .action(Box::new(Explain)),
                        )
                        .item(item("Run and measure each step", false, Mode::Profile, How::Normal))
                        .separator()
                        .item(item(
                            "Run in pieces, without a transaction…",
                            false,
                            Mode::Run,
                            How::Pieces,
                        ))
                })
                .into_any_element(),
        };
        h_flex()
            .px(space::MD)
            .py(space::SM)
            .gap(space::SM)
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
        // The least height of the SQL and of the rows, and the first of the SQL, so that a low window has room for the bar.
        let least = match window.viewport_size().height / rem < 40. {
            true => (3., 5., 4.5),
            false => (5., 8., 14.),
        };
        let results = self.render_results(window, cx);
        let form = (!self.params.read(cx).is_empty()).then(|| self.params.clone());
        let editor = v_flex().size_full().child(
            div().id(ui::id("editor")).test_support().flex_1().min_h_0().child(
                Editor::new(&self.editor)
                    .appearance(false)
                    .aria_label("SQL")
                    .h(relative(1.)),
            ),
        );
        v_flex()
            .key_context("Query")
            .size_full()
            .on_action(cx.listener(|this, _: &Run, window, cx| this.run(false, Mode::Run, How::Normal, window, cx)))
            .on_action(cx.listener(|this, _: &RunAll, window, cx| this.run(true, Mode::Run, How::Normal, window, cx)))
            .on_action(cx.listener(|this, _: &Commit, window, cx| this.commit(window, cx)))
            .on_action(cx.listener(|this, _: &RollBack, window, cx| this.roll_back(window, cx)))
            .on_action(
                cx.listener(|this, _: &Explain, window, cx| this.run(false, Mode::Plan, How::Normal, window, cx)),
            )
            .on_action(cx.listener(|this, _: &Stop, window, cx| this.stop(window, cx)))
            .on_action(cx.listener(|this, _: &FormatSql, window, cx| this.format(window, cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &SwapPane, window, cx| this.swap_pane(window, cx)))
            .child(self.render_toolbar(narrow, cx))
            // The values have their own place: the SQL may be only a few lines high.
            .children(form)
            .child(div().flex_1().min_h_0().overflow_hidden().map(|area| match results {
                None => area.child(editor),
                Some(results) => area.child(self.split.show(
                    Span {
                        first: least.2,
                        range: least.0..80.,
                        share: 0.5,
                        rest: least.1,
                    },
                    editor,
                    results,
                    window,
                    cx,
                )),
            }))
            .children(self.render_transaction(window, cx))
    }
}
