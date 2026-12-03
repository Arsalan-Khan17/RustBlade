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
//! This release (Milestone 2) supports echoes, comments, conditionals (`@if`, `@unless`,
//! `@isset`, `@empty`, `@switch`), loops (`@foreach`, `@forelse`) with Blade's `loop`
//! metadata, `@class`, `@style`, the boolean attribute directives, `@json`, `@js`, `@method`,
//! escapes and `@verbatim`, and the full expression language. See `docs/SYNTAX.md` and
//! `docs/COMPATIBILITY.md`.

mod cache;
mod components;
mod context;
mod engine;
mod error;
mod format;
mod helpers;
mod loader;
mod renderer;

pub use cache::DEFAULT_CACHE_CAPACITY;
pub use components::Component;
pub use context::{Context, SerializeError, to_value};
pub use engine::{
    Builder, DEFAULT_MAX_DEPTH, DEFAULT_MAX_LOOP_ITERATIONS, DEFAULT_MAX_OUTPUT_BYTES, Escape,
    RawOutput, RenderRequest, RustBlade,
};
pub use error::{Error, ErrorKind};
pub use helpers::HelperFn;
pub use loader::{
    DEFAULT_MAX_TEMPLATE_BYTES, EXTENSION, FileSystemLoader, InvalidName, LoadError, Loader,
    MemoryLoader, Source, Stamp, ViewName,
};
pub use rustblade_core::component::{AttributeBag, Slot};
pub use rustblade_core::{Html, Map, MapIntoIter, MapIter, Value, escape_html};
