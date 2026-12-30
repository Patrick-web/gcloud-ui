//! The jobs and the queues of one project, which every page of the tool starts from.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::scheduling::{Job, Queue};
use cloud_gcp::{Jobs, Queues};
use gpui_kit::{Context, EventEmitter};
use std::collections::HashSet;

use super::act::Thing;

/// Tasks or a queue were changed: the page of a queue reads its tasks again.
pub struct TasksChanged;

/// "location/name", which tells apart two of the same name.
pub fn key(location: &str, id: &str) -> String {
    format!("{location}/{id}")
}

pub struct Catalog {
    project: String,
    pub jobs: Load<Jobs>,
    pub queues: Load<Queues>,
    /// What has a change on its way, by the full name.
    pub sending: HashSet<String>,
}

impl EventEmitter<TasksChanged> for Catalog {}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            jobs: Load::default(),
            queues: Load::default(),
            sending: HashSet::new(),
        };
        this.load(cx);
        this
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    /// Reads again what a change to this kind of thing may have changed.
    pub fn changed(&mut self, thing: Thing, cx: &mut Context<Self>) {
        match thing {
            Thing::Job => self.load_jobs(cx),
            Thing::Queue | Thing::Task => {
                self.load_queues(cx);
                cx.emit(TasksChanged);
            }
        }
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.load_jobs(cx);
        self.load_queues(cx);
    }

    pub fn load_jobs(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.scheduler.jobs(&project).await };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.jobs), work);
    }

    pub fn load_queues(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.tasks.queues(&project).await };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.queues), work);
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.jobs.cancel();
        self.queues.cancel();
        cx.notify();
    }

    pub fn job(&self, at: &str) -> Option<&Job> {
        let jobs = self.jobs.get()?.list.iter();
        jobs.into_iter().find(|j| key(&j.location, &j.id) == at)
    }

    pub fn queue(&self, at: &str) -> Option<&Queue> {
        let queues = self.queues.get()?.list.iter();
        queues.into_iter().find(|q| key(&q.location, &q.id) == at)
    }
}
