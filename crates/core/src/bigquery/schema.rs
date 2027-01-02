use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Nullable,
    Required,
    Repeated,
}

impl Mode {
    pub fn word(self) -> &'static str {
        match self {
            Self::Nullable => "Nullable",
            Self::Required => "Required",
            Self::Repeated => "Repeated",
        }
    }
}

/// A column, or a field of a record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    /// The name as GoogleSQL writes it, such as `INT64`.
    pub kind: String,
    pub mode: Mode,
    pub description: String,
    pub fields: Vec<Field>,
}

impl Field {
    /// From the `schema` object of a table or a result.
    pub fn list(schema: &Value) -> Vec<Field> {
        schema["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Field::read)
            .collect()
    }

    fn read(field: &Value) -> Field {
        let text = |key: &str| field[key].as_str().unwrap_or_default().to_string();
        let kind = match field["type"].as_str().unwrap_or_default() {
            "INTEGER" => "INT64".into(),
            "FLOAT" => "FLOAT64".into(),
            "BOOLEAN" => "BOOL".into(),
            "RECORD" => "STRUCT".into(),
            _ => text("type"),
        };
        Field {
            name: text("name"),
            kind,
            mode: match field["mode"].as_str() {
                Some("REQUIRED") => Mode::Required,
                Some("REPEATED") => Mode::Repeated,
                _ => Mode::Nullable,
            },
            description: text("description"),
            fields: Field::list(field),
        }
    }

    pub fn is_record(&self) -> bool {
        self.kind == "STRUCT"
    }

    pub fn is_number(&self) -> bool {
        matches!(self.kind.as_str(), "INT64" | "FLOAT64" | "NUMERIC" | "BIGNUMERIC")
    }
}
