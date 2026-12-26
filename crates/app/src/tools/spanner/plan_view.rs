//! How Spanner answers a query, step by step.

use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::format::{count, duration_ms};
use cloud_core::spanner::plan::{Plan, Step};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, TestSupportExt as _, div, relative, rems};

fn time(ms: f64) -> String {
    match ms {
        ms if ms < 10. => format!("{ms:.2} ms"),
        ms => duration_ms(ms.round() as u64),
    }
}

/// One step in words, for a screen reader.
fn spoken(s: &Step) -> String {
    let mut out = vec![s.title.clone()];
    out.extend(s.details.iter().cloned());
    out.extend(s.warning.map(str::to_string));
    out.extend(s.rows.map(|n| format!("{} rows", count(n as i128))));
    out.extend(s.latency_ms.map(|t| format!("{} time", time(t))));
    out.extend(s.cpu_ms.map(|t| format!("{} CPU", time(t))));
    out.extend(s.executions.map(|n| format!("ran {} times", count(n as i128))));
    out.join(", ")
}

/// A number under its heading. What was not measured stays empty.
fn figure(text: Option<String>) -> gpui_kit::Div {
    div()
        .w(rems(5.5))
        .flex_none()
        .text_right()
        .font_features(crate::ui::tabular())
        .children(text)
}

pub fn draw(plan: &Plan, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let measured = plan.profiled();
    let slowest = plan.slowest().filter(|t| *t > 0.);
    let muted = theme.muted_foreground;
    let heading = h_flex()
        .px(space::MD)
        .py(space::XS)
        .gap(space::SM)
        .text_small()
        .text_color(muted)
        .border_b_1()
        .border_color(theme.border)
        .child(div().flex_1().child("Step"))
        .when(measured, |h| {
            h.child(div().w(rems(6.)).child("Share of time"))
                .child(figure(Some("Time".into())))
                .child(figure(Some("CPU".into())))
                .child(figure(Some("Rows".into())))
                .child(figure(Some("Runs".into())))
        });
    let steps = plan.steps.iter().enumerate().map(|(i, s)| {
        let share = s.latency_ms.zip(slowest).map(|(t, most)| (t / most) as f32);
        h_flex()
            .id(("plan-step", i))
            .test_support()
            .role(Role::TreeItem)
            .aria_label(spoken(s))
            .px(space::MD)
            .py(space::XS)
            .gap(space::SM)
            .items_start()
            .text_body()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .pl(rems(s.depth.min(20) as f32))
                    .child(div().text_label().child(s.title.clone()))
                    .children(s.warning.map(|w| {
                        h_flex()
                            .gap(space::XS)
                            .text_color(theme.warning)
                            .child(Icon::new(IconName::TriangleAlert).xsmall())
                            .child(w)
                    }))
                    .children(
                        s.details
                            .iter()
                            .map(|d| div().text_code(cx).text_color(muted).child(d.clone())),
                    ),
            )
            .when(measured, |row| {
                row.child(div().w(rems(6.)).flex_none().pt(space::SM).children(share.map(|share| {
                    div().h_1p5().w_full().rounded_full().bg(theme.muted).child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(theme.link)
                            .w(relative(share.max(0.02))),
                    )
                })))
                .child(figure(s.latency_ms.map(time)))
                .child(figure(s.cpu_ms.map(time)))
                .child(figure(s.rows.map(|n| count(n as i128))))
                .child(figure(s.executions.map(|n| count(n as i128))))
            })
    });
    let totals = plan.totals.iter().map(|(name, value)| {
        h_flex()
            .id(crate::ui::id(format!("total-{name}")))
            .test_support()
            .role(Role::Label)
            .aria_label(format!("{name} {value}"))
            .gap(space::XS)
            .child(div().text_color(muted).child(name.clone()))
            .child(div().font_features(crate::ui::tabular()).child(value.clone()))
    });
    let advice = plan.advice.iter().map(|sql| {
        v_flex()
            .id("plan-advice")
            .test_support()
            .role(Role::Note)
            .aria_label(format!("An index could make this faster: {sql}"))
            .px(space::MD)
            .py(space::SM)
            .gap(space::XS)
            .text_body()
            .bg(roles(cx).warning_soft)
            .child("An index could make this faster")
            .child(div().text_code(cx).child(sql.clone()))
    });
    v_flex()
        .size_full()
        .children(advice.collect::<Vec<_>>())
        .when(!plan.totals.is_empty(), |v| {
            v.child(
                h_flex()
                    .px(space::MD)
                    .py(space::SM)
                    .gap_x(space::LG)
                    .gap_y(space::XS)
                    .flex_wrap()
                    .text_body()
                    .children(totals.collect::<Vec<_>>()),
            )
        })
        .child(heading)
        .child(
            v_flex()
                .id("plan")
                .test_support()
                .role(Role::Tree)
                .aria_label("Execution plan")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(steps.collect::<Vec<_>>()),
        )
}
