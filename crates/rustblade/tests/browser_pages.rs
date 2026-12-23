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
    context: String,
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
            context: context.to_owned(),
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

    // The same for `@js` in a single-quoted attribute (0.7.1): `@js` writes a string as
    // `'…'`, as Laravel's `Js::from` does, and its first quote ends the attribute. Data can
    // then add attributes. `rustblade check` warns about it; this page proves the warning true.
    write(
        "js-in-single-quoted-attribute--event-handler.html".to_owned(),
        "js-in-single-quoted-attribute",
        "event-handler",
        "injectable",
        " onclick=window.__pwned=1 x".to_owned(),
        r"<button id='out' x-data='{ v: @js(payload) }'>go</button>",
    );

    // The same contexts in compiled templates (`#[derive(Template)]`), whose escaping is
    // generated Rust rather than the runtime engine's.
    #[cfg(feature = "derive")]
    for (context_name, check, render) in compiled::contexts() {
        for (payload_name, payload) in payloads() {
            let file = format!("compiled-{context_name}--{payload_name}.html");
            let title = format!("compiled-{context_name}: {payload_name}");
            let html = render(title, payload.clone());
            if let Some(directory) = &directory {
                std::fs::write(directory.join(&file), html).unwrap();
            }
            pages.push(Page {
                file,
                context: format!("compiled-{context_name}"),
                payload_name,
                check,
                payload,
            });
        }
    }

    let compiled_pages = if cfg!(feature = "derive") {
        CONTEXTS.len() * payloads().len()
    } else {
        0
    };
    assert_eq!(
        pages.len(),
        CONTEXTS.len() * payloads().len() + 2 + compiled_pages
    );

    if let Some(directory) = &directory {
        // The manifest is rendered by RustBlade's own `@json`.
        let manifest = engine
            .render_source("{\"pages\": @json(pages)}", &context! { pages })
            .unwrap();
        std::fs::write(directory.join("manifest.json"), manifest).unwrap();
    }
}

/// Compiled versions of [`CONTEXTS`], in the same order, each extending
/// `tests/compiled/browser/page.blade.rs`.
#[cfg(feature = "derive")]
mod compiled {
    use rustblade::Template;

    type Render = fn(String, String) -> String;

    macro_rules! context {
        ($name:ident, $source:literal) => {
            #[derive(Template)]
            #[template(source = $source, root = "tests/compiled/browser")]
            struct $name {
                title: String,
                payload: String,
            }
        };
    }

    context!(
        Text,
        r#"@extends('page')@section('body')<p id="out">{{ payload }}</p>@endsection"#
    );
    context!(
        DoubleQuoted,
        r#"@extends('page')@section('body')<div id="out" title="{{ payload }}"></div>@endsection"#
    );
    context!(
        SingleQuoted,
        r#"@extends('page')@section('body')<div id="out" title='{{ payload }}'></div>@endsection"#
    );
    context!(
        Textarea,
        r#"@extends('page')@section('body')<textarea id="out">{{ payload }}</textarea>@endsection"#
    );
    context!(
        JsonInScript,
        r#"@extends('page')@section('body')<script>window.__value = @json(payload);</script>@endsection"#
    );
    context!(
        JsInScript,
        r#"@extends('page')@section('body')<script>window.__value = @js(payload);</script>@endsection"#
    );
    context!(
        JsInEvent,
        r#"@extends('page')@section('body')<button id="out" onclick="window.__value = @js(payload)">go</button>@endsection"#
    );
    context!(
        JsonInSingleQuoted,
        r#"@extends('page')@section('body')<div id="out" data-value='@json(payload)'></div>@endsection"#
    );
    context!(
        BoundAttribute,
        r#"@extends('page')@section('body')<x-box :title="payload.as_str()" />@endsection"#
    );
    context!(
        LiteralAttribute,
        r#"@extends('page')@section('body')<x-box title="{{ payload }}" />@endsection"#
    );

    macro_rules! render {
        ($name:ident) => {
            (|title, payload| $name { title, payload }.render().unwrap()) as Render
        };
    }

    /// Name, check and renderer, as in `CONTEXTS`.
    pub(crate) fn contexts() -> Vec<(&'static str, &'static str, Render)> {
        let renders = [
            render!(Text),
            render!(DoubleQuoted),
            render!(SingleQuoted),
            render!(Textarea),
            render!(JsonInScript),
            render!(JsInScript),
            render!(JsInEvent),
            render!(JsonInSingleQuoted),
            render!(BoundAttribute),
            render!(LiteralAttribute),
        ];
        super::CONTEXTS
            .iter()
            .zip(renders)
            .map(|(&(name, _, check), render)| (name, check, render))
            .collect()
    }
}
