//! The syntax tree of a parsed template.
//!
//! Spans point into the template's source. This module has no stability guarantee in 0.x.

use crate::diagnostics::Span;
use crate::expression::Expr;

/// A node of a template.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Node {
    /// Literal text, copied to the output.
    Text(Span),
    /// `{{ expr }}` (escaped) or `{!! expr !!}` (`raw`).
    Echo {
        /// The expression to print.
        expr: Expr,
        /// Whether this is a raw echo, `{!! !!}`.
        raw: bool,
        /// The whole echo, including delimiters.
        span: Span,
    },
}
