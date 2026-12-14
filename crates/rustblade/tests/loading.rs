//! Template loading and `.blade.rs` extension recognition (Milestone 1 acceptance).

mod common;

use rustblade::{ErrorKind, FileSystemLoader, MemoryLoader, RustBlade, context};

fn basic() -> std::path::PathBuf {
    common::fixtures("basic")
}

#[test]
fn logical_names_resolve_to_blade_rs_files() {
    let engine = RustBlade::new(basic());
    let user = context! { name => "Ada" };
    assert_eq!(
        engine.render("welcome", &context! { user }).unwrap(),
        "<h1>Hello, Ada</h1>\n"
    );
}

#[test]
fn explicit_blade_rs_paths_resolve_to_the_same_file() {
    let engine = RustBlade::new(basic());
    let user = context! { name => "Ada" };
    let dotted = engine.render("welcome", &context! { user }).unwrap();
    let user = context! { name => "Ada" };
    let explicit = engine
        .render("welcome.blade.rs", &context! { user })
        .unwrap();
    assert_eq!(dotted, explicit);
}

#[test]
fn blade_php_and_html_files_are_never_loaded() {
    let engine = RustBlade::new(basic());
    // `users/show.blade.php` and `users/show.html` exist; neither is a RustBlade template.
    let error = engine.render("users.show", &context! {}).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(
        error.message().contains("show.blade.rs"),
        "the error names the .blade.rs file it looked for: {error}"
    );
    assert!(!error.message().contains(".php") && !error.message().contains(".html"));

    // `/` and `.` both separate directories, as in Laravel's view finder, so this names
    // `users/show/blade/php.blade.rs`, which doesn't exist.
    let error = engine
        .render("users/show.blade.php", &context! {})
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(
        error.message().contains("users/show/blade/php.blade.rs"),
        "{error}"
    );
}

#[test]
fn missing_templates_list_the_files_tried() {
    let engine = RustBlade::builder()
        .root(basic())
        .root(basic().join("second"))
        .build();
    let error = engine.render("nope.missing", &context! {}).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(
        error
            .message()
            .starts_with("the view `nope.missing` doesn't exist: there's no ")
    );
    assert_eq!(
        error.message().matches("missing.blade.rs").count(),
        2,
        "{error}"
    );
}

#[test]
fn roots_are_searched_in_order() {
    let engine = RustBlade::builder()
        .root(basic())
        .root(basic().join("second"))
        .build();
    assert_eq!(
        engine.render("shadowed", &context! {}).unwrap(),
        "first root\n"
    );
    assert_eq!(
        engine.render("users.only-second", &context! {}).unwrap(),
        "second root only\n"
    );
}

#[test]
fn namespaces_resolve_with_application_overrides_first() {
    let engine = RustBlade::builder()
        .root(basic())
        .namespace("billing", common::fixtures("billing-package"))
        .build();
    assert_eq!(
        engine.render("billing::invoice", &context! {}).unwrap(),
        "application override of the invoice\n"
    );
    assert_eq!(
        engine.render("billing::receipt", &context! {}).unwrap(),
        "package receipt\n"
    );
    let error = engine.render("shipping::label", &context! {}).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert_eq!(
        error.message(),
        "the view `shipping::label` is in the namespace `shipping`, which isn't registered"
    );
}

#[test]
fn directories_named_like_templates_are_not_templates() {
    let dir = common::TempDir::new("dir-template");
    std::fs::create_dir_all(dir.path().join("weird.blade.rs")).unwrap();
    let error = RustBlade::new(dir.path())
        .render("weird", &context! {})
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn oversized_templates_are_refused() {
    let dir = common::TempDir::with_files("big", &[("big.blade.rs", "0123456789")]);
    let engine = RustBlade::builder()
        .root(dir.path())
        .max_template_bytes(5)
        .build();
    let error = engine.render("big", &context! {}).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Load);
    assert!(
        error.message().contains("more than the 5-byte limit"),
        "{error}"
    );
}

