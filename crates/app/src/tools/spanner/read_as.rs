//! The question which protobuf type the bytes of a column hold.

use super::Common;
use super::grid::Grid;
use crate::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IndexPath, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, PathPromptOptions, Role, SharedString, Subscription, TestSupportExt as _, Window, div, rems,
};
use std::path::PathBuf;

pub struct ReadAs {
    common: Common,
    database: String,
    column: String,
    grid: Entity<Grid>,
    names: Vec<String>,
    chosen: Entity<SelectState<SearchableVec<SharedString>>>,
    wrong: Option<String>,
    _subscriptions: Vec<Subscription>,
}

pub fn ask(common: &Common, database: &str, column: &str, grid: &Entity<Grid>, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let title: SharedString = format!("Read {column} as a protobuf type").into();
    let question = cx.new(|cx| {
        let chosen = cx.new(|cx| {
            SelectState::new(SearchableVec::new(Vec::<SharedString>::new()), None, window, cx).searchable(true)
        });
        let mut this = ReadAs {
            _subscriptions: vec![
                cx.observe_in(&common.catalog, window, |this: &mut ReadAs, _, window, cx| {
                    this.list_types(window, cx)
                }),
                cx.observe(&chosen, |_, _, cx| cx.notify()),
            ],
            common: common.clone(),
            database: database.to_string(),
            column: column.to_string(),
            grid: grid.clone(),
            names: vec![],
            chosen,
            wrong: None,
        };
        this.list_types(window, cx);
        this
    });
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .title(title.clone())
            .w(rems(32.).to_pixels(window.rem_size()))
            .child(question.clone())
    });
}

impl ReadAs {
    fn list_types(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let catalog = self.common.catalog.read(cx);
        let described = catalog.described(&self.database).and_then(|d| d.get().cloned());
        let names = described.as_ref().map(|d| d.types.messages()).unwrap_or_default();
        if let Some(problem) = described.and_then(|d| d.file_problem.clone()) {
            self.wrong = Some(problem);
        }
        if names != self.names {
            self.names = names;
            let current = self.grid.read(cx).columns().read_as.get(&self.column).cloned();
            let at = current.and_then(|c| self.names.iter().position(|n| *n == c));
            let items: Vec<SharedString> = self.names.iter().cloned().map(Into::into).collect();
            self.chosen.update(cx, |s, cx| {
                s.set_items(SearchableVec::new(items), window, cx);
                s.set_selected_index(at.map(|i| IndexPath::default().row(i)), window, cx);
            });
        }
        cx.notify();
    }

    fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Read the types".into()),
        });
        self.wrong = None;
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                this.update(cx, |this, cx| this.use_file(path, cx)).ok();
            }
        })
        .detach();
        cx.notify();
    }

    fn use_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let database = self.database.clone();
        self.common.prefs.update(cx, |p, cx| {
            p.descriptors
                .insert(database.clone(), path.to_string_lossy().to_string());
            cx.notify();
        });
        self.common
            .catalog
            .update(cx, |c, cx| c.set_descriptors(&database, path, cx));
    }

    fn finish(&mut self, name: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let column = self.column.clone();
        self.grid.update(cx, |g, cx| {
            g.edit_columns(
                |c| match name {
                    Some(n) => {
                        c.read_as.insert(column, n);
                    }
                    None => {
                        c.read_as.remove(&column);
                    }
                },
                cx,
            )
        });
        window.close_dialog(cx);
    }
}

impl Render for ReadAs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let file = self.common.prefs.read(cx).descriptors.get(&self.database).cloned();
        let note = match (&file, self.names.is_empty()) {
            (Some(f), _) => format!("With the types in {f}."),
            (None, true) => {
                "This database brings no protobuf types. Choose a descriptor file, as protoc --descriptor_set_out writes it.".into()
            }
            (None, false) => "The types that this database brings. A descriptor file adds more.".to_string(),
        };
        let chosen = self.chosen.read(cx).selected_value().map(|v| v.to_string());
        let has_type = self.grid.read(cx).columns().read_as.contains_key(&self.column);
        v_flex()
            .gap_3()
            .pt_2()
            .pb_4()
            .child(
                div()
                    .id("read-as-note")
                    .test_support()
                    .role(Role::Note)
                    .aria_label(note.clone())
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(note),
            )
            .child(
                Select::new(&self.chosen)
                    .id("message-type")
                    .placeholder("Choose a type")
                    .accessibility_label("Message type")
                    .search_placeholder("Find a type")
                    .disabled(self.names.is_empty()),
            )
            .children(self.wrong.clone().map(|w| {
                div()
                    .id("read-as-wrong")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(w.clone())
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(w)
            }))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("descriptor-file")
                            .icon(IconName::FolderOpen)
                            .label("Choose a descriptor file…")
                            .on_click(cx.listener(|this, _, window, cx| this.choose_file(window, cx))),
                    )
                    .child(div().flex_1())
                    .when(has_type, |row| {
                        row.child(
                            Button::new(ui::id("read-as-bytes"))
                                .label("Show the bytes")
                                .on_click(cx.listener(|this, _, window, cx| this.finish(None, window, cx))),
                        )
                    })
                    .child(
                        Button::new("read-as-ok")
                            .primary()
                            .label("Read")
                            .disabled(chosen.is_none())
                            .on_click(cx.listener(move |this, _, window, cx| this.finish(chosen.clone(), window, cx))),
                    ),
            )
    }
}
