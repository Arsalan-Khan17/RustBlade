//! `number_format` against real PHP: `tests/fixtures/number_format/php.tsv` holds PHP 8.5's
//! results for edge cases and seeded random values (`generate.php` writes it).

use rustblade::{Context, RustBlade, Value, context, escape_html};

fn fixture() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/number_format/php.tsv"
    ))
    .unwrap()
    .replace("\r\n", "\n")
}

/// Decodes PHP's `rawurlencode`.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn number(token: &str) -> Value {
    let (kind, text) = token.split_once(':').unwrap();
    match (kind, text) {
        ("i", text) => Value::Int(text.parse().unwrap()),
        ("s", text) => Value::from(percent_decode(text)),
        ("f", "NAN") => Value::Float(f64::NAN),
        ("f", "INF") => Value::Float(f64::INFINITY),
        ("f", "-INF") => Value::Float(f64::NEG_INFINITY),
        ("f", text) => Value::Float(text.parse().unwrap()),
        _ => panic!("bad token {token}"),
    }
}

#[test]
fn matches_php() {
    let fixture = fixture();
    let mut lines = fixture.lines();
    let version = lines.next().unwrap();
    assert!(version.starts_with("PHP 8.5"), "{version}");

    let engine = RustBlade::builder().build();
    let mut failures = Vec::new();
    let mut checked = 0;
    for line in lines {
        let fields: Vec<&str> = line.split('\t').collect();
        let [n, decimals, point, thousands, expected] = fields[..] else {
            panic!("bad line {line:?}");
        };
        let mut context = Context::new();
        context.insert("n", &number(n));
        let mut args = vec!["n"];
        if decimals != "~" {
            context.insert("d", &decimals.parse::<i64>().unwrap());
            args.push("d");
        }
        if point != "~" {
            context.insert("p", point);
            args.push("p");
        }
        if thousands != "~" {
            context.insert("t", thousands);
            args.push("t");
        }
        let source = format!("{{{{ number_format({}) }}}}", args.join(", "));
        let actual = engine.render_source(&source, &context).unwrap();
        if actual != escape_html(expected) {
            failures.push(format!("{line}  →  RustBlade: {actual}"));
        }
        checked += 1;
    }
    assert!(checked > 4000, "only {checked} cases");
    assert!(
        failures.is_empty(),
        "{} of {checked} differ from PHP:\n{}",
        failures.len(),
        failures[..failures.len().min(40)].join("\n")
    );
}

#[test]
fn rejects_what_php_rejects_or_what_would_be_unsafe() {
    let engine = RustBlade::builder().build();
    for (source, message) in [
        ("{{ number_format('12abc') }}", "expects a number"),
        ("{{ number_format('0x1A') }}", "expects a number"),
        ("{{ number_format('inf') }}", "expects a number"),
        ("{{ number_format(null) }}", "expects a number"),
        ("{{ number_format(1, 1.5) }}", "whole decimals"),
        ("{{ number_format(1, 5000) }}", "at most 1000"),
        ("{{ number_format() }}", "1 to 4 arguments"),
    ] {
        let error = engine.render_source(source, &context! {}).unwrap_err();
        assert!(error.message().contains(message), "{source}: {error}");
    }
}
