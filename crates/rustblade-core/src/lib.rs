//! The language core of [RustBlade](https://github.com/Arsalan-Khan17/RustBlade): lexer, parser,
//! AST, expression language, evaluator, values and diagnostics.
//!
//! This crate has no framework dependencies. Applications should depend on the `rustblade`
//! crate instead: the types here, in particular the AST, carry **no stability guarantee** in
//! 0.x releases.

pub mod ast;
pub mod component;
pub mod diagnostics;
pub mod directives;
pub mod evaluator;
pub mod expression;
mod html;
pub mod json;
pub mod lexer;
pub mod parser;
#[cfg(feature = "serde")]
mod serde_impls;
mod std_methods;
mod value;

pub use diagnostics::{Diagnostic, DiagnosticKind, Location, Span};
pub use html::{Html, escape_html, escape_html_into};
#[cfg(feature = "serde")]
pub use serde_impls::HTML_SERDE_NAME;
pub use value::{Map, Value};
