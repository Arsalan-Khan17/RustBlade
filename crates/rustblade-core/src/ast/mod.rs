//! The syntax tree of a parsed template.
//!
//! Spans point into the template's source. This module has no stability guarantee in 0.x.

use crate::diagnostics::Span;
use crate::expression::{Expr, ForeachHead};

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
    /// `@if`, `@unless`, `@isset` or `@empty(…)`, with any `@elseif` and `@else` branches.
    If {
        /// The branches in order; the first whose test passes renders.
        branches: Vec<Branch>,
        /// The `@else` branch.
        otherwise: Option<Vec<Node>>,
        /// The opening directive.
        span: Span,
    },
    /// `@switch` with its `@case`s and `@default`. There is no fall-through (decision D-7).
    Switch {
        /// The value compared with each case.
        subject: Expr,
        /// The cases in order.
        cases: Vec<Case>,
        /// The `@default` body.
        default: Option<Vec<Node>>,
        /// The opening directive.
        span: Span,
    },
    /// `@foreach` or `@forelse`.
    Foreach {
        /// What to loop over, and the names to bind.
        head: ForeachHead,
        /// The loop body.
        body: Vec<Node>,
        /// `@forelse`'s `@empty` branch, rendered when there is nothing to loop over.
        empty: Option<Vec<Node>>,
        /// The opening directive.
        span: Span,
    },
    /// `@break` or `@break(condition)`: leaves the innermost loop or `@switch`.
    Break {
        /// The condition, if any.
        when: Option<Expr>,
        /// The directive.
        span: Span,
    },
    /// `@continue` or `@continue(condition)`: starts the next iteration of the innermost loop.
    Continue {
        /// The condition, if any.
        when: Option<Expr>,
        /// The directive.
        span: Span,
    },
    /// `@class`, `@style`, `@checked` and the other attribute directives.
    Attribute {
        /// Which directive.
        kind: AttributeKind,
        /// Its argument.
        expr: Expr,
        /// The directive.
        span: Span,
    },
    /// `@json(value)`.
    Json {
        /// The value.
        expr: Expr,
        /// The directive.
        span: Span,
    },
    /// `@js(value)`.
    Js {
        /// The value.
        expr: Expr,
        /// The directive.
        span: Span,
    },
    /// `@method('PUT')`.
    Method {
        /// The HTTP method.
        expr: Expr,
        /// The directive.
        span: Span,
    },
}

/// One branch of an [`If`](Node::If).
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    /// When the branch renders.
    pub test: Test,
    /// What it renders.
    pub body: Vec<Node>,
}

/// The test of a branch.
#[derive(Clone, Debug, PartialEq)]
pub enum Test {
    /// `@if` and `@elseif`: the value is truthy.
    Truthy(Expr),
    /// `@unless`: the value is falsy.
    Falsy(Expr),
    /// `@isset`: the value is defined and not null.
    Isset(Expr),
    /// `@empty(…)`: the value is missing or falsy.
    Empty(Expr),
}

/// One `@case` of a [`Switch`](Node::Switch). Adjacent cases with no body share one.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    /// The values that select this case.
    pub values: Vec<Expr>,
    /// What it renders.
    pub body: Vec<Node>,
}

/// Which attribute directive an [`Attribute`](Node::Attribute) node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeKind {
    /// `@class({ 'name': condition })`.
    Class,
    /// `@style({ 'property: value': condition })`.
    Style,
    /// `@checked(condition)`.
    Checked,
    /// `@selected(condition)`.
    Selected,
    /// `@disabled(condition)`.
    Disabled,
    /// `@readonly(condition)`.
    Readonly,
    /// `@required(condition)`.
    Required,
}

impl AttributeKind {
    /// The attribute's name, for the boolean attributes; `class` or `style` otherwise.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Style => "style",
            Self::Checked => "checked",
            Self::Selected => "selected",
            Self::Disabled => "disabled",
            Self::Readonly => "readonly",
            Self::Required => "required",
        }
    }
}
