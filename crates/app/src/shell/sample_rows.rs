//! Invented rows to export from the Components screen: what a tool has to say about its rows.

use crate::ui::rows_file::{About, Form, Sink, Source, Writing};
use gpui_kit::App;

#[derive(Clone)]
pub struct Sample;

const FORMS: [Form; 2] = [
    Form {
        label: "CSV",
        extension: "csv",
    },
    Form {
        label: "Text",
        extension: "txt",
    },
];

const LINES: [&str; 3] = ["northwind,1", "contoso,2", "fabrikam,3"];

impl Source for Sample {
    fn about(&self) -> About {
        About {
            title: "invented rows".into(),
            name: "invented".into(),
            loaded: LINES.len(),
            every: Some("All rows".into()),
        }
    }

    fn forms(&self) -> &'static [Form] {
        &FORMS
    }

    fn write(self, _every: bool, _form: usize, _cx: &App) -> Writing {
        Box::new(|mut file: Sink| {
            Box::pin(async move {
                for line in LINES {
                    file.text(&format!("{line}\n"))?;
                }
                file.wrote(LINES.len());
                Ok(file)
            })
        })
    }
}
