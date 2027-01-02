//! The screen of a query, without the running of it: the SQL and what is marked in it, formatting and
//! saving, the bar above and the line between the SQL and what came back.

use crate::state::AppState;
use crate::ui::actions::{FormatSql, Save};
use crate::ui::controls::Fitted as _;
use crate::ui::prompt::{self, Confirm};
use crate::ui::queries::Shelf;
use crate::ui::roles::roles;
use crate::ui::split::{Span, Split};
use crate::ui::tokens::space;
use crate::ui::{self, notice};
use cloud_core::settings::SavedQuery;
use cloud_core::spanner::complete::{About, Offer};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::highlighter::{Diagnostic, DiagnosticSeverity};
use gpui_kit::component::input::{
    Editor, EditorState, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, Rope, RopeExt as _,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable as _, TestSupportExt as _, Window, div, relative,
};
use lsp_types::{CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, TextEdit};
use std::ops::Range;

/// The SQL of one tab.
pub struct Script {
    editor: Entity<EditorState>,
    /// Around the statements that ran.
    ran: RangeDecorationCollection,
    /// The word that the shown error is about.
    mistake: Option<Range<usize>>,
    split: Split,
    /// The name that it is kept under.
    pub saved_as: Option<String>,
}

impl Script {
    /// `install` adds what the tool offers while one writes.
    pub fn new<V: 'static>(
        sql: String,
        saved_as: Option<String>,
        install: impl FnOnce(&mut EditorState),
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let mut ran = None;
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("sql")
                .line_number(true)
                .placeholder("SELECT …")
                .default_value(sql);
            install(&mut state);
            ran = Some(state.create_range_decorations_collection(vec![], cx));
            state
        });
        Self {
            editor,
            ran: ran.expect("made with the editor"),
            mistake: None,
            split: Split::top("query-panes", cx),
            saved_as,
        }
    }

    /// For what tells of changes, and for the keyboard.
    pub fn editor(&self) -> &Entity<EditorState> {
        &self.editor
    }

    pub fn text(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.editor.update(cx, |e, cx| e.focus(window, cx));
    }

    /// The selected statements, or the one at the cursor. The tool says where statements are.
    pub fn chosen(
        &self,
        statements: fn(&str) -> Vec<Range<usize>>,
        statement_at: fn(&str, usize) -> Option<Range<usize>>,
        cx: &App,
    ) -> Vec<Range<usize>> {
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

    /// Marks the statements that run now, each with the text that it had.
    pub fn running<'a>(&mut self, statements: impl Iterator<Item = (Range<usize>, &'a str)>, cx: &mut App) {
        self.clear_mistake(cx);
        // The list of offers would lie over the rows.
        self.editor.update(cx, |e, cx| e.dismiss_lsp_overlays(cx));
        let colour = roles(cx).accent_soft;
        let text = self.text(cx);
        // Only where they still stand, after the text was changed.
        let there = statements.filter(|(range, sql)| text.get(range.clone()) == Some(*sql));
        let marks = there.map(|(range, _)| {
            RangeDecoration::new(range)
                .with_style(RangeDecorationStyle::Fill)
                .with_color(colour)
        });
        self.ran.set(marks.collect(), cx);
    }

    /// Underlines the word of a statement that an error is about, if the statement still stands.
    pub fn mark_mistake(
        &mut self,
        statement: Range<usize>,
        sql: &str,
        word: Range<usize>,
        message: String,
        cx: &mut App,
    ) {
        if self.text(cx).get(statement.clone()) != Some(sql) {
            return;
        }
        let word = word.start + statement.start..word.end + statement.start;
        self.mistake = Some(word.clone());
        self.editor.update(cx, |e, cx| {
            let rope = e.text();
            let place = rope.offset_to_position(word.start)..rope.offset_to_position(word.end);
            if let Some(marks) = e.diagnostics_mut() {
                marks.clear();
                marks.push(Diagnostic::new(place, message).with_severity(DiagnosticSeverity::Error));
            }
            cx.notify();
        });
    }

    pub fn clear_mistake(&mut self, cx: &mut App) {
        if self.mistake.take().is_some() {
            self.editor.update(cx, |e, cx| {
                if let Some(marks) = e.diagnostics_mut() {
                    marks.clear();
                }
                cx.notify();
            });
        }
    }

    pub fn go_to_mistake(&self, window: &mut Window, cx: &mut App) {
        if let Some(word) = self.mistake.clone() {
            self.editor.update(cx, |e, cx| {
                e.focus(window, cx);
                e.set_selected_range(word, cx);
            });
        }
    }

    /// The SQL, and below it what came back once there is something.
    pub fn area(&mut self, results: Option<AnyElement>, window: &mut Window, cx: &mut App) -> Div {
        // The least height of the SQL and of the rows, and the first of the SQL, so that a low window has room for the bar.
        let least = match window.viewport_size().height / window.rem_size() < 40. {
            true => (3., 5., 4.5),
            false => (5., 8., 14.),
        };
        let editor = v_flex().size_full().child(
            div().id(ui::id("editor")).test_support().flex_1().min_h_0().child(
                Editor::new(&self.editor)
                    .appearance(false)
                    .aria_label("SQL")
                    .h(relative(1.)),
            ),
        );
        div().flex_1().min_h_0().overflow_hidden().map(|area| match results {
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
        })
    }
}

