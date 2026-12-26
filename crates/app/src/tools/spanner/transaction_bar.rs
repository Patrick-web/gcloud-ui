//! The bar under a query while its changes are not saved yet, and how that ended.

use super::DocEvent;
use super::actions::{Commit, RollBack};
use super::grid::zone;
use super::query_doc::QueryDoc;
use super::transaction::{Ended, Open, TOO_LONG, Why};
use crate::state::AppState;
use crate::ui;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::ErrorKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Hsla, Role, SharedString, TestSupportExt as _, Window, div, rems};
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

fn age(d: Duration) -> String {
    match d.as_secs() {
        s if s < 60 => format!("{s} s"),
        s => format!("{} min {} s", s / 60, s % 60),
    }
}

/// The parts of the bar: an icon, a strong word, what it means, and what one can do.
struct Bar {
    icon: IconName,
    colour: Hsla,
    title: SharedString,
    lines: Vec<SharedString>,
    mark: Option<AnyElement>,
    buttons: Vec<Button>,
}

impl Bar {
    fn draw(self, id: &'static str, window: &Window, cx: &App) -> AnyElement {
        // Without room beside the text, the buttons go below it.
        let low = window.viewport_size().height / window.rem_size() < 40.;
        let tight = window.viewport_size().width / window.rem_size() < 76. && self.buttons.len() > 1;
        let all = std::iter::once(&self.title).chain(&self.lines);
        let label = all.map(|l| l.to_string()).collect::<Vec<_>>().join(". ");
        let colour = self.colour;
        let line = |i: usize, text: SharedString| {
            div()
                .id(ui::id(format!("transaction-line-{i}")))
                .test_support()
                .role(Role::Label)
                .aria_label(text.clone())
                .child(text)
        };
        let text = v_flex()
            .id("transaction-text")
            .flex_1()
            .min_w_0()
            // Many changes in a low window: the text scrolls, and the buttons stay.
            .when(low, |t| t.max_h(rems(6.5)).overflow_y_scroll())
            .child(line(0, self.title).text_heading())
            .children(self.lines.into_iter().enumerate().map(|(i, l)| line(i + 1, l)));
        let words = h_flex()
            .min_w_0()
            .gap(space::MD)
            .child(Icon::new(self.icon).small().text_color(colour));
        let buttons = h_flex().flex_none().gap(space::MD).children(self.buttons);
        let mark = self.mark;
        div()
            .id(id)
            .test_support()
            .role(Role::Status)
            .aria_label(label)
            .w_full()
            .flex_none()
            .flex()
            .px(space::MD)
            .py(space::SM)
            .gap(space::MD)
            .text_body()
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(colour.opacity(0.1))
            .map(|bar| match tight {
                true => bar.flex_col().gap(space::XS).child(words.w_full().child(text)).child(
                    h_flex()
                        .w_full()
                        .gap(space::MD)
                        .children(mark)
                        .child(div().flex_1())
                        .child(buttons),
                ),
                false => bar
                    .items_center()
                    .child(words.flex_1().children(mark).child(text))
                    .child(buttons),
            })
            .into_any_element()
    }
}

impl QueryDoc {
    pub(super) fn render_transaction(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        if let Some(open) = &session.open {
            return (session.is_busy() || !open.changes.is_empty()).then(|| self.render_open(open, window, cx));
        }
        session.ended.as_ref().map(|e| self.render_ended(e, window, cx))
    }

