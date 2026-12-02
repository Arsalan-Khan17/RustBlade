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

    let error = engine
        .render("users/show.blade.php", &context! {})
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidName);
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
fn templates_are_reread_on_each_render() {
    // Milestone 1 has no cache: edits show on the next render. Caching arrives in Milestone 3.
    let dir = common::TempDir::with_files("reload", &[("page.blade.rs", "one")]);
    let engine = RustBlade::new(dir.path());
    assert_eq!(engine.render("page", &context! {}).unwrap(), "one");
    dir.write("page.blade.rs", "two");
    assert_eq!(engine.render("page", &context! {}).unwrap(), "two");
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
