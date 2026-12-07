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
//! Templates have Blade's directives:
//! - conditionals and loops with `loop`;
//! - `@class`, `@style`, `@json` and `@js`;
//! - includes, layouts, stacks and fragments;
//! - `<x-…>` components with props, slots and attribute bags, and Rust-backed [`Component`]s.
//!
//! Expressions are Rust-native, with Rust's std methods on values (`name.to_uppercase()`,
//! `items.len()`) and `format(..)` as Rust's `format!`.
//!
//! The [syntax](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/SYNTAX.md) and
//! [Blade compatibility](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/COMPATIBILITY.md)
//! documents cover every construct.

// The README's Rust examples are compiled (and, unless `no_run`, run) as doctests, so the
// crates.io page can't drift from the API.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

// So are docs/GUIDE.md's, which use only this crate.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/GUIDE.md")]
struct GuideDoctests;

mod cache;
pub mod compiled;
mod components;
mod context;
mod engine;
mod error;
mod format;
pub(crate) mod gate;
mod helpers;
mod loader;
mod renderer;
pub(crate) mod routes;

pub use cache::DEFAULT_CACHE_CAPACITY;
pub use components::Component;
pub use context::{Context, SerializeError, to_value};
pub use engine::{
    Builder, DEFAULT_MAX_DEPTH, DEFAULT_MAX_LOOP_ITERATIONS, DEFAULT_MAX_OUTPUT_BYTES, Escape,
    RawOutput, RenderRequest, RustBlade,
};
pub use error::{Error, ErrorKind};
pub use gate::{GATE_VARIABLE, Gate};
pub use helpers::HelperFn;
pub use loader::{
    DEFAULT_MAX_TEMPLATE_BYTES, EXTENSION, FileSystemLoader, InvalidName, LoadError, Loader,
    MemoryLoader, Source, Stamp, ViewName,
};
pub use routes::Routes;

/// `route(…)` in a compiled template, with Blade's one to three arguments.
#[doc(hidden)]
#[macro_export]
macro_rules! __route {
    ($name:expr $(,)?) => {
        $crate::compiled::route($name, $crate::compiled::RouteArgs::to_route_value(()), true)
    };
    ($name:expr, $parameters:expr $(,)?) => {
        $crate::compiled::route(
            $name,
            $crate::compiled::RouteArgs::to_route_value($parameters),
            true,
        )
    };
    ($name:expr, $parameters:expr, $absolute:expr $(,)?) => {
        $crate::compiled::route(
            $name,
            $crate::compiled::RouteArgs::to_route_value($parameters),
            $absolute,
        )
    };
}
pub use rustblade_core::component::{AttributeBag, Slot};
pub use rustblade_core::{Html, Map, MapIntoIter, MapIter, Value, escape_html};

/// The trait compiled templates implement; see [`compiled`].
pub use compiled::Template;
/// `#[derive(Template)]`: compiles a `.blade.rs` template into Rust (feature `derive`).
#[cfg(feature = "derive")]
pub use rustblade_macros::Template;
/// `view!("users.index", users = &users)`: renders a compiled template with the variables
/// given, like Blade's `view('users.index', compact('users'))` (feature `derive`).
#[cfg(feature = "derive")]
pub use rustblade_macros::view;
