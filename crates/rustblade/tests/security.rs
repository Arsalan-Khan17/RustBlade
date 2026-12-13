//! Security: XSS escaping and path traversal (docs/SECURITY.md §2 and §7).

mod common;

use rustblade::{ErrorKind, RustBlade, context};

const PAYLOADS: &[&str] = &[
    "<script>alert(1)</script>",
    "<img src=x onerror=alert(1)>",
    "\"><script>alert(1)</script>",
    "'><script>alert(1)</script>",
    "</textarea><script>alert(1)</script>",
];

fn render(source: &str, payload: &str) -> String {
    RustBlade::builder()
        .build()
        .render_source(source, &context! { payload })
        .unwrap()
}

#[test]
fn payloads_in_element_content_cannot_create_markup() {
    for payload in PAYLOADS {
        let html = render("<p>{{ payload }}</p>", payload);
        let inner = html
            .strip_prefix("<p>")
            .unwrap()
            .strip_suffix("</p>")
            .unwrap();
        assert!(!inner.contains('<'), "{payload} -> {html}");
        assert!(!inner.contains('>'), "{payload} -> {html}");
    }
}

#[test]
fn payloads_cannot_break_out_of_quoted_attributes() {
    for payload in PAYLOADS {
        for (open, close) in [("<a title=\"", "\">x</a>"), ("<a title='", "'>x</a>")] {
            let html = render(&format!("{open}{{{{ payload }}}}{close}"), payload);
            let value = html
                .strip_prefix(open)
                .unwrap()
                .strip_suffix(close)
                .unwrap();
            assert!(
                !value.contains(['"', '\'', '<', '>']),
                "{payload} broke out of {open}: {html}"
            );
        }
    }
}

#[test]
fn escaped_output_is_exact() {
    assert_eq!(
        render("{{ payload }}", "\"><script>alert(1)</script>"),
        "&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;"
    );
}

#[test]
fn ordinary_strings_are_never_trusted() {
    for payload in PAYLOADS {
        let error = RustBlade::builder()
            .build()
            .render_source("{!! payload !!}", &context! { payload })
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Render);
    }
}

#[test]
fn traversal_names_are_rejected_before_touching_the_filesystem() {
    let engine = RustBlade::new(common::fixtures("basic"));
    for name in [
        "../secret",
        "..\\secret",
        "/etc/passwd",
        "C:\\Windows\\win.ini",
        "C:secret",
        "users..index",
        ".hidden",
        "users.",
        "users//index.blade.rs",
        "users/./index.blade.rs",
        "users/../welcome.blade.rs",
        "billing::../invoice.blade.rs",
        "users.in\0dex",
    ] {
        let error = engine.render(name, &context! {}).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidName, "{name:?}");
    }
}

#[test]
fn a_template_outside_the_root_is_unreachable_by_name() {
    let outside = common::TempDir::with_files("outside", &[("secret.blade.rs", "SECRET")]);
    let root = common::TempDir::new("root");
    let engine = RustBlade::new(root.path());
    let relative = format!(
        "{}/secret.blade.rs",
        outside.path().file_name().unwrap().to_str().unwrap()
    );
    for name in [format!("../{relative}"), relative] {
        let error = engine.render(&name, &context! {}).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::InvalidName | ErrorKind::NotFound),
            "{name}: {error}"
        );
        assert!(!error.to_string().contains("SECRET"));
    }
}

#[cfg(unix)]
#[test]
fn symlinks_cannot_escape_the_root() {
    let outside = common::TempDir::with_files("outside-link", &[("secret.blade.rs", "SECRET")]);
    let root = common::TempDir::new("root-link");
    std::os::unix::fs::symlink(
        outside.path().join("secret.blade.rs"),
        root.path().join("leak.blade.rs"),
    )
    .unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("dir")).unwrap();

    let engine = RustBlade::new(root.path());
    for name in ["leak", "dir.secret"] {
        let error = engine.render(name, &context! {}).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Load, "{name}");
        assert!(
            error
                .message()
                .contains("resolves outside its template directory")
        );
    }
}

#[cfg(unix)]
#[test]
fn symlinks_inside_the_root_are_allowed() {
    let root = common::TempDir::with_files("inside-link", &[("real.blade.rs", "real")]);
    std::os::unix::fs::symlink(
        root.path().join("real.blade.rs"),
        root.path().join("alias.blade.rs"),
    )
    .unwrap();
    let engine = RustBlade::new(root.path());
    assert_eq!(engine.render("alias", &context! {}).unwrap(), "real");
}

/// View names that come from data at render time go through the same rules as names given
/// to `render`: a dynamic `@include`, `@each` or `<x-dynamic-component>` can't leave the roots.
#[test]
fn view_names_from_data_are_checked_too() {
    let engine = RustBlade::builder()
        .loader(rustblade::MemoryLoader::new().with("row", "row"))
        .build();
    for template in [
        "@include(name)",
        "@each(name, items, 'item')",
        "<x-dynamic-component :component=\"name\" />",
    ] {
        for name in [
            "../secret",
            "..\\secret",
            "/etc/passwd",
            "row/../../x",
            "x\ny",
        ] {
            let result = engine.render_source(
                template,
                &rustblade::context! { name => name, items => vec![1] },
            );
            assert!(result.is_err(), "{template} with {name:?}: {result:?}");
        }
    }
}
