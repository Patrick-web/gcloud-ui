//! What could not be read, for every tool: a button to the side panel with each place and
//! permission, the message for an admin, a lock beside what is incomplete, and the page that stands
//! where nothing could be read.

use crate::shell::actions::OpenSettings;
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, line_icon};
use crate::ui::desk::strip;
use crate::ui::dialog;
use crate::ui::note::Note;
use crate::ui::roles::roles;
use crate::ui::states;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::CloudError;
use cloud_core::denied::{self, Sort, Unread};
use cloud_core::error::ErrorKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Role, SharedString, TestSupportExt as _, Window, div};

/// The places that could not be read, and what was wanted there.
#[derive(Clone)]
pub struct Report {
    /// Ends the sentence "I can't read …".
    pub what: &'static str,
    pub places: Vec<Unread>,
}

impl Report {
    pub fn request(&self, cx: &App) -> String {
        denied::request(AppState::account(cx), self.what, &self.places)
    }

    fn copy_button(&self, id: &'static str) -> Button {
        let report = self.clone();
        Button::new(id)
            .fitted()
            .icon(IconName::Copy)
            .label("Copy request for an admin")
            .on_click(move |_, window, cx| {
                crate::ui::copy("Admin request", report.request(cx), cx);
                crate::ui::notice::done("Request copied", window, cx);
            })
    }

    /// Opens the side panel.
    pub fn details_button(&self, id: &'static str) -> Button {
        let report = self.clone();
        Button::new(id)
            .fitted()
            .ghost()
            .label("Details")
            .on_click(move |_, window, cx| open(report.clone(), window, cx))
    }
}

fn open(report: Report, window: &mut Window, cx: &mut App) {
    window.open_sheet(cx, move |sheet, _, cx| {
        sheet
            .title("What could not be read")
            .size(width::DIALOG)
            .footer(report.copy_button("unread-copy").primary())
            .child(body(&report, cx))
    });
}

fn said(id: impl Into<SharedString>, label: impl Into<SharedString>, shown: impl IntoElement) -> impl IntoElement {
    div()
        .id(crate::ui::id(id.into()))
        .test_support()
        .role(Role::Label)
        .aria_label(label.into())
        .child(shown)
}

fn heading(text: &'static str, cx: &App) -> impl IntoElement {
    div()
        .pt(space::LG)
        .pb(space::XS)
        .text_small()
        .text_color(roles(cx).quiet)
        .child(text)
}

fn body(report: &Report, cx: &App) -> impl IntoElement {
    let quiet = roles(cx).quiet;
    let permissions = denied::permissions(&report.places);
    let places = report.places.iter().enumerate().map(|(i, p)| {
        let sort = match p.sort {
            denied::Sort::Project => "Project",
            denied::Sort::Folder => "Folder",
            denied::Sort::Organization => "Organisation",
            denied::Sort::Account => "Service account",
        };
        let name = format!("{sort} {}", p.name);
        // Why it is missing, when no permission says it.
        let why = p.permission.is_none().then(|| p.why.clone());
        let label = [
            name.clone(),
            p.id.clone(),
            p.permission.clone().unwrap_or_else(|| p.why.clone()),
        ];
        let lines = v_flex()
            .w_full()
            .py(space::SM)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().text_body().child(name))
            .child(div().text_small().text_color(quiet).child(p.id.clone()))
            .children(why.map(|w| div().text_small().text_color(quiet).child(w)));
        said(format!("unread-{i}"), label.join(", "), lines)
    });
    let needed = permissions.iter().enumerate().map(|(i, p)| {
        let line = div().text_code(cx).child(p.to_string());
        said(format!("permission-{i}"), p.to_string(), line)
    });
    let role = denied::role(&permissions).map(|(id, title)| {
        let line = div().text_code(cx).child(id);
        v_flex()
            .child(heading(
                if permissions.len() > 1 {
                    "A role that gives them"
                } else {
                    "A role that gives it"
                },
                cx,
            ))
            .child(said("unread-role", id, line))
            .child(div().text_small().text_color(quiet).child(title))
    });
    v_flex()
        .w_full()
        .children(places)
        .when(!permissions.is_empty(), |d| {
            d.child(heading("Missing permissions", cx)).children(needed)
        })
        .children(role)
        .child(heading("Message for an admin", cx))
        .child(dialog::code("unread-message", report.request(cx), width::PANEL))
}

