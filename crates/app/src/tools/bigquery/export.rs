//! What a query found as a file. It is read from the job, so nothing runs a second time.

use super::data::columns;
use crate::state::AppState;
use crate::ui::rows_file::{About, Form, Sink, Source, Writing};
use cloud_core::CloudError;
use cloud_core::bigquery::{Field, JobRef, insert};
use cloud_core::format::plural;
use cloud_core::spanner::export::{Format, Writer};
use cloud_gcp::BigQueryApi;
use gpui_kit::App;
use serde_json::Value;
use std::sync::Arc;

const FORMATS: [Format; 4] = [Format::Csv, Format::Json, Format::JsonLines, Format::Insert];

const FORMS: [Form; 4] = [
    form(Format::Csv),
    form(Format::Json),
    form(Format::JsonLines),
    form(Format::Insert),
];

const fn form(f: Format) -> Form {
    Form {
        label: f.label(),
        extension: f.extension(),
    }
}

/// The name of the file, and of the table that INSERT writes into.
const NAME: &str = "results";

#[derive(Clone)]
pub struct Found {
    pub job: JobRef,
    pub fields: Vec<Field>,
    pub loaded: Vec<Vec<Value>>,
    /// Only rows that were picked.
    pub selected: bool,
    /// Rows the job found in all.
    pub total: u64,
}

impl Source for Found {
    fn about(&self) -> About {
        let every = self.total > self.loaded.len() as u64;
        About {
            title: match self.selected {
                true => format!("{} of the results", plural(self.loaded.len() as i128, "row", "rows")),
                false => "the results".into(),
            },
            name: NAME.into(),
            loaded: self.loaded.len(),
            every: every.then(|| "Every row of the result".into()),
        }
    }

    fn forms(&self) -> &'static [Form] {
        &FORMS
    }

    fn write(self, every: bool, form: usize, cx: &App) -> Writing {
        let api = AppState::cloud(cx).bigquery.clone();
        Box::new(move |file| Box::pin(write(api, self, every, FORMATS[form], file)))
    }
}

async fn write(
    api: Arc<dyn BigQueryApi>,
    found: Found,
    every: bool,
    format: Format,
    mut file: Sink,
) -> Result<Sink, CloudError> {
    let shown: Vec<usize> = (0..found.fields.len()).collect();
    let mut writer = Writer::new(format, &columns(&found.fields, &shown), NAME);
    file.text(&writer.start())?;
    let mut add = |rows: &[Vec<Value>], file: &mut Sink| {
        match format {
            Format::Insert if rows.is_empty() => {}
            // BigQuery writes its values otherwise than Spanner does.
            Format::Insert => {
                let rows: Vec<&[Value]> = rows.iter().map(Vec::as_slice).collect();
                let table = format!("`{NAME}`");
                file.text(&(insert(&table, &found.fields, &rows, &shown) + "\n"))?;
            }
            _ => {
                for row in rows {
                    file.text(&writer.row(row))?;
                }
            }
        }
        file.wrote(rows.len());
        Ok::<_, CloudError>(())
    };
    if every {
        let mut page = None;
        loop {
            let results = api.results(&found.job, page.as_deref()).await?;
            add(&results.page.rows, &mut file)?;
            page = results.page.next;
            if page.is_none() {
                break;
            }
        }
    } else {
        add(&found.loaded, &mut file)?;
    }
    file.text(&writer.end())?;
    Ok(file)
}
