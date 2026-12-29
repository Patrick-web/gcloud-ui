//! The repositories of one project, which every page of the tool starts from.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::registry::Repository;
use cloud_gcp::Repositories;
use gpui_kit::Context;

pub struct Catalog {
    project: String,
    pub repositories: Load<Repositories>,
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            repositories: Load::default(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let cloud = AppState::cloud(cx);
        let project = self.project.clone();
        let work = async move { cloud.registry.repositories(&project).await };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.repositories), work);
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.repositories.cancel();
        cx.notify();
    }

    pub fn repository(&self, key: &str) -> Option<&Repository> {
        self.repositories.get()?.list.iter().find(|r| r.key() == key)
    }
}