/// The lock beside a list or a count that a missing part leaves short.
pub fn mark(id: &'static str, words: &'static str, cx: &App) -> AnyElement {
    let lock = line_icon(IconName::Lock).text_color(Tone::Warning.text(cx));
    let line = h_flex()
        .flex_none()
        .gap(space::XS)
        .text_small()
        .child(lock)
        .child(words);
    div()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(words)
        .child(line)
        .into_any_element()
}

/// Why a list of a whole project can't be read: what to ask an admin for, or else the failure
/// itself. `ids` names the block for a missing permission and the block for any other failure.
pub fn cant_list(
    ids: (&'static str, &'static str),
    project: &str,
    (title, what): (&'static str, &'static str),
    e: &CloudError,
    retry: &crate::ui::Handler,
    cx: &App,
) -> AnyElement {
    let Some(permission) = permission(e) else {
        return crate::ui::states::error(ids.1, e, retry.clone(), cx).into_any_element();
    };
    let report = Report {
        what,
        places: vec![Unread {
            sort: Sort::Project,
            name: project.to_string(),
            id: format!("projects/{project}"),
            permission: Some(permission.to_string()),
            why: e.explanation(),
        }],
    };
    barred(ids.0, title, &report, retry, cx)
}

/// Stands where a list would, when nothing of it could be read for lack of a permission.
pub fn barred(
    id: &'static str,
    title: &'static str,
    report: &Report,
    retry: &crate::ui::Handler,
    cx: &App,
) -> AnyElement {
    let permissions = denied::permissions(&report.places);
    let need = match denied::role(&permissions) {
        Some((_, role)) => format!("You need the role {role} on this project or above it."),
        None => format!("You need {}.", permissions.join(", ")),
    };
    let text = format!("{need} Ask an admin for it, then try again.");
    let quiet = cx.theme().muted_foreground;
    let line = |id: &'static str, text: String| {
        let shown = div()
            .max_w(width::TEXT)
            .text_body()
            .text_color(quiet)
            .child(text.clone());
        said(id, text, shown)
    };
    states::block(id, title)
        .child(line_icon(IconName::Lock).size_6().text_color(quiet))
        .child(div().text_heading().child(title))
        .child(line("explanation", text))
        .child(line(
            "needed",
            format!("Missing permission: {}", permissions.join(", ")),
        ))
        .child(
            h_flex()
                .pt(space::SM)
                .gap(space::SM)
                .child(report.copy_button("barred-copy").primary())
                .child(report.details_button("barred-details"))
                .child(
                    Button::new("barred-again")
                        .fitted()
                        .ghost()
                        .label("Try again")
                        .on_click(crate::ui::on_click(retry)),
                ),
        )
        .into_any_element()
}

/// The missing permission of a failure, when that is why it failed.
pub fn permission(error: &cloud_core::CloudError) -> Option<&str> {
    match &error.kind {
        ErrorKind::PermissionDenied { permission, .. } => permission.as_deref(),
        _ => None,
    }
}

/// Whose domain counts as the own one while nobody set any. Colleagues can have others.
pub fn own_domains_strip(cx: &App) -> Option<Note> {
    let own = AppState::own_domains(cx).filter(|_| AppState::settings(cx).domains.is_none())?;
    let from = match own.is_empty() {
        true => "Everybody counts as outside, because anybody can have an address like yours.".to_string(),
        false => format!("Only {} counts as yours, the domain of your login.", own.join(", ")),
    };
    let text = format!("{from} Add the other domains of your company in Settings.");
    let set = Button::new("set-domains")
        .fitted()
        .outline()
        .label("Open Settings")
        .tooltip_with_action("Open Settings", &OpenSettings, None)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx));
    Some(strip("own-domains", Tone::Quiet, text).button(set))
}
