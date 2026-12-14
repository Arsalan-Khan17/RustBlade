//! Renders `<views>/cases/<name>.blade.rs` with `<data>/<name>.json`.
//! Usage: `rustblade-laravel-conformance <views> <data> <out>`.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, views, data, out] = args.as_slice() else {
        panic!("usage: rustblade-laravel-conformance <views> <data> <out>");
    };
    // The custom directives render.php registers with `Blade::directive` and `Blade::if`
    // (decision R-6).
    let engine = rustblade::RustBlade::builder()
        .root(views)
        .environment("staging")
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
        let request = rustblade::RenderRequest::view(format!("cases.{name}"))
            .data(data)
            .shared(shared);
        let html = match engine.render_with(request) {
            Ok(html) => html,
            Err(error) => format!("ERROR: {error}"),
        };
        std::fs::write(format!("{out}/{name}.html"), html).unwrap();
    }
    println!("RustBlade rendered the cases");
}
