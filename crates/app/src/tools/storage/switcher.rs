//! Another bucket, from anywhere in the tool.

use super::catalog::Catalog;
use super::state::{Spot, go_to};
use crate::ui::controls::{Tone, badge};
use crate::ui::dialog::searched;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, dialog, states};
use cloud_core::storage::words;
use gpui_kit::assets::IconName;
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Subscription, Window, div};
use std::rc::Rc;

/// Not an event: the switcher is gone with its layer before anybody could hear one.
type Done = Rc<dyn Fn(Spot, &mut Window, &mut App)>;

pub struct Switcher {
    catalog: Entity<Catalog>,
    command: Entity<CommandState>,
    current: String,
    query: String,
    /// Where the lines on screen lead.
    lines: Vec<Spot>,
    /// Still has to select the open bucket.
    preselect: bool,
    done: Done,
    _catalog: Subscription,
}

struct Line {
    name: String,
    about: String,
    public: bool,
    current: bool,
}

impl Switcher {
    pub fn open(
        catalog: Entity<Catalog>,
        current: String,
        done: impl Fn(Spot, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let this = cx.new(|cx| Self {
            command: cx.new(|cx| CommandState::new(window, cx)),
            current,
            query: String::new(),
            lines: vec![],
            preselect: true,
            done: Rc::new(done),
            _catalog: cx.observe(&catalog, |_, _, cx| cx.notify()),
            catalog,
        });
        let command = this.read(cx).command.clone();
        dialog::layer(
            this,
            move |window, cx| command.update(cx, |c, cx| c.focus(window, cx)),
            window,
            cx,
        );
    }

    fn choose(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spot) = self.lines.get(index.row).cloned() else {
            return;
        };
        window.close_dialog(cx);
        // After the layer gave the keyboard back.
        let done = self.done.clone();
        window.defer(cx, move |window, cx| done(spot, window, cx));
    }
}

fn item(line: Line) -> CommandItem {
    let mut label = format!("{}, {}", line.name, line.about);
    for (on, word) in [(line.public, ", public"), (line.current, ", open now")] {
        if on {
            label.push_str(word);
        }
    }
    CommandItem::new().label(label).child(move |_, cx| {
        let muted = cx.theme().muted_foreground;
        let quiet = |text: String| div().flex_none().text_body().text_color(muted).child(text);
        h_flex()
            .w_full()
            .gap(space::MD)
            .child(Icon::new(IconName::Archive).small().text_color(muted))
            .child(div().flex_1().min_w_0().truncate().child(line.name.clone()))
            .when(line.public, |r| r.child(badge(Tone::Warning, "Public", cx)))
            .when(line.current, |r| r.child(quiet("Open now".into())))
            .child(quiet(line.about.clone()))
    })
}

impl Render for Switcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let catalog = self.catalog.read(cx);
        let mut items = vec![];
        self.lines.clear();
        if let Some(spot) = go_to(&self.query) {
            items.push(
                CommandItem::new()
                    .icon(IconName::CornerDownRight)
                    .label(format!("Go to {}", spot.place.gs())),
            );
            self.lines.push(spot);
        } else {
            for b in catalog.matching(self.query.trim()) {
                self.lines.push(Spot::bucket(&b.name));
                items.push(item(Line {
                    name: b.name.clone(),
                    about: words::about(b),
                    public: catalog.is_public(&b.name),
                    current: b.name == self.current,
                }));
            }
        }
        let missing = catalog.buckets.get().is_none();
        if std::mem::take(&mut self.preselect)
            && let Some(row) = self.lines.iter().position(|l| l.place.bucket == self.current)
        {
            let command = self.command.clone();
            // The list knows its rows only once it is drawn.
            window.defer(cx, move |window, cx| {
                command.update(cx, |c, cx| c.set_selected_index(Some(IndexPath::new(row)), window, cx));
            });
        }
        let view = cx.entity().downgrade();
        let on_query = {
            let view = view.clone();
            move |query: &str, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.query = query.to_string();
                    cx.notify();
                })
                .ok();
            }
        };
        let command = searched(
            &self.command,
            "Search buckets, or paste a gs:// address",
            "Search buckets",
            false,
            cx,
        )
        .max_h(ui::list_height(26., false, window))
        .empty(move |_, _, cx| match missing {
            true => states::empty(
                "The buckets are not loaded",
                "One you know can still be opened: paste its gs:// address.",
                cx,
            ),
            false => states::empty("No bucket matches", "Any part of a name finds it.", cx),
        })
        .on_query(on_query)
        .on_confirm(move |index, window, cx| {
            view.update(cx, |this, cx| this.choose(index, window, cx)).ok();
        });
        div().w_full().child(items.into_iter().fold(command, Command::item))
    }
}
