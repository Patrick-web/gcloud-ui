//! Decodes protobuf columns with the descriptors of the database, or of a file.

use super::value::Type;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use prost_reflect::{DescriptorPool, DynamicMessage, Kind, MessageDescriptor, SerializeOptions};
use serde_json::Value;

/// A field of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inside {
    pub name: String,
    /// Such as `string`, or the last part of the name of a message.
    pub kind: String,
    /// It is a message with fields of its own.
    pub opens: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Types {
    pool: Option<DescriptorPool>,
}

impl Types {
    /// Reads a `FileDescriptorSet`, as `protoc --descriptor_set_out` writes it.
    pub fn read(set: &[u8]) -> Result<Types, String> {
        // Starts with Google's well-known types, which many sets leave out.
        let mut pool = DescriptorPool::global();
        pool.decode_file_descriptor_set(set)
            .map_err(|e| format!("This is not a complete descriptor set: {e}"))?;
        Ok(Types { pool: Some(pool) })
    }

    /// These types and those of another set. A type that both have stays as it is here.
    pub fn with(&self, set: &[u8]) -> Result<Types, String> {
        let mut pool = self.pool.clone().unwrap_or_else(DescriptorPool::global);
        match pool.decode_file_descriptor_set(set) {
            Ok(()) => Ok(Types { pool: Some(pool) }),
            // The same file in another version: the picked one is what the user means.
            Err(_) => Types::read(set),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.pool.is_none()
    }

    /// Every message type a column can be decoded as.
    pub fn messages(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .pool
            .iter()
            .flat_map(|p| p.all_messages())
            .filter(|m| !m.is_map_entry() && !m.full_name().starts_with("google.protobuf."))
            .map(|m| m.full_name().to_string())
            .collect();
        names.sort();
        names
    }

    /// Every message and enum, also those that no column uses.
    pub fn names(&self) -> Vec<String> {
        let enums = self
            .pool
            .iter()
            .flat_map(|p| p.all_enums())
            .map(|e| e.full_name().to_string());
        let mut names = self.messages();
        names.extend(enums.filter(|n| !n.starts_with("google.protobuf.")));
        names.sort();
        names
    }

    pub fn knows(&self, name: &str) -> bool {
        self.pool
            .as_ref()
            .is_some_and(|p| p.get_message_by_name(name).is_some())
    }

    /// The fields at a place inside a message. Nothing when the type or the place is not known.
    pub fn fields(&self, message: &str, path: &[String]) -> Option<Vec<Inside>> {
        let inside = self.walk(message, path).ok()??;
        let all = inside.fields().map(|f| {
            let kind = match f.kind() {
                Kind::Message(m) => m.name().to_string(),
                Kind::Enum(e) => e.name().to_string(),
                other => format!("{other:?}").to_lowercase(),
            };
            Inside {
                name: f.name().to_string(),
                opens: matches!(f.kind(), Kind::Message(_)) && !f.is_map(),
                kind: if f.is_list() { format!("repeated {kind}") } else { kind },
            }
        });
        Some(all.collect())
    }

    /// Says which name of a path is wrong, when the type is known.
    pub fn check_path(&self, message: &str, path: &[String]) -> Result<(), String> {
        self.walk(message, path).map(|_| ())
    }

    /// The message at the end of the path, or nothing when that is a value or not known.
    fn walk(&self, message: &str, path: &[String]) -> Result<Option<MessageDescriptor>, String> {
        let Some(mut at) = self.pool.as_ref().and_then(|p| p.get_message_by_name(message)) else {
            return Ok(None);
        };
        let mut place = message.rsplit('.').next().unwrap_or(message).to_string();
        let mut names = path.iter().filter(|p| p.parse::<usize>().is_err()).peekable();
        while let Some(name) = names.next() {
            let Some(field) = at.get_field_by_name(name) else {
                let known: Vec<String> = at.fields().map(|f| f.name().to_string()).collect();
                return Err(format!(
                    "There is no field “{name}” in {place}. It has {}.",
                    known.join(", ")
                ));
            };
            match field.kind() {
                // A map has keys that only the data knows.
                _ if field.is_map() => return Ok(None),
                Kind::Message(m) => at = m,
                _ if names.peek().is_some() => return Err(format!("{name} is a single value, without fields")),
                _ => return Ok(None),
            }
            place = name.clone();
        }
        Ok(Some(at))
    }

    /// The message as JSON with the field names of the `.proto` file.
    pub fn decode(&self, name: &str, value: &Value) -> Result<Value, String> {
        let pool = self
            .pool
            .as_ref()
            .ok_or("The descriptors of this type are not loaded")?;
        let message = pool
            .get_message_by_name(name)
            .ok_or_else(|| format!("{name} is not among the known types"))?;
        let bytes = BASE64
            .decode(value.as_str().unwrap_or_default())
            .map_err(|_| "The value is not base64".to_string())?;
        let message =
            DynamicMessage::decode(message, bytes.as_slice()).map_err(|_| format!("These bytes are not a {name}"))?;
        let options = SerializeOptions::new()
            .use_proto_field_name(true)
            .stringify_64_bit_integers(true);
        message
            .serialize_with_options(serde_json::value::Serializer, &options)
            .map_err(|e| e.to_string())
    }

    pub fn enum_name(&self, name: &str, value: &Value) -> Option<String> {
        let number: i32 = match value {
            Value::String(s) => s.parse().ok()?,
            v => i32::try_from(v.as_i64()?).ok()?,
        };
        let found = self
            .pool
            .as_ref()?
            .get_enum_by_name(name)?
            .get_value(number)?
            .name()
            .to_string();
        Some(found)
    }

    /// The number of a named value.
    pub fn enum_number(&self, name: &str, value: &str) -> Option<i32> {
        let found = self.pool.as_ref()?.get_enum_by_name(name)?;
        Some(found.get_value_by_name(value)?.number())
    }

    /// The value with everything that can be decoded decoded, as text or JSON, and its new type.
    pub fn open(&self, t: &Type, v: &Value) -> Option<Value> {
        match t {
            _ if v.is_null() => None,
            Type::Proto(name) => self.decode(name, v).ok(),
            Type::Enum(name) => self.enum_name(name, v).map(Value::String),
            Type::Array(e) if matches!(**e, Type::Proto(_) | Type::Enum(_)) => {
                let items = v.as_array()?;
                items
                    .iter()
                    .map(|i| {
                        if i.is_null() {
                            Some(Value::Null)
                        } else {
                            self.open(e, i)
                        }
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(Value::Array)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost_reflect::prost::Message as _;
    use prost_reflect::prost_types::field_descriptor_proto::{Label, Type as Field};
    use prost_reflect::prost_types::{
        DescriptorProto, EnumDescriptorProto, EnumValueDescriptorProto, FieldDescriptorProto, FileDescriptorProto,
        FileDescriptorSet,
    };
    use serde_json::json;

    fn set() -> Vec<u8> {
        let field = |name: &str, number, t: Field, type_name: Option<&str>| FieldDescriptorProto {
            name: Some(name.into()),
            number: Some(number),
            label: Some(Label::Optional as i32),
            r#type: Some(t as i32),
            type_name: type_name.map(Into::into),
            ..Default::default()
        };
        FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("shop/v1/order.proto".into()),
                package: Some("shop.v1".into()),
                dependency: vec!["google/protobuf/timestamp.proto".into()],
                syntax: Some("proto3".into()),
                message_type: vec![DescriptorProto {
                    name: Some("Order".into()),
                    field: vec![
                        field("order_id", 1, Field::Int64, None),
                        field("state", 2, Field::Enum, Some(".shop.v1.State")),
                        field("paid_at", 3, Field::Message, Some(".google.protobuf.Timestamp")),
                    ],
                    ..Default::default()
                }],
                enum_type: vec![EnumDescriptorProto {
                    name: Some("State".into()),
                    value: ["NONE", "PAID"]
                        .iter()
                        .zip(0..)
                        .map(|(n, i)| EnumValueDescriptorProto {
                            name: Some(n.to_string()),
                            number: Some(i),
                            options: None,
                        })
                        .collect(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
        }
        .encode_to_vec()
    }

    #[test]
    fn a_message_is_decoded_with_its_field_names() {
        let types = Types::read(&set()).unwrap();
        assert_eq!(types.messages(), ["shop.v1.Order"]);
        let bytes = json!(BASE64.encode([0x08, 0x96, 0x01, 0x10, 0x01, 0x1a, 0x02, 0x08, 0x3c]));
        assert_eq!(
            types.decode("shop.v1.Order", &bytes).unwrap(),
            json!({"order_id": "150", "state": "PAID", "paid_at": "1970-01-01T00:01:00Z"})
        );
        assert_eq!(types.enum_name("shop.v1.State", &json!("1")).as_deref(), Some("PAID"));
        assert_eq!(types.enum_name("shop.v1.State", &json!("9")), None);
        assert_eq!(types.enum_number("shop.v1.State", "PAID"), Some(1));
        assert_eq!(types.enum_number("shop.v1.State", "paid?"), None);
        let list = Type::Array(Box::new(Type::Enum("shop.v1.State".into())));
        assert_eq!(types.open(&list, &json!(["1", null])), Some(json!(["PAID", null])));
    }

    #[test]
    fn what_cannot_be_decoded_says_why() {
        let types = Types::read(&set()).unwrap();
        assert!(
            types
                .decode("shop.v1.Order", &json!("/////w=="))
                .unwrap_err()
                .contains("are not a")
        );
        assert!(
            types
                .decode("shop.v1.Nope", &json!(""))
                .unwrap_err()
                .contains("known types")
        );
        assert!(Types::default().decode("a.B", &json!("")).is_err());
        assert!(Types::read(b"no").is_err());
    }
}
