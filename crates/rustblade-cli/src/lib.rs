//! The `rustblade` command-line tool, as a library so it can be tested.
//!
//! **The stable interface is the command** (its subcommands, flags, exit codes and `--json`
//! output), not this library, which may change in any release (`docs/API.md`).
//!
//! - [`check`]: parses `.blade.rs` templates and reports errors with their locations, plus
//!   warnings for patterns that are valid but probably wrong.
//! - [`report`]: reads a Laravel `.blade.php` view directory and says what converts
//!   automatically, what needs manual work and why.
//! - [`migrate`](mod@migrate): writes `.blade.rs` files beside the originals, keeping and
//!   marking what it can't convert.
//!
//! The Blade reader follows Laravel's own scanning rules, but it never runs PHP: it converts a
//! documented subset of PHP expressions (`docs/MIGRATION.md`) and refuses the rest.

mod blade;
pub mod check;
pub mod migrate;
mod php;
pub mod project;
pub mod report;

pub use check::{Finding, check_dir, check_source};
pub use migrate::{Issue, Migration, Severity, migrate};
pub use project::{Outcome, WriteResult, migrate_dir};
pub use report::{FileReport, Report, report_dir};
