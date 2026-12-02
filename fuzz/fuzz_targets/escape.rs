//! An escaped echo never lets a value's markup characters through, in text or in a quoted
//! attribute.
#![no_main]

use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use rustblade::{RustBlade, context};

fuzz_target!(|value: &str| {
    static ENGINE: OnceLock<RustBlade> = OnceLock::new();
    let engine = ENGINE.get_or_init(|| RustBlade::builder().build());
    let html = engine
        .render_source(
            "<p title=\"{{ value }}\" data-x='{{ value }}'>{{ value }}</p>",
            &context! { value },
        )
        .expect("an escaped echo of a string always renders");
    let inner = html
        .strip_prefix("<p title=\"")
        .and_then(|rest| rest.strip_suffix("</p>"))
        .expect("the markup around the values is intact");
    let values: String = inner.replace("\" data-x='", "").replace("'>", "");
    assert!(
        !values.contains(['<', '>', '"', '\'']),
        "unescaped markup in {html:?}"
    );
    assert_eq!(rustblade::escape_html(value).len() * 3, values.len());
});
