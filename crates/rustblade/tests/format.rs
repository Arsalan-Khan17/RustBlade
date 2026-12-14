//! `format(spec, args…)` in a template gives exactly what Rust's `format!` gives for the same
//! spec and value: every case below is checked against the real macro.

use rustblade::{Context, RustBlade, context, escape_html};

fn template(spec: &str, values: &[rustblade::Value]) -> String {
    let mut context = Context::new();
    context.insert("spec", spec);
    let mut names = vec!["spec".to_owned()];
    for (index, value) in values.iter().enumerate() {
        let name = format!("v{index}");
        context.insert(&name, value);
        names.push(name);
    }
    // Between brackets: a view's output starts without white space, as in Laravel, and
    // padding must survive.
    let source = format!("[{{{{ format({}) }}}}]", names.join(", "));
    let html = RustBlade::builder()
        .build()
        .render_source(&source, &context)
        .unwrap_or_else(|error| panic!("{spec}: {error}"));
    html[1..html.len() - 1].to_owned()
}

/// `check!("{:>8.2}", 3.14159)`: the template's output equals `format!("{:>8.2}", 3.14159)`.
macro_rules! check {
    ($spec:literal $(, $value:expr)*) => {{
        let expected = format!($spec $(, $value)*);
        let actual = template($spec, &[$(rustblade::to_value(&$value).unwrap()),*]);
        assert_eq!(actual, escape_html(&expected), "spec {}", $spec);
    }};
}

#[test]
fn floats_match_format() {
    for v in [
        0.0,
        -0.0,
        1.0,
        2.5,
        0.5,
        -0.5,
        1.005,
        2.675,
        1234.5678,
        -1234.5678,
        1e21,
        1e-7,
        0.1,
        123_456_789.987_654_33,
        f64::MAX,
        f64::MIN_POSITIVE,
    ] {
        check!("{}", v);
        check!("{:.0}", v);
        check!("{:.2}", v);
        check!("{:.5}", v);
        check!("{:+.2}", v);
        check!("{:10.2}", v);
        check!("{:<10.2}", v);
        check!("{:^10.2}", v);
        check!("{:*>12.3}", v);
        check!("{:010.2}", v);
        check!("{:+010.2}", v);
        check!("{:e}", v);
        check!("{:.3e}", v);
        check!("{:E}", v);
        check!("{:+12.2e}", v);
    }
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        check!("{}", v);
        check!("{:.2}", v);
        check!("{:8}", v);
        check!("{:08.2}", v);
        check!("{:+}", v);
        check!("{:<8}", v);
    }
}

#[test]
fn integers_match_format() {
    for v in [0i64, 7, -7, 255, -255, 1_000_000, i64::MAX, i64::MIN] {
        check!("{}", v);
        check!("{:+}", v);
        check!("{:8}", v);
        check!("{:<8}", v);
        check!("{:^9}", v);
        check!("{:_>9}", v);
        check!("{:08}", v);
        check!("{:+08}", v);
        check!("{:.3}", v);
        check!("{:x}", v);
        check!("{:#x}", v);
        check!("{:X}", v);
        check!("{:#X}", v);
        check!("{:#010x}", v);
        check!("{:o}", v);
        check!("{:#o}", v);
        check!("{:b}", v);
        check!("{:#b}", v);
        check!("{:#012b}", v);
        check!("{:e}", v);
        check!("{:.2e}", v);
    }
}

#[test]
fn strings_and_bools_match_format() {
    for v in ["", "abc", "Straße", "日本語テキスト", "<b>&"] {
        check!("{}", v);
        check!("{:.2}", v);
        check!("{:8}", v);
        check!("{:>8}", v);
        check!("{:^8}", v);
        check!("{:-^9}", v);
        check!("{:*<6.2}", v);
        check!("{:08}", v);
    }
    for v in [true, false] {
        check!("{}", v);
        check!("{:>7}", v);
        check!("{:.2}", v);
    }
}

#[test]
fn several_arguments_and_literal_braces_match_format() {
    check!("{} of {}", 3i64, 10i64);
    check!("{1} before {0}", "a", "b");
    check!("{0}-{0}", 7i64);
    check!("{{literal}} {:.1}%", 99.95);
    check!("{} {} {0}", "x", "y");
    check!("Total: {:>10.2} {}", 1234.5, "EUR");
}

#[test]
fn errors_where_format_would_not_compile_or_rust_has_no_equivalent() {
    let engine = RustBlade::builder().build();
    for (source, message) in [
        (
            "{{ format('{:x}', 1.5) }}",
            "an f64 can't be formatted with `{:x}`",
        ),
        ("{{ format('{:.2}', null) }}", "Rust has no null"),
        ("{{ format('{} {}', 1) }}", "refers to argument 1"),
        ("{{ format('{}', 1, 2) }}", "argument 1 is never used"),
        (
            "{{ format('{name}', 1) }}",
            "named arguments aren't supported",
        ),
        ("{{ format('{:?}', 1) }}", "`Debug` formatting"),
        ("{{ format('{:1$}', 1, 5) }}", "`width$`"),
        ("{{ format('{:5000}', 1) }}", "limited to 1000"),
        ("{{ format('{', 1) }}", "unclosed"),
        ("{{ format('}', 1) }}", "unmatched"),
        ("{{ format(1) }}", "expects a format string"),
    ] {
        let error = engine.render_source(source, &context! {}).unwrap_err();
        assert!(error.message().contains(message), "{source}: {error}");
    }
}
