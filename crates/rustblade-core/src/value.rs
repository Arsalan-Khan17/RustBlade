use std::sync::Arc;

use crate::Html;
use crate::component::{AttributeBag, Slot};

/// An insertion-ordered map of names to values.
///
/// RustBlade's own type, so the storage behind it can change without breaking callers.
/// Iteration follows insertion order; inserting an existing key replaces its value in place.
///
/// ```
/// use rustblade_core::{Map, Value};
///
/// let mut map = Map::new();
/// map.insert("b", Value::Int(1));
/// map.insert("a", Value::Int(2));
/// map.insert("b", Value::Int(3)); // replaced in place
/// let keys: Vec<&str> = map.keys().map(|key| &**key).collect();
/// assert_eq!(keys, ["b", "a"]);
/// assert_eq!(map["b"], Value::Int(3));
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map(indexmap::IndexMap<Arc<str>, Value>);

impl Map {
    /// An empty map.
    ///
    /// ```
    /// let map = rustblade_core::Map::new();
    /// assert!(map.is_empty());
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty map with room for `capacity` entries.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let names = ["title", "body", "author"];
    /// let mut map = Map::with_capacity(names.len());
    /// for name in names {
    ///     map.insert(name, Value::Null);
    /// }
    /// assert_eq!(map.len(), 3);
    /// ```
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self(indexmap::IndexMap::with_capacity(capacity))
    }

    /// Makes room for at least `additional` more entries.
    ///
    /// ```
    /// let mut map = rustblade_core::Map::new();
    /// map.reserve(10);
    /// assert!(map.is_empty());
    /// ```
    pub fn reserve(&mut self, additional: usize) {
        self.0.reserve(additional);
    }

    /// The number of entries.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("a", Value::Int(1));
    /// assert_eq!(map.len(), 1);
    /// ```
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the map has no entries.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// assert!(map.is_empty());
    /// map.insert("a", Value::Null);
    /// assert!(!map.is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The value for `key`.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("name", Value::from("Ada"));
    /// assert_eq!(map.get("name"), Some(&Value::from("Ada")));
    /// assert_eq!(map.get("age"), None);
    /// ```
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// The value for `key`, mutably.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("count", Value::Int(1));
    /// if let Some(Value::Int(count)) = map.get_mut("count") {
    ///     *count += 1;
    /// }
    /// assert_eq!(map["count"], Value::Int(2));
    /// ```
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.0.get_mut(key)
    }

    /// Whether `key` is present.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("nickname", Value::Null);
    /// assert!(map.contains_key("nickname")); // present, even though null
    /// assert!(!map.contains_key("age"));
    /// ```
    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    /// Sets `key` to `value`, returning the previous value. A new key goes last; an existing
    /// key keeps its position.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// assert_eq!(map.insert("a", Value::Int(1)), None);
    /// assert_eq!(map.insert("a", Value::Int(2)), Some(Value::Int(1)));
    /// ```
    pub fn insert(&mut self, key: impl Into<Arc<str>>, value: Value) -> Option<Value> {
        self.0.insert(key.into(), value)
    }

    /// Removes `key`, keeping the order of the other entries.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// for (key, n) in [("a", 1), ("b", 2), ("c", 3)] {
    ///     map.insert(key, Value::Int(n));
    /// }
    /// assert_eq!(map.remove("b"), Some(Value::Int(2)));
    /// let keys: Vec<&str> = map.keys().map(|key| &**key).collect();
    /// assert_eq!(keys, ["a", "c"]);
    /// ```
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.0.shift_remove(key)
    }

    /// The entries, in order.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("x", Value::Int(1));
    /// map.insert("y", Value::Int(2));
    /// let pairs: Vec<String> = map.iter().map(|(key, value)| format!("{key}={value:?}")).collect();
    /// assert_eq!(pairs, ["x=Int(1)", "y=Int(2)"]);
    /// ```
    #[must_use]
    pub fn iter(&self) -> MapIter<'_> {
        MapIter(self.0.iter())
    }

    /// The entries, in order, with mutable values.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("a", Value::Int(1));
    /// map.insert("b", Value::Int(2));
    /// for (_, value) in map.iter_mut() {
    ///     *value = Value::Null;
    /// }
    /// assert!(map.values().all(Value::is_null));
    /// ```
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Arc<str>, &mut Value)> {
        self.0.iter_mut()
    }

    /// The keys, in order.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("first", Value::Null);
    /// map.insert("second", Value::Null);
    /// assert_eq!(map.keys().map(|key| key.to_string()).collect::<Vec<_>>(), ["first", "second"]);
    /// ```
    pub fn keys(&self) -> impl Iterator<Item = &Arc<str>> {
        self.0.keys()
    }

    /// The values, in order.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("a", Value::Int(1));
    /// map.insert("b", Value::Int(2));
    /// let total: i64 = map.values().filter_map(|value| match value {
    ///     Value::Int(n) => Some(*n),
    ///     _ => None,
    /// }).sum();
    /// assert_eq!(total, 3);
    /// ```
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.0.values()
    }

    /// The values, in order, mutably.
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// let mut map = Map::new();
    /// map.insert("a", Value::Int(1));
    /// for value in map.values_mut() {
    ///     *value = Value::Bool(true);
    /// }
    /// assert_eq!(map["a"], Value::Bool(true));
    /// ```
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        self.0.values_mut()
    }
}

