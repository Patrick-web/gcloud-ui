//! What exists in a project: instances, databases, their schemas. Shared by all tabs.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::CloudError;
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::schema::Schema;
use cloud_gcp::SpannerApi;
use cloud_gcp::spanner::{Database, Instance};
use gpui_kit::{App, Context};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;

/// The statements of a database and the protobuf types it brings.
#[derive(Debug, Clone, Default)]
pub struct Described {
    pub statements: Vec<String>,
    pub types: Types,
    /// Why the descriptor file that the user picked is not used.
    pub file_problem: Option<String>,
}

#[derive(Default)]
pub struct Catalog {
    project: String,
    pub instances: Load<Vec<Instance>>,
    databases: HashMap<String, Load<Vec<Database>>>,
    schemas: HashMap<String, Load<Arc<Schema>>>,
    described: HashMap<String, Load<Arc<Described>>>,
    /// Descriptor files that the user picked, by database.
    files: HashMap<String, PathBuf>,
    /// The databases of instances that are not known yet are wanted too.
    all: bool,
}

pub fn api(cx: &App) -> Arc<dyn SpannerApi> {
    AppState::cloud(cx).spanner.clone()
}

impl Catalog {
    pub fn new(project: &str, files: HashMap<String, PathBuf>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project: project.to_string(),
            files,
            ..Default::default()
        };
        this.load_instances(cx);
        this
    }

    pub fn load_instances(&mut self, cx: &mut Context<Self>) {
        let (api, project) = (api(cx), self.project.clone());
        load::start(
            self,
            cx,
            |v| &mut v.instances,
            async move { api.instances(&project).await },
        );
    }

    pub fn databases(&self, instance: &str) -> Option<&Load<Vec<Database>>> {
        self.databases.get(instance)
    }

    pub fn load_databases(&mut self, instance: &str, cx: &mut Context<Self>) {
        let (api, instance) = (api(cx), instance.to_string());
        let key = instance.clone();
        let place = load::place(move |v: &mut Self| v.databases.entry(key.clone()).or_default());
        load::start(self, cx, place, async move { api.databases(&instance).await });
    }

    /// The databases of every instance, also of those that are still to come.
    pub fn want_databases(&mut self, cx: &mut Context<Self>) {
        self.all = true;
        if self.instances.value.is_idle() {
            self.load_instances(cx);
        }
        self.need_databases(cx);
    }

    /// Loads the databases of every instance that was not asked yet.
    pub fn need_databases(&mut self, cx: &mut Context<Self>) {
        for i in self.not_asked() {
            self.load_databases(&i, cx);
        }
    }

    fn not_asked(&self) -> Vec<String> {
        let all = self.instances.get().into_iter().flatten().map(|i| i.name.clone());
        all.filter(|i| !self.databases.contains_key(i)).collect()
    }

    /// Whether instances came in after somebody wanted the databases of all.
    pub fn misses_databases(&self) -> bool {
        self.all && !self.not_asked().is_empty()
    }

    pub fn need_databases_of(&mut self, instance: &str, cx: &mut Context<Self>) {
        if self.databases.get(instance).is_none_or(|d| d.value.is_idle()) {
            self.load_databases(instance, cx);
        }
    }

    /// Why databases that are on screen are not the newest, and when the oldest of them came.
    pub fn stale_databases(&self) -> Option<(CloudError, OffsetDateTime)> {
        let old = self.databases.values().filter(|d| d.get().is_some());
        old.filter_map(|d| Some((d.value.error()?.clone(), d.at)))
            .min_by_key(|(_, at)| *at)
    }

    /// Asks again for every list of databases.
    pub fn reload_databases(&mut self, cx: &mut Context<Self>) {
        let known: Vec<String> = self.databases.keys().cloned().collect();
        for i in known {
            self.load_databases(&i, cx);
        }
    }

    pub fn schema(&self, database: &str) -> Option<&Load<Arc<Schema>>> {
        self.schemas.get(database)
    }

    pub fn known_schemas(&self) -> Vec<(String, Arc<Schema>)> {
        let all = self.schemas.iter();
        all.filter_map(|(d, s)| Some((d.clone(), s.get()?.clone()))).collect()
    }

    pub fn ready_schema(&self, database: &str) -> Option<Arc<Schema>> {
        self.schemas.get(database)?.get().cloned()
    }

    pub fn described(&self, database: &str) -> Option<&Load<Arc<Described>>> {
        self.described.get(database)
    }

    pub fn load_schema(&mut self, database: &str, cx: &mut Context<Self>) {
        let (client, key, name) = (api(cx), database.to_string(), database.to_string());
        let place = load::place(move |v: &mut Self| v.schemas.entry(key.clone()).or_default());
        load::start(self, cx, place, async move { client.schema(&name).await.map(Arc::new) });
        self.load_described(database, cx);
    }

    /// Reads types from a file too.
    pub fn set_descriptors(&mut self, database: &str, file: PathBuf, cx: &mut Context<Self>) {
        self.files.insert(database.to_string(), file);
        self.load_described(database, cx);
    }

    fn load_described(&mut self, database: &str, cx: &mut Context<Self>) {
        let file = self.files.get(database).cloned();
        let (client, key, name) = (api(cx), database.to_string(), database.to_string());
        let place = load::place(move |v: &mut Self| v.described.entry(key.clone()).or_default());
        load::start(self, cx, place, async move {
            let ddl = client.ddl(&name).await?;
            // Types that cannot be read leave their columns as bytes.
            let types = ddl
                .protos
                .as_deref()
                .and_then(|p| Types::read(p).ok())
                .unwrap_or_default();
            let mut described = Described {
                statements: ddl.statements,
                types,
                file_problem: None,
            };
            if let Some(file) = file {
                let short = file.file_name().unwrap_or_default().to_string_lossy().to_string();
                match std::fs::read(&file).map_err(|e| e.to_string()) {
                    Ok(set) => match described.types.with(&set) {
                        Ok(types) => described.types = types,
                        Err(_) => described.file_problem = Some(format!("{short} is not a descriptor set")),
                    },
                    Err(e) => described.file_problem = Some(format!("{short} could not be read: {e}")),
                }
            }
            Ok(Arc::new(described))
        });
    }

    pub fn need_schema(&mut self, database: &str, cx: &mut Context<Self>) {
        if self.schemas.get(database).is_none_or(|s| s.value.is_idle()) {
            self.load_schema(database, cx);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.instances.value.is_busy()
            || self.databases.values().any(|d| d.value.is_busy())
            || self.schemas.values().any(|d| d.value.is_busy())
            || self.described.values().any(|d| d.value.is_busy())
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.instances.cancel();
        self.databases.values_mut().for_each(Load::cancel);
        self.schemas.values_mut().for_each(Load::cancel);
        self.described.values_mut().for_each(Load::cancel);
        cx.notify();
    }

    /// The name a person gave the instance.
    pub fn instance_title(&self, name: &str) -> String {
        let found = self.instances.get().into_iter().flatten().find(|i| i.name == name);
        found
            .map(|i| i.display_name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| cloud_core::format::short_name(name).to_string())
    }
}

pub fn instance_of(database: &str) -> &str {
    database.split_once("/databases/").map_or(database, |(i, _)| i)
}
