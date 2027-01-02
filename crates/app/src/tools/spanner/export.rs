//! The rows of Spanner as a file: what can be written, and how it is read.

use super::catalog::api;
use crate::ui::rows_file::{About, Form, Sink, Source, Writing};
pub use crate::ui::rows_file::{Exporter, ask};
use cloud_core::CloudError;
use cloud_core::spanner::cell::{Field, for_export, row_for_export};
use cloud_core::spanner::export::{Format, Writer};
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::value::Type;
use cloud_gcp::spanner::{Part, Query};
use cloud_gcp::{SpannerApi, mpsc};
use gpui_kit::App;
use serde_json::Value;
use std::collections::BTreeMap;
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

/// What can be written.
#[derive(Clone)]
pub struct Rows {
    /// What the question says it writes, such as "Orders" or "2 rows of Orders".
    pub title: String,
    /// For the file's name, and for INSERT.
    pub name: String,
    pub database: String,
    pub fields: Vec<Field>,
    pub loaded: Vec<Vec<Value>>,
    /// Reads all of them, when there can be more than the loaded ones.
    pub every: Option<Query>,
    pub every_label: String,
    pub types: Types,
}

/// How a column is read, by name. The fields of an answer are only known once it arrives.
type ReadAs = BTreeMap<String, String>;

impl Source for Rows {
    fn about(&self) -> About {
        About {
            title: self.title.clone(),
            name: self.name.clone(),
            loaded: self.loaded.len(),
            every: self.every.is_some().then(|| self.every_label.clone()),
        }
    }

    fn forms(&self) -> &'static [Form] {
        &FORMS
    }

    fn write(self, every: bool, form: usize, cx: &App) -> Writing {
        let api = api(cx);
        Box::new(move |file| Box::pin(write(api, self, every, FORMATS[form], file)))
    }
}

async fn write(
    api: Arc<dyn SpannerApi>,
    rows: Rows,
    all: bool,
    format: Format,
    mut file: Sink,
) -> Result<Sink, CloudError> {
    let read_as: ReadAs = rows
        .fields
        .iter()
        .filter_map(|f| Some((f.name.clone(), f.read_as.clone()?)))
        .collect();
    let mut fields = rows.fields.clone();
    let mut writer = Writer::new(format, &for_export(&fields, format), &rows.name);
    let mut started = false;
    let add = |part: Vec<Vec<Value>>, fields: &[Field], writer: &mut Writer, file: &mut Sink| {
        for r in &part {
            file.text(&writer.row(&row_for_export(fields, r, &rows.types, format)))?;
        }
        file.wrote(part.len());
        Ok::<_, CloudError>(())
    };
    if let Some(query) = rows.every.clone().filter(|_| all) {
        // Rows wait here only while the disk is slower than the network.
        let (out, mut parts) = mpsc::channel(8);
        let reading = api.query(&rows.database, query, out);
        let writing = async {
            while let Some(part) = parts.recv().await {
                match part {
                    Part::Fields(f) => {
                        fields = f
                            .into_iter()
                            .map(|(name, kind): (String, Type)| {
                                let mut f = Field::new(name, kind);
                                f.read_as = read_as.get(&f.name).cloned();
                                f
                            })
                            .collect();
                        writer = Writer::new(format, &for_export(&fields, format), &rows.name);
                        file.text(&writer.start())?;
                        started = true;
                    }
                    Part::Rows(part) => add(part, &fields, &mut writer, &mut file)?,
                }
            }
            Ok::<_, CloudError>(())
        };
        let (read, wrote) = futures::join!(reading, writing);
        wrote?;
        read?;
    } else {
        file.text(&writer.start())?;
        started = true;
        add(rows.loaded.clone(), &fields, &mut writer, &mut file)?;
    }
    if !started {
        file.text(&writer.start())?;
    }
    file.text(&writer.end())?;
    Ok(file)
}
