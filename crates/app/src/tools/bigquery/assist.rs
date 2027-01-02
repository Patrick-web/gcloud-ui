//! Completion in the editor, from the names that were read.

use super::catalog::Catalog;
use crate::ui::query;
use cloud_core::bigquery::complete::offers;
use cloud_core::spanner::complete::letters_typed;
use gpui_kit::component::input::{CompletionProvider, EditorState, Rope};
use gpui_kit::{App, Entity, Task, Window};
use lsp_types::{CompletionContext, CompletionResponse};
use std::rc::Rc;

pub struct Assist(pub Entity<Catalog>);

impl Assist {
    pub fn install(catalog: Entity<Catalog>, editor: &mut EditorState) {
        let lsp = editor.lsp_mut();
        lsp.completion_provider = Some(Rc::new(Self(catalog)));
        lsp.set_completion_highlighter(Rc::new(|typed, item| letters_typed(typed, &item.label)));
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
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let sql = text.to_string();
        let (range, found) = offers(&sql, offset, &self.0.read(cx).names());
        Task::ready(Ok(query::completions(text, range, found)))
    }

    fn is_completion_trigger(&self, _: usize, new_text: &str, _: &mut App) -> bool {
        query::asks_for_names(new_text)
    }
}
