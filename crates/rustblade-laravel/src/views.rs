//! Finding templates through Laravel Rust's `ViewFinder`, and converting its data.

use std::sync::{Arc, Weak};

use laravel::view::{ViewError, ViewFinder};
use rustblade::{LoadError, Loader, Map, Source, Value, ViewName};

/// Loads templates through the application's [`ViewFinder`], so includes, layouts and
/// components resolve exactly as Laravel Rust resolves views: dotted names, `namespace::`
/// package views (embedded or not), and `resources/views/vendor/…` overrides. Templates are
/// read with `ViewFile::contents`, never from their path, because package views can be
/// embedded in the binary.
pub(crate) struct FinderLoader {
    pub(crate) finder: Weak<ViewFinder>,
    pub(crate) extension: String,
}

impl Loader for FinderLoader {
    fn load(&self, name: &ViewName) -> Result<Source, LoadError> {
        let view = name.to_string();
        let Some(finder) = self.finder.upgrade() else {
            return Err(LoadError::Other {
                name: view,
                message: "the application's views are gone".to_owned(),
            });
        };
        let file = finder
            .find_with(&view, &[self.extension.as_str()])
            .map_err(|error| match error {
                ViewError::NotFound { tried, .. } => LoadError::NotFound {
                    name: view.clone(),
                    tried,
                },
                ViewError::UnknownNamespace { namespace, .. } => LoadError::UnknownNamespace {
                    name: view.clone(),
                    namespace,
                },
                other => LoadError::Other {
                    name: view.clone(),
                    message: other.to_string(),
                },
            })?;
        let text = file.contents().map_err(|source| LoadError::Io {
            path: file.path.clone(),
            source,
        })?;
        Ok(Source::new(text.into_owned(), Some(file.path.clone())))
    }
}

/// Converts Laravel Rust's view data (`serde_json` values) into RustBlade values.
///
/// Numbers go through `serde_json::Number`'s accessors, which work whether or not serde_json's
/// `arbitrary_precision` feature (which Laravel Rust turns on) is enabled: integers that fit
/// `i64` stay integers; other numbers become floats.
#[must_use]
pub fn from_json(value: &serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(flag) => Value::Bool(*flag),
        serde_json::Value::String(text) => Value::from(text.as_str()),
        serde_json::Value::Number(number) => number.as_i64().map_or_else(
            || {
                number
                    .as_f64()
                    .map_or_else(|| Value::from(number.to_string()), Value::Float)
            },
            Value::Int,
        ),
        serde_json::Value::Array(items) => {
            Value::from(items.iter().map(from_json).collect::<Vec<_>>())
        }
        serde_json::Value::Object(map) => Value::from(map_from_json(map)),
    }
}

pub(crate) fn map_from_json(map: &serde_json::Map<String, serde_json::Value>) -> Map {
    map.iter()
        .map(|(name, value)| (Arc::from(name.as_str()), from_json(value)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_json() {
        let value =
            serde_json::json!({ "n": 1, "big": u64::MAX, "f": 1.5, "list": [true, null, "s"] });
        let Value::Map(map) = from_json(&value) else {
            panic!()
        };
        assert_eq!(map["n"], Value::Int(1));
        assert!(matches!(map["big"], Value::Float(_)));
        assert_eq!(map["f"], Value::Float(1.5));
        assert_eq!(
            map["list"],
            Value::from(vec![Value::Bool(true), Value::Null, Value::from("s")])
        );
    }
}