/// `map["key"]`, as on a `HashMap`.
///
/// # Panics
///
/// Panics if `key` is missing.
impl std::ops::Index<&str> for Map {
    type Output = Value;

    fn index(&self, key: &str) -> &Value {
        self.get(key)
            .unwrap_or_else(|| panic!("the map has no key `{key}`"))
    }
}

impl<K: Into<Arc<str>>> Extend<(K, Value)> for Map {
    fn extend<I: IntoIterator<Item = (K, Value)>>(&mut self, entries: I) {
        self.0
            .extend(entries.into_iter().map(|(key, value)| (key.into(), value)));
    }
}

impl<K: Into<Arc<str>>> FromIterator<(K, Value)> for Map {
    fn from_iter<I: IntoIterator<Item = (K, Value)>>(entries: I) -> Self {
        let mut map = Self::new();
        map.extend(entries);
        map
    }
}

/// The entries of a [`Map`], in order, by value.
///
/// ```
/// use rustblade_core::{Map, Value};
///
/// let mut map = Map::new();
/// map.insert("a", Value::Int(1));
/// let owned: Vec<(std::sync::Arc<str>, Value)> = map.into_iter().collect();
/// assert_eq!(&*owned[0].0, "a");
/// ```
#[derive(Debug)]
pub struct MapIntoIter(indexmap::map::IntoIter<Arc<str>, Value>);

impl Iterator for MapIntoIter {
    type Item = (Arc<str>, Value);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for MapIntoIter {}

/// The entries of a [`Map`], in order, by reference.
///
/// ```
/// use rustblade_core::{Map, Value};
///
/// let mut map = Map::new();
/// map.insert("a", Value::Int(1));
/// for (key, value) in &map {
///     assert_eq!((&**key, value), ("a", &Value::Int(1)));
/// }
/// ```
#[derive(Debug, Clone)]
pub struct MapIter<'a>(indexmap::map::Iter<'a, Arc<str>, Value>);

impl<'a> Iterator for MapIter<'a> {
    type Item = (&'a Arc<str>, &'a Value);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for MapIter<'_> {}

impl IntoIterator for Map {
    type Item = (Arc<str>, Value);
    type IntoIter = MapIntoIter;

    fn into_iter(self) -> Self::IntoIter {
        MapIntoIter(self.0.into_iter())
    }
}

impl<'a> IntoIterator for &'a Map {
    type Item = (&'a Arc<str>, &'a Value);
    type IntoIter = MapIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        MapIter(self.0.iter())
    }
}

