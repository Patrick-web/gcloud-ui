//! Handing a view over: a link, the command for gcloud, the search.

use super::page::Logs;
use crate::ui::controls::Fitted as _;
use crate::ui::{self, notice};
use cloud_core::logging::read::Time;
use cloud_core::logging::share::{View, command};
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};

/// What the Share menu copies.
#[derive(Clone, Copy)]
pub(super) enum Copy {
    /// The link with the time as chosen: "last hour" is the last hour of whoever opens it.
    Link,
    /// The link with the time as it is now.
    FixedLink,
    Command,
    Search,
}

impl Logs {
    /// The view as it was asked last.
    fn view(&self) -> View {
        let ask = self.reading.ask();
        View {
            project: self.project.clone(),
            query: ask.query.clone(),
            time: ask.time,
            line: None,
        }
    }

    /// A link to these lines as they are now, not to "the last hour" of a later day.
    pub(super) fn place(&self, cx: &App) -> String {
        let now = self.zones(cx).now;
        self.view().fixed(now).link()
    }

    pub(super) fn share(&mut self, copy: Copy, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.zones(cx).now;
        let (text, said) = match copy {
            Copy::Link => (self.view().link(), "Copied the link"),
            Copy::FixedLink => (self.view().fixed(now).link(), "Copied the link"),
            Copy::Command => {
                let time = self.reading.ask().time;
                let text = command(&self.project, self.reading.wanted(), time, now);
                (text, "Copied the gcloud command")
            }
            Copy::Search => (self.reading.ask().query.clone(), "Copied the search"),
        };
        ui::copy(crate::ui::copied_part(said), text, cx);
        notice::done(said, window, cx);
    }

    /// Shows what a link holds. A link to another project says so and changes nothing.
    pub(super) fn follow_link(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if view.project != self.project {
            let text = format!(
                "This link is for the project {}. Open that project and paste the link there.",
                view.project
            );
            return notice::warn(text, window, cx);
        }
        self.desk.write(&view.query, window, cx);
        self.offer_nothing(cx);
        self.wanted_line = view.line;
        self.look(view.time, cx);
        self.show(window, cx);
        self.mark(window, cx);
    }

    pub(super) fn render_share(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = cx.weak_entity();
        Button::new("logs-share")
            .fitted()
            .outline()
            .label("Share")
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                // The menu is built when it opens, so it names the time that holds then.
                let time = page.read_with(cx, |this, _| this.reading.ask().time).ok();
                let item = |label: String, copy: Copy| {
                    let page = page.clone();
                    PopupMenuItem::new(label).on_click(move |_, window, cx| {
                        page.update(cx, |this, cx| this.share(copy, window, cx)).ok();
                    })
                };
                let menu = match time {
                    Some(time) if !matches!(time, Time::Between(..)) => menu
                        .item(item(
                            format!("Copy link: the {}, whenever it is opened", time.words()),
                            Copy::Link,
                        ))
                        .item(item("Copy link: this time exactly".into(), Copy::FixedLink)),
                    _ => menu.item(item("Copy link".into(), Copy::FixedLink)),
                };
                menu.separator()
                    .item(item("Copy gcloud command".into(), Copy::Command))
                    .item(item("Copy search".into(), Copy::Search))
            })
    }
}
