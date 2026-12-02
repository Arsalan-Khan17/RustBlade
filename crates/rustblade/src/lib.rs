//! **RustBlade**: a Blade-inspired template engine with Rust-native expressions.
//!
//! Templates use the `.blade.rs` extension and familiar Blade syntax. Data comes from Rust
//! through [`serde::Serialize`], and every value printed with `{{ }}` is HTML-escaped.
//!
//! ```no_run
//! use rustblade::{RustBlade, context};
//!
//! // resources/views/welcome.blade.rs:  <h1>Hello, {{ user.name }}</h1>
//! let engine = RustBlade::new("resources/views");
//!
//! #[derive(serde::Serialize)]
//! struct User { name: String }
//!
//! let user = User { name: "Ada".into() };
//! let html = engine.render("welcome", &context! { user })?;
//! # Ok::<(), rustblade::Error>(())
//! ```
//!
//! This release (Milestone 1) supports text, `{{ }}`, `{!! !!}` and `{{-- --}}`, with
//! expressions made of variables, `.` property access, `[ ]` indexing, literals and
//! parentheses. See `docs/SYNTAX.md` and `docs/COMPATIBILITY.md` for what is planned.

mod context;
mod engine;
mod error;
mod loader;
mod renderer;

pub use context::{Context, SerializeError, to_value};
pub use engine::{Builder, DEFAULT_MAX_OUTPUT_BYTES, Escape, RawOutput, RustBlade};
pub use error::{Error, ErrorKind};
pub use loader::{
    DEFAULT_MAX_TEMPLATE_BYTES, EXTENSION, FileSystemLoader, InvalidName, LoadError, Loader,
    MemoryLoader, Source, ViewName,
};
pub use rustblade_core::{Html, Map, Value, escape_html};
