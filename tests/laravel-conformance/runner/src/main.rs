//! Renders `<views>/cases/<name>.blade.rs` with `<data>/<name>.json`.
//! Usage: `rustblade-laravel-conformance <views> <data> <out>`.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, views, data, out] = args.as_slice() else {
        panic!("usage: rustblade-laravel-conformance <views> <data> <out>");
    };
    // Named routes, matching render.php's: the same names, URIs and root.
    let routes = rustblade::Routes::new()
        .root("https://example.com")
        .add("articles", "/articles")
        .add("articles.show", "/articles/{article}")
        .add("tags", "/tags/{tag}/{page?}")
        .add("posts.show", "/users/{user}/posts/{post}");
    // The session fixture render.php sets up, as helpers that return the same values, so
    // `@csrf`, `@session`, `old()` and `@error` render the same bytes.
    const CSRF_TOKEN: &str = "TESTTOKEN123";
    // The custom directives render.php registers with `Blade::directive` and `Blade::if`
    // (decision R-6).
    let engine = rustblade::RustBlade::builder()
        .root(views)
        .environment("staging")
        .routes(routes)
        .helper("csrf_token", |_: &[rustblade::Value]| {
            Ok(rustblade::Value::from(CSRF_TOKEN))
        })
        .helper("csrf_field", |_: &[rustblade::Value]| {
            // The same markup as Laravel's `csrf_field()`.
            Ok(rustblade::Value::Html(rustblade::Html::trusted(format!(
                r#"<input type="hidden" name="_token" value="{}" autocomplete="off">"#,
                rustblade::escape_html(CSRF_TOKEN)
            ))))
        })
        .helper("session", |args: &[rustblade::Value]| {
            let key = match args.first() {
                Some(rustblade::Value::Str(key)) => &**key,
                _ => return Err("`session` needs a string key".to_owned()),
            };
            Ok(match key {
                "status" => rustblade::Value::from("Saved <b>ok</b>"),
                _ => rustblade::Value::Null,
            })
        })
        .helper("old", |args: &[rustblade::Value]| {
            let name = match args.first() {
                Some(rustblade::Value::Str(name)) => &**name,
                _ => return Err("`old` needs a string name".to_owned()),
            };
            let default = || args.get(1).cloned().unwrap_or(rustblade::Value::Null);
            Ok(match name {
                "name" => rustblade::Value::from("Ada & co"),
                "nested.city" => rustblade::Value::from("Oslo"),
                _ => default(),
            })
        })
        .helper("error", |args: &[rustblade::Value]| {
            let field = match args.first() {
                Some(rustblade::Value::Str(field)) => &**field,
                _ => return Err("`error` needs a string field".to_owned()),
            };
            Ok(match field {
                "email" => rustblade::Value::from("The email is invalid."),
                _ => rustblade::Value::Null,
            })
        })
        .assign_directive("title", "title")
        .directive("shout", |args: &[rustblade::Value]| match args {
            [rustblade::Value::Str(text)] => Ok(rustblade::Value::from(format!(
                "{}!",
                text.to_ascii_uppercase()
            ))),
            _ => Err("@shout(text)".to_owned()),
        })
        .if_directive("disk", |args: &[rustblade::Value]| {
            let local = |value: Option<&rustblade::Value>| {
                matches!(value, Some(rustblade::Value::Str(name)) if &**name == "local")
            };
            Ok(local(args.first()) || local(args.get(1)))
        })
        .build();
    std::fs::create_dir_all(out).unwrap();
    for entry in std::fs::read_dir(data).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let mut value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        // A case's `__gate` is the application's gate. It goes in shared data, as
        // `RenderRequest::gate` puts it: a `__gate` in the template's own data is ignored,
        // because data can come from users (0.7).
        let mut shared = rustblade::Map::new();
        // `__arrays` tells render.php to give Laravel PHP arrays; RustBlade's maps are the same.
        if let Some(data) = value.as_object_mut() {
            data.remove("__arrays");
        }
        // `__fragment` renders only that `@fragment(...)`, as render.php's `View::fragment` does.
        let fragment = value
            .as_object_mut()
            .and_then(|data| data.remove("__fragment"))
            .and_then(|value| value.as_str().map(str::to_owned));
        if let Some(gate) = value.as_object_mut().and_then(|data| data.remove("__gate")) {
            shared.insert(
                rustblade::GATE_VARIABLE,
                rustblade::to_value(&gate).unwrap(),
            );
        }
        let data = match rustblade::to_value(&value).unwrap() {
            rustblade::Value::Map(map) => (*map).clone(),
            _ => rustblade::Map::new(),
        };
        let mut request = rustblade::RenderRequest::view(format!("cases.{name}"))
            .data(data)
            .shared(shared);
        if let Some(fragment) = fragment {
            request = request.fragment(fragment);
        }
        let html = match engine.render_with(request) {
            Ok(html) => html,
            Err(error) => format!("ERROR: {error}"),
        };
        std::fs::write(format!("{out}/{name}.html"), html).unwrap();
    }
    println!("RustBlade rendered the cases");
}
