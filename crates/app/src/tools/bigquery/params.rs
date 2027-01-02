//! The types that a parameter of a BigQuery query can have.

use crate::ui::params::Kinds;
use cloud_core::bigquery::param_value;
use cloud_core::spanner::request::Param;
use gpui_kit::App;
use serde_json::Value;

pub struct BigQueryKinds;

impl Kinds for BigQueryKinds {
    type Kind = &'static str;

    const TYPES: &'static [&'static str] = &[
        "STRING",
        "INT64",
        "BOOL",
        "FLOAT64",
        "NUMERIC",
        "BIGNUMERIC",
        "DATE",
        "DATETIME",
        "TIMESTAMP",
        "TIME",
        "BYTES",
    ];
    const UNCHOSEN: &'static str = "STRING, unless chosen";

    fn kind(&self, param: &Param, _: &str, _: &App) -> &'static str {
        let chosen = Self::TYPES.iter().find(|t| **t == param.kind);
        chosen.copied().unwrap_or(Self::first())
    }

    fn first() -> &'static str {
        "STRING"
    }

    fn name(kind: &&'static str) -> String {
        kind.to_string()
    }

    fn hint(kind: &&'static str) -> &'static str {
        match *kind {
            "INT64" => "42",
            "BOOL" => "true or false",
            "FLOAT64" | "NUMERIC" | "BIGNUMERIC" => "3.14",
            "DATE" => "2026-03-31",
            "DATETIME" => "2026-03-31 14:05:00",
            "TIMESTAMP" => "2026-03-31 14:05:00+00",
            "TIME" => "14:05:00",
            "BYTES" => "Base64",
            _ => "Text",
        }
    }

    fn value(param: &Param, kind: &&'static str) -> Result<Value, String> {
        let value = param_value(kind, &param.text, param.null)?;
        Ok(value.map_or(Value::Null, Value::String))
    }

    fn is_text(kind: &&'static str) -> bool {
        *kind == "STRING"
    }
}

pub type ParamForm = crate::ui::params::ParamForm<BigQueryKinds>;