/// What the editor shows for the names that were found, each one written in place of `range`.
pub fn completions(text: &Rope, range: Range<usize>, found: Vec<Offer>) -> CompletionResponse {
    let sql = text.to_string();
    // A finished word needs no list, which would take the next Enter for itself.
    let done = found
        .first()
        .is_some_and(|o| o.insert.eq_ignore_ascii_case(&sql[range.clone()]));
    let place = lsp_types::Range::new(text.offset_to_position(range.start), text.offset_to_position(range.end));
    let items = found.into_iter().filter(|_| !done).map(|o| CompletionItem {
        label: o.label,
        detail: Some(o.detail).filter(|d| !d.is_empty()),
        kind: Some(match o.about {
            About::Column => CompletionItemKind::FIELD,
            About::Table => CompletionItemKind::CLASS,
            About::Function => CompletionItemKind::FUNCTION,
            About::Keyword => CompletionItemKind::KEYWORD,
        }),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit {
            range: place,
            new_text: o.insert,
        })),
        ..Default::default()
    });
    CompletionResponse::Array(items.collect())
}

/// One typed letter asks for names, not a pasted text.
pub fn asks_for_names(new_text: &str) -> bool {
    new_text.chars().count() <= 1
        && new_text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ' '))
}

/// A view with a query in it, which can be formatted and kept.
pub trait Writes: Sized + 'static {
    fn script(&self) -> &Script;
    fn script_mut(&mut self) -> &mut Script;
    /// Where its saved queries are kept.
    fn shelf(&self) -> Shelf;
    /// Where it runs, as it is kept with a saved query.
    fn place(&self) -> String;
    /// The same SQL, laid out anew.
    fn formatted(sql: &str) -> String;
    /// It is kept under this name now.
    fn saved(&mut self, name: String, cx: &mut Context<Self>);
}

pub fn format<V: Writes>(view: &mut V, window: &mut Window, cx: &mut Context<V>) {
    let old = view.script().text(cx);
    let new = V::formatted(&old);
    if new != old {
        let editor = view.script().editor.clone();
        editor.update(cx, |e, cx| e.replace_all(new, window, cx));
    }
}

/// Keeps the query under its name, or asks for one.
pub fn save<V: Writes>(view: &mut V, window: &mut Window, cx: &mut Context<V>) {
    if view.script().text(cx).trim().is_empty() {
        notice::warn("There is nothing to save yet", window, cx);
        return;
    }
    if let Some(name) = view.script().saved_as.clone() {
        save_as(view, name, window, cx);
        return;
    }
    let view = cx.entity();
    let done = move |name: String, window: &mut Window, cx: &mut App| {
        let shelf = view.read(cx).shelf();
        let taken = AppState::settings(cx)
            .saved(shelf.tool, &shelf.project)
            .iter()
            .any(|q| q.name == name);
        if !taken {
            view.update(cx, |view, cx| save_as(view, name, window, cx));
            return;
        }
        let view = view.clone();
        Confirm::new(format!("Replace the saved query “{name}”?"), "Replace")
            .text("There is already a query with this name. Its text will be lost.")
            .ask(
                move |window, cx| view.update(cx, |view, cx| save_as(view, name.clone(), window, cx)),
                window,
                cx,
            );
    };
    prompt::name("Save the query", "Name", String::new(), "Save", done, window, cx);
}

fn save_as<V: Writes>(view: &mut V, name: String, window: &mut Window, cx: &mut Context<V>) {
    let query = SavedQuery {
        name: name.clone(),
        sql: view.script().text(cx),
        database: view.place(),
    };
    let shelf = view.shelf();
    AppState::edit_settings(cx, |s| {
        let list = s.saved_mut(shelf.tool, &shelf.project);
        match list.iter_mut().find(|q| q.name == name) {
            Some(old) => *old = query,
            None => list.push(query),
        }
    });
    view.script_mut().saved_as = Some(name.clone());
    notice::done(format!("Saved as “{name}”"), window, cx);
    view.saved(name, cx);
}

/// The bar above the SQL: how to run it, where it runs, then Format and Save.
pub fn narrow(window: &Window) -> bool {
    window.viewport_size().width / window.rem_size() < 76.
}

pub fn toolbar<V: Writes>(run: AnyElement, place: AnyElement, window: &Window, cx: &mut Context<V>) -> Div {
    let narrow = self::narrow(window);
    h_flex()
        .px(space::MD)
        .py(space::SM)
        .gap(space::SM)
        .child(run)
        .child(place)
        .child(div().flex_1())
        .child(
            Button::new("format")
                .fitted()
                .ghost()
                .icon(IconName::WandSparkles)
                .when(!narrow, |b| b.label("Format"))
                .accessibility_label("Format the SQL")
                .tooltip_with_action("Format the SQL", &FormatSql, Some("Query"))
                .on_click(cx.listener(|view, _, window, cx| format(view, window, cx))),
        )
        .child(
            Button::new("save-query")
                .fitted()
                .ghost()
                .icon(IconName::Bookmark)
                .when(!narrow, |b| b.label("Save"))
                .accessibility_label("Save the query")
                .tooltip_with_action("Save the query", &Save, Some("Query"))
                .on_click(cx.listener(|view, _, window, cx| save(view, window, cx))),
        )
}
