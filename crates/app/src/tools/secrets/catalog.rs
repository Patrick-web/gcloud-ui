//! The secrets of one project, which every page of the tool starts from. Names and facts only:
//! a value is never read here.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::secrets::Secret;
use gpui_kit::Context;

pub struct Catalog {
    project: String,
    pub secrets: Load<Vec<Secret>>,
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            secrets: Load::default(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let cloud = AppState::cloud(cx);
        let project = self.project.clone();
        let work = async move { cloud.secrets.secrets(&project).await };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.secrets), work);
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.secrets.cancel();
        cx.notify();
    }

    pub fn secret(&self, name: &str) -> Option<&Secret> {
        self.secrets.get()?.iter().find(|s| s.name == name)
    }
}
