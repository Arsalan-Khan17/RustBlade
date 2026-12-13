//! Laravel's `route()` helper (decision R-7): named routes and the URLs Laravel builds for them.
//!
//! The URL generation is a port of `Illuminate\Routing\RouteUrlGenerator` (laravel/framework
//! 13.45), function by function, so `route('articles.show', ['article' => 1, 'page' => 2])`
//! gives the URL Laravel gives. `tests/routes.rs` checks it against Laravel's own output.
//!
//! PHP arrays are RustBlade lists and maps: a list is positional parameters, a map is named
//! parameters (the rest go to the query string), and a scalar is one positional parameter, as
//! Laravel's `Arr::wrap` makes it. A map *inside* the parameters stands for a model: it fills a
//! placeholder with its `id` (Laravel's default route key), or with the field a placeholder such
//! as `{article:slug}` names. A map passed directly is a PHP array, so pass a model in a list:
//! `route('articles.show', [article])`. `rustblade migrate` writes that for `route('…', $model)`.
//!
//! Not supported: domain routes, `URL::defaults`, custom route keys (`getRouteKeyName`) other
//! than through `{name:field}`, and Laravel's signed URLs.

use std::collections::HashMap;
use std::sync::Arc;

use rustblade_core::{Map, Value};

/// Named routes for the `route()` helper, with Laravel's URI syntax: `{name}`, `{name?}` and
/// `{name:field}`.
///
/// ```
/// use rustblade::{RustBlade, Routes, context};
///
/// let routes = Routes::new()
///     .root("https://example.com")
///     .add("articles.show", "/articles/{article:slug}");
/// let engine = RustBlade::builder().routes(routes).build();
/// let html = engine.render_source(
///     "{{ route('articles.show', [article], false) }}",
///     &context! { article => context! { id => 7, slug => "hello-world" } },
/// )?;
/// assert_eq!(html, "/articles/hello-world");
/// # Ok::<(), rustblade::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Routes {
    root: String,
    routes: HashMap<String, Route>,
}

#[derive(Clone, Debug)]
struct Route {
    /// The URI as Laravel stores it: without its leading `/`, binding fields removed.
    uri: String,
    /// `{article:slug}` → (`article`, `slug`), in order.
    binding_fields: Vec<(String, String)>,
}

impl Default for Routes {
    fn default() -> Self {
        Self::new()
    }
}

