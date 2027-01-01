//! Who can read, add to or manage one secret.

use super::columns;
use crate::shell::actions::Visit;
use crate::ui::controls::Fitted as _;
use crate::ui::listing::{self, Listing};
use crate::ui::tokens::space;
use crate::ui::who_can::{Subject, WhoCan};
use cloud_core::CloudError;
use cloud_core::iam::Policy;
use cloud_core::logging::read::{Span, Time};
use cloud_core::logging::share::View;
use cloud_core::secrets::may;
use cloud_gcp::Cloud;
use futures::future::BoxFuture;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity};

pub type Access = WhoCan<SecretAccess>;

pub struct SecretAccess {
    pub project: String,
    pub secret: String,
    /// All secrets, which stay beside this view in columns.
    pub secrets: Entity<Listing>,
}

impl Subject for SecretAccess {
    const KEYS: &'static str = "Secrets";
    const LIST: &'static str = "Secrets";
    const THIS: &'static str = "This secret";
    const ROLE_PREFIX: &'static str = "Secret Manager ";
    const ID: &'static str = "secret-access";
    const SEARCH: &'static str = "search-secrets";
    const LEFT_OUT: &'static str =
        "Group members and deny rules are not shown. Reads are logged only when data access logs are on";
    const NOBODY: &'static str = "No role that was read lets anybody read, add to or manage this secret.";

    fn project(&self) -> &str {
        &self.project
    }

    fn name(&self) -> &str {
        &self.secret
    }

    fn policy(&self, cloud: Cloud) -> BoxFuture<'static, Result<Policy, CloudError>> {
        let (project, name) = (self.project.clone(), self.secret.clone());
        Box::pin(async move { cloud.secrets.policy(&project, &name).await })
    }

    fn may(permissions: &[String]) -> Vec<&'static str> {
        may(permissions).into_iter().map(|m| m.word()).collect()
    }

    /// Leads to who did read the value in the last week.
    fn main(&self) -> AnyElement {
        let query = format!(
            "protoPayload.methodName:\"AccessSecretVersion\"\nprotoPayload.resourceName:\"secrets/{}/versions/\"",
            self.secret
        );
        let view = View {
            project: self.project.clone(),
            query,
            time: Time::Span(Span::Day7),
            line: None,
        };
        let link = view.link();
        Button::new("access-logs")
            .fitted()
            .icon(IconName::FileText)
            .label("Reads in Logs")
            .on_click(move |_, window, cx| {
                let visit = Visit {
                    tool: "logging".into(),
                    place: link.clone(),
                };
                window.dispatch_action(Box::new(visit), cx);
            })
            .into_any_element()
    }

    fn places(&self, parts: AnyElement, cx: &mut Context<Access>) -> (Option<AnyElement>, Option<AnyElement>) {
        let layout = h_flex()
            .gap(space::SM)
            .child(parts)
            .child(columns::layout(&self.project, cx));
        (None, Some(layout.into_any_element()))
    }

    fn beside(&self, body: AnyElement, alone: bool, cx: &mut App) -> AnyElement {
        match self.secrets.read(cx).is_column() && !alone {
            true => listing::side_by_side(std::slice::from_ref(&self.secrets), body, cx),
            false => body,
        }
    }
}
