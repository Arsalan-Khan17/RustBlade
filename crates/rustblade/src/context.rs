//! Rust data to template values: the [`Context`] type, the [`context!`](crate::context!) macro
//! and serde ingestion with [`to_value`].

use std::fmt;
use std::sync::Arc;

use rustblade_core::{Html, Map, Value};
use serde::ser::{self, Serialize};

/// The struct name serde_json uses for numbers when its `arbitrary_precision` feature is on.
/// Laravel Rust turns that feature on, and Cargo unifies features across a build, so numbers
/// can arrive in this form even in applications that never asked for it.
const JSON_NUMBER_TOKEN: &str = "$serde_json::private::Number";

use rustblade_core::HTML_SERDE_NAME as HTML_TOKEN;

/// Data for a template: names mapped to values.
///
/// Build one with [`context!`](crate::context!), or pass any `Serialize` struct or map to the
/// render methods instead.
///
/// ```
/// use rustblade::{Context, RustBlade};
///
/// let mut context = Context::new();
/// context.insert("title", "Users");
/// context.insert("users", &vec!["Ada", "Grace"]);
///
/// let engine = RustBlade::builder().build();
/// let html = engine.render_source("{{ title }}: {{ users.len() }}", &context)?;
/// assert_eq!(html, "Users: 2");
/// # Ok::<(), rustblade::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Context {
    values: Map,
    error: Option<String>,
}

impl Context {
    /// An empty context.
    ///
    /// ```
    /// let context = rustblade::Context::new();
    /// assert!(context.is_empty());
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a value under `name`, replacing any value with that name. A raw identifier's `r#`
    /// prefix is removed. A value that can't be serialized is reported when the template
    /// renders.
    ///
    /// ```
    /// use rustblade::{Context, Value};
    ///
    /// let mut context = Context::new();
    /// context.insert("count", &3);
    /// context.insert("r#type", "admin"); // available to templates as `type`
    /// assert_eq!(context.get("count"), Some(&Value::Int(3)));
    /// assert!(context.get("type").is_some());
    /// ```
    pub fn insert<T: Serialize + ?Sized>(&mut self, name: &str, value: &T) {
        let name = name.strip_prefix("r#").unwrap_or(name);
        match to_value(value) {
            Ok(value) => {
                self.values.insert(Arc::from(name), value);
            }
            Err(error) => {
                self.error.get_or_insert_with(|| {
                    format!("the context value `{name}` can't be serialized: {error}")
                });
            }
        }
    }

    /// The value under `name`.
    ///
    /// ```
    /// use rustblade::{Value, context};
    ///
    /// let context = context! { name => "Ada" };
    /// assert_eq!(context.get("name"), Some(&Value::from("Ada")));
    /// assert_eq!(context.get("age"), None);
    /// ```
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    /// The values as a map, or the first serialization error.
    pub(crate) fn into_map(self) -> Result<Map, String> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.values),
        }
    }

    /// Whether the context has no values.
    ///
    /// ```
    /// use rustblade::context;
    ///
    /// assert!(context! {}.is_empty());
    /// assert!(!context! { page => 1 }.is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

impl Serialize for Context {
    fn serialize<S: ser::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Some(error) = &self.error {
            return Err(ser::Error::custom(error));
        }
        serializer.collect_map(self.values.iter().map(|(name, value)| (&**name, value)))
    }
}