/// A value that templates read. Cloning is cheap: strings, lists and maps are shared.
///
/// ```
/// use rustblade_core::Value;
///
/// let list = Value::from(vec![Value::from("Ada"), Value::Int(36), Value::Null]);
/// assert_eq!(list.type_name(), "list");
/// assert_eq!(Value::from("Ada"), Value::Str("Ada".into()));
/// ```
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
    ///
    /// ```
    /// use rustblade_core::{Map, Value};
    ///
    /// assert_eq!(Value::Int(1).type_name(), "int");
    /// assert_eq!(Value::from("x").type_name(), "string");
    /// assert_eq!(Value::from(Map::new()).type_name(), "map");
    /// ```
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Str(_) => "string",
            // A quoted component attribute is a string in Blade.
            Self::Html(html) if html.is_escaped_text() => "string",
            Self::List(_) => "list",
            Self::Map(_) => "map",
            Self::Html(_) => "html",
            Self::Attributes(_) => "attributes",
            Self::Slot(_) => "slot",
        }
    }

    /// The value's text when it is a string: a [`Value::Str`], or
    /// [escaped text](crate::Html::escaped_text), which is a string in Blade.
    ///
    /// ```
    /// use rustblade_core::{Html, Value};
    ///
    /// assert_eq!(Value::from("a").as_text(), Some("a"));
    /// assert_eq!(Value::Html(Html::escaped_text("a &amp; b")).as_text(), Some("a &amp; b"));
    /// assert_eq!(Value::Html(Html::trusted("<b>")).as_text(), None);
    /// ```
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Str(text) => Some(text),
            Self::Html(html) if html.is_escaped_text() => Some(html.as_str()),
            _ => None,
        }
    }

    /// Whether the value is null.
    ///
    /// ```
    /// use rustblade_core::Value;
    ///
    /// assert!(Value::Null.is_null());
    /// assert!(!Value::from("").is_null());
    /// ```
    #[must_use]
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Truthiness, as PHP's: `false`, `null`, `0`, `0.0`, `""`, `"0"`, `[]` and `{}` are falsy;
    /// everything else is truthy, including `NaN`, and trusted HTML, an attribute bag and a
    /// slot, which are objects in Blade (`HtmlString`, `ComponentAttributeBag`,
    /// `ComponentSlot`). A map is a PHP array, so an empty one is falsy.
    ///
    /// ```
    /// use rustblade_core::Value;
    ///
    /// assert!(!Value::Int(0).is_truthy());
    /// assert!(!Value::from("").is_truthy());
    /// assert!(!Value::from("0").is_truthy());
    /// assert!(!Value::from(Vec::new()).is_truthy());
    /// assert!(Value::from("0.0").is_truthy());
    /// ```
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(value) => *value != 0,
            Self::Float(value) => *value != 0.0,
            Self::Str(value) => !value.is_empty() && &**value != "0",
            Self::Html(html) if html.is_escaped_text() => !matches!(html.as_str(), "" | "0"),
            Self::List(items) => !items.is_empty(),
            Self::Map(map) => !map.is_empty(),
            Self::Html(_) | Self::Attributes(_) | Self::Slot(_) => true,
        }
    }

    /// Template equality, as `==` uses it: values of the same type compare structurally, `int`
    /// and `float` compare numerically, trusted HTML equals a string with the same text, and
    /// values of different types are unequal. There is no coercion, so `'1' == 1` is false.
    ///
    /// ```
    /// use rustblade_core::{Html, Value};
    ///
    /// assert!(Value::Int(1).equals(&Value::Float(1.0)));
    /// assert!(Value::Html(Html::trusted("a")).equals(&Value::from("a")));
    /// assert!(!Value::from("1").equals(&Value::Int(1)));
    /// ```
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
            (Self::Html(a), Self::Html(b)) => a.as_str() == b.as_str(),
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
