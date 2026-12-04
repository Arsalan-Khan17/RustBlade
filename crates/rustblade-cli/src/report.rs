//! `rustblade report`: what converts automatically, and what needs manual work.

use std::io;
use std::path::Path;

use crate::migrate::{Issue, Options, Severity, migrate_with};
use crate::project::{component_exists, display, find, view_exists};

/// The report for one `.blade.php` file.
#[derive(Clone, Debug, serde::Serialize)]
pub struct FileReport {
    /// The file, relative to the root, with `/` separators.
    pub file: String,
    /// Constructs that convert automatically.
    pub converted: usize,
    /// What needs attention, in source order.
    pub issues: Vec<Issue>,
}

/// The report for a view directory.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Report {
    /// One entry per file, in path order.
    pub files: Vec<FileReport>,
    /// Constructs that convert automatically, in all files.
    pub converted: usize,
    /// Items needing manual work.
    pub manual: usize,
    /// Warnings.
    pub warnings: usize,
}

/// Reports on every `.blade.php` file under `root`.
///
/// # Errors
///
/// Fails if the directory or a file can't be read.
pub fn report_dir(root: &Path) -> io::Result<Report> {
    report_dir_with(root, &Options::default())
}

/// Reports on every `.blade.php` file under `root`, migrating with `options`.
///
/// # Errors
///
/// Fails if the directory or a file can't be read.
pub fn report_dir_with(root: &Path, options: &Options) -> io::Result<Report> {
    let mut files = Vec::new();
    for path in find(root, ".blade.php")? {
        let source = std::fs::read_to_string(&path)?;
        let migration = migrate_with(&source, options);
        let mut issues = migration.issues;
        for reference in &migration.references {
            let name = reference.name.as_str();
            if name.contains("::") {
                // A package's views (`mail::message`): not under this directory.
                issues.push(Issue {
                    line: reference.line,
                    column: reference.column,
                    severity: Severity::Warning,
                    construct: name.to_owned(),
                    message: "a package's namespaced view: register its directory with `Builder::namespace`, with templates converted to `.blade.rs`".to_owned(),
                });
                continue;
            }
            let (exists, message) = match reference.kind {
                "view" => (
                    view_exists(root, name),
                    format!("the view `{name}` isn't in this directory"),
                ),
                _ => (
                    component_exists(root, name),
                    format!(
                        "`<x-{name}>` has no anonymous component template: it is probably a class component (`App\\View\\Components`), which needs a Rust `Component` or a template under `components/`"
                    ),
                ),
            };
            if !exists {
                issues.push(Issue {
                    line: reference.line,
                    column: reference.column,
                    severity: Severity::Manual,
                    construct: if reference.kind == "view" {
                        name.to_owned()
                    } else {
                        format!("<x-{name}>")
                    },
                    message,
                });
            }
        }
        issues.sort_by_key(|issue| (issue.line, issue.column));
        files.push(FileReport {
            file: display(root, &path),
            converted: migration.converted,
            issues,
        });
    }
    let count = |severity| {
        files
            .iter()
            .flat_map(|file| &file.issues)
            .filter(|issue| issue.severity == severity)
            .count()
    };
    Ok(Report {
        converted: files.iter().map(|file| file.converted).sum(),
        manual: count(Severity::Manual),
        warnings: count(Severity::Warning),
        files,
    })
}
