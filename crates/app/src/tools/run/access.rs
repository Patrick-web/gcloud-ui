//! Who can call or change one service.

use super::parts;
use crate::ui::controls::Fitted as _;
use crate::ui::who_can::{Subject, WhoCan};
use cloud_core::CloudError;
use cloud_core::iam::Policy;
use cloud_core::run::{Logs, may};
use cloud_gcp::Cloud;
use futures::future::BoxFuture;
use gpui_kit::AnyElement;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;

pub type Access = WhoCan<ServiceAccess>;

pub struct ServiceAccess {
    pub project: String,
    /// The whole name of the service.
    pub full: String,
    pub name: String,
    pub location: String,
    pub sign_in_off: bool,
}

impl Subject for ServiceAccess {
    const KEYS: &'static str = "CloudRun";
    const LIST: &'static str = "Callers";
    const THIS: &'static str = "This service";
    const ROLE_PREFIX: &'static str = "Cloud Run ";
    const ID: &'static str = "run-access";
    const SEARCH: &'static str = "search-callers";
    const LEFT_OUT: &'static str = "Group members, deny rules and network limits are not shown";
    const NOBODY: &'static str = "No role that was read lets anybody call or change this service.";
    const PUBLIC: Option<&'static str> = Some("No sign-in is needed: anybody who can reach this service can call it.");

    fn open_to_all(&self) -> bool {
        self.sign_in_off
    }

    fn nobody(&self) -> &'static str {
        match self.sign_in_off {
            true => "Anybody who can reach this service can call it. No role that was read lets anybody change it.",
            false => Self::NOBODY,
        }
    }

    fn project(&self) -> &str {
        &self.project
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn policy(&self, cloud: Cloud) -> BoxFuture<'static, Result<Policy, CloudError>> {
        let (project, name) = (self.project.clone(), self.full.clone());
        Box::pin(async move { cloud.run.policy(&project, &name).await })
    }

    fn may(permissions: &[String]) -> Vec<&'static str> {
        may(permissions)
    }

    fn main(&self) -> AnyElement {
        let (project, location, service) = (self.project.clone(), self.location.clone(), self.name.clone());
        Button::new("run-logs")
            .fitted()
            .primary()
            .icon(IconName::FileText)
            .label("Open logs")
            .on_click(move |_, window, cx| {
                let of = Logs::Service(&service);
                window.dispatch_action(parts::logs_visit(&project, of, &location), cx);
            })
            .into_any_element()
    }
}
