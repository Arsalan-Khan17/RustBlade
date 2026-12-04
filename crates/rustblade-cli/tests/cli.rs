//! The migration tools on a representative Laravel view directory,
//! `tests/fixtures/laravel-blade/views`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rustblade::{Html, RenderRequest, RustBlade, Value};
use rustblade_cli::{Outcome, Target, check_dir, migrate_dir, migrate_with, report_dir};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/laravel-blade/views")
}

/// A fresh copy of the fixture, so migrations don't write into the repository.
fn copy() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let target = std::env::temp_dir().join(format!(
        "rustblade-cli-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&target);
    copy_dir(&fixture(), &target);
    target
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

#[test]
fn report_lists_what_converts_and_what_needs_work() {
    let report = report_dir(&fixture()).unwrap();
    insta::assert_snapshot!("report", serde_json::to_string_pretty(&report).unwrap());
    assert_eq!(report.files.len(), 7);
    assert!(report.manual > 0 && report.converted > 0);
}

#[test]
fn migrate_writes_beside_the_originals_and_never_overwrites_without_force() {
    let root = copy();

    let dry = migrate_dir(&root, true, false).unwrap();
    assert!(
        dry.iter()
            .all(|result| result.outcome == Outcome::WouldWrite)
    );
    assert!(
        !root.join("users/index.blade.rs").exists(),
        "a dry run writes nothing"
    );

    let written = migrate_dir(&root, false, false).unwrap();
    assert!(
        written
            .iter()
            .all(|result| result.outcome == Outcome::Written)
    );
    assert!(
        root.join("users/index.blade.php").exists(),
        "originals are kept"
    );

    // Every file without TODOs is valid RustBlade as written.
    for result in &written {
        assert_eq!(result.parses, result.todo == 0, "{}", result.source);
    }

    let mut migrated = String::new();
    for result in &written {
        migrated.push_str(&format!("==== {} ====\n", result.target));
        migrated.push_str(&std::fs::read_to_string(root.join(&result.target)).unwrap());
    }
    insta::assert_snapshot!("migrated", migrated);

    std::fs::write(root.join("users/index.blade.rs"), "edited").unwrap();
    let again = migrate_dir(&root, false, false).unwrap();
    assert!(
        again
            .iter()
            .all(|result| result.outcome == Outcome::SkippedExisting)
    );
    assert_eq!(
        std::fs::read_to_string(root.join("users/index.blade.rs")).unwrap(),
        "edited"
    );

    let forced = migrate_dir(&root, false, true).unwrap();
    assert!(
        forced
            .iter()
            .all(|result| result.outcome == Outcome::Written)
    );
    assert_ne!(
        std::fs::read_to_string(root.join("users/index.blade.rs")).unwrap(),
        "edited"
    );

    std::fs::remove_dir_all(&root).unwrap();
}

/// Regression test: `--force` must not write through a symbolic link at the target path, which
/// could overwrite a file outside the view directory.
#[cfg(unix)]
#[test]
fn migrate_never_writes_through_a_symbolic_link() {
    let root = copy();
    let outside = root.join("outside.txt");
    std::fs::write(&outside, "keep").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("layouts/app.blade.rs")).unwrap();
    std::os::unix::fs::symlink(root.join("missing"), root.join("dashboard.blade.rs")).unwrap();

    let results = migrate_dir(&root, false, true).unwrap();
    let outcome = |target: &str| {
        results
            .iter()
            .find(|result| result.target == target)
            .unwrap()
            .outcome
    };
    assert_eq!(outcome("layouts/app.blade.rs"), Outcome::SkippedNotAFile);
    assert_eq!(
        outcome("dashboard.blade.rs"),
        Outcome::SkippedNotAFile,
        "a dangling link too"
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
    assert!(!root.join("missing").exists());

    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn migrated_templates_render_with_rustblade() {
    let root = copy();
    migrate_dir(&root, false, false).unwrap();

    let Value::Map(data) = rustblade::to_value(&serde_json::json!({
        "year": 2026,
        "links": [
            { "url": "/", "label": "Home", "active": false },
            { "url": "/users", "label": "Users & teams", "active": true },
        ],
        "title": "People",
        "notice": "Saved <ok>",
        "locked": true,
        "users": [
            { "id": 1, "name": "Ada", "role": "admin", "teams": ["a"], "verified": true },
            { "id": 2, "name": "<b>Bob</b>", "role": "member", "teams": ["a", "b"], "verified": false },
        ],
    }))
    .unwrap() else {
        panic!("a map");
    };

    let engine = RustBlade::new(&root);
    let html = engine
        .render_with(
            RenderRequest::view("users.index")
                .data((*data).clone())
                .helper("csrf_field", |_: &[Value]| {
                    Ok(Value::Html(Html::trusted(
                        r#"<input type="hidden" name="_token" value="test-token">"#,
                    )))
                })
                .helper("old", |_: &[Value]| Ok(Value::from("ada@example.com")))
                .helper("error", |args: &[Value]| {
                    Ok(match args {
                        [Value::Str(field)] if &**field == "email" => Value::from("Taken"),
                        _ => Value::Null,
                    })
                }),
        )
        .unwrap();
    insta::assert_snapshot!("rendered_users_index", html);

    // Files with TODOs fail `check` until they are finished; the rest pass.
    let (files, findings) = check_dir(&root).unwrap();
    assert_eq!(files, 7);
    let mut failing: Vec<&str> = findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .map(|finding| finding.file.as_str())
        .collect();
    failing.dedup();
    assert_eq!(failing, ["dashboard.blade.rs", "partials/account.blade.rs"]);

    std::fs::remove_dir_all(&root).unwrap();
}

/// `crates/rustblade/tests/migrated` holds Blade views and their `migrate --compiled` output,
/// which `rustblade`'s `tests/migrated.rs` renders with `view!` and compares with Laravel's HTML.
/// This keeps that output current: regenerate it with `tests/migrated/run.sh`.
#[test]
fn compiled_migration_fixture_is_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rustblade/tests/migrated/views");
    let mut checked = 0;
    for dir in ["layouts", "components", "partials", "users"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let Some(name) = path.to_str().and_then(|p| p.strip_suffix(".blade.php")) else {
                continue;
            };
            let source = std::fs::read_to_string(&path).unwrap();
            let migration = migrate_with(&source, &Target::Compiled.into());
            assert!(
                migration
                    .issues
                    .iter()
                    .all(|issue| issue.severity != rustblade_cli::Severity::Manual),
                "{name}: {:?}",
                migration.issues
            );
            let committed = std::fs::read_to_string(format!("{name}.blade.rs")).unwrap();
            assert_eq!(
                migration.output, committed,
                "{name}.blade.rs is stale: run crates/rustblade/tests/migrated/run.sh"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 4);
}
