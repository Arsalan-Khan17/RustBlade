//! Renders XSS payloads into each output context, for the browser tests in `tests/browser`.
//!
//! With `RUSTBLADE_BROWSER_PAGES=<dir>` set, the pages and a `manifest.json` describing what
//! each page must do are written there, and Playwright then loads every page in Chromium,
//! Firefox and WebKit (see `tests/browser/README.md`). Without it, the pages are only rendered,
//! which still checks that every context renders.

use std::path::PathBuf;

use rustblade::{MemoryLoader, RustBlade, context};
use serde::Serialize;

/// Every payload tries to set `window.__pwned`. Escaping must stop all of them.
fn payloads() -> Vec<(&'static str, String)> {
    let separators = format!(
        "line{}para{}end",
        char::from_u32(0x2028).unwrap(),
        char::from_u32(0x2029).unwrap()
    );
    vec![
        ("script-tag", "<script>window.__pwned=1</script>".to_owned()),
        (
            "img-onerror",
            "<img src=x onerror=\"window.__pwned=1\">".to_owned(),
        ),
        (
            "break-double-quote",
            "\"><script>window.__pwned=1</script>".to_owned(),
        ),
        (
            "break-single-quote",
            "'><img src=x onerror=window.__pwned=1>".to_owned(),
        ),
        (
            "close-textarea",
            "</textarea><script>window.__pwned=1</script>".to_owned(),
        ),
        (
            "close-script",
            "</script><script>window.__pwned=1</script>".to_owned(),
        ),
        (
            "event-attribute",
            "\" onclick=\"window.__pwned=1\" x=\"".to_owned(),
        ),
        ("template-backtick", "`;window.__pwned=1;//".to_owned()),
        ("template-interpolation", "${window.__pwned=1}".to_owned()),
        (
            "entity",
            "&lt;script&gt;window.__pwned=1&lt;/script&gt;".to_owned(),
        ),
        (
            "comment",
            "<!-- --><script>window.__pwned=1</script>".to_owned(),
        ),
        ("separators-and-quotes", format!("{separators} \\ ' \" `")),
    ]
}

/// The output contexts: name, template snippet, and how the browser test checks the result.
const CONTEXTS: &[(&str, &str, &str)] = &[
    ("text", r#"<p id="out">{{ payload }}</p>"#, "text"),
    (
        "attribute-double-quoted",
        r#"<div id="out" title="{{ payload }}"></div>"#,
        "attribute",
    ),
    (
        "attribute-single-quoted",
        r#"<div id="out" title='{{ payload }}'></div>"#,
        "attribute",
    ),
    (
        "textarea",
        r#"<textarea id="out">{{ payload }}</textarea>"#,
        "value",
    ),
    (
        "json-in-script",
        r"<script>window.__value = @json(payload);</script>",
        "global",
    ),
    (
        "js-in-script",
        r"<script>window.__value = @js(payload);</script>",
        "global",
    ),
    (
        "js-in-event-attribute",
        r#"<button id="out" onclick="window.__value = @js(payload)">go</button>"#,
        "click",
    ),
    (
        "json-in-single-quoted-attribute",
        r#"<div id="out" data-value='@json(payload)'></div>"#,
        "json-attribute",
    ),
    // Component attribute bags: the value printed by `<div id="out" {{ attributes }}>`.
    (
        "component-bound-attribute",
        r#"<x-box :title="payload" />"#,
        "attribute",
    ),
    (
        "component-literal-attribute",
        r#"<x-box title="{{ payload }}" />"#,
        "attribute",
    ),
];

const PAGE: &str = r#"<!DOCTYPE html>
<html>
<head><meta charset="utf-8"><title>{{ title }}</title></head>
<body>
@@BODY@@
</body>
</html>
"#;

#[derive(Serialize)]
struct Page {
    file: String,
    context: &'static str,
    payload_name: &'static str,
    check: &'static str,
    payload: String,
}

#[test]
fn render_browser_pages() {
    let engine = RustBlade::builder()
        .loader(
            MemoryLoader::new().with("components.box", r#"<div id="out" {{ attributes }}></div>"#),
        )
        .build();
    let directory = std::env::var_os("RUSTBLADE_BROWSER_PAGES").map(PathBuf::from);
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
    }

    let mut pages = Vec::new();
    let mut write = |file: String,
                     context: &'static str,
                     payload_name: &'static str,
                     check: &'static str,
                     payload: String,
                     snippet: &str| {
        let source = PAGE.replace("@@BODY@@", snippet);
        let title = format!("{context}: {payload_name}");
        let html = engine
            .render_source(&source, &context! { title, payload })
            .unwrap_or_else(|error| panic!("{context}/{payload_name}: {error}"));
        if let Some(directory) = &directory {
            std::fs::write(directory.join(&file), html).unwrap();
        }
        pages.push(Page {
            file,
            context,
            payload_name,
            check,
            payload,
        });
    };

    for &(context_name, snippet, check) in CONTEXTS {
        for (payload_name, payload) in payloads() {
            let file = format!("{context_name}--{payload_name}.html");
            write(file, context_name, payload_name, check, payload, snippet);
        }
    }

    // The documented limitation (docs/SECURITY.md §3): HTML escaping doesn't make an
    // unquoted attribute safe. This page must stay injectable, proving the warning true.
    write(
        "unquoted-attribute--event-handler.html".to_owned(),
        "unquoted-attribute",
        "event-handler",
        "injectable",
        "x onclick=window.__pwned=1".to_owned(),
        r#"<button id="out" title={{ payload }}>go</button>"#,
    );

    assert_eq!(pages.len(), CONTEXTS.len() * payloads().len() + 1);

    if let Some(directory) = &directory {
        // The manifest is rendered by RustBlade's own `@json`.
        let manifest = engine
            .render_source("{\"pages\": @json(pages)}", &context! { pages })
            .unwrap();
        std::fs::write(directory.join("manifest.json"), manifest).unwrap();
    }
}
