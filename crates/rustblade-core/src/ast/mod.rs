//! The syntax tree of a parsed template.
//!
//! Spans point into the template's source. This module has no stability guarantee in 0.x.

use crate::diagnostics::Span;
use crate::expression::{Expr, ForHead, ForeachHead, Statement};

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
    /// `@code(…)` or `@code … @endcode` (0.7): assignments, in order.
    Code {
        /// The statements.
        statements: Vec<Statement>,
        /// The directive, through `@endcode`.
        span: Span,
    },
    /// `@for(name in source)` … `@endfor` (0.7), with Rust's syntax.
    For {
        /// The loop variable and what to loop over.
        head: ForHead,
        /// The loop body.
        body: Vec<Node>,
        /// The opening directive.
        span: Span,
    },
    /// `@while(condition)` … `@endwhile` (0.7).
    While {
        /// The condition, tested before each iteration.
        condition: Expr,
        /// The loop body.
        body: Vec<Node>,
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
    /// `@include` and its variants.
    Include {
        /// Which variant.
        kind: IncludeKind,
        /// The arguments, already checked for count: `[name, data?]` for `@include`,
        /// `@includeIf` and `@includeFirst` (whose name is a list); `[condition, name, data?]`
        /// for `@includeWhen` and `@includeUnless`.
        args: Vec<Expr>,
        /// The directive.
        span: Span,
    },
    /// `@extends('layout')` or `@extends('layout', { data })`. Only at the top level of a
    /// template, at most once.
    Extends {
        /// The layout's name.
        name: Expr,
        /// Data for the layout, over the child's variables, as in Blade.
        data: Option<Expr>,
        /// The directive.
        span: Span,
    },
    /// `@section('name') … @endsection`, `@section('name') … @show`, or
    /// `@section('name', value)`.
    Section {
        /// The section's name.
        name: Expr,
        /// Its content.
        body: SectionBody,
        /// Whether it ends with `@show`, yielding the section where it is defined.
        show: bool,
        /// The opening directive.
        span: Span,
    },
    /// `@section('name') … @append` or `@section('name') … @overwrite`, Blade's other two
    /// ways to end a section block (`@stop` is `@endsection`, a [`Section`](Node::Section)).
    SectionClosedBy {
        /// The section's name.
        name: Expr,
        /// Its content.
        body: Vec<Node>,
        /// How it ends.
        close: SectionClose,
        /// The opening directive.
        span: Span,
    },
    /// `@yield('name')` or `@yield('name', default)`.
    Yield {
        /// The section's name.
        name: Expr,
        /// The value printed (escaped) when the section is missing.
        default: Option<Expr>,
        /// The directive.
        span: Span,
    },
    /// `@parent`, inside a section: the parent layout's content for the same section.
    Parent {
        /// The directive.
        span: Span,
    },
    /// `@push`, `@prepend`, their `Once` variants, and `@pushIf`.
    Push {
        /// The stack's name.
        stack: Expr,
        /// Whether the content goes before earlier pushes.
        prepend: bool,
        /// For `@pushOnce`/`@prependOnce`: the key that identifies the content, when given.
        /// `Some(None)` means "once, keyed by this directive's position".
        once: Option<Option<Expr>>,
        /// For `@pushIf`: the condition.
        when: Option<Expr>,
        /// The content.
        body: Vec<Node>,
        /// The opening directive.
        span: Span,
    },
    /// `@stack('name')`: where pushed content is printed, once the whole render is done.
    Stack {
        /// The stack's name.
        name: Expr,
        /// The directive.
        span: Span,
    },
    /// `@once … @endonce`: rendered only the first time in a render.
    Once {
        /// The content.
        body: Vec<Node>,
        /// The opening directive.
        span: Span,
    },
    /// `<x-name …>…</x-name>` or `<x-name … />`.
    Component {
        /// Which component.
        name: ComponentName,
        /// The tag's attributes, in order.
        attrs: Vec<Attr>,
        /// The content between the tags: the default slot plus any `<x-slot>`s. `None` for a
        /// self-closing tag.
        body: Option<Vec<Node>>,
        /// The opening tag.
        span: Span,
    },
    /// `<x-slot:name …>…</x-slot>` or `<x-slot name="name">…</x-slot>`, inside a component.
    Slot {
        /// The slot's variable name, camel-cased (`user-info` becomes `userInfo`).
        name: String,
        /// The slot tag's attributes.
        attrs: Vec<Attr>,
        /// The slot's content.
        body: Vec<Node>,
        /// The opening tag.
        span: Span,
    },
    /// `@component('view', data?) … @endcomponent` and `@componentFirst([views], data?) …
    /// @endComponentFirst`: Blade's directive form of a component. The view renders in a scope
    /// of its own with the data, `slot` (the trimmed content) and the named slots, as Laravel's
    /// `ManagesComponents`.
    DirectiveComponent {
        /// `@componentFirst`: the first argument is a list of views, the first that exists.
        first: bool,
        /// `[view or views, data?]`.
        args: Vec<Expr>,
        /// The content, including `@slot`s.
        body: Vec<Node>,
        /// The directive.
        span: Span,
    },
    /// `@slot('name') … @endslot`, `@slot('name', null, { attributes })` with a body, or
    /// `@slot('name', value)` without one, inside a directive component.
    DirectiveSlot {
        /// `[name, value?, attributes?]`.
        args: Vec<Expr>,
        /// The content; `None` for `@slot('name', value)`.
        body: Option<Vec<Node>>,
        /// The directive.
        span: Span,
    },
    /// `@each(view, data, iterator, empty?)`: `view` once per item of `data`, in a scope of
    /// its own holding `key` and the item named `iterator`, as Laravel's `renderEach`; when
    /// `data` is empty, the `empty` view, or the text after `raw|`.
    Each {
        /// `[view, data, iterator, empty?]`.
        args: Vec<Expr>,
        /// The directive.
        span: Span,
    },
    /// A directive the host registered (decision R-6).
    Custom {
        /// Its name, without `@`.
        name: String,
        /// What it does.
        kind: crate::directives::CustomKind,
        /// The arguments; exactly one for [`CustomKind::Assign`].
        ///
        /// [`CustomKind::Assign`]: crate::directives::CustomKind::Assign
        args: Vec<Expr>,
        /// The whole directive.
        span: Span,
    },
    /// `@props([required], { defaults })`, at the top of a component.
    Props {
        /// Props without defaults, which callers must pass.
        required: Vec<String>,
        /// Props with defaults.
        defaults: Vec<(String, Expr)>,
        /// The directive.
        span: Span,
    },
    /// `@fragment('name') … @endfragment`: renders in place, and can be rendered alone, as
    /// Laravel Rust's `View::fragment` asks.
    Fragment {
        /// The fragment's name.
        name: Expr,
        /// Its content.
        body: Vec<Node>,
        /// The opening directive.
        span: Span,
    },
    /// `@error('field') … @enderror` and `@session('key') … @endsession`: calls a helper, and
    /// when it returns something other than null, renders the body with the result bound to a
    /// variable (`message` or `value`), as in Blade.
    Bind {
        /// The helper to call: `error` or `session`.
        helper: String,
        /// Its arguments.
        args: Vec<Expr>,
        /// The variable the result is bound to.
        var: String,
        /// Rendered when the result isn't null.
        body: Vec<Node>,
        /// The `@else` branch.
        otherwise: Option<Vec<Node>>,
        /// The opening directive.
        span: Span,
    },
    /// `@aware([names], { defaults })`: values from the nearest parent component that has them.
    Aware {
        /// The names, each with its default when one is given.
        entries: Vec<(String, Option<Expr>)>,
        /// The directive.
        span: Span,
    },
}

