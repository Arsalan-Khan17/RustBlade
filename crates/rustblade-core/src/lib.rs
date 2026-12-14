//! The language core of [RustBlade](https://github.com/Arsalan-Khan17/RustBlade): lexer, parser,
//! AST, expression language, evaluator, values and diagnostics.
//!
//! This crate has no framework dependencies. **It is internal** (decision R-3 in
//! `docs/ROADMAP.md`): applications should depend on the `rustblade` crate, which re-exports
//! the types meant for them (`Value`, `Map`, `Html`, `AttributeBag`, `Slot`, `escape_html`).
//! Everything else here, in particular the AST, may change in any release, including 1.x
//! minor releases. Its version moves in lock-step with `rustblade`.

pub mod ast;
pub mod component;
pub mod diagnostics;
pub mod directives;
pub mod evaluator;
pub mod expression;
mod html;
pub mod json;
pub mod lexer;
pub mod number;
pub mod parser;
#[cfg(feature = "serde")]
mod serde_impls;
mod std_methods;
mod value;

pub use diagnostics::{Diagnostic, DiagnosticKind, Location, Span};
pub use html::{Html, escape_html, escape_html_into};
#[cfg(feature = "serde")]
pub use serde_impls::HTML_SERDE_NAME;
pub use value::{Map, MapIntoIter, MapIter, Value};