impl Routes {
    /// No routes, and Laravel's default `APP_URL`, `http://localhost`, as the root of absolute
    /// URLs.
    ///
    /// ```
    /// use rustblade::Routes;
    ///
    /// let routes = Routes::new();
    /// assert_eq!(routes.root_url(), "http://localhost");
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self {
            root: "http://localhost".to_owned(),
            routes: HashMap::new(),
        }
    }

    /// The root of absolute URLs, such as `https://example.com`: Laravel's request root. The
    /// Laravel Rust adapter sets it from each request.
    ///
    /// ```
    /// use rustblade::Routes;
    ///
    /// let routes = Routes::new().root("https://example.com");
    /// assert_eq!(routes.root_url(), "https://example.com");
    /// ```
    #[must_use]
    pub fn root(mut self, root: impl Into<String>) -> Self {
        self.root = root.into();
        self
    }

    /// The root of absolute URLs.
    ///
    /// ```
    /// use rustblade::Routes;
    ///
    /// assert_eq!(Routes::new().root("https://shop.test").root_url(), "https://shop.test");
    /// ```
    #[must_use]
    pub fn root_url(&self) -> &str {
        &self.root
    }

    /// Adds the route `name` with `uri`, as `Route::get(uri)->name(name)` does. A later route
    /// with the same name replaces it, as in Laravel.
    ///
    /// ```
    /// use rustblade::{Routes, Value};
    ///
    /// let routes = Routes::new()
    ///     .add("home", "/")
    ///     .add("users.show", "/users/{user}")
    ///     .add("search", "/search/{term?}");
    /// assert_eq!(routes.url("search", &Value::Null, false)?, "/search");
    /// # Ok::<(), String>(())
    /// ```
    #[must_use]
    pub fn add(mut self, name: impl Into<String>, uri: &str) -> Self {
        self.routes.insert(name.into(), Route::parse(uri));
        self
    }

    /// Whether a route is named `name`.
    ///
    /// ```
    /// use rustblade::Routes;
    ///
    /// let routes = Routes::new().add("home", "/");
    /// assert!(routes.has("home"));
    /// assert!(!routes.has("admin"));
    /// ```
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.routes.contains_key(name)
    }

    /// Laravel's `route(name, parameters, absolute)`.
    ///
    /// ```
    /// use rustblade::{Routes, to_value};
    ///
    /// let routes = Routes::new()
    ///     .root("https://example.com")
    ///     .add("articles.show", "/articles/{article}");
    ///
    /// let one = to_value(&[7]).unwrap();
    /// assert_eq!(routes.url("articles.show", &one, true)?, "https://example.com/articles/7");
    ///
    /// // Extra parameters become the query string, as in Laravel.
    /// let named = to_value(&serde_json::json!({ "article": 7, "page": 2 })).unwrap();
    /// assert_eq!(routes.url("articles.show", &named, false)?, "/articles/7?page=2");
    ///
    /// assert!(routes.url("articles.show", &to_value(&()).unwrap(), true).is_err());
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Laravel's messages: `Route [name] not defined.`, or `Missing required parameter for …`.
    pub fn url(&self, name: &str, parameters: &Value, absolute: bool) -> Result<String, String> {
        self.url_from(&self.root, name, parameters, absolute)
    }

    /// [`Routes::url`] with another root, such as the current request's.
    ///
    /// ```
    /// use rustblade::{Routes, to_value};
    ///
    /// let routes = Routes::new().add("home", "/");
    /// let url = routes.url_from("https://tenant-a.example.com", "home", &to_value(&()).unwrap(), true)?;
    /// assert_eq!(url, "https://tenant-a.example.com");
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Routes::url`].
    pub fn url_from(
        &self,
        root: &str,
        name: &str,
        parameters: &Value,
        absolute: bool,
    ) -> Result<String, String> {
        let route = self
            .routes
            .get(name)
            .ok_or_else(|| format!("Route [{name}] not defined."))?;
        route.to(root, name, parameters, absolute)
    }

    /// The `route()` helper, with Laravel's arguments `(name, parameters = [], absolute =
    /// true)` and `root` as the root of absolute URLs. For an adapter that registers the helper
    /// itself, with each request's root.
    ///
    /// ```
    /// use rustblade::{Routes, Value};
    ///
    /// let routes = Routes::new().add("users.show", "/users/{user}");
    /// let url = routes.call(
    ///     "https://example.com",
    ///     &[Value::from("users.show"), Value::Int(5)],
    /// )?;
    /// assert_eq!(url, Value::from("https://example.com/users/5"));
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Routes::url`], or for arguments of the wrong type.
    pub fn call(&self, root: &str, args: &[Value]) -> Result<Value, String> {
        let name = match args.first() {
            Some(Value::Str(name)) => name,
            Some(other) => {
                return Err(format!(
                    "`route` expects a route name, not {}",
                    other.type_name()
                ));
            }
            None => return Err("`route` needs a route name".to_owned()),
        };
        if args.len() > 3 {
            return Err(format!(
                "`route` takes 1 to 3 arguments, not {}",
                args.len()
            ));
        }
        let parameters = args.get(1).unwrap_or(&Value::Null);
        let absolute = match args.get(2) {
            None => true,
            Some(Value::Bool(absolute)) => *absolute,
            Some(other) => {
                return Err(format!(
                    "`route`'s third argument (absolute) must be true or false, not {}",
                    other.type_name()
                ));
            }
        };
        self.url_from(root, name, parameters, absolute)
            .map(Value::from)
    }
}

// --- PHP arrays -------------------------------------------------------------------------------

/// A PHP array key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Int(i64),
    Str(String),
}

impl Key {
    /// PHP turns a decimal integer string key, such as `"0"`, into an integer key.
    fn from_str(key: &str) -> Self {
        match key.parse::<i64>() {
            Ok(int) if int.to_string() == key => Self::Int(int),
            _ => Self::Str(key.to_owned()),
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Int(int) => int.to_string(),
            Self::Str(text) => text.clone(),
        }
    }
}

/// A PHP array: ordered keys and values.
#[derive(Clone, Debug, Default)]
struct Array(Vec<(Key, Value)>);

impl Array {
    /// `Arr::wrap`.
    fn wrap(value: &Value) -> Self {
        match value {
            Value::Null => Self::default(),
            Value::List(items) => Self(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| (Key::Int(i as i64), item.clone()))
                    .collect(),
            ),
            Value::Map(map) => Self::from_map(map),
            other => Self(vec![(Key::Int(0), other.clone())]),
        }
    }

    fn from_map(map: &Map) -> Self {
        Self::from_pairs(
            map.iter()
                .map(|(key, value)| (Key::from_str(key), value.clone())),
        )
    }

    /// `$array[$key] = $value` for each pair, in order: a repeated key replaces in place.
    /// Keys are indexed, so building from many parameters (a request's whole query, say)
    /// takes linear time, not quadratic.
    fn from_pairs(pairs: impl IntoIterator<Item = (Key, Value)>) -> Self {
        let mut index: std::collections::HashMap<Key, usize> = std::collections::HashMap::new();
        let mut entries: Vec<(Key, Value)> = Vec::new();
        for (key, value) in pairs {
            match index.get(&key) {
                Some(&i) => entries[i].1 = value,
                None => {
                    index.insert(key.clone(), entries.len());
                    entries.push((key, value));
                }
            }
        }
        Self(entries)
    }

    fn len(&self) -> usize {
        self.0.len()
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn position(&self, key: &Key) -> Option<usize> {
        self.0.iter().position(|(k, _)| k == key)
    }

    fn get(&self, key: &Key) -> Option<&Value> {
        self.position(key).map(|i| &self.0[i].1)
    }

    /// `isset($array[$key])`: present and not null.
    fn isset(&self, key: &Key) -> bool {
        self.get(key)
            .is_some_and(|value| !matches!(value, Value::Null))
    }

    /// `$array[$key] = $value`: replaces in place, or appends.
    fn set(&mut self, key: Key, value: Value) {
        match self.position(&key) {
            Some(i) => self.0[i].1 = value,
            None => self.0.push((key, value)),
        }
    }

    /// `Arr::pull` / `unset`: removes and returns the value.
    fn pull(&mut self, key: &Key) -> Option<Value> {
        self.position(key).map(|i| self.0.remove(i).1)
    }

    /// `array_pop`.
    fn pop(&mut self) -> Option<Value> {
        self.0.pop().map(|(_, value)| value)
    }

    /// `array_shift`: removes the first value and renumbers integer keys.
    fn shift(&mut self) -> Option<Value> {
        if self.0.is_empty() {
            return None;
        }
        let (_, value) = self.0.remove(0);
        self.renumber();
        Some(value)
    }

    /// `array_merge($array)`: integer keys renumbered from 0, string keys kept.
    fn renumber(&mut self) {
        let mut next = 0;
        for (key, _) in &mut self.0 {
            if let Key::Int(int) = key {
                *int = next;
                next += 1;
            }
        }
    }

    /// `array_merge($a, $b, …)`: string keys overwrite in place, integer keys are appended
    /// and renumbered.
    fn merge(arrays: Vec<Self>) -> Self {
        let mut merged = Self::default();
        let mut strings: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        let mut next = 0;
        for array in arrays {
            for (key, value) in array.0 {
                match key {
                    Key::Int(_) => {
                        merged.0.push((Key::Int(next), value));
                        next += 1;
                    }
                    Key::Str(name) => match strings.get(&name) {
                        Some(&i) => merged.0[i].1 = value,
                        None => {
                            strings.insert(name.clone(), merged.0.len());
                            merged.0.push((Key::Str(name), value));
                        }
                    },
                }
            }
        }
        merged
    }
}

/// `$value === ''`.
fn is_empty_string(value: &Value) -> bool {
    matches!(value, Value::Str(text) if text.is_empty())
}

/// PHP's `(string) $value`.
fn php_string(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::Int(int) => int.to_string(),
        Value::Float(float) => php_float(*float),
        Value::Str(text) => text.to_string(),
        Value::Html(html) => html.as_str().to_owned(),
        // PHP prints "Array" (with a warning) for an array, and fails for most objects.
        _ => "Array".to_owned(),
    }
}

/// PHP 8's float to string (`serialize_precision = -1`): the shortest round-trip digits,
/// with an exponent from 1.0E+15 up or below 1.0E-4.
fn php_float(float: f64) -> String {
    if float.is_nan() {
        return "NAN".to_owned();
    }
    if float.is_infinite() {
        return if float > 0.0 { "INF" } else { "-INF" }.to_owned();
    }
    if float == 0.0 {
        return if float.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    let magnitude = float.abs();
    if (1e-4..1e15).contains(&magnitude) {
        return format!("{float}");
    }
    // Rust: `1.5e15`, `1e-5`; PHP: `1.5E+15`, `1.0E-5`.
    let text = format!("{float:e}");
    let (mantissa, exponent) = text.split_once('e').expect("`{:e}` has an exponent");
    let mantissa = if mantissa.contains('.') {
        mantissa.to_owned()
    } else {
        format!("{mantissa}.0")
    };
    let exponent = exponent
        .strip_prefix('-')
        .map_or_else(|| format!("+{exponent}"), |e| format!("-{e}"));
    format!("{mantissa}E{exponent}")
}

/// PHP's `rawurlencode`: everything but `A-Z a-z 0-9 - _ . ~` as `%XX`.
fn rawurlencode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `RouteUrlGenerator::$dontEncode`, applied with `strtr`.
fn dont_encode(text: &str) -> String {
    const TABLE: [(&str, char); 14] = [
        ("%2F", '/'),
        ("%40", '@'),
        ("%3A", ':'),
        ("%3B", ';'),
        ("%2C", ','),
        ("%3D", '='),
        ("%2B", '+'),
        ("%21", '!'),
        ("%2A", '*'),
        ("%7C", '|'),
        ("%3F", '?'),
        ("%26", '&'),
        ("%23", '#'),
        ("%25", '%'),
    ];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some((code, c)) = TABLE.iter().find(|(code, _)| rest.starts_with(code)) {
            out.push(*c);
            rest = &rest[code.len()..];
        } else {
            let c = rest.chars().next().expect("not empty");
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// `http_build_query($array, '', '&', PHP_QUERY_RFC3986)`.
fn http_build_query(array: &Array) -> String {
    fn build(out: &mut Vec<String>, prefix: Option<&str>, entries: &[(Key, Value)]) {
        for (key, value) in entries {
            let name = match prefix {
                None => rawurlencode(&key.text()),
                Some(prefix) => format!("{prefix}%5B{}%5D", rawurlencode(&key.text())),
            };
            match value {
                Value::Null => {}
                Value::List(_) | Value::Map(_) => build(out, Some(&name), &Array::wrap(value).0),
                Value::Bool(flag) => out.push(format!("{name}={}", u8::from(*flag))),
                other => out.push(format!("{name}={}", rawurlencode(&php_string(other)))),
            }
        }
    }
    let mut out = Vec::new();
    build(&mut out, None, &array.0);
    out.join("&")
}

// --- Scanning the URI, as Laravel's regular expressions do -----------------------------------

/// The matches of `/\{(.*?)\}/`: each `{` to the next `}`. Returns (start, end) byte ranges,
/// with `end` after the `}`.
fn braces(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|i| from + i) {
        let Some(close) = text[open + 1..].find('}').map(|i| open + 1 + i) else {
            break;
        };
        found.push((open, close + 1));
        from = close + 1;
    }
    found
}

/// `preg_replace('/\{.*?\?\}/', '', $text)`: from each `{`, through the first `?}` after it.
fn remove_optional(text: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|i| from + i) {
        let Some(end) = text[open + 1..].find("?}").map(|i| open + 1 + i + 2) else {
            break;
        };
        out.push_str(&text[from..open]);
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// `RouteUrlGenerator::encodeParameter`, then PHP's conversion to a string.
fn encode_parameter(value: Option<Value>) -> String {
    match value {
        Some(Value::Str(text)) => text
            .replace('%', "%25")
            .replace('?', "%3F")
            .replace('#', "%23"),
        Some(other) => php_string(&other),
        None => String::new(),
    }
}

impl Route {
    /// `RouteUri::parse`, after Laravel's trimming of the URI.
    fn parse(uri: &str) -> Self {
        let trimmed = uri.trim_matches('/');
        let original = if trimmed.is_empty() { "/" } else { trimmed };
        let mut uri = original.to_owned();
        let mut binding_fields = Vec::new();
        // The matches of `/\{([\w\:]+?)\??\}/` in the original URI, each replaced in the
        // URI as it is by then (`str_replace`).
        for (start, end) in braces(original) {
            let matched = original[start..end].to_owned();
            let inner = matched[1..matched.len() - 1].trim_end_matches('?');
            let valid = !inner.is_empty()
                && inner
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b':');
            if !valid || !inner.contains(':') {
                continue;
            }
            let mut segments = inner.split(':');
            let name = segments.next().unwrap_or_default().to_owned();
            let field = segments.next().unwrap_or_default().to_owned();
            let replacement = if matched.contains('?') {
                format!("{{{name}?}}")
            } else {
                format!("{{{name}}}")
            };
            uri = uri.replace(&matched, &replacement);
            binding_fields.retain(|(n, _): &(String, String)| *n != name);
            binding_fields.push((name, field));
        }
        Self {
            uri,
            binding_fields,
        }
    }

    /// `Route::parameterNames`: `/\{(.*?)\}/`, `?` trimmed.
    fn parameter_names(&self) -> Vec<String> {
        braces(&self.uri)
            .into_iter()
            .map(|(start, end)| self.uri[start + 1..end - 1].trim_matches('?').to_owned())
            .collect()
    }

    /// `Route::bindingFieldFor`.
    fn binding_field_for(&self, key: &Key) -> Option<&str> {
        match key {
            Key::Str(name) => self
                .binding_fields
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, field)| field.as_str()),
            Key::Int(index) => usize::try_from(*index)
                .ok()
                .and_then(|i| self.binding_fields.get(i))
                .map(|(_, field)| field.as_str()),
        }
    }

    /// `RouteUrlGenerator::formatParameters` (with no `URL::defaults`).
    fn format_parameters(&self, parameters: &Value) -> Array {
        let mut parameters = Array::wrap(parameters);
        let mut named = Array::default();
        let mut required: Vec<String> = Vec::new();

        for name in self.parameter_names() {
            let key = Key::from_str(&name);
            if parameters.isset(&key) {
                let value = parameters.pull(&key).expect("isset");
                named.set(key, value);
                continue;
            }
            // Laravel skips optional parameters here with
            // `isset($optionalParameters[$name])`, but that array's values are all null, so
            // `isset` is false and optional parameters count as required, as here.
            required.push(name.clone());
            named.set(key, Value::from(""));
        }

        // Named parameters that aren't route parameters go to the query string.
        let mut positional = Array::default();
        let mut query = Vec::new();
        for (key, value) in std::mem::take(&mut parameters.0) {
            match key {
                Key::Str(_) => query.push((key, value)),
                Key::Int(_) => positional.0.push((key, value)),
            }
        }
        let named_query = Array::from_pairs(query);
        let mut parameters = positional;

        // Positional parameters fill the required parameters without a value, in order.
        if parameters.len() == required.len() {
            for name in required.iter().rev() {
                let Some(value) = parameters.pop() else {
                    break;
                };
                named.set(Key::from_str(name), value);
            }
        }

        let mut offset: i64 = 0;
        let empty = named.0.iter().filter(|(_, v)| is_empty_string(v)).count() as i64;
        if !required.is_empty() && parameters.len() as i64 != empty {
            let first = Key::from_str(&required[0]);
            offset = named.position(&first).expect("a route parameter") as i64;
            let remaining = empty - offset - parameters.len() as i64;
            if remaining < 0 {
                offset += remaining;
            }
            offset = offset.max(0);
        } else if required.is_empty() && !parameters.is_empty() {
            let mut remaining = parameters.len();
            for i in (0..named.len()).rev() {
                if is_empty_string(&named.0[i].1) {
                    offset = i as i64;
                    remaining -= 1;
                    if remaining == 0 {
                        break;
                    }
                }
            }
        }

        let offset = usize::try_from(offset).unwrap_or(0);
        for (_, value) in named.0.iter_mut().skip(offset) {
            if !is_empty_string(value) {
                continue;
            }
            if let Some(next) = parameters.shift() {
                *value = next;
            }
        }

        let mut merged = Array::merge(vec![named, named_query, parameters]);

        // A model: the field `{name:field}` names, else its route key (`id`).
        for (key, value) in &mut merged.0 {
            if let Value::Map(map) = value {
                let field = self.binding_field_for(key).unwrap_or("id");
                *value = map.get(field).cloned().unwrap_or(Value::Null);
            }
        }
        merged
    }

    /// `RouteUrlGenerator::replaceRouteParameters`.
    fn replace_route_parameters(path: &str, parameters: &mut Array) -> String {
        let path = Self::replace_named_parameters(path, parameters);
        let mut out = String::new();
        let mut from = 0;
        for (start, end) in braces(&path) {
            out.push_str(&path[from..start]);
            let matched = &path[start..end];
            parameters.renumber();
            if !parameters.isset(&Key::Int(0)) && !matched.ends_with("?}") {
                out.push_str(matched);
            } else {
                out.push_str(&encode_parameter(parameters.pull(&Key::Int(0))));
            }
            from = end;
        }
        out.push_str(&path[from..]);
        remove_optional(&out).trim_matches('/').to_owned()
    }

    /// `RouteUrlGenerator::replaceNamedParameters`: `/\{(.*?)(\?)?\}/`.
    fn replace_named_parameters(path: &str, parameters: &mut Array) -> String {
        let mut out = String::new();
        let mut from = 0;
        for (start, end) in braces(path) {
            out.push_str(&path[from..start]);
            let matched = &path[start..end];
            let inner = &matched[1..matched.len() - 1];
            let name = inner.strip_suffix('?').unwrap_or(inner);
            let key = Key::from_str(name);
            if parameters.isset(&key) && !is_empty_string(parameters.get(&key).expect("isset")) {
                out.push_str(&encode_parameter(parameters.pull(&key)));
            } else {
                if parameters.isset(&key) {
                    parameters.pull(&key);
                }
                out.push_str(matched);
            }
            from = end;
        }
        out.push_str(&path[from..]);
        out
    }

    /// `RouteUrlGenerator::getRouteQueryString`.
    fn query_string(parameters: &Array) -> String {
        if parameters.is_empty() {
            return String::new();
        }
        let keyed = Array(
            parameters
                .0
                .iter()
                .filter(|(key, _)| matches!(key, Key::Str(_)))
                .cloned()
                .collect(),
        );
        let mut query = http_build_query(&keyed);
        if keyed.len() < parameters.len() {
            let numeric: Vec<String> = parameters
                .0
                .iter()
                .filter(|(key, _)| matches!(key, Key::Int(_)))
                .map(|(_, value)| rawurlencode(&php_string(value)))
                .collect();
            query.push('&');
            query.push_str(&numeric.join("&"));
        }
        let query = query.trim_matches('&');
        if query.is_empty() {
            String::new()
        } else {
            format!("?{query}")
        }
    }

    /// `RouteUrlGenerator::to`.
    fn to(
        &self,
        root: &str,
        name: &str,
        parameters: &Value,
        absolute: bool,
    ) -> Result<String, String> {
        let mut parameters = self.format_parameters(parameters);
        let root = remove_optional(root).trim_matches('/').to_owned();
        let path = Self::replace_route_parameters(&self.uri, &mut parameters);
        // `UrlGenerator::format`.
        let uri = format!("{root}/{}", path.trim_matches('/'))
            .trim_matches('/')
            .to_owned();
        // `addQueryString`: a fragment moves after the query string.
        let uri = match uri.split_once('#') {
            Some((before, fragment)) => {
                format!("{before}{}#{fragment}", Self::query_string(&parameters))
            }
            None => format!("{uri}{}", Self::query_string(&parameters)),
        };

        let missing: Vec<&str> = braces(&uri)
            .into_iter()
            .map(|(start, end)| &uri[start + 1..end - 1])
            .collect();
        if !missing.is_empty() {
            let label = if missing.len() == 1 {
                "parameter"
            } else {
                "parameters"
            };
            return Err(format!(
                "Missing required {label} for [Route: {name}] [URI: {}] [Missing {label}: {}].",
                self.uri,
                missing.join(", ")
            ));
        }

        let uri = dont_encode(&rawurlencode(&uri));
        if absolute {
            return Ok(uri);
        }
        // `preg_replace('#^(//|[^/?])+#', '', $uri)`: drops the scheme and host.
        let mut rest = uri.as_str();
        loop {
            if let Some(after) = rest.strip_prefix("//") {
                rest = after;
            } else if let Some(c) = rest.chars().next().filter(|c| *c != '/' && *c != '?') {
                rest = &rest[c.len_utf8()..];
            } else {
                break;
            }
        }
        Ok(format!("/{}", rest.trim_start_matches('/')))
    }
}

/// The `route` helper for [`crate::Builder::routes`].
pub(crate) fn helper(
    routes: Arc<Routes>,
) -> impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static {
    move |args: &[Value]| routes.call(&routes.root, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn php_conversions() {
        assert_eq!(php_float(1.5), "1.5");
        assert_eq!(php_float(2.0), "2");
        assert_eq!(php_float(-0.0), "-0");
        assert_eq!(php_float(1e15), "1.0E+15");
        assert_eq!(php_float(1.5e-5), "1.5E-5");
        assert_eq!(rawurlencode("a b/ü~"), "a%20b%2F%C3%BC~");
        assert_eq!(dont_encode("%2F%20%25"), "/%20%");
        assert_eq!(remove_optional("a/{b?}/{c}"), "a//{c}");
    }

    #[test]
    fn parses_binding_fields() {
        let route = Route::parse("/posts/{post:slug}/{page?}");
        assert_eq!(route.uri, "posts/{post}/{page?}");
        assert_eq!(
            route.binding_fields,
            [("post".to_owned(), "slug".to_owned())]
        );
        assert_eq!(route.parameter_names(), ["post", "page"]);
        assert_eq!(Route::parse("/").uri, "/");
    }
}
