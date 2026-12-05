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
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let html = match engine.render(&format!("cases.{name}"), &value) {
            Ok(html) => html,
            Err(error) => format!("ERROR: {error}"),
        };
        std::fs::write(format!("{out}/{name}.html"), html).unwrap();
    }
    println!("RustBlade rendered the cases");
}