/// A component's name: written in the tag, or computed by `<x-dynamic-component>`.
#[derive(Clone, Debug, PartialEq)]
pub enum ComponentName {
    /// `<x-alert>`: `alert`. May hold dots and a `namespace::` prefix.
    Static(String),
    /// `<x-dynamic-component :component="expr">`.
    Dynamic(Expr),
}

/// One attribute written on a component or slot tag.
#[derive(Clone, Debug, PartialEq)]
pub enum Attr {
    /// `name="text {{ interpolated }}"`, or a bare `name` (`value` is `None`, meaning `true`).
    /// `::name="text"` arrives here as the literal attribute `:name`.
    Literal {
        /// The attribute's name, as written.
        name: String,
        /// The value's parts, or `None` for a bare attribute.
        value: Option<Vec<Interp>>,
        /// The whole attribute.
        span: Span,
    },
    /// `:name="expression"`.
    Bound {
        /// The attribute's name, without the colon.
        name: String,
        /// The expression.
        expr: Expr,
        /// The whole attribute.
        span: Span,
    },
    /// `{{ attributes }}` inside the tag: forwards an attribute bag's attributes.
    Forward {
        /// The expression, which must be an attribute bag.
        expr: Expr,
        /// The echo.
        span: Span,
    },
}

/// A part of a literal attribute value.
#[derive(Clone, Debug, PartialEq)]
pub enum Interp {
    /// Literal text.
    Text(Span),
    /// `{{ expression }}`.
    Echo(Expr),
}

/// The content of a [`Section`](Node::Section).
#[derive(Clone, Debug, PartialEq)]
pub enum SectionBody {
    /// `@section('name') … @endsection`.
    Block(Vec<Node>),
    /// `@section('name', value)`: the value, escaped.
    Inline(Expr),
}

/// Which `@include` variant an [`Include`](Node::Include) is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncludeKind {
    /// `@include(name, data?)`: a missing view is an error.
    Include,
    /// `@includeIf(name, data?)`: a missing view renders nothing.
    IncludeIf,
    /// `@includeWhen(condition, name, data?)`.
    IncludeWhen,
    /// `@includeUnless(condition, name, data?)`.
    IncludeUnless,
    /// `@includeFirst([names], data?)`: the first view that exists.
    IncludeFirst,
}

/// How a [`SectionClosedBy`](Node::SectionClosedBy) ends, as Laravel's `ManagesLayouts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SectionClose {
    /// `@append`: the content is added after the section's content so far
    /// (`appendSection`).
    Append,
    /// `@overwrite`: the content replaces the section's content so far
    /// (`stopSection(true)`).
    Overwrite,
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
    /// `@isset(a, b, …)`: every value is defined and not null, as PHP's `isset`.
    Isset(Vec<Expr>),
    /// `@empty(…)`: the value is missing or falsy.
    Empty(Expr),
    /// `@hasSection('name')`: a section with this name has been defined.
    HasSection(Expr),
    /// `@sectionMissing('name')`: no section with this name has been defined.
    SectionMissing(Expr),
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
