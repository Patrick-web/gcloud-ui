//! The types of the parameters of Spanner, and how their values are written.

use super::Common;
use crate::ui::params::{self, Kinds};
use cloud_core::spanner::request::Param;
use cloud_core::spanner::value::Type;
use gpui_kit::App;
use serde_json::Value;

pub type ParamForm = params::ParamForm<SpannerKinds>;

/// The types follow from the schema of the database that the query runs in.
pub struct SpannerKinds {
    pub common: Common,
    pub database: String,
}

impl Kinds for SpannerKinds {
    type Kind = Type;

    const TYPES: &'static [&'static str] = &[
        "STRING",
        "INT64",
        "BOOL",
        "FLOAT64",
        "NUMERIC",
        "DATE",
        "TIMESTAMP",
        "JSON",
        "BYTES",
        "UUID",
        "ARRAY<STRING>",
        "ARRAY<INT64>",
        "ARRAY<DATE>",
    ];
    const UNCHOSEN: &'static str = "As the query needs";

    fn kind(&self, param: &Param, sql: &str, cx: &App) -> Type {
        let schema = self.common.catalog.read(cx).ready_schema(&self.database);
        param.kind(sql, schema.as_deref())
    }

    fn first() -> Type {
        Type::String
    }

    fn name(kind: &Type) -> String {
        kind.name()
    }

    fn hint(kind: &Type) -> &'static str {
        match kind {
            Type::String => "text",
            Type::Int64 => "such as 123",
            Type::Bool => "true or false",
            Type::Float64 | Type::Float32 | Type::Numeric => "such as 12.5",
            Type::Date => "such as 2024-05-31",
            Type::Timestamp => "such as 2024-05-31T08:00:00Z",
            Type::Json => "such as {\"name\": 1}",
            Type::Bytes => "base64",
            Type::Array(_) => "such as [\"one\", \"two\"]",
            _ => "value",
        }
    }

    fn value(param: &Param, kind: &Type) -> Result<Value, String> {
        param.value(kind)
    }

    fn is_text(kind: &Type) -> bool {
        *kind == Type::String
    }
}
