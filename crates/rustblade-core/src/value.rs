use std::sync::Arc;

use crate::Html;
use crate::component::{AttributeBag, Slot};

/// An insertion-ordered map of names to values.
pub type Map = indexmap::IndexMap<Arc<str>, Value>;

/// A value that templates read. Cloning is cheap: strings, lists and maps are shared.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// The absence of a value. Prints as nothing.
    #[default]
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A signed 64-bit integer.
    Int(i64),
    /// A 64-bit float.
    Float(f64),
    /// Text, escaped when printed with `{{ }}`.
    Str(Arc<str>),
    /// A list of values.
    List(Arc<Vec<Value>>),
    /// A map of names to values, in insertion order.
    Map(Arc<Map>),
    /// Trusted markup, printed as is.
    Html(Html),
    /// A component's attribute bag, `attributes`. Prints as HTML attributes, each value
    /// escaped.
    Attributes(Arc<AttributeBag>),
    /// A component slot, such as `slot` or a named slot. Prints as its (trusted) markup.
    Slot(Arc<Slot>),
}

impl Value {
    /// The name of the value's type, for messages: `null`, `bool`, `int`, `float`, `string`,
    /// `list`, `map`, `html`, `attributes` or `slot`.
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Str(_) => "string",
            Self::List(_) => "list",
            Self::Map(_) => "map",
            Self::Html(_) => "html",
            Self::Attributes(_) => "attributes",
            Self::Slot(_) => "slot",
        }
    }

    /// Whether the value is null.
    #[must_use]
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Truthiness (decision D-5): `false`, `null`, `0`, `0.0`, `NaN`, `""`, `[]`, `{}`, empty
    /// HTML, an empty attribute bag and an empty slot are falsy. Everything else is truthy, **including the string `"0"`**.
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(value) => *value != 0,
            Self::Float(value) => *value != 0.0 && !value.is_nan(),
            Self::Str(value) => !value.is_empty(),
            Self::List(items) => !items.is_empty(),
            Self::Map(map) => !map.is_empty(),
            Self::Html(html) => !html.is_empty(),
            Self::Attributes(bag) => !bag.is_empty(),
            Self::Slot(slot) => !slot.is_empty(),
        }
    }

    /// Template equality, as `==` uses it: values of the same type compare structurally, `int`
    /// and `float` compare numerically, trusted HTML equals a string with the same text, and
    /// values of different types are unequal. There is no coercion, so `'1' == 1` is false.
    #[must_use]
    pub fn equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            // Documented: ints compare with floats numerically, through `f64`.
            (Self::Int(a), Self::Float(b)) | (Self::Float(b), Self::Int(a)) => *a as f64 == *b,
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::Str(text), Self::Html(html)) | (Self::Html(html), Self::Str(text)) => {
                **text == *html.as_str()
            }
            (Self::Html(a), Self::Html(b)) => a == b,
            (Self::Slot(slot), Self::Str(text)) | (Self::Str(text), Self::Slot(slot)) => {
                slot.html().as_str() == &**text
            }
            (Self::Slot(slot), Self::Html(html)) | (Self::Html(html), Self::Slot(slot)) => {
                slot.html() == html
            }
            (Self::Slot(a), Self::Slot(b)) => a.html() == b.html(),
            (Self::Attributes(a), Self::Attributes(b)) => a == b,
            (Self::List(a), Self::List(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.equals(y))
            }
            (Self::Map(a), Self::Map(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(key, x)| b.get(key).is_some_and(|y| x.equals(y)))
            }
            _ => false,
        }
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

macro_rules! from_int {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Value {
            fn from(value: $ty) -> Self {
                Self::Int(i64::from(value))
            }
        }
    )*};
}
from_int!(i8, i16, i32, i64, u8, u16, u32);

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Str(Arc::from(value))
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Str(Arc::from(value))
    }
}

impl From<Html> for Value {
    fn from(value: Html) -> Self {
        Self::Html(value)
    }
}

impl From<Vec<Value>> for Value {
    fn from(value: Vec<Value>) -> Self {
        Self::List(Arc::new(value))
    }
}

impl From<Map> for Value {
    fn from(value: Map) -> Self {
        Self::Map(Arc::new(value))
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}
