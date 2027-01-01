//! The services and jobs of one project, which every page of the tool starts from.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_gcp::{RunJobs, Services};
use gpui_kit::Context;

pub struct Catalog {
    project: String,
    pub services: Load<Services>,
    pub jobs: Load<RunJobs>,
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            services: Load::default(),
            jobs: Load::default(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        // A location that stops answering keeps what was read of it.
        let old = self.services.value.value().cloned().unwrap_or_default();
        let work = async move { cloud.run.services(&project).await.map(|new| new.keeping(&old)) };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.services), work);
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        // A location that stops answering keeps what was read of it.
        let old = self.jobs.value.value().cloned().unwrap_or_default();
        let work = async move { cloud.run.jobs(&project).await.map(|new| new.keeping(&old)) };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.jobs), work);
    }

    pub fn busy(&self) -> bool {
        self.services.value.is_busy() || self.jobs.value.is_busy()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.services.cancel();
        self.jobs.cancel();
        cx.notify();
    }
}
