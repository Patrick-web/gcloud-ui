//! What was read of the project: its datasets, their tables and the schemas of tables.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::bigquery::complete::Names;
use cloud_core::bigquery::{Dataset, Table, TableRef};
use cloud_gcp::TablePage;
use gpui_kit::Context;
use std::collections::BTreeMap;

/// How many datasets the palette reads the tables of, so that opening it stays light.
const PALETTE_DATASETS: usize = 50;

/// The tables of one dataset, as far as they were read.
#[derive(Default)]
pub struct Listing {
    pub tables: Vec<TableRef>,
    /// Where the next page starts.
    pub next: Option<String>,
    /// Ready once a page has arrived.
    pub load: Load<()>,
}

pub struct Catalog {
    project: String,
    pub datasets: Load<Vec<Dataset>>,
    pub listings: BTreeMap<String, Listing>,
    /// By dataset and table.
    pub tables: BTreeMap<(String, String), Load<Table>>,
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            datasets: Load::default(),
            listings: BTreeMap::new(),
            tables: BTreeMap::new(),
        };
        this.load_datasets(cx);
        this
    }

    pub fn load_datasets(&mut self, cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).bigquery.clone(), self.project.clone());
        load::start(self, cx, |c: &mut Self| &mut c.datasets, async move {
            api.datasets(&project).await
        });
    }

    /// Reads the first page of a dataset's tables, unless it was read or is on its way.
    pub fn need_tables(&mut self, dataset: &str, cx: &mut Context<Self>) {
        let listing = self.listings.get(dataset);
        if listing.is_none_or(|l| l.load.value.is_idle()) {
            self.list(dataset, None, cx);
        }
    }

    /// For the palette: the first page of every dataset, of up to `PALETTE_DATASETS`.
    pub fn need_all_tables(&mut self, cx: &mut Context<Self>) {
        let datasets = self.datasets.get().into_iter().flatten();
        let ids: Vec<String> = datasets.take(PALETTE_DATASETS).map(|d| d.id.clone()).collect();
        for id in ids {
            self.need_tables(&id, cx);
        }
    }

    pub fn reload_tables(&mut self, dataset: &str, cx: &mut Context<Self>) {
        self.list(dataset, None, cx);
    }

    pub fn more_tables(&mut self, dataset: &str, cx: &mut Context<Self>) {
        let Some(listing) = self.listings.get(dataset) else {
            return;
        };
        if let Some(page) = listing.next.clone()
            && !listing.load.value.is_busy()
        {
            self.list(dataset, Some(page), cx);
        }
    }

    fn list(&mut self, dataset: &str, page: Option<String>, cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).bigquery.clone(), self.project.clone());
        let (name, here, kept) = (dataset.to_string(), dataset.to_string(), dataset.to_string());
        let first = page.is_none();
        load::start_with(
            self,
            cx,
            load::place(move |c: &mut Self| &mut c.listings.entry(here.clone()).or_default().load),
            async move { api.tables(&project, &name, page.as_deref()).await },
            move |c, found: TablePage, _| {
                let listing = c.listings.entry(kept).or_default();
                if first {
                    listing.tables = found.tables;
                } else {
                    listing.tables.extend(found.tables);
                }
                listing.next = found.next;
            },
        );
    }

    pub fn need_table(&mut self, name: &TableRef, cx: &mut Context<Self>) {
        let key = (name.dataset.clone(), name.id.clone());
        if self.tables.get(&key).is_none_or(|l| l.value.is_idle()) {
            self.load_table(name, cx);
        }
    }

    pub fn load_table(&mut self, name: &TableRef, cx: &mut Context<Self>) {
        let (api, name) = (AppState::cloud(cx).bigquery.clone(), name.clone());
        let key = (name.dataset.clone(), name.id.clone());
        load::start(
            self,
            cx,
            load::place(move |c: &mut Self| c.tables.entry(key.clone()).or_default()),
            async move { api.table(&name).await },
        );
    }

    pub fn table(&self, dataset: &str, table: &str) -> Option<&Load<Table>> {
        self.tables.get(&(dataset.to_string(), table.to_string()))
    }

    pub fn location_of(&self, dataset: &str) -> Option<&str> {
        let found = self.datasets.get()?.iter().find(|d| d.id == dataset)?;
        Some(&found.location)
    }

    /// The places where the datasets of the project are.
    pub fn locations(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .datasets
            .get()
            .into_iter()
            .flatten()
            .map(|d| d.location.clone())
            .chain(["US".into(), "EU".into()])
            .filter(|l| !l.is_empty())
            .collect();
        all.sort();
        all.dedup();
        all
    }

    /// The names that completion can offer.
    pub fn names(&self) -> Names<'_> {
        Names {
            datasets: self
                .datasets
                .get()
                .into_iter()
                .flatten()
                .map(|d| d.id.as_str())
                .collect(),
            tables: self.listings.values().flat_map(|l| &l.tables).collect(),
            schemas: self
                .tables
                .values()
                .filter_map(|l| l.get())
                .map(|t| (&t.name, t.fields.as_slice()))
                .collect(),
        }
    }

    pub fn busy(&self) -> bool {
        self.datasets.value.is_busy()
            || self.listings.values().any(|l| l.load.value.is_busy())
            || self.tables.values().any(|l| l.value.is_busy())
    }

    pub fn cancel(&mut self) {
        self.datasets.cancel();
        self.listings.values_mut().for_each(|l| l.load.cancel());
        self.tables.values_mut().for_each(Load::cancel);
    }
}
