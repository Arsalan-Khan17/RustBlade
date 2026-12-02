use serde::ser::{Serialize, SerializeMap as _, SerializeSeq as _, Serializer};

use crate::{Html, Value};

/// The newtype-struct name [`Html`] serializes under. RustBlade's own serializer recognises it
/// and keeps the markup trusted. Every other serializer, such as serde_json, sees a plain
/// string.
pub const HTML_SERDE_NAME: &str = "$rustblade::Html";

impl Serialize for Html {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_newtype_struct(HTML_SERDE_NAME, self.as_str())
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(value) => serializer.serialize_bool(*value),
            Self::Int(value) => serializer.serialize_i64(*value),
            Self::Float(value) => serializer.serialize_f64(*value),
            Self::Str(value) => serializer.serialize_str(value),
            Self::Html(html) => html.serialize(serializer),
            Self::Slot(slot) => slot.html().serialize(serializer),
            Self::Attributes(bag) => {
                let mut out = serializer.serialize_map(None)?;
                for (name, item) in bag.iter() {
                    out.serialize_entry(name, item)?;
                }
                out.end()
            }
            Self::List(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items.iter() {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Self::Map(map) => {
                let mut out = serializer.serialize_map(Some(map.len()))?;
                for (key, item) in map.iter() {
                    out.serialize_entry(&**key, item)?;
                }
                out.end()
            }
        }
    }
}
