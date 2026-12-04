//! Finding templates in a view directory, and writing migrated files.

use std::io;
use std::path::{Path, PathBuf};

use crate::migrate::{Migration, Options, Target, migrate_with};

/// Every file under `root` whose name ends with `suffix`, sorted. Symbolic links aren't followed.
///
/// # Errors
///
/// Fails if a directory can't be read.
pub fn find(root: &Path, suffix: &str) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(suffix))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// `path` relative to `root`, with `/` separators.
#[must_use]
pub fn display(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether a view named `name` (`layouts.app`) exists under `root`, as Blade or RustBlade.
#[must_use]
pub fn view_exists(root: &Path, name: &str) -> bool {
    let relative: PathBuf = name.split('.').collect();
    ["blade.php", "blade.rs"].iter().any(|extension| {
        let mut file = root.join(&relative).into_os_string();
        file.push(".");
        file.push(extension);
        Path::new(&file).is_file()
    })
}

/// Whether `<x-name>` has an anonymous component template under `root/components`, in any of
/// the places Blade looks: `name.blade.php`, `name/index.blade.php` or `name/name.blade.php`.
#[must_use]
pub fn component_exists(root: &Path, name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    [
        name.to_owned(),
        format!("{name}.index"),
        format!("{name}.{last}"),
    ]
    .iter()
    .any(|candidate| view_exists(root, &format!("components.{candidate}")))
}

/// The `.blade.rs` path beside a `.blade.php` file.
#[must_use]
pub fn target(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let stem = name.strip_suffix(".blade.php").unwrap_or(name);
    path.with_file_name(format!("{stem}.blade.rs"))
}

/// What happened to one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// Written.
    Written,
    /// Would be written (`--dry-run`).
    WouldWrite,
    /// A `.blade.rs` file is already there; pass `--force` to overwrite it.
    SkippedExisting,
    /// Something other than a regular file is at the `.blade.rs` path, such as a symbolic link
    /// or a directory. It is never written through, even with `--force`.
    SkippedNotAFile,
}

/// One migrated file.
#[derive(Clone, Debug, serde::Serialize)]
pub struct WriteResult {
    /// The `.blade.php` file, relative to the root.
    pub source: String,
    /// The `.blade.rs` file, relative to the root.
    pub target: String,
    /// What happened.
    pub outcome: Outcome,
    /// How many constructs were converted.
    pub converted: usize,
    /// How many places carry a `RUSTBLADE-TODO` comment.
    pub todo: usize,
    /// Whether the migrated file is valid RustBlade as written (for compiled templates: its
    /// template syntax; `cargo build` checks the Rust). Files with TODOs usually aren't
    /// until they are finished; `rustblade check` shows where.
    pub parses: bool,
}

/// Migrates every `.blade.php` file under `root`.
///
/// # Errors
///
/// Fails if a file can't be read or written.
pub fn migrate_dir(root: &Path, dry_run: bool, force: bool) -> io::Result<Vec<WriteResult>> {
    migrate_dir_with(root, dry_run, force, &Options::default())
}

/// Migrates every `.blade.php` file under `root` with `options`.
///
/// # Errors
///
/// Fails if a file can't be read or written.
pub fn migrate_dir_with(
    root: &Path,
    dry_run: bool,
    force: bool,
    options: &Options,
) -> io::Result<Vec<WriteResult>> {
    let kind = options.target;
    let mut results = Vec::new();
    for path in find(root, ".blade.php")? {
        let source = std::fs::read_to_string(&path)?;
        let Migration {
            output,
            issues,
            converted,
            ..
        } = migrate_with(&source, options);
        let target = target(&path);
        // `symlink_metadata` doesn't follow links, so a link at the target (even a dangling
        // one) is never written through to wherever it points.
        let outcome = match std::fs::symlink_metadata(&target) {
            Ok(metadata) if !metadata.file_type().is_file() => Outcome::SkippedNotAFile,
            Ok(_) if !force => Outcome::SkippedExisting,
            _ if dry_run => Outcome::WouldWrite,
            Ok(_) => {
                std::fs::write(&target, &output)?;
                Outcome::Written
            }
            Err(_) => {
                // `create_new` fails if anything appeared at the path since the check.
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                    .and_then(|mut file| std::io::Write::write_all(&mut file, output.as_bytes()))?;
                Outcome::Written
            }
        };
        results.push(WriteResult {
            source: display(root, &path),
            target: display(root, &target),
            outcome,
            converted,
            todo: issues
                .iter()
                .filter(|issue| issue.severity == crate::Severity::Manual)
                .count(),
            parses: match kind {
                Target::Runtime => rustblade_core::parser::parse(&output).is_ok(),
                // The expressions are Rust, checked when the crate builds; the template's own
                // syntax is read by RustBlade's lexer, as `view!` reads it.
                Target::Compiled => rustblade_core::lexer::tokenize(&output).is_ok(),
            },
        });
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_and_display() {
        assert_eq!(
            target(Path::new("a/b/home.blade.php")),
            Path::new("a/b/home.blade.rs")
        );
        assert_eq!(
            display(
                Path::new("root"),
                &Path::new("root").join("a").join("b.blade.php")
            ),
            "a/b.blade.php"
        );
    }
}
