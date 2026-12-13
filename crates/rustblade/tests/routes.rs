//! Decision R-7: `route()` gives the URLs Laravel gives.
//!
//! `tests/routes/routes.json` and `tests/routes/cases.json` are read by both sides:
//! `tests/routes/laravel.php` asks Laravel 13.45 for each URL (`tests/routes/run.sh` writes
//! `laravel.json`), and this test requires RustBlade's `Routes` to give the same URL or the same
//! error message.
//!
//! A case's `{"__model": {...}}` is a model in PHP (an `UrlRoutable` whose route key is `id`).
//! In RustBlade a model is a map: inside the parameters as is, and passed directly in a list,
//! as `rustblade migrate` writes `route('…', $model)`.

use rustblade::{Map, Routes, RustBlade, Value, context};

/// JSON read into a RustBlade value with object keys in file order (`serde_json::Value`
/// sorts them, and the query string's order depends on them).
struct Ordered(Value);

impl<'de> serde::Deserialize<'de> for Ordered {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Ordered;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E>(self) -> Result<Ordered, E> {
                Ok(Ordered(Value::Null))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Ordered, E> {
                Ok(Ordered(Value::Bool(v)))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Ordered, E> {
                Ok(Ordered(Value::Int(v)))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Ordered, E> {
                Ok(Ordered(Value::Int(i64::try_from(v).unwrap())))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Ordered, E> {
                Ok(Ordered(Value::Float(v)))
            }
            fn visit_str<E>(self, v: &str) -> Result<Ordered, E> {
                Ok(Ordered(Value::from(v)))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Ordered, A::Error> {
                let mut items = Vec::new();
                while let Some(Ordered(item)) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Ordered(Value::from(items)))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Ordered, A::Error> {
                let mut out = Map::new();
                while let Some((key, Ordered(value))) = map.next_entry::<String, Ordered>()? {
                    out.insert(key, value);
                }
                // With serde_json's `arbitrary_precision` (another workspace crate turns it
                // on), a number arrives as this one-entry map.
                if let (1, Some(Value::Str(number))) =
                    (out.len(), out.get("$serde_json::private::Number"))
                {
                    return Ok(Ordered(match number.parse::<i64>() {
                        Ok(int) => Value::Int(int),
                        Err(_) => Value::Float(number.parse().map_err(serde::de::Error::custom)?),
                    }));
                }
                Ok(Ordered(Value::from(out)))
            }
        }
        deserializer.deserialize_any(Visitor)
    }
}

/// `{"__model": {...}}` → the model's map.
fn model(value: &Value) -> Option<&Value> {
    match value {
        Value::Map(map) if map.len() == 1 => map.get("__model"),
        _ => None,
    }
}

fn value(json: &Value) -> Value {
    if let Some(inner) = model(json) {
        return value(inner);
    }
    match json {
        Value::Map(map) => Value::from(
            map.iter()
                .map(|(key, item)| (key.clone(), value(item)))
                .collect::<Map>(),
        ),
        Value::List(items) => Value::from(items.iter().map(value).collect::<Vec<_>>()),
        other => other.clone(),
    }
}

/// The parameters as RustBlade takes them: a model passed directly goes in a list.
fn parameters(json: &Value) -> Value {
    if model(json).is_some() {
        Value::from(vec![value(json)])
    } else {
        value(json)
    }
}

fn read(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/routes/{name}", env!("CARGO_MANIFEST_DIR"));
    let Ordered(value) = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    match value {
        Value::List(items) => items.to_vec(),
        other => panic!("{name} isn't a list: {other:?}"),
    }
}

fn text(value: &Value) -> &str {
    match value {
        Value::Str(text) => text,
        other => panic!("not a string: {other:?}"),
    }
}

fn item(value: &Value, index: usize) -> &Value {
    match value {
        Value::List(items) => &items[index],
        other => panic!("not a list: {other:?}"),
    }
}

fn routes() -> Routes {
    let mut routes = Routes::new();
    for route in read("routes.json") {
        routes = routes.add(text(item(&route, 0)), text(item(&route, 1)));
    }
    routes
}

#[test]
fn route_urls_match_laravel() {
    let routes = routes();
    let cases = read("cases.json");
    let expected = read("laravel.json");
    assert_eq!(cases.len(), expected.len());
    for (case, expected) in cases.iter().zip(&expected) {
        let name = text(item(case, 0));
        let absolute = matches!(item(case, 2), Value::Bool(true));
        let actual = match routes.url(name, &parameters(item(case, 1)), absolute) {
            Ok(url) => url,
            Err(message) => format!("ERROR: {message}"),
        };
        assert_eq!(actual, text(expected), "case {case:?}");
    }
}

#[test]
fn the_helper_takes_laravels_arguments() {
    let engine = RustBlade::builder()
        .routes(routes().root("https://example.com"))
        .build();
    let render = |source: &str| {
        engine.render_source(
            source,
            &context! { article => context! { id => 3, slug => "first-post" }, filter => "recent" },
        )
    };
    assert_eq!(
        render("{{ route('articles', { 'filter': filter }) }}").unwrap(),
        "https://example.com/articles?filter=recent"
    );
    assert_eq!(
        render("{{ route('articles.slug', [article], false) }}").unwrap(),
        "/posts/first-post"
    );
    assert_eq!(
        render("{{ route('articles.show', { 'article': article }) }}").unwrap(),
        "https://example.com/articles/3"
    );
    let error = render("{{ route('nope') }}").unwrap_err();
    assert!(
        error.to_string().contains("Route [nope] not defined."),
        "{error}"
    );
    assert!(render("{{ route('home', [], 'yes') }}").is_err());
}

/// Found in the 0.7 review: building `route()`'s parameters took quadratic time, so a
/// request's whole query map (a usual Laravel idiom for pagination links) with tens of
/// thousands of keys took seconds. Measured before the fix: 32,000 keys in 2.74 s.
#[test]
fn many_query_parameters_take_linear_time() {
    let routes = rustblade::Routes::new().add("search", "/search");
    let engine = rustblade::RustBlade::builder().routes(routes).build();
    let mut q = rustblade::Map::new();
    for i in 0..32_000 {
        q.insert(format!("k{i}"), rustblade::Value::Int(i));
    }
    let mut data = rustblade::Map::new();
    data.insert("q", rustblade::Value::from(q));
    let started = std::time::Instant::now();
    let html = engine
        .render_with(
            rustblade::RenderRequest::source("page", "{{ route('search', q, false) }}").data(data),
        )
        .unwrap();
    let took = started.elapsed();
    assert!(html.starts_with("/search?k0=0&amp;k1=1"), "{}", &html[..40]);
    // Generous for a debug build on a slow runner; the quadratic version took seconds even
    // in release builds.
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
}

/// Hostile route parameters can't break out of the attribute or change the URL's origin:
/// the path and query are percent-encoded as Laravel's are, and the URL is escaped where it
/// is printed. (`../` stays, as in Laravel 13.45, checked by running its `route()`.)
#[test]
fn hostile_parameters_stay_inside_the_url() {
    let routes = rustblade::Routes::new()
        .root("https://example.com")
        .add("users.show", "/users/{user}");
    let engine = rustblade::RustBlade::builder().routes(routes).build();
    let render = |value: &str| {
        let mut data = rustblade::Map::new();
        data.insert("v", rustblade::Value::from(value));
        data.insert(
            "q",
            rustblade::to_value(&serde_json::json!({ "user": 1, "x\"<": value })).unwrap(),
        );
        engine
            .render_with(
                rustblade::RenderRequest::source(
                    "page",
                    "<a href=\"{{ route('users.show', [v]) }}\"></a><a href=\"{{ route('users.show', q) }}\"></a>",
                )
                .data(data),
            )
            .unwrap()
    };
    for value in [
        "\"><script>x</script>",
        "javascript:alert(1)",
        "//evil.com",
        "a\\b?c#d",
    ] {
        let html = render(value);
        // Only the two tags' own quotes and angle brackets.
        assert_eq!(html.matches('"').count(), 4, "{value}: {html}");
        assert_eq!(html.matches('<').count(), 4, "{value}: {html}");
        assert!(
            html.contains("href=\"https://example.com/users/"),
            "{value}: {html}"
        );
        assert!(
            !html.contains("href=\"javascript:") && !html.contains("href=\"//"),
            "{value}: {html}"
        );
    }
}