    fn render_open(&self, open: &Open, window: &Window, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let busy = self.is_busy(cx);
        let since = open.age(cx.background_executor().now());
        let production = AppState::settings(cx).is_production(&self.common.project);
        let mut lines: Vec<SharedString> = vec![match open.changes.is_empty() {
            true => "Nothing is changed yet".into(),
            false => format!("{}, open for {}", open.summary(), age(since)).into(),
        }];
        lines.extend(open.reaches_everything().into_iter().map(SharedString::from));
        let low = window.viewport_size().height / window.rem_size() < 40.;
        if since >= TOO_LONG && low {
            // Little room: the same in fewer words.
            lines[0] = format!("{}, and is undone after 5 min", lines[0]).into();
        } else if since >= TOO_LONG {
            lines.push("It keeps others from changing these rows, and is rolled back after 5 minutes".into());
        }
        let warn = since >= TOO_LONG || lines.len() > 1;
        let mark = production.then(|| {
            div()
                .id("transaction-production")
                .test_support()
                .role(Role::Label)
                .aria_label("Production")
                .flex_none()
                .px(space::SM)
                .rounded(theme.radius)
                .bg(theme.danger)
                .text_color(theme.danger_foreground)
                .text_heading()
                .child("Production")
                .into_any_element()
        });
        Bar {
            icon: if warn {
                IconName::TriangleAlert
            } else {
                IconName::LockOpen
            },
            colour: if warn { theme.warning } else { theme.info },
            title: if open.committing { "Saving" } else { "Not saved yet" }.into(),
            lines,
            mark,
            buttons: vec![
                Button::new("roll-back")
                    .small()
                    .outline()
                    .label("Roll back")
                    .disabled(open.committing)
                    .tooltip_with_action("Undo every change of this transaction", &RollBack, Some("Query"))
                    .on_click(cx.listener(|this, _, window, cx| this.roll_back(window, cx))),
                Button::new("commit")
                    .small()
                    .primary()
                    .label("Commit")
                    .loading(open.committing)
                    .disabled(busy)
                    .tooltip_with_action("Save every change of this transaction", &Commit, Some("Query"))
                    .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
            ],
        }
        .draw("transaction", window, cx)
    }

    fn render_ended(&self, ended: &Ended, window: &Window, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let close = Button::new("close-ended")
            .small()
            .ghost()
            .icon(IconName::X)
            .accessibility_label("Hide this message")
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, |s, cx| {
                    s.ended = None;
                    cx.notify();
                })
            }));
        let bar = |icon, colour, title: String, lines: Vec<String>, buttons| Bar {
            icon,
            colour,
            title: title.into(),
            lines: lines.into_iter().map(SharedString::from).collect(),
            mark: None,
            buttons,
        };
        match ended {
            Ended::Saved { at, summary } => {
                let at = OffsetDateTime::parse(at, &Rfc3339).ok();
                let clock = at.map(|t| format!(" at {}", ui::clock(t, zone(&self.common, cx).0)));
                bar(
                    IconName::CircleCheck,
                    theme.success,
                    format!("Saved{}", clock.unwrap_or_default()),
                    vec![summary.clone()],
                    vec![close],
                )
            }
            Ended::RolledBack(why) => {
                let what = match why {
                    Why::Asked => "Nothing was changed",
                    Why::TooLong => "It was open for 5 minutes. Nothing was changed",
                    Why::Stopped => "The change was stopped half way, so all of it was undone. Nothing was changed",
                };
                bar(
                    IconName::Undo2,
                    theme.muted_foreground,
                    "Rolled back".into(),
                    vec![what.into()],
                    vec![close],
                )
            }
            Ended::Lost { error, .. } => bar(
                IconName::CircleX,
                theme.danger,
                "Nothing was saved".into(),
                vec![match error.is_login() && self.session.read(cx).signed_in {
                    true => "The login ended before it was saved. You are signed in again".into(),
                    false if error.kind == ErrorKind::Aborted => error.explanation().replace(" Nothing was saved.", ""),
                    false => format!("{}. {}", error.title(), error.explanation()),
                }],
                vec![
                    Button::new("run-lost")
                        .small()
                        .outline()
                        .icon(IconName::RotateCw)
                        .label("Run it again")
                        .on_click(cx.listener(|this, _, window, cx| this.run_lost(window, cx))),
                    close,
                ],
            ),
            Ended::Unknown { error, .. } => bar(
                IconName::TriangleAlert,
                theme.warning,
                "It is not known whether this was saved".into(),
                vec![format!(
                    "The answer to the commit never came: {}. Look at the rows before you run it again",
                    error.title()
                )],
                vec![
                    Button::new("check-rows")
                        .small()
                        .outline()
                        .icon(IconName::Search)
                        .label("Look at the rows")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Ended::Unknown { database, check, .. }) = &this.session.read(cx).ended {
                                let (database, sql) = (database.clone(), check.clone());
                                cx.emit(DocEvent::Query { database, sql });
                            }
                        })),
                    close,
                ],
            ),
        }
        .draw("transaction-ended", window, cx)
    }

    fn run_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Ended::Lost { jobs, .. }) = &self.session.read(cx).ended {
            let jobs = jobs.clone();
            self.submit(jobs, window, cx);
        }
    }
}
