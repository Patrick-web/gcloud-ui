//! What the editor knows about SQL: names to offer, what a name is, and colours.

use super::catalog::Catalog;
use cloud_core::spanner::complete::{About, Paint, about, fields_at, letters_typed, offers, paint};
use cloud_core::spanner::schema::Schema;
use gpui_kit::component::input::{
    CompletionProvider, DocumentRangeSemanticTokensProvider, EditorState, HoverProvider, Rope, RopeExt as _,
};
use gpui_kit::{App, Entity, Task, Window};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Hover,
    HoverContents, MarkupContent, MarkupKind, Range, SemanticToken, SemanticTokenType, SemanticTokens,
    SemanticTokensLegend, TextEdit,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

type Answer<T> = Task<anyhow::Result<T>>;

/// Helps with the names of one database. The tab changes which one.
pub struct Assist {
    catalog: Entity<Catalog>,
    pub database: RefCell<String>,
}

impl Assist {
    pub fn install(catalog: Entity<Catalog>, database: &str, editor: &mut EditorState) -> Rc<Self> {
        let this = Rc::new(Self {
            catalog,
            database: RefCell::new(database.to_string()),
        });
        let lsp = editor.lsp_mut();
        lsp.completion_provider = Some(this.clone());
        lsp.set_completion_highlighter(Rc::new(|typed, item| letters_typed(typed, &item.label)));
        lsp.hover_provider = Some(this.clone());
        lsp.semantic_tokens_provider = Some(this.clone());
        this
    }

    fn schema(&self, cx: &App) -> Option<Arc<Schema>> {
        self.catalog.read(cx).ready_schema(&self.database.borrow())
    }
}

impl CompletionProvider for Assist {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Answer<CompletionResponse> {
        let sql = text.to_string();
        let schema = self.schema(cx);
        let catalog = self.catalog.read(cx);
        let described = catalog.described(&self.database.borrow()).and_then(|d| d.get());
        let inside = schema
            .as_deref()
            .zip(described)
            .and_then(|(s, d)| fields_at(&sql, offset, s, &d.types));
        let (range, found) = inside.unwrap_or_else(|| offers(&sql, offset, schema.as_deref()));
        // A finished word needs no list, which would take the next Enter for itself.
        let done = found
            .first()
            .is_some_and(|o| o.insert.eq_ignore_ascii_case(&sql[range.clone()]));
        let place = Range::new(text.offset_to_position(range.start), text.offset_to_position(range.end));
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
        Task::ready(Ok(CompletionResponse::Array(items.collect())))
    }

    fn is_completion_trigger(&self, _: usize, new_text: &str, _: &mut App) -> bool {
        // One typed letter, not a pasted text.
        new_text.chars().count() <= 1
            && new_text
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ' '))
    }
}

impl HoverProvider for Assist {
    fn hover(&self, text: &Rope, offset: usize, _: &mut Window, cx: &mut App) -> Answer<Option<Hover>> {
        let sql = text.to_string();
        let found = about(&sql, offset, self.schema(cx).as_deref()).map(|(range, title, lines)| Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: format!("**{title}**\n\n{}", lines.join("\n\n")),
            }),
            range: Some(Range::new(
                text.offset_to_position(range.start),
                text.offset_to_position(range.end),
            )),
        });
        Task::ready(Ok(found))
    }
}

/// Names of colours that the themes have.
const COLOURS: [(Paint, &str); 9] = [
    (Paint::Keyword, "keyword"),
    (Paint::Type, "type"),
    (Paint::Function, "function"),
    (Paint::Name, "variable"),
    (Paint::Param, "variable.special"),
    (Paint::Hint, "attribute"),
    (Paint::String, "string"),
    (Paint::Number, "number"),
    (Paint::Comment, "comment"),
];

/// The kit's own grammar is for SQL in general. Where the two differ, these colours win.
impl DocumentRangeSemanticTokensProvider for Assist {
    fn legend(&self) -> SemanticTokensLegend {
        SemanticTokensLegend {
            token_types: COLOURS.iter().map(|(_, name)| SemanticTokenType::new(name)).collect(),
            token_modifiers: vec![],
        }
    }

    fn semantic_tokens(
        &self,
        text: &Rope,
        _: std::ops::Range<usize>,
        _: &mut Window,
        cx: &mut App,
    ) -> Answer<SemanticTokens> {
        let sql = text.to_string();
        cx.background_executor().spawn(async move {
            Ok(SemanticTokens {
                result_id: None,
                data: coded(&sql),
            })
        })
    }
}

/// Each part relative to the one before, one line at a time, in UTF-16 units.
fn coded(sql: &str) -> Vec<SemanticToken> {
    let units = |s: &str| s.encode_utf16().count() as u32;
    let mut out = vec![];
    let (mut line, mut start, mut line_at) = (0u32, 0u32, 0usize);
    let (mut old_line, mut at) = (0u32, 0usize);
    for (range, paint) in paint(sql) {
        let token_type = COLOURS.iter().position(|(p, _)| *p == paint).unwrap_or(0) as u32;
        let mut from = range.start;
        for piece in sql[range].split_inclusive('\n') {
            line += sql[at..from].matches('\n').count() as u32;
            if let Some(i) = sql[at..from].rfind('\n') {
                line_at = at + i + 1;
            }
            at = from;
            let column = units(&sql[line_at..from]);
            let length = units(piece.trim_end_matches(['\n', '\r']));
            if length > 0 {
                out.push(SemanticToken {
                    delta_line: line - old_line,
                    delta_start: if line == old_line { column - start } else { column },
                    length,
                    token_type,
                    token_modifiers_bitset: 0,
                });
                (old_line, start) = (line, column);
            }
            from += piece.len();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_lines_and_wide_letters() {
        let sql = "SELECT '😀' AS a\n/* one\ntwo */ FROM T";
        let mut line = 0;
        let mut column = 0;
        let lines: Vec<Vec<u16>> = sql.lines().map(|l| l.encode_utf16().collect()).collect();
        let seen: Vec<String> = coded(sql)
            .iter()
            .map(|t| {
                if t.delta_line > 0 {
                    column = 0;
                }
                line += t.delta_line;
                column += t.delta_start;
                let l = &lines[line as usize][column as usize..(column + t.length) as usize];
                String::from_utf16(l).unwrap()
            })
            .collect();
        assert_eq!(seen, ["SELECT", "'😀'", "AS", "a", "/* one", "two */", "FROM", "T"]);
    }
}