#[test]
fn non_utf8_templates_are_load_errors() {
    let dir = common::TempDir::new("utf8");
    std::fs::write(dir.path().join("bin.blade.rs"), [0xff, 0xfe, 0x00]).unwrap();
    let error = RustBlade::new(dir.path())
        .render("bin", &context! {})
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Load);
}

#[test]
fn templates_are_cached_until_cleared() {
    let dir = common::TempDir::with_files("cache", &[("page.blade.rs", "one")]);
    let engine = RustBlade::new(dir.path());
    assert_eq!(engine.render("page", &context! {}).unwrap(), "one");
    assert_eq!(engine.cached_templates(), 1);
    dir.write("page.blade.rs", "two, edited");
    assert_eq!(
        engine.render("page", &context! {}).unwrap(),
        "one",
        "served from the cache"
    );
    engine.clear_cache();
    assert_eq!(engine.render("page", &context! {}).unwrap(), "two, edited");
}

#[test]
fn development_reload_picks_up_edits() {
    let dir = common::TempDir::with_files("reload", &[("page.blade.rs", "one")]);
    let engine = RustBlade::builder().root(dir.path()).reload(true).build();
    assert_eq!(engine.render("page", &context! {}).unwrap(), "one");
    // A different length changes the stamp even where file timestamps are coarse.
    dir.write("page.blade.rs", "two, edited");
    assert_eq!(engine.render("page", &context! {}).unwrap(), "two, edited");
}

#[test]
fn syntax_errors_are_not_cached() {
    let dir = common::TempDir::with_files("broken", &[("page.blade.rs", "{{ x")]);
    let engine = RustBlade::new(dir.path());
    assert!(engine.render("page", &context! {}).is_err());
    assert_eq!(engine.cached_templates(), 0);
    dir.write("page.blade.rs", "fixed");
    assert_eq!(engine.render("page", &context! {}).unwrap(), "fixed");
}

#[test]
fn the_cache_is_bounded() {
    let files: Vec<(String, String)> = (0..5)
        .map(|n| (format!("p{n}.blade.rs"), format!("{n}")))
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let dir = common::TempDir::with_files("bounded", &files);
    let engine = RustBlade::builder()
        .root(dir.path())
        .cache_capacity(3)
        .build();
    for n in 0..5 {
        assert_eq!(
            engine.render(&format!("p{n}"), &context! {}).unwrap(),
            n.to_string()
        );
    }
    assert_eq!(engine.cached_templates(), 3);
    let engine = RustBlade::builder()
        .root(dir.path())
        .cache_capacity(0)
        .build();
    engine.render("p0", &context! {}).unwrap();
    assert_eq!(engine.cached_templates(), 0);
}

#[test]
fn one_engine_renders_from_many_threads() {
    let engine = std::sync::Arc::new(RustBlade::new(basic()));
    let handles: Vec<_> = (0..8)
        .map(|n| {
            let engine = std::sync::Arc::clone(&engine);
            std::thread::spawn(move || {
                let user = context! { name => format!("user {n}") };
                engine.render("welcome", &context! { user }).unwrap()
            })
        })
        .collect();
    for (n, handle) in handles.into_iter().enumerate() {
        assert_eq!(
            handle.join().unwrap(),
            format!(
                "<h1>Hello, user {n}</h1>
"
            )
        );
    }
}

#[test]
fn custom_loaders_replace_directories() {
    let engine = RustBlade::builder()
        .root(basic())
        .loader(MemoryLoader::new().with("welcome", "memory"))
        .build();
    assert_eq!(engine.render("welcome", &context! {}).unwrap(), "memory");
}

#[test]
fn the_filesystem_loader_can_be_used_directly() {
    let engine = RustBlade::builder()
        .loader(FileSystemLoader::new(basic()))
        .build();
    assert_eq!(
        engine.render("shadowed", &context! {}).unwrap(),
        "first root\n"
    );
}
