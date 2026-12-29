//! Schema statements to read: coloured, searched and copied, never changed.

use super::Common;
use super::assist::Assist;
use crate::ui;
use crate::ui::controls::Fitted as _;
use crate::ui::tokens::space;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div, relative,
};

pub struct DdlView {
    label: &'static str,
    text: String,
    editor: Entity<EditorState>,
    _editor: Subscription,
}

impl DdlView {
    pub fn new(
        common: &Common,
        database: &str,
        label: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let catalog = common.catalog.clone();
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx).language("sql").line_number(true);
            Assist::install(catalog, database, &mut state);
            state
        });
        Self {
            label,
            text: String::new(),
            _editor: cx.observe(&editor, |_, _, cx| cx.notify()),
            editor,
        }
    }

    pub fn set(&mut self, statements: &[impl AsRef<str>], window: &mut Window, cx: &mut Context<Self>) {
        let all: Vec<String> = statements
            .iter()
            .map(|s| format!("{};", s.as_ref().trim().trim_end_matches(';')))
            .collect();
        let text = all.join("\n\n");
        if text != self.text {
            self.text = text.clone();
            self.editor.update(cx, |e, cx| e.set_value(text, window, cx));
            cx.notify();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle(cx).focus(window, cx);
        self.editor.update(cx, |e, cx| e.open_search(false, cx));
    }
}

impl Focusable for DdlView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Render for DdlView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.text.clone();
        let search = self.editor.read(cx).search_session();
        // The search bar draws its count, but says nothing to a screen reader.
        let finds = (search.open && !search.query.is_empty()).then(|| match search.matcher.current() {
            Some(at) => format!("Find {} of {}", at + 1, search.matcher.len()),
            None => "Not found".to_string(),
        });
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px(space::MD)
                    .py(space::SM)
                    .gap(space::SM)
                    .child(
                        Button::new("find-ddl")
                            .fitted()
                            .outline()
                            .icon(IconName::Search)
                            .label("Find")
                            .on_click(cx.listener(|this, _, window, cx| this.find(window, cx))),
                    )
                    .child(
                        Button::new("copy-ddl")
                            .fitted()
                            .outline()
                            .icon(IconName::Copy)
                            .label("Copy all")
                            .on_click(move |_, window, cx| {
                                ui::copy("Schema", text.clone(), cx);
                                ui::notice::done("Copied", window, cx);
                            }),
                    )
                    .children(finds.map(|f| div().id("ddl-finds").test_support().role(Role::Status).aria_label(f))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    Editor::new(&self.editor)
                        .appearance(false)
                        .readonly(true)
                        .aria_label(self.label)
                        .h(relative(1.)),
                ),
            )
    }
}