/// Builds a [`Context`] from variables, `name => value` pairs, or `"name" => value` pairs for
/// names that aren't identifiers.
///
/// ```
/// use rustblade::context;
///
/// let users = vec!["Ada", "Grace"];
/// let context = context! { users, title => "Users", "page-title" => "All users" };
/// assert!(context.get("users").is_some());
/// assert!(context.get("page-title").is_some());
/// ```
#[macro_export]
macro_rules! context {
    () => { $crate::Context::new() };
    ($($tokens:tt)+) => {{
        let mut context = $crate::Context::new();
        $crate::__context_insert!(context; $($tokens)+);
        context
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __context_insert {
    ($context:ident;) => {};
    ($context:ident; $name:ident => $value:expr $(, $($rest:tt)*)?) => {
        $context.insert(::std::stringify!($name), &$value);
        $crate::__context_insert!($context; $($($rest)*)?);
    };
    ($context:ident; $name:literal => $value:expr $(, $($rest:tt)*)?) => {
        $context.insert($name, &$value);
        $crate::__context_insert!($context; $($($rest)*)?);
    };
    ($context:ident; $name:ident $(, $($rest:tt)*)?) => {
        $context.insert(::std::stringify!($name), &$name);
        $crate::__context_insert!($context; $($($rest)*)?);
    };
}

/// Why a value couldn't become a template value.
///
/// ```
/// use std::collections::HashMap;
///
/// // Map keys must be strings, chars or integers.
/// let by_pair = HashMap::from([((1, 2), "a")]);
/// let error = rustblade::to_value(&by_pair).unwrap_err();
/// println!("{error}");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializeError(String);

impl fmt::Display for SerializeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SerializeError {}

impl ser::Error for SerializeError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// Converts any `Serialize` value into a template [`Value`].
///
/// * Integers that fit in `i64` become `Int`. Larger `u64`/`i128`/`u128` values become `Float`,
///   which may lose precision.
/// * Structs and maps become `Map`s in field order. Map keys must be strings, chars or integers.
/// * `Option::None` and `()` become `Null`; unit enum variants become their name as a string.
/// * [`Html`] stays trusted.
///
/// # Errors
///
/// Fails when the value's `Serialize` implementation fails, or a map key isn't a string, char
/// or integer.
///
/// ```
/// use rustblade::{Value, to_value};
///
/// #[derive(serde::Serialize)]
/// struct User {
///     name: String,
///     admin: bool,
///     nickname: Option<String>,
/// }
///
/// let user = to_value(&User { name: "Ada".into(), admin: true, nickname: None })?;
/// let Value::Map(fields) = &user else { unreachable!() };
/// assert_eq!(fields.get("name"), Some(&Value::from("Ada")));
/// assert_eq!(fields.get("nickname"), Some(&Value::Null));
/// # Ok::<(), rustblade::SerializeError>(())
/// ```
pub fn to_value<T: Serialize + ?Sized>(value: &T) -> Result<Value, SerializeError> {
    value.serialize(ValueSerializer)
}

struct ValueSerializer;

fn int_or_float(value: i128) -> Value {
    i64::try_from(value).map_or_else(|_| Value::Float(value as f64), Value::Int)
}

impl ser::Serializer for ValueSerializer {
    type Ok = Value;
    type Error = SerializeError;
    type SerializeSeq = SeqSerializer;
    type SerializeTuple = SeqSerializer;
    type SerializeTupleStruct = SeqSerializer;
    type SerializeTupleVariant = VariantSerializer<SeqSerializer>;
    type SerializeMap = MapSerializer;
    type SerializeStruct = StructSerializer;
    type SerializeStructVariant = VariantSerializer<StructSerializer>;

    fn serialize_bool(self, value: bool) -> Result<Value, SerializeError> {
        Ok(Value::Bool(value))
    }
    fn serialize_i8(self, value: i8) -> Result<Value, SerializeError> {
        Ok(Value::Int(value.into()))
    }
    fn serialize_i16(self, value: i16) -> Result<Value, SerializeError> {
        Ok(Value::Int(value.into()))
    }
    fn serialize_i32(self, value: i32) -> Result<Value, SerializeError> {
        Ok(Value::Int(value.into()))
    }
    fn serialize_i64(self, value: i64) -> Result<Value, SerializeError> {
        Ok(Value::Int(value))
    }
    fn serialize_i128(self, value: i128) -> Result<Value, SerializeError> {
        Ok(int_or_float(value))
    }
    fn serialize_u8(self, value: u8) -> Result<Value, SerializeError> {
        Ok(Value::Int(value.into()))
    }
    fn serialize_u16(self, value: u16) -> Result<Value, SerializeError> {
        Ok(Value::Int(value.into()))
    }
    fn serialize_u32(self, value: u32) -> Result<Value, SerializeError> {
        Ok(Value::Int(value.into()))
    }
    fn serialize_u64(self, value: u64) -> Result<Value, SerializeError> {
        Ok(int_or_float(value.into()))
    }
    fn serialize_u128(self, value: u128) -> Result<Value, SerializeError> {
        Ok(i128::try_from(value).map_or(Value::Float(value as f64), int_or_float))
    }
    fn serialize_f32(self, value: f32) -> Result<Value, SerializeError> {
        Ok(Value::Float(value.into()))
    }
    fn serialize_f64(self, value: f64) -> Result<Value, SerializeError> {
        Ok(Value::Float(value))
    }
    fn serialize_char(self, value: char) -> Result<Value, SerializeError> {
        Ok(Value::Str(Arc::from(value.to_string())))
    }
    fn serialize_str(self, value: &str) -> Result<Value, SerializeError> {
        Ok(Value::Str(Arc::from(value)))
    }
    fn serialize_bytes(self, value: &[u8]) -> Result<Value, SerializeError> {
        Ok(Value::from(
            value
                .iter()
                .map(|&byte| Value::from(byte))
                .collect::<Vec<_>>(),
        ))
    }
    fn serialize_none(self) -> Result<Value, SerializeError> {
        Ok(Value::Null)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Value, SerializeError> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<Value, SerializeError> {
        Ok(Value::Null)
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<Value, SerializeError> {
        Ok(Value::Null)
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<Value, SerializeError> {
        Ok(Value::from(variant))
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<Value, SerializeError> {
        let inner = value.serialize(self)?;
        if name == HTML_TOKEN {
            if let Value::Str(markup) = inner {
                return Ok(Value::Html(Html::trusted(&*markup)));
            }
        }
        Ok(inner)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Value, SerializeError> {
        let mut map = Map::new();
        map.insert(Arc::from(variant), value.serialize(ValueSerializer)?);
        Ok(Value::from(map))
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<SeqSerializer, SerializeError> {
        Ok(SeqSerializer(Vec::with_capacity(len.unwrap_or(0))))
    }
    fn serialize_tuple(self, len: usize) -> Result<SeqSerializer, SerializeError> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<SeqSerializer, SerializeError> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, SerializeError> {
        Ok(VariantSerializer {
            variant,
            inner: SeqSerializer(Vec::with_capacity(len)),
        })
    }
    fn serialize_map(self, len: Option<usize>) -> Result<MapSerializer, SerializeError> {
        Ok(MapSerializer {
            map: Map::with_capacity(len.unwrap_or(0)),
            key: None,
        })
    }
    fn serialize_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<StructSerializer, SerializeError> {
        Ok(StructSerializer {
            map: Map::with_capacity(len),
            json_number: name == JSON_NUMBER_TOKEN,
        })
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, SerializeError> {
        Ok(VariantSerializer {
            variant,
            inner: StructSerializer {
                map: Map::with_capacity(len),
                json_number: false,
            },
        })
    }
}

struct SeqSerializer(Vec<Value>);

impl SeqSerializer {
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerializeError> {
        self.0.push(value.serialize(ValueSerializer)?);
        Ok(())
    }
}

impl ser::SerializeSeq for SeqSerializer {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_element<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), SerializeError> {
        self.push(value)
    }
    fn end(self) -> Result<Value, SerializeError> {
        Ok(Value::from(self.0))
    }
}

impl ser::SerializeTuple for SeqSerializer {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_element<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), SerializeError> {
        self.push(value)
    }
    fn end(self) -> Result<Value, SerializeError> {
        Ok(Value::from(self.0))
    }
}

impl ser::SerializeTupleStruct for SeqSerializer {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerializeError> {
        self.push(value)
    }
    fn end(self) -> Result<Value, SerializeError> {
        Ok(Value::from(self.0))
    }
}

struct MapSerializer {
    map: Map,
    key: Option<Arc<str>>,
}

fn map_key(key: Value) -> Result<Arc<str>, SerializeError> {
    match key {
        Value::Str(key) => Ok(key),
        Value::Int(key) => Ok(Arc::from(key.to_string())),
        other => Err(SerializeError(format!(
            "map keys must be strings or integers, not {}",
            other.type_name()
        ))),
    }
}

impl ser::SerializeMap for MapSerializer {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), SerializeError> {
        self.key = Some(map_key(key.serialize(ValueSerializer)?)?);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerializeError> {
        let key = self
            .key
            .take()
            .ok_or_else(|| SerializeError("a map value was serialized before its key".into()))?;
        self.map.insert(key, value.serialize(ValueSerializer)?);
        Ok(())
    }
    fn end(self) -> Result<Value, SerializeError> {
        Ok(Value::from(self.map))
    }
}

struct StructSerializer {
    map: Map,
    json_number: bool,
}

impl ser::SerializeStruct for StructSerializer {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerializeError> {
        self.map
            .insert(Arc::from(key), value.serialize(ValueSerializer)?);
        Ok(())
    }
    fn end(self) -> Result<Value, SerializeError> {
        if self.json_number {
            if let Some(Value::Str(digits)) = self.map.get(JSON_NUMBER_TOKEN) {
                return Ok(parse_json_number(digits));
            }
        }
        Ok(Value::from(self.map))
    }
}

/// Parses a serde_json `arbitrary_precision` number. Integers that fit in `i64` stay exact;
/// anything else becomes a float; text that isn't a number stays a string.
fn parse_json_number(digits: &str) -> Value {
    if let Ok(value) = digits.parse::<i64>() {
        return Value::Int(value);
    }
    digits
        .parse::<f64>()
        .map_or_else(|_| Value::from(digits), Value::Float)
}

struct VariantSerializer<S> {
    variant: &'static str,
    inner: S,
}

impl<S> VariantSerializer<S> {
    fn wrap(variant: &'static str, value: Value) -> Value {
        let mut map = Map::new();
        map.insert(Arc::from(variant), value);
        Value::from(map)
    }
}

impl ser::SerializeTupleVariant for VariantSerializer<SeqSerializer> {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerializeError> {
        self.inner.push(value)
    }
    fn end(self) -> Result<Value, SerializeError> {
        Ok(Self::wrap(self.variant, Value::from(self.inner.0)))
    }
}

impl ser::SerializeStructVariant for VariantSerializer<StructSerializer> {
    type Ok = Value;
    type Error = SerializeError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerializeError> {
        ser::SerializeStruct::serialize_field(&mut self.inner, key, value)
    }
    fn end(self) -> Result<Value, SerializeError> {
        Ok(Self::wrap(self.variant, Value::from(self.inner.map)))
    }
}
