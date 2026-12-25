//! Builds the [`Node`] tree from the lexer's tokens.

mod tags;

use std::cell::RefCell;

use crate::ast::{
    Attr, AttributeKind, Branch, Case, ComponentName, IncludeKind, Interp, Node, SectionBody,
    SectionClose, Test,
};
use crate::component::camel;
use crate::diagnostics::{Diagnostic, Span, locate};
use crate::directives::{self, ConditionForm, CustomDirectives, CustomKind, Support};
use crate::expression::{
    Expr, ForHead, ForSource, ForeachHead, Literal, parse_arguments, parse_expression, parse_for,
    parse_foreach, parse_statements,
};
use crate::lexer::{Token, TokenKind, tokenize_with};

/// The deepest nesting of directive blocks a template may have. Measured: parsing 32 nested
/// blocks plus a 31-deep expression needs about 735 KiB of stack in a debug build and
/// 143 KiB in a release build (docs/SECURITY.md §6).
pub const MAX_NESTING: usize = 32;

/// Parses a template.
///
/// # Errors
///
/// Fails with a [syntax](crate::DiagnosticKind::Syntax) diagnostic at the first error.
pub fn parse(source: &str) -> Result<Vec<Node>, Diagnostic> {
    parse_with(source, &CustomDirectives::new())
}

/// [`parse`] with the host's custom directives (decision R-6).
///
/// # Errors
///
/// As [`parse`].
pub fn parse_with(source: &str, custom: &CustomDirectives) -> Result<Vec<Node>, Diagnostic> {
    let mut parser = Parser::new(source, custom, tokenize_with(source, custom)?, false);
    let (nodes, _) = parser.block(&[])?;
    Ok(nodes)
}

/// [`parse_with`] that doesn't stop at the first error, for tools such as `rustblade check`:
/// every syntax error it can find independently, in source order.
///
/// After an error it carries on. A bad expression or argument list is replaced with a
/// placeholder, so the block it opens still parses and its `@end…` isn't reported as well;
/// any other bad directive or tag is skipped. A lexer error, such as an unterminated `{{`, is
/// the only error reported, because the rest of the template can't be split into tokens.
///
/// # Errors
///
/// The errors, when there is at least one.
pub fn parse_recovering(
    source: &str,
    custom: &CustomDirectives,
) -> Result<Vec<Node>, Vec<Diagnostic>> {
    let tokens = tokenize_with(source, custom).map_err(|error| vec![error])?;
    let mut parser = Parser::new(source, custom, tokens, true);
    let result = parser.block(&[]);
    let mut errors = parser.errors.into_inner();
    match result {
        Ok((nodes, _)) if errors.is_empty() => return Ok(nodes),
        Ok(_) => {}
        Err(error) => errors.push(error),
    }
    errors.sort_by_key(|error| (error.span.start, error.span.end));
    errors.dedup_by(|a, b| a.span == b.span && a.message == b.message);
    Err(errors)
}

/// A null literal standing in for an expression that didn't parse, while recovering.
fn placeholder(span: Span) -> Expr {
    Expr::Literal {
        value: Literal::Null,
        span,
    }
}

/// The text a span covers.
#[must_use]
pub fn text(source: &str, span: Span) -> &str {
    &source[span.start..span.end]
}

struct Parser<'s> {
    source: &'s str,
    custom: &'s CustomDirectives,
    tokens: Vec<Token>,
    pos: usize,
    /// The blocks currently open, for messages: the directive's name and span.
    open: Vec<(&'s str, Span)>,
    loops: usize,
    switches: usize,
    /// How many `@section` blocks are open, for `@parent`.
    sections: usize,
    /// Whether the template has an `@extends`.
    extends: bool,
    /// The names of the component and slot tags currently open, innermost last.
    closing: Vec<String>,
    /// How many `@component` blocks are open, for `@slot`.
    directive_components: usize,
    /// How many components are open, for `<x-slot>`.
    components: usize,
    /// Whether to record errors and carry on ([`parse_recovering`]) rather than stop.
    recovering: bool,
    /// The errors recorded while recovering.
    errors: RefCell<Vec<Diagnostic>>,
}

/// What ended a block: the terminator's key (its name, or `empty:bare` for `@empty` without
/// arguments) and its token.
type Stop<'s> = Option<(&'s str, Token)>;

impl<'s> Parser<'s> {
    fn new(
        source: &'s str,
        custom: &'s CustomDirectives,
        tokens: Vec<Token>,
        recovering: bool,
    ) -> Self {
        Self {
            source,
            custom,
            tokens,
            pos: 0,
            open: Vec::new(),
            loops: 0,
            switches: 0,
            sections: 0,
            extends: false,
            closing: Vec::new(),
            components: 0,
            directive_components: 0,
            recovering,
            errors: RefCell::new(Vec::new()),
        }
    }

    /// While recovering, records an error and goes on with `placeholder()`; otherwise returns
    /// the error.
    fn recover<T>(
        &self,
        result: Result<T, Diagnostic>,
        placeholder: impl FnOnce() -> T,
    ) -> Result<T, Diagnostic> {
        match result {
            Err(error) if self.recovering => {
                self.errors.borrow_mut().push(error);
                Ok(placeholder())
            }
            other => other,
        }
    }

    /// Adds a node to `nodes`; while recovering, a failed node is recorded and left out.
    fn keep(
        &self,
        node: Result<Node, Diagnostic>,
        nodes: &mut Vec<Node>,
    ) -> Result<(), Diagnostic> {
        if let Some(node) = self.recover(node.map(Some), || None)? {
            nodes.push(node);
        }
        Ok(())
    }

    /// Where `tags` records attribute errors while recovering.
    fn sink(&self) -> Option<&RefCell<Vec<Diagnostic>>> {
        self.recovering.then_some(&self.errors)
    }

    fn name(&self, token: &Token) -> &'s str {
        text(self.source, token.inner)
    }

    fn key(&self, token: &Token) -> &'s str {
        let name = self.name(token);
        if name == "empty" && token.args.is_none() {
            return "empty:bare";
        }
        match directives::lookup(name) {
            Some(spec) => spec.name,
            // A custom condition's `@else…` and `@end…` continue or close its block.
            None => match self.custom.condition_form(name) {
                Some((_, ConditionForm::Else | ConditionForm::End)) => name,
                _ => "",
            },
        }
    }

    fn expression(&self, token: &Token) -> Result<Expr, Diagnostic> {
        let result = match token.args {
            Some(args) => parse_expression(self.source, args),
            None => Err(Diagnostic::syntax(
                format!("`@{}` needs an argument", self.name(token)),
                token.span,
            )),
        };
        self.recover(result, || placeholder(token.span))
    }

    /// Parses a directive's argument list and checks how many arguments there are.
    fn arguments(&self, token: &Token, min: usize, max: usize) -> Result<Vec<Expr>, Diagnostic> {
        let placeholders = |count: usize| (0..count).map(|_| placeholder(token.span)).collect();
        let mut args = match token.args {
            Some(args) => self.recover(parse_arguments(self.source, args), || placeholders(min))?,
            None => Vec::new(),
        };
        if (min..=max).contains(&args.len()) {
            return Ok(args);
        }
        let expected = match (min, max) {
            (1, 1) => "1 argument".to_owned(),
            (1, usize::MAX) => "at least 1 argument".to_owned(),
            (min, usize::MAX) => format!("at least {min} arguments"),
            (min, max) if min == max => format!("{min} arguments"),
            (min, max) if max == min + 1 => format!("{min} or {max} arguments"),
            (min, max) => format!("{min} to {max} arguments"),
        };
        let error = Diagnostic::syntax(
            format!(
                "`@{}` takes {expected}, not {}",
                self.name(token),
                args.len()
            ),
            token.span,
        );
        // While recovering, go on with as many arguments as the directive takes.
        let count = args.len().clamp(min, max);
        args.truncate(count);
        let missing = count - args.len();
        args.extend::<Vec<Expr>>(placeholders(missing));
        self.recover(Err(error), || args)
    }

    /// `@json(value)` / `@js(value)`: one value, no flags or depth. RustBlade's `@json` and
    /// `@js` always use the script-safe escaping Laravel's `JSON_HEX_*` flags give, so there is
    /// no flags argument to pass; `JSON_PRETTY_PRINT` and a depth aren't supported (decision;
    /// `docs/COMPATIBILITY.md`). Extra arguments are an error that says so, instead of the
    /// generic "unexpected `,`".
    fn json_argument(&self, token: &Token) -> Result<Expr, Diagnostic> {
        let name = self.name(token);
        let Some(args) = token.args else {
            return self.recover(
                Err(Diagnostic::syntax(
                    format!("`@{name}` needs a value"),
                    token.span,
                )),
                || placeholder(token.span),
            );
        };
        let parsed = self.recover(parse_arguments(self.source, args), || {
            vec![placeholder(args)]
        })?;
        if parsed.len() > 1 {
            let error = Diagnostic::syntax(
                format!(
                    "`@{name}` takes one value, not {} (RustBlade's `@{name}` has no flags or depth)",
                    parsed.len()
                ),
                token.span,
            )
            .with_help(format!(
                "drop the flags: `@{name}` always uses the script-safe escaping Laravel's `JSON_HEX_*` flags give, and `JSON_PRETTY_PRINT` and a depth aren't supported (`rustblade migrate` drops them)"
            ));
            return self.recover(Err(error), || parsed.into_iter().next().unwrap());
        }
        Ok(parsed
            .into_iter()
            .next()
            .unwrap_or_else(|| placeholder(args)))
    }

    fn line(&self, span: Span) -> usize {
        locate(self.source, span.start).line
    }

    /// Parses nodes until a directive whose key is in `stops`, which is consumed and returned,
    /// or the end of the template.
    fn block(&mut self, stops: &[&str]) -> Result<(Vec<Node>, Stop<'s>), Diagnostic> {
        let mut nodes = Vec::new();
        while let Some(token) = self.tokens.get(self.pos).copied() {
            self.pos += 1;
            match token.kind {
                TokenKind::Text => nodes.push(Node::Text(token.span)),
                TokenKind::Comment => {}
                TokenKind::Echo | TokenKind::RawEcho => {
                    let node = self.echo(&token);
                    self.keep(node, &mut nodes)?;
                }
                TokenKind::Tag => {
                    let tag = match tags::parse_tag(self.source, &token, self.sink()) {
                        Ok(tag) => tag,
                        Err(error) => {
                            self.keep(Err(error), &mut nodes)?;
                            continue;
                        }
                    };
                    if tag.closing {
                        if stops.contains(&"tag:close") && self.closes_innermost(&tag.name) {
                            return Ok((nodes, Some(("tag:close", token))));
                        }
                        let error = self.unexpected_close(&tag.name, token.span);
                        self.keep(Err(error), &mut nodes)?;
                        continue;
                    }
                    let node = if tag.name == "slot" || tag.name.starts_with("slot:") {
                        self.slot(tag)
                    } else {
                        self.component(tag)
                    };
                    self.keep(node, &mut nodes)?;
                }
                TokenKind::Directive => {
                    let key = self.key(&token);
                    if stops.contains(&key) {
                        return Ok((nodes, Some((key, token))));
                    }
                    let node = self.directive(&token, stops);
                    self.keep(node, &mut nodes)?;
                }
            }
        }
        Ok((nodes, None))
    }

    fn echo(&self, token: &Token) -> Result<Node, Diagnostic> {
        let raw = token.kind == TokenKind::RawEcho;
        let expr = if text(self.source, token.inner).trim().is_empty() {
            let echo = if raw { "{!! !!}" } else { "{{ }}" };
            Err(Diagnostic::syntax(
                format!("empty `{echo}`: expected an expression"),
                token.span,
            ))
        } else {
            parse_expression(self.source, token.inner)
        };
        Ok(Node::Echo {
            expr: self.recover(expr, || placeholder(token.span))?,
            raw,
            span: token.span,
        })
    }

    /// Parses a nested block, tracking it for messages and the nesting limit.
    fn nested(
        &mut self,
        opener: &'s str,
        span: Span,
        stops: &[&str],
    ) -> Result<(Vec<Node>, Stop<'s>), Diagnostic> {
        if self.open.len() >= MAX_NESTING {
            return Err(Diagnostic::syntax(
                format!("blocks are nested more than {MAX_NESTING} levels deep"),
                span,
            ));
        }
        self.open.push((opener, span));
        let result = self.block(stops);
        self.open.pop();
        result
    }

    fn unclosed(&self, name: &str, closer: &str, span: Span) -> Diagnostic {
        Diagnostic::syntax(
            format!("`@{name}` is never closed: expected `@{closer}`"),
            span,
        )
    }

    /// Dispatches a directive. This function is on the parser's recursion path (block →
    /// directive → block), so it only dispatches: each directive's work lives in its own
    /// function, keeping this frame small. In a debug build a frame holds every arm's locals,
    /// and a fat frame here once overflowed the 1 MiB nesting test.
    fn directive(&mut self, token: &Token, stops: &[&str]) -> Result<Node, Diagnostic> {
        let Some(spec) = directives::lookup(self.name(token)) else {
            return self.custom_directive(token, stops);
        };
        if spec.support != Support::Yes {
            return Err(Self::unsupported(spec, token));
        }
        match spec.name {
            "if" => self.conditional(token, "if", Test::Truthy),
            "unless" => self.conditional(token, "unless", Test::Falsy),
            "isset" => {
                // Blade passes the arguments to PHP's `isset`, which takes several.
                let test = Test::Isset(self.arguments(token, 1, usize::MAX)?);
                self.conditional_from(token, "isset", test)
            }
            "empty" if token.args.is_some() => self.conditional(token, "empty", Test::Empty),
            "hasSection" => self.conditional(token, "hasSection", Test::HasSection),
            "sectionMissing" => self.conditional(token, "sectionMissing", Test::SectionMissing),
            "env" | "production" => self.environment(token, spec.name),
            "can" | "cannot" | "canany" | "auth" | "guest" => self.gate(token, spec.name),
            "component" | "componentFirst" => {
                let first = spec.name == "componentFirst";
                let closer = if first {
                    "endComponentFirst"
                } else {
                    "endcomponent"
                };
                let args = self.arguments(token, 1, 2)?;
                self.directive_components += 1;
                let result = self.nested(spec.name, token.span, &[closer]);
                self.directive_components -= 1;
                let (body, stop) = result?;
                if stop.is_none() {
                    return Err(self.unclosed(spec.name, closer, token.span));
                }
                Ok(Node::DirectiveComponent {
                    first,
                    args,
                    body,
                    span: token.span,
                })
            }
            "slot" => {
                if self.directive_components == 0 {
                    return Err(Diagnostic::syntax(
                        "`@slot` is only valid inside `@component`; in an `<x-…>` component, use `<x-slot>`",
                        token.span,
                    ));
                }
                let args = self.arguments(token, 1, 3)?;
                // As Laravel's `slot()`: two arguments, or a value other than `null`, set the
                // slot to that value; otherwise the slot is the content up to `@endslot`.
                let inline = args.len() == 2
                    || (args.len() == 3
                        && !matches!(
                            args[1],
                            Expr::Literal {
                                value: crate::expression::Literal::Null,
                                ..
                            }
                        ));
                let body = if inline {
                    None
                } else {
                    let (body, stop) = self.nested("slot", token.span, &["endslot"])?;
                    if stop.is_none() {
                        return Err(self.unclosed("slot", "endslot", token.span));
                    }
                    Some(body)
                };
                Ok(Node::DirectiveSlot {
                    args,
                    body,
                    span: token.span,
                })
            }
            "each" => Ok(Node::Each {
                args: self.arguments(token, 3, 4)?,
                span: token.span,
            }),
            "include" | "includeIf" | "includeWhen" | "includeUnless" | "includeFirst" => {
                self.include(token, spec.name)
            }
            "extends" => self.extends(token),
            "section" => self.section(token),
            "push" | "prepend" | "pushOnce" | "prependOnce" | "pushIf" => {
                self.push(token, spec.name)
            }
            "props" | "aware" => self.props(token, spec.name),
            "fragment" => self.fragment(token),
            "error" | "session" => self.bind(token, spec.name),
            "once" => self.once(token),
            "switch" => self.switch(token),
            "foreach" => self.foreach(token, false),
            "forelse" => self.foreach(token, true),
            "for" => self.for_loop(token),
            "while" => self.while_loop(token),
            "code" => self.code(token),
            "yield" | "parent" | "stack" | "csrf" | "vite" | "break" | "continue" | "class"
            | "style" | "checked" | "selected" | "disabled" | "readonly" | "required" | "json"
            | "js" | "method" => self.leaf(token, spec.name),
            _ => Err(self.unexpected(spec.name, token.span, stops)),
        }
    }

    #[inline(never)]
    fn unsupported(spec: &directives::Spec, token: &Token) -> Diagnostic {
        let name = spec.name;
        if spec.support == Support::Never {
            let help = if name == "php" || name == "endphp" {
                "write `@code(total = 0)` or `@code … @endcode`, with RustBlade assignments"
            } else {
                "compute values in Rust and pass them in the template's context"
            };
            Diagnostic::syntax(
                format!("`@{name}` is not supported: RustBlade templates don't run PHP"),
                token.span,
            )
            .with_help(help)
        } else {
            // `@lang` and `@choice`: translations aren't in 1.0 (decision of 2026-12-15).
            Diagnostic::syntax(
                format!("`@{name}` is not supported yet in this version of RustBlade"),
                token.span,
            )
            .with_help(
                "translations aren't in RustBlade 1.0: register a `__` helper with \
                 `Builder::helper` and write `{{ __('messages.welcome') }}`",
            )
        }
    }

    /// Directives without a body.
    #[inline(never)]
    /// A directive the host registered: the lexer only emits Blade's and these.
    fn custom_directive(&mut self, token: &Token, stops: &[&str]) -> Result<Node, Diagnostic> {
        let name = self.name(token);
        match self.custom.condition_form(name) {
            Some((base, ConditionForm::If)) => return self.custom_condition(token, base, false),
            Some((base, ConditionForm::Unless)) => return self.custom_condition(token, base, true),
            Some(_) => return Err(self.unexpected(name, token.span, stops)),
            None => {}
        }
        let kind = self
            .custom
            .get(name)
            .expect("the lexer only emits known directives");
        let args = match kind {
            CustomKind::Assign => self.arguments(token, 1, 1)?,
            _ => self.arguments(token, 0, usize::MAX)?,
        };
        Ok(Node::Custom {
            name: name.to_owned(),
            kind,
            args,
            span: token.span,
        })
    }

    fn leaf(&mut self, token: &Token, name: &'static str) -> Result<Node, Diagnostic> {
        let span = token.span;
        match name {
            "yield" => {
                let mut args = self.arguments(token, 1, 2)?.into_iter();
                Ok(Node::Yield {
                    name: args.next().expect("checked"),
                    default: args.next(),
                    span,
                })
            }
            "parent" => {
                if self.sections == 0 {
                    return Err(Diagnostic::syntax(
                        "`@parent` can only be used inside `@section`",
                        span,
                    ));
                }
                Ok(Node::Parent { span })
            }
            "stack" => Ok(Node::Stack {
                name: self.arguments(token, 1, 1)?.remove(0),
                span,
            }),
            // `@csrf` and `@vite(…)` print what the host's helpers return.
            "csrf" => Ok(Node::Echo {
                expr: Expr::Call {
                    name: "csrf_field".to_owned(),
                    args: Vec::new(),
                    span,
                },
                raw: true,
                span,
            }),
            "vite" => {
                let args = self.arguments(token, 1, 8)?;
                Ok(Node::Echo {
                    expr: Expr::Call {
                        name: "vite".to_owned(),
                        args,
                        span,
                    },
                    raw: true,
                    span,
                })
            }
            "break" | "continue" => {
                let is_break = name == "break";
                if self.loops == 0 && (!is_break || self.switches == 0) {
                    let place = if is_break {
                        "a loop or `@switch`"
                    } else {
                        "a loop"
                    };
                    return Err(Diagnostic::syntax(
                        format!("`@{name}` can only be used inside {place}"),
                        span,
                    ));
                }
                let when = token
                    .args
                    .map(|args| {
                        self.recover(parse_expression(self.source, args), || placeholder(args))
                    })
                    .transpose()?;
                Ok(if is_break {
                    Node::Break { when, span }
                } else {
                    Node::Continue { when, span }
                })
            }
            "json" => Ok(Node::Json {
                expr: self.json_argument(token)?,
                span,
            }),
            "js" => Ok(Node::Js {
                expr: self.json_argument(token)?,
                span,
            }),
            "method" => Ok(Node::Method {
                expr: self.expression(token)?,
                span,
            }),
            _ => {
                let kind = match name {
                    "class" => AttributeKind::Class,
                    "style" => AttributeKind::Style,
                    "checked" => AttributeKind::Checked,
                    "selected" => AttributeKind::Selected,
                    "disabled" => AttributeKind::Disabled,
                    "readonly" => AttributeKind::Readonly,
                    _ => AttributeKind::Required,
                };
                Ok(Node::Attribute {
                    kind,
                    expr: self.expression(token)?,
                    span,
                })
            }
        }
    }

    #[inline(never)]
    fn fragment(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let span = token.span;
        let name = self.arguments(token, 1, 1)?.remove(0);
        let (body, stop) = self.nested("fragment", span, &["endfragment"])?;
        if stop.is_none() {
            return Err(self.unclosed("fragment", "endfragment", span));
        }
        Ok(Node::Fragment { name, body, span })
    }

    /// `@error` and `@session`.
    #[inline(never)]
    fn bind(&mut self, token: &Token, name: &'static str) -> Result<Node, Diagnostic> {
        let span = token.span;
        let (helper, closer, var, max) = if name == "error" {
            ("error", "enderror", "message", 2)
        } else {
            ("session", "endsession", "value", 1)
        };
        let args = self.arguments(token, 1, max)?;
        let (body, stop) = self.nested(name, span, &["else", closer])?;
        let otherwise = match stop {
            None => return Err(self.unclosed(name, closer, span)),
            Some(("else", _)) => {
                let (otherwise, stop) = self.nested(name, span, &[closer])?;
                if stop.is_none() {
                    return Err(self.unclosed(name, closer, span));
                }
                Some(otherwise)
            }
            Some(_) => None,
        };
        Ok(Node::Bind {
            helper: helper.to_owned(),
            args,
            var: var.to_owned(),
            body,
            otherwise,
            span,
        })
    }

    #[inline(never)]
    fn once(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let span = token.span;
        let (body, stop) = self.nested("once", span, &["endonce"])?;
        if stop.is_none() {
            return Err(self.unclosed("once", "endonce", span));
        }
        Ok(Node::Once { body, span })
    }

    /// An error for a closing or branch directive that doesn't belong where it is.
    fn unexpected(&self, name: &str, span: Span, stops: &[&str]) -> Diagnostic {
        let message = if name == "empty" {
            "`@empty` without arguments belongs inside `@forelse`".to_owned()
        } else {
            format!("unexpected `@{name}`")
        };
        let help = match self.open.last() {
            Some((opener, opened)) if !stops.is_empty() => {
                let expected: Vec<String> = stops
                    .iter()
                    .map(|stop| format!("`@{}`", stop.trim_end_matches(":bare")))
                    .collect();
                format!(
                    "the `@{opener}` on line {} is still open; expected {}",
                    self.line(*opened),
                    expected.join(" or ")
                )
            }
            _ => "there is no open block here for it to continue or close".to_owned(),
        };
        Diagnostic::syntax(message, span).with_help(help)
    }

    fn conditional(
        &mut self,
        token: &Token,
        name: &'static str,
        make: fn(Expr) -> Test,
    ) -> Result<Node, Diagnostic> {
        let test = make(self.expression(token)?);
        self.conditional_from(token, name, test)
    }

    /// `@env(patterns…)` and `@production`: Laravel's `app()->environment(…)`, as a call to
    /// the renderer's internal `@env` function (a name templates can't write).
    fn environment(&mut self, token: &Token, name: &'static str) -> Result<Node, Diagnostic> {
        let args = if name == "production" {
            vec![Expr::Literal {
                value: crate::expression::Literal::Str("production".to_owned()),
                span: token.span,
            }]
        } else {
            self.arguments(token, 1, usize::MAX)?
        };
        let test = Test::Truthy(Expr::Call {
            name: "@env".to_owned(),
            args,
            span: token.span,
        });
        self.conditional_from(token, name, test)
    }

    /// `@can`, `@cannot`, `@canany`, `@auth` and `@guest`, with their `@else…` forms: tests
    /// on the gate the application provides (`__gate`), as calls to the renderer's internal
    /// `@gate` function.
    fn gate(&mut self, token: &Token, name: &'static str) -> Result<Node, Diagnostic> {
        let test = self.gate_test(token, name)?;
        self.conditional_from(token, name, test)
    }

    fn gate_test(&self, token: &Token, kind: &str) -> Result<Test, Diagnostic> {
        let args = match kind {
            "auth" | "guest" => self.arguments(token, 0, 1)?,
            "can" | "cannot" | "canany" => self.arguments(token, 1, 2)?,
            _ => unreachable!("a gate directive"),
        };
        let span = token.span;
        // `__gate ?? null`: a missing gate is the renderer's error to explain.
        let gate = Expr::Binary {
            op: crate::expression::BinaryOp::Coalesce,
            lhs: Box::new(Expr::Var {
                name: "__gate".to_owned(),
                span,
            }),
            rhs: Box::new(Expr::Literal {
                value: crate::expression::Literal::Null,
                span,
            }),
            span,
        };
        let mut call_args = vec![
            Expr::Literal {
                value: crate::expression::Literal::Str(kind.to_owned()),
                span,
            },
            gate,
        ];
        call_args.extend(args);
        Ok(Test::Truthy(Expr::Call {
            name: "@gate".to_owned(),
            args: call_args,
            span,
        }))
    }

    /// The test of a custom condition's `@name(args)` or `@elsename(args)`: a call to the
    /// renderer's internal `@if` function, with the condition's name first.
    fn custom_test(&self, token: &Token, base: &str) -> Result<Expr, Diagnostic> {
        let mut args = vec![Expr::Literal {
            value: crate::expression::Literal::Str(base.to_owned()),
            span: token.span,
        }];
        args.extend(self.arguments(token, 0, usize::MAX)?);
        Ok(Expr::Call {
            name: "@if".to_owned(),
            args,
            span: token.span,
        })
    }

    /// A custom condition (`Blade::if`): `@name(args)` or `@unlessname(args)`, then
    /// `@elsename(args)`, `@elseif`, `@else`, and `@endname`, as Laravel compiles them.
    fn custom_condition(
        &mut self,
        token: &Token,
        base: &'s str,
        negate: bool,
    ) -> Result<Node, Diagnostic> {
        let opener = self.name(token);
        let alternative = format!("else{base}");
        let closer = format!("end{base}");
        let first = self.custom_test(token, base)?;
        let mut test = if negate {
            Test::Falsy(first)
        } else {
            Test::Truthy(first)
        };
        let mut branches = Vec::new();
        let otherwise = loop {
            let (body, stop) = self.nested(
                opener,
                token.span,
                &["elseif", &alternative, "else", &closer],
            )?;
            let Some((key, stop)) = stop else {
                return Err(self.unclosed(opener, &closer, token.span));
            };
            branches.push(Branch { test, body });
            match key {
                "elseif" => test = Test::Truthy(self.expression(&stop)?),
                "else" => {
                    let (body, stop) = self.nested(opener, token.span, &[&closer])?;
                    if stop.is_none() {
                        return Err(self.unclosed(opener, &closer, token.span));
                    }
                    break Some(body);
                }
                key if key == alternative => test = Test::Truthy(self.custom_test(&stop, base)?),
                _ => break None,
            }
        };
        Ok(Node::If {
            branches,
            otherwise,
            span: token.span,
        })
    }

    fn conditional_from(
        &mut self,
        token: &Token,
        name: &'static str,
        test: Test,
    ) -> Result<Node, Diagnostic> {
        let closer = match name {
            "if" | "hasSection" | "sectionMissing" => "endif",
            "unless" => "endunless",
            "isset" => "endisset",
            "env" => "endenv",
            "production" => "endproduction",
            "can" => "endcan",
            "cannot" => "endcannot",
            "canany" => "endcanany",
            "auth" => "endauth",
            "guest" => "endguest",
            _ => "endempty",
        };
        // Blade's `@elsecan`, `@elseauth` …: an `@elseif` with the same kind of test.
        let alternative = match name {
            "can" => "elsecan",
            "cannot" => "elsecannot",
            "canany" => "elsecanany",
            "auth" => "elseauth",
            "guest" => "elseguest",
            _ => "elseif",
        };
        let mut branches = Vec::new();
        let mut test = test;
        let otherwise = loop {
            let (body, stop) =
                self.nested(name, token.span, &["elseif", alternative, "else", closer])?;
            let Some((key, stop)) = stop else {
                return Err(self.unclosed(name, closer, token.span));
            };
            branches.push(Branch { test, body });
            match key {
                "elseif" => test = Test::Truthy(self.expression(&stop)?),
                "elsecan" | "elsecannot" | "elsecanany" | "elseauth" | "elseguest" => {
                    test = self.gate_test(&stop, &key["else".len()..])?;
                }
                "else" => {
                    let (body, stop) = self.nested(name, token.span, &[closer])?;
                    if stop.is_none() {
                        return Err(self.unclosed(name, closer, token.span));
                    }
                    break Some(body);
                }
                _ => break None,
            }
        };
        Ok(Node::If {
            branches,
            otherwise,
            span: token.span,
        })
    }

    fn include(&self, token: &Token, name: &str) -> Result<Node, Diagnostic> {
        let (kind, min) = match name {
            "include" => (IncludeKind::Include, 1),
            "includeIf" => (IncludeKind::IncludeIf, 1),
            "includeWhen" => (IncludeKind::IncludeWhen, 2),
            "includeUnless" => (IncludeKind::IncludeUnless, 2),
            _ => (IncludeKind::IncludeFirst, 1),
        };
        Ok(Node::Include {
            kind,
            args: self.arguments(token, min, min + 1)?,
            span: token.span,
        })
    }

    fn extends(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        if let Some((opener, _)) = self.open.last() {
            return Err(Diagnostic::syntax(
                format!(
                    "`@extends` must be at the top level of a template, not inside `@{opener}`"
                ),
                token.span,
            ));
        }
        if self.extends {
            return Err(Diagnostic::syntax(
                "a template can only `@extends` one layout",
                token.span,
            ));
        }
        self.extends = true;
        let mut args = self.arguments(token, 1, 2)?.into_iter();
        Ok(Node::Extends {
            name: args.next().expect("checked"),
            data: args.next(),
            span: token.span,
        })
    }

    fn section(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let mut args = self.arguments(token, 1, 2)?.into_iter();
        let name = args.next().expect("checked");
        if let Some(value) = args.next() {
            return Ok(Node::Section {
                name,
                body: SectionBody::Inline(value),
                show: false,
                span: token.span,
            });
        }
        self.sections += 1;
        let result = self.nested(
            "section",
            token.span,
            &["endsection", "show", "stop", "append", "overwrite"],
        );
        self.sections -= 1;
        let (body, stop) = result?;
        let Some((key, _)) = stop else {
            return Err(Diagnostic::syntax(
                "`@section` is never closed: expected `@endsection` or `@show`",
                token.span,
            ));
        };
        let close = match key {
            "append" => SectionClose::Append,
            "overwrite" => SectionClose::Overwrite,
            // `@stop` is `@endsection`.
            _ => {
                return Ok(Node::Section {
                    name,
                    body: SectionBody::Block(body),
                    show: key == "show",
                    span: token.span,
                });
            }
        };
        Ok(Node::SectionClosedBy {
            name,
            body,
            close,
            span: token.span,
        })
    }

    fn push(&mut self, token: &Token, name: &'static str) -> Result<Node, Diagnostic> {
        let (closer, prepend) = match name {
            "push" => ("endpush", false),
            "prepend" => ("endprepend", true),
            "pushOnce" => ("endPushOnce", false),
            "prependOnce" => ("endPrependOnce", true),
            _ => ("endPushIf", false),
        };
        let (stack, once, when) = match name {
            "pushOnce" | "prependOnce" => {
                let mut args = self.arguments(token, 1, 2)?.into_iter();
                (args.next().expect("checked"), Some(args.next()), None)
            }
            "pushIf" => {
                let mut args = self.arguments(token, 2, 2)?.into_iter();
                let when = args.next().expect("checked");
                (args.next().expect("checked"), None, Some(when))
            }
            _ => {
                let mut args = self.arguments(token, 1, 2)?.into_iter();
                let stack = args.next().expect("checked");
                // `@push('scripts', '<script …>')`: Blade's inline form, with no closing
                // directive; the content prints as `{!! !!}` prints it. An empty string is the
                // block form, as in Blade.
                match args.next() {
                    Some(Expr::Literal {
                        value: Literal::Str(text),
                        ..
                    }) if text.is_empty() => {}
                    Some(content) => {
                        return Ok(Node::Push {
                            stack,
                            prepend,
                            once: None,
                            when: None,
                            body: vec![Node::Echo {
                                expr: content,
                                raw: true,
                                span: token.span,
                            }],
                            span: token.span,
                        });
                    }
                    None => {}
                }
                (stack, None, None)
            }
        };
        let (body, stop) = self.nested(name, token.span, &[closer])?;
        if stop.is_none() {
            return Err(self.unclosed(name, closer, token.span));
        }
        Ok(Node::Push {
            stack,
            prepend,
            once,
            when,
            body,
            span: token.span,
        })
    }

    /// Whether a closing tag named `name` closes the innermost open tag. `</x-slot>` closes
    /// any slot; `</x-slot:title>` only `<x-slot:title>`.
    fn closes_innermost(&self, name: &str) -> bool {
        self.closing.last().is_some_and(|open| {
            open == name || (name == "slot" && (open == "slot" || open.starts_with("slot:")))
        })
    }

    fn unexpected_close(&self, name: &str, span: Span) -> Diagnostic {
        match self.closing.last() {
            Some(open) => Diagnostic::syntax(
                format!("`</x-{name}>` doesn't close the open `<x-{open}>`"),
                span,
            ),
            None => Diagnostic::syntax(
                format!("unexpected `</x-{name}>`: no component is open"),
                span,
            ),
        }
    }

    /// Parses a tag's content up to its closing tag.
    fn tag_body(
        &mut self,
        tag: &tags::Tag,
        opener: &'static str,
        closing_name: String,
    ) -> Result<Vec<Node>, Diagnostic> {
        self.closing.push(closing_name);
        let result = self.nested(opener, tag.span, &["tag:close"]);
        self.closing.pop();
        let (body, stop) = result?;
        if stop.is_none() {
            return Err(Diagnostic::syntax(
                format!(
                    "`<x-{}>` is never closed: expected `</x-{}>`",
                    tag.name, tag.name
                ),
                tag.span,
            ));
        }
        Ok(body)
    }

    fn component(&mut self, tag: tags::Tag) -> Result<Node, Diagnostic> {
        let mut attrs = tag.attrs.clone();
        let name = if tag.name == "dynamic-component" {
            let position = attrs.iter().position(|attr| match attr {
                Attr::Bound { name, .. } | Attr::Literal { name, .. } => name == "component",
                Attr::Forward { .. } => false,
            });
            let missing = || {
                Diagnostic::syntax(
                    "`<x-dynamic-component>` needs `:component=\"…\"` or `component=\"name\"`, the component's name",
                    tag.span,
                )
            };
            match position.map(|index| attrs.remove(index)) {
                Some(Attr::Bound { expr, .. }) => ComponentName::Dynamic(expr),
                // `component="alert"`: a name written in the tag, as Blade allows.
                Some(Attr::Literal {
                    value: Some(parts), ..
                }) => match parts.as_slice() {
                    [Interp::Text(span)] => {
                        ComponentName::Static(text(self.source, *span).to_owned())
                    }
                    _ => return Err(missing()),
                },
                _ => return Err(missing()),
            }
        } else {
            ComponentName::Static(tag.name.clone())
        };

        let body = if tag.self_closing {
            None
        } else {
            // The content is the component's slot, rendered on its own: `@break` and
            // `@continue` can't reach a loop outside the component.
            let loops = std::mem::take(&mut self.loops);
            let switches = std::mem::take(&mut self.switches);
            self.components += 1;
            let body = self.tag_body(&tag, "component", tag.name.clone());
            self.components -= 1;
            self.loops = loops;
            self.switches = switches;
            Some(body?)
        };
        Ok(Node::Component {
            name,
            attrs,
            body,
            span: tag.span,
        })
    }

    fn slot(&mut self, tag: tags::Tag) -> Result<Node, Diagnostic> {
        if self.components == 0 {
            return Err(Diagnostic::syntax(
                "`<x-slot>` can only be used inside a component",
                tag.span,
            ));
        }
        let mut attrs = tag.attrs.clone();
        let name = if let Some(name) = tag.name.strip_prefix("slot:") {
            name.to_owned()
        } else {
            let position = attrs
                .iter()
                .position(|attr| matches!(attr, Attr::Literal { name, .. } if name == "name"));
            let static_name = position.and_then(|index| match &attrs[index] {
                Attr::Literal {
                    value: Some(parts), ..
                } => match parts.as_slice() {
                    [Interp::Text(span)] => Some(text(self.source, *span).to_owned()),
                    _ => None,
                },
                _ => None,
            });
            let (Some(index), Some(name)) = (position, static_name) else {
                return Err(Diagnostic::syntax(
                    "a slot needs a name: `<x-slot:title>` or `<x-slot name=\"title\">`",
                    tag.span,
                ));
            };
            attrs.remove(index);
            name
        };
        let body = if tag.self_closing {
            Vec::new()
        } else {
            // `<x-slot name="x">` closes with `</x-slot>` or `</x-slot:x>`.
            self.tag_body(&tag, "slot", format!("slot:{name}"))?
        };
        Ok(Node::Slot {
            name: camel(&name),
            attrs,
            body,
            span: tag.span,
        })
    }

    /// `@props([required], { defaults })` and `@aware(…)`.
    fn props(&self, token: &Token, name: &'static str) -> Result<Node, Diagnostic> {
        if let Some((opener, _)) = self.open.last() {
            return Err(Diagnostic::syntax(
                format!(
                    "`@{name}` must be at the top level of a component, not inside `@{opener}`"
                ),
                token.span,
            ));
        }
        let invalid = || {
            Diagnostic::syntax(
                format!(
                    "`@{name}` takes a list of names and/or a map of defaults, such as `@{name}(['user'], {{ type: 'info' }})`"
                ),
                token.span,
            )
        };
        let mut required = Vec::new();
        let mut defaults = Vec::new();
        for arg in self.arguments(token, 1, 2)? {
            match arg {
                Expr::List { items, .. } => {
                    for item in items {
                        match item {
                            Expr::Literal {
                                value: crate::expression::Literal::Str(prop),
                                ..
                            } => required.push(camel(&prop)),
                            _ => return Err(invalid()),
                        }
                    }
                }
                Expr::Map { entries, .. } => {
                    for (prop, value) in entries {
                        defaults.push((camel(&prop), value));
                    }
                }
                _ => return Err(invalid()),
            }
        }
        Ok(if name == "props" {
            Node::Props {
                required,
                defaults,
                span: token.span,
            }
        } else {
            let mut entries: Vec<(String, Option<Expr>)> =
                required.into_iter().map(|prop| (prop, None)).collect();
            entries.extend(
                defaults
                    .into_iter()
                    .map(|(prop, value)| (prop, Some(value))),
            );
            Node::Aware {
                entries,
                span: token.span,
            }
        })
    }

    /// Removes a trailing unconditional `@break` (and the whitespace around it) from a case,
    /// and says whether there was one.
    fn strip_break(&self, mut body: Vec<Node>) -> (Vec<Node>, bool) {
        let last = body.iter().rposition(
            |node| !matches!(node, Node::Text(span) if text(self.source, *span).trim().is_empty()),
        );
        if let Some(index) = last {
            if matches!(body[index], Node::Break { when: None, .. }) {
                body.truncate(index);
                return (body, true);
            }
        }
        (body, false)
    }

    /// Skips whitespace and comments after `@switch` to the first `@case`, `@default` or
    /// `@endswitch`.
    fn first_label(&mut self, switch: &Token) -> Result<(&'s str, Token), Diagnostic> {
        while let Some(token) = self.tokens.get(self.pos).copied() {
            self.pos += 1;
            match token.kind {
                TokenKind::Comment => {}
                TokenKind::Text if text(self.source, token.span).trim().is_empty() => {}
                TokenKind::Directive => {
                    let key = self.key(&token);
                    if matches!(key, "case" | "default" | "endswitch") {
                        return Ok((key, token));
                    }
                    return Err(self.only_cases(token.span));
                }
                _ => return Err(self.only_cases(token.span)),
            }
        }
        Err(self.unclosed("switch", "endswitch", switch.span))
    }

    fn only_cases(&self, span: Span) -> Diagnostic {
        Diagnostic::syntax("only `@case` and `@default` may follow `@switch`", span)
    }

    fn switch(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let subject = self.expression(token)?;
        self.switches += 1;
        let result = self.switch_cases(token);
        self.switches -= 1;
        let (cases, default) = result?;
        Ok(Node::Switch {
            subject,
            cases,
            default,
            span: token.span,
        })
    }

    /// The cases and the default, each with the bodies it falls through to: as in PHP's
    /// `switch`, a case without a final `@break` goes on into the next case's body.
    fn switch_cases(
        &mut self,
        token: &Token,
    ) -> Result<(Vec<Case>, Option<Vec<Node>>), Diagnostic> {
        let labels = ["case", "default", "endswitch"];
        // Each label in source order: its values (`None` for `@default`), its own body, and
        // whether that body ends with `@break`.
        let mut written: Vec<(Option<Expr>, Vec<Node>, bool)> = Vec::new();

        let mut label = self.first_label(token)?;
        if label.0 == "default" {
            return Err(Diagnostic::syntax(
                "a `@switch` must start with a `@case`: Blade's compiled PHP fails when `@default` comes first",
                label.1.span,
            ));
        }
        loop {
            let (key, label_token) = label;
            if key == "endswitch" {
                break;
            }
            let value = if key == "case" {
                Some(self.expression(&label_token)?)
            } else if written.iter().any(|(value, ..)| value.is_none()) {
                return Err(Diagnostic::syntax(
                    "a `@switch` can only have one `@default`",
                    label_token.span,
                ));
            } else {
                None
            };
            let (body, stop) = self.nested("switch", token.span, &labels)?;
            let Some(next) = stop else {
                return Err(self.unclosed("switch", "endswitch", token.span));
            };
            let (body, breaks) = self.strip_break(body);
            written.push((value, body, breaks));
            label = next;
        }

        // From the last label back: a body without `@break` is followed by the next one's.
        let mut cases = Vec::new();
        let mut default = None;
        let mut following: Vec<Node> = Vec::new();
        for (value, mut body, breaks) in written.into_iter().rev() {
            if !breaks {
                body.extend(following.iter().cloned());
            }
            following.clone_from(&body);
            match value {
                Some(value) => cases.push(Case {
                    values: vec![value],
                    body,
                }),
                None => default = Some(body),
            }
        }
        cases.reverse();
        Ok((cases, default))
    }

    /// `@code(…)` and `@code … @endcode` (the lexer gives a block's code as the arguments).
    fn code(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let args = token
            .args
            .unwrap_or_else(|| Span::new(token.span.end, token.span.end));
        let statements = self.recover(parse_statements(self.source, args), Vec::new)?;
        Ok(Node::Code {
            statements,
            span: token.span,
        })
    }

    /// `@for(name in source)` … `@endfor`, with Rust's syntax.
    fn for_loop(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let args = token.args.expect("the lexer requires @for arguments");
        let head = self.recover(parse_for(self.source, args), || ForHead {
            name: "_".to_owned(),
            source: ForSource::Items(placeholder(args)),
        })?;
        self.loops += 1;
        let body = self.nested("for", token.span, &["endfor"]);
        self.loops -= 1;
        let (body, stop) = body?;
        if stop.is_none() {
            return Err(self.unclosed("for", "endfor", token.span));
        }
        Ok(Node::For {
            head,
            body,
            span: token.span,
        })
    }

    /// `@while(condition)` … `@endwhile`.
    fn while_loop(&mut self, token: &Token) -> Result<Node, Diagnostic> {
        let condition = self.expression(token)?;
        self.loops += 1;
        let body = self.nested("while", token.span, &["endwhile"]);
        self.loops -= 1;
        let (body, stop) = body?;
        if stop.is_none() {
            return Err(self.unclosed("while", "endwhile", token.span));
        }
        Ok(Node::While {
            condition,
            body,
            span: token.span,
        })
    }

    fn foreach(&mut self, token: &Token, forelse: bool) -> Result<Node, Diagnostic> {
        let args = token.args.expect("the lexer requires @foreach arguments");
        let head = self.recover(parse_foreach(self.source, args), || ForeachHead {
            subject: placeholder(args),
            key: None,
            value: "_".to_owned(),
        })?;
        let (name, closer, stops): (&'static str, &str, &[&str]) = if forelse {
            ("forelse", "endforelse", &["empty:bare", "endforelse"])
        } else {
            ("foreach", "endforeach", &["endforeach"])
        };

        self.loops += 1;
        let body = self.nested(name, token.span, stops);
        self.loops -= 1;
        let (body, stop) = body?;

        let empty = match stop {
            None => return Err(self.unclosed(name, closer, token.span)),
            Some(("empty:bare", _)) => {
                let (empty, stop) = self.nested(name, token.span, &[closer])?;
                if stop.is_none() {
                    return Err(self.unclosed(name, closer, token.span));
                }
                Some(empty)
            }
            Some(_) => None,
        };
        Ok(Node::Foreach {
            head,
            body,
            empty,
            span: token.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_and_echoes_and_drops_comments() {
        let source = "<p>{{ name }}</p>{{-- x --}}{!! body !!}";
        let nodes = parse(source).unwrap();
        // text, echo, text, raw echo: the comment leaves no node behind.
        assert_eq!(nodes.len(), 4);
        assert!(matches!(&nodes[0], Node::Text(span) if text(source, *span) == "<p>"));
        assert!(
            matches!(&nodes[1], Node::Echo { expr: Expr::Var { name, .. }, raw: false, .. } if name == "name")
        );
        assert!(matches!(&nodes[2], Node::Text(span) if text(source, *span) == "</p>"));
        assert!(
            matches!(&nodes[3], Node::Echo { expr: Expr::Var { name, .. }, raw: true, .. } if name == "body")
        );
    }

    #[test]
    fn json_and_js_take_one_value_and_no_flags() {
        assert!(parse("@json(data)").is_ok());
        assert!(parse("@js(data)").is_ok());
        let error = parse("@json(data, 0)").unwrap_err();
        assert_eq!(
            error.message,
            "`@json` takes one value, not 2 (RustBlade's `@json` has no flags or depth)"
        );
        assert!(
            error
                .help
                .as_deref()
                .unwrap_or("")
                .contains("drop the flags")
        );
        assert_eq!(
            parse("@js(data, 0, 512)").unwrap_err().message,
            "`@js` takes one value, not 3 (RustBlade's `@js` has no flags or depth)"
        );
    }

    #[test]
    fn empty_echoes_are_errors() {
        let error = parse("a {{   }}").unwrap_err();
        assert_eq!(error.message, "empty `{{ }}`: expected an expression");
        assert_eq!(error.span, Span::new(2, 9));
        assert_eq!(
            parse("{!!!!}").unwrap_err().message,
            "empty `{!! !!}`: expected an expression"
        );
    }

    #[test]
    fn expression_errors_point_into_the_template() {
        let source = "line\n{{ user. }}";
        let error = parse(source).unwrap_err();
        assert_eq!(text(source, error.span), " ");
        assert!(
            error.message.contains("expected a name after `.`"),
            "{error}"
        );
    }

    #[test]
    fn parses_conditionals_with_branches() {
        let nodes = parse("@if(a) A @elseif(b) B @else C @endif").unwrap();
        let [
            Node::If {
                branches,
                otherwise,
                ..
            },
        ] = nodes.as_slice()
        else {
            panic!("{nodes:?}")
        };
        assert_eq!(branches.len(), 2);
        assert!(matches!(branches[1].test, Test::Truthy(_)));
        assert!(otherwise.is_some());

        for (source, test) in [
            ("@unless(a) x @endunless", "Falsy"),
            ("@isset(a) x @endisset", "Isset"),
            ("@empty(a) x @endempty", "Empty"),
        ] {
            let nodes = parse(source).unwrap();
            let [Node::If { branches, .. }] = nodes.as_slice() else {
                panic!()
            };
            assert!(
                format!("{:?}", branches[0].test).starts_with(test),
                "{source}"
            );
        }
    }

    #[test]
    fn parses_nested_loops_and_conditionals() {
        let source =
            "@foreach(a as x) @if(x) @foreach(x as y){{ y }} @endforeach @endif @endforeach";
        let nodes = parse(source).unwrap();
        let blocks = |nodes: &[Node]| -> Vec<Node> {
            nodes
                .iter()
                .filter(|node| !matches!(node, Node::Text(_)))
                .cloned()
                .collect()
        };
        let [
            Node::Foreach {
                body, empty: None, ..
            },
        ] = nodes.as_slice()
        else {
            panic!("{nodes:?}")
        };
        let inner = blocks(body);
        let [Node::If { branches, .. }] = inner.as_slice() else {
            panic!("{body:?}")
        };
        assert!(matches!(
            blocks(&branches[0].body).as_slice(),
            [Node::Foreach { .. }]
        ));
    }

    #[test]
    fn parses_forelse_with_and_without_empty() {
        let nodes = parse("@forelse(a as x) {{ x }} @empty(x) e @endempty @empty none @endforelse")
            .unwrap();
        let [
            Node::Foreach {
                body,
                empty: Some(empty),
                ..
            },
        ] = nodes.as_slice()
        else {
            panic!()
        };
        assert!(
            body.iter().any(|node| matches!(node, Node::If { .. })),
            "@empty(x) is a conditional"
        );
        assert!(!empty.is_empty());
        assert!(parse("@forelse(a as x) x @endforelse").is_ok());
    }

    #[test]
    fn switch_cases_fall_through_and_drop_trailing_breaks() {
        let source = "@switch(r)\n  @case('a')\n  @case('b')\n    AB\n    @break\n  @case('c')\n    C\n  @default\n    D\n@endswitch";
        let nodes = parse(source).unwrap();
        let [
            Node::Switch {
                cases,
                default: Some(default),
                ..
            },
        ] = nodes.as_slice()
        else {
            panic!("{nodes:?}")
        };
        // One case per `@case`; `a` falls through into `b`'s body, which ends at its
        // `@break`; `c` falls through into the default.
        assert_eq!(cases.len(), 3);
        let has = |body: &[Node], word: &str| {
            body.iter()
                .any(|node| matches!(node, Node::Text(span) if text(source, *span).contains(word)))
        };
        assert!(has(&cases[0].body, "AB") && has(&cases[1].body, "AB"));
        assert!(!has(&cases[1].body, "C"));
        assert!(
            !cases[1]
                .body
                .iter()
                .any(|node| matches!(node, Node::Break { .. }))
        );
        assert!(has(&cases[2].body, "C") && has(&cases[2].body, "D"));
        assert!(has(default, "D"));
    }

    #[test]
    fn an_empty_case_before_default_shares_the_default_body() {
        let nodes = parse("@switch(r) @case('a') @default D @endswitch").unwrap();
        let [
            Node::Switch {
                cases,
                default: Some(default),
                ..
            },
        ] = nodes.as_slice()
        else {
            panic!()
        };
        // The case falls through into the default: its own body (the space before
        // `@default`, which PHP prints too), then the default's.
        assert_eq!(cases.len(), 1);
        assert!(cases[0].body.ends_with(default));
    }

    #[test]
    fn switch_errors() {
        assert_eq!(
            parse("@switch(r) text @case(1) @endswitch")
                .unwrap_err()
                .message,
            "only `@case` and `@default` may follow `@switch`"
        );
        assert_eq!(
            parse("@switch(r) @case(1) @default a @default b @endswitch")
                .unwrap_err()
                .message,
            "a `@switch` can only have one `@default`"
        );
        assert!(
            parse("@switch(r) @default a @endswitch")
                .unwrap_err()
                .message
                .contains("must start with a `@case`")
        );
        assert_eq!(
            parse("@switch(r) @case(1) a").unwrap_err().message,
            "`@switch` is never closed: expected `@endswitch`"
        );
    }

    #[test]
    fn unclosed_blocks_point_at_their_opener() {
        let source = "a\n@if(x)\n  @foreach(y as z)\n  @endforeach\n";
        let error = parse(source).unwrap_err();
        assert_eq!(error.message, "`@if` is never closed: expected `@endif`");
        assert_eq!(text(source, error.span), "@if(x)");
        assert_eq!(
            parse("@foreach(a as b) x").unwrap_err().message,
            "`@foreach` is never closed: expected `@endforeach`"
        );
        assert_eq!(
            parse("@if(a) x @else y").unwrap_err().message,
            "`@if` is never closed: expected `@endif`"
        );
    }

    #[test]
    fn mismatched_closers_name_the_open_block() {
        let source = "@if(a)\n@foreach(b as c)\n@endif";
        let error = parse(source).unwrap_err();
        assert_eq!(error.message, "unexpected `@endif`");
        assert_eq!(
            error.help.as_deref(),
            Some("the `@foreach` on line 2 is still open; expected `@endforeach`")
        );
        let error = parse("@endforeach").unwrap_err();
        assert_eq!(error.message, "unexpected `@endforeach`");
        assert_eq!(
            error.help.as_deref(),
            Some("there is no open block here for it to continue or close")
        );
        assert_eq!(
            parse("@if(a) @else @elseif(b) @endif").unwrap_err().message,
            "unexpected `@elseif`"
        );
        assert_eq!(
            parse("x @else y").unwrap_err().message,
            "unexpected `@else`"
        );
        assert_eq!(
            parse("@foreach(a as b) @empty @endforeach")
                .unwrap_err()
                .message,
            "`@empty` without arguments belongs inside `@forelse`"
        );
        assert_eq!(
            parse("@endverbatim").unwrap_err().message,
            "unexpected `@endverbatim`"
        );
    }

    #[test]
    fn break_and_continue_need_a_loop() {
        assert_eq!(
            parse("@break").unwrap_err().message,
            "`@break` can only be used inside a loop or `@switch`"
        );
        assert_eq!(
            parse("@switch(a) @case(1) @continue @endswitch")
                .unwrap_err()
                .message,
            "`@continue` can only be used inside a loop"
        );
        assert!(parse("@foreach(a as b) @continue(b) @break(b) @endforeach").is_ok());
        assert!(
            parse("@foreach(a as b) @switch(b) @case(1) @continue @endswitch @endforeach").is_ok()
        );
    }

    #[test]
    fn unsupported_directives_fail_loudly() {
        let error = parse("@php echo 1; @endphp").unwrap_err();
        assert_eq!(
            error.message,
            "`@php` is not supported: RustBlade templates don't run PHP"
        );
        let error = parse("@lang('x')").unwrap_err();
        assert_eq!(
            error.message,
            "`@lang` is not supported yet in this version of RustBlade"
        );
    }

    #[test]
    fn parses_includes_with_argument_counts() {
        assert!(matches!(
            parse("@include('a')").unwrap().as_slice(),
            [Node::Include { kind: IncludeKind::Include, args, .. }] if args.len() == 1
        ));
        assert!(parse("@include('a', { b: 1 })").is_ok());
        assert!(parse("@includeWhen(x, 'a', { b: 1 })").is_ok());
        assert!(parse("@includeFirst(['a', 'b'])").is_ok());
        assert_eq!(
            parse("@include('a', {}, 3)").unwrap_err().message,
            "`@include` takes 1 or 2 arguments, not 3"
        );
        assert_eq!(
            parse("@includeWhen('a')").unwrap_err().message,
            "`@includeWhen` takes 2 or 3 arguments, not 1"
        );
        assert_eq!(
            parse("@include()").unwrap_err().message,
            "`@include` takes 1 or 2 arguments, not 0"
        );
    }

    #[test]
    fn parses_layouts() {
        let nodes = parse("@extends('app')\n@section('title', 'Home')\n@section('body')\nx @parent\n@endsection\n").unwrap();
        // `@extends` keeps its line break, as in Blade (it compiles to nothing).
        assert!(matches!(nodes[0], Node::Extends { .. }));
        assert!(matches!(nodes[1], Node::Text(_)));
        assert!(matches!(
            nodes[2],
            Node::Section {
                body: SectionBody::Inline(_),
                show: false,
                ..
            }
        ));
        let Node::Section {
            body: SectionBody::Block(body),
            show: false,
            ..
        } = &nodes[3]
        else {
            panic!("{nodes:?}")
        };
        assert!(body.iter().any(|node| matches!(node, Node::Parent { .. })));
        let nodes = parse("@section('nav') x @show @yield('title', 'Default')").unwrap();
        assert!(matches!(nodes[0], Node::Section { show: true, .. }));
        assert!(matches!(
            nodes[2],
            Node::Yield {
                default: Some(_),
                ..
            }
        ));
        assert!(parse("@hasSection('a') x @else y @endif @sectionMissing('b') z @endif").is_ok());
    }

    #[test]
    fn layout_errors() {
        assert_eq!(
            parse("@if(a) @extends('x') @endif").unwrap_err().message,
            "`@extends` must be at the top level of a template, not inside `@if`"
        );
        assert_eq!(
            parse("@extends('a') @extends('b')").unwrap_err().message,
            "a template can only `@extends` one layout"
        );
        assert_eq!(
            parse("x @parent").unwrap_err().message,
            "`@parent` can only be used inside `@section`"
        );
        assert_eq!(
            parse("@section('a') x").unwrap_err().message,
            "`@section` is never closed: expected `@endsection` or `@show`"
        );
        assert_eq!(
            parse("@hasSection('a') x @endhasSection")
                .unwrap_err()
                .message,
            "`@hasSection` is never closed: expected `@endif`"
        );
    }

    #[test]
    fn parses_stacks() {
        let nodes = parse("@push('js') a @endpush @prepend('js') b @endprepend @pushOnce('js', 'chart') c @endPushOnce @prependOnce('js') d @endPrependOnce @pushIf(x, 'js') e @endPushIf @stack('js') @once f @endonce").unwrap();
        let pushes: Vec<(bool, bool, bool)> = nodes
            .iter()
            .filter_map(|node| match node {
                Node::Push {
                    prepend,
                    once,
                    when,
                    ..
                } => Some((*prepend, once.is_some(), when.is_some())),
                _ => None,
            })
            .collect();
        assert_eq!(
            pushes,
            [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (true, true, false),
                (false, false, true)
            ]
        );
        assert!(nodes.iter().any(|node| matches!(node, Node::Stack { .. })));
        assert!(nodes.iter().any(|node| matches!(node, Node::Once { .. })));
        assert_eq!(
            parse("@push('js') a").unwrap_err().message,
            "`@push` is never closed: expected `@endpush`"
        );
        assert_eq!(
            parse("@stack()").unwrap_err().message,
            "`@stack` takes 1 argument, not 0"
        );
    }

    #[test]
    fn parses_framework_directives() {
        let nodes = parse("@csrf @vite(['a.ts']) @fragment('list') x @endfragment @error('email') {{ message }} @else ok @enderror @session('status') {{ value }} @endsession").unwrap();
        let blocks: Vec<&Node> = nodes
            .iter()
            .filter(|node| !matches!(node, Node::Text(_)))
            .collect();
        assert!(
            matches!(blocks[0], Node::Echo { raw: true, expr: Expr::Call { name, .. }, .. } if name == "csrf_field")
        );
        assert!(
            matches!(blocks[1], Node::Echo { raw: true, expr: Expr::Call { name, args, .. }, .. } if name == "vite" && args.len() == 1)
        );
        assert!(matches!(blocks[2], Node::Fragment { .. }));
        assert!(
            matches!(blocks[3], Node::Bind { var, otherwise: Some(_), .. } if var == "message")
        );
        assert!(matches!(blocks[4], Node::Bind { var, otherwise: None, .. } if var == "value"));
        assert_eq!(
            parse("@error('a') x").unwrap_err().message,
            "`@error` is never closed: expected `@enderror`"
        );
        assert_eq!(
            parse("@fragment('a') x").unwrap_err().message,
            "`@fragment` is never closed: expected `@endfragment`"
        );
        assert_eq!(
            parse("@vite()").unwrap_err().message,
            "`@vite` takes 1 to 8 arguments, not 0"
        );
    }

    #[test]
    fn parses_components_and_slots() {
        let source = "<x-card class=\"p-{{ size }}\" :user=\"user\" disabled ::x-on=\"y\" {{ attributes }}><x-slot:card-title class=\"t\">T</x-slot>body<x-slot name=\"footer\">F</x-slot:footer></x-card><x-icon/>";
        let nodes = parse(source).unwrap();
        let Node::Component {
            name: ComponentName::Static(name),
            attrs,
            body: Some(body),
            ..
        } = &nodes[0]
        else {
            panic!("{nodes:?}")
        };
        assert_eq!(name, "card");
        assert_eq!(attrs.len(), 5);
        assert!(
            matches!(&attrs[0], Attr::Literal { name, value: Some(parts), .. } if name == "class" && parts.len() == 2)
        );
        assert!(matches!(&attrs[1], Attr::Bound { name, .. } if name == "user"));
        assert!(matches!(&attrs[2], Attr::Literal { name, value: None, .. } if name == "disabled"));
        assert!(matches!(&attrs[3], Attr::Literal { name, .. } if name == ":x-on"));
        assert!(matches!(&attrs[4], Attr::Forward { .. }));
        let slots: Vec<&str> = body
            .iter()
            .filter_map(|node| match node {
                Node::Slot { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(slots, ["cardTitle", "footer"]);
        assert!(matches!(&nodes[1], Node::Component { body: None, .. }));
    }

    #[test]
    fn parses_dynamic_components_props_and_aware() {
        let nodes = parse("<x-dynamic-component :component=\"kind\" a=\"b\" />").unwrap();
        assert!(
            matches!(&nodes[0], Node::Component { name: ComponentName::Dynamic(_), attrs, .. } if attrs.len() == 1)
        );
        let nodes =
            parse("@props(['user-id'], { type: 'info' })\n@aware({ color: 'gray' })").unwrap();
        assert!(
            matches!(&nodes[0], Node::Props { required, defaults, .. } if required == &["userId"] && defaults.len() == 1)
        );
        assert!(matches!(&nodes[1], Node::Aware { entries, .. } if entries.len() == 1));
    }

    #[test]
    fn component_errors() {
        for (source, message) in [
            (
                "<x-card>",
                "`<x-card>` is never closed: expected `</x-card>`",
            ),
            (
                "<x-card></x-panel>",
                "`</x-panel>` doesn't close the open `<x-card>`",
            ),
            ("</x-card>", "unexpected `</x-card>`: no component is open"),
            (
                "<x-slot:title>T</x-slot>",
                "`<x-slot>` can only be used inside a component",
            ),
            (
                "<x-card><x-slot>T</x-slot></x-card>",
                "a slot needs a name: `<x-slot:title>` or `<x-slot name=\"title\">`",
            ),
            (
                "<x-card><x-slot:a>T</x-slot:b></x-card>",
                "`</x-slot:b>` doesn't close the open `<x-slot:a>`",
            ),
            (
                "<x-dynamic-component />",
                "`<x-dynamic-component>` needs `:component=\"…\"` or `component=\"name\"`, the component's name",
            ),
            (
                "<x-card :user />",
                "`:user` needs an expression: `:user=\"…\"`",
            ),
            ("<x-card a=b />", "the value of `a` must be quoted"),
            ("<x-card a$b=\"c\" />", "`a$b` isn't a valid attribute name"),
            (
                "@if(a) @props(['x']) @endif",
                "`@props` must be at the top level of a component, not inside `@if`",
            ),
            (
                "@props('x')",
                "`@props` takes a list of names and/or a map of defaults, such as `@props(['user'], { type: 'info' })`",
            ),
            (
                "@foreach(a as b) <x-card> @break </x-card> @endforeach",
                "`@break` can only be used inside a loop or `@switch`",
            ),
        ] {
            assert_eq!(parse(source).unwrap_err().message, message, "{source}");
        }
    }

    /// Runs `f` on a thread with a 1 MiB stack: half the 2 MiB that test threads and Tokio
    /// workers get, so the nesting limits are proven with headroom.
    fn on_small_stack(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap();
    }

    /// As in Blade, an `@` directly after a letter is part of a word, so directives written
    /// back to back need a separator.
    #[test]
    fn directives_glued_to_a_word_are_text() {
        assert_eq!(
            parse("@if(a) x@endif").unwrap_err().message,
            "`@if` is never closed: expected `@endif`"
        );
    }

    #[test]
    fn deep_block_nesting_is_an_error_not_a_stack_overflow() {
        on_small_stack(|| {
            let error = parse(&"@if(a)".repeat(10_000)).unwrap_err();
            assert!(
                error.message.contains("nested more than 32 levels"),
                "{error}"
            );
        });
    }

    #[test]
    fn nesting_at_the_limit_parses_on_a_small_stack() {
        on_small_stack(|| {
            let depth = MAX_NESTING;
            let source = format!(
                "{}{{{{ {}a{} }}}}{}",
                "@foreach(a as b)@if((b))".repeat(depth / 2),
                "(".repeat(crate::expression::MAX_NESTING - 1),
                ")".repeat(crate::expression::MAX_NESTING - 1),
                " @endif @endforeach".repeat(depth / 2),
            );
            parse(&source).unwrap();
        });
    }

    // --- Recovery (`parse_recovering`, for `rustblade check`) ----------------------------------

    /// Each error's line and message, in order.
    fn recovered(source: &str) -> Vec<(usize, String)> {
        parse_recovering(source, &CustomDirectives::new())
            .unwrap_err()
            .into_iter()
            .map(|error| (locate(source, error.span.start).line, error.message))
            .collect()
    }

    #[test]
    fn recovery_reports_five_independent_errors_and_nothing_else() {
        let source = "<p>{{ }}</p>\n@if(user +)\n  <p>yes</p>\n@endif\n@include()\n<x-card :title=\"(\">body</x-card>\n@endforeach\n<p>{{ name }}</p>\n";
        let errors = recovered(source);
        let lines: Vec<usize> = errors.iter().map(|(line, _)| *line).collect();
        // No knock-on errors: not the `@endif` of the bad `@if`, nor the `</x-card>`.
        assert_eq!(lines, [1, 2, 5, 6, 7], "{errors:?}");
        assert_eq!(errors[0].1, "empty `{{ }}`: expected an expression");
        assert_eq!(errors[2].1, "`@include` takes 1 or 2 arguments, not 0");
        assert_eq!(errors[4].1, "unexpected `@endforeach`");
        // The ordinary parser still stops at the first.
        assert_eq!(
            parse(source).unwrap_err().message,
            "empty `{{ }}`: expected an expression"
        );
    }

    #[test]
    fn recovery_keeps_blocks_whose_opener_is_bad() {
        // The loop's head, a `@break` condition and an argument count are all wrong, but each
        // block still closes where it should.
        let source = "@foreach(items as)\n@break(x +)\n@endforeach\n@section('a', 'b', 'c')\n@if(ok)\n{{ a + }}\n@endif";
        let lines: Vec<usize> = recovered(source).iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [1, 2, 4, 6]);
        // An error in a nested block is found too, and an unclosed block at the end.
        let errors = recovered("@if(a)\n@unless(b)\n{{ }}\n@endunless\n@foreach(xs as x)\n");
        let expected = [
            (1, "`@if` is never closed: expected `@endif`"),
            (3, "empty `{{ }}`: expected an expression"),
            (5, "`@foreach` is never closed: expected `@endforeach`"),
        ];
        let expected: Vec<(usize, String)> = expected
            .into_iter()
            .map(|(line, message)| (line, message.to_owned()))
            .collect();
        assert_eq!(errors, expected);
    }

    #[test]
    fn recovery_finds_errors_in_component_attributes() {
        let source = "<x-card :a=\"(\" b=\"{{ ) }}\" />\n<x-card :c=\"1 +\">x</x-card>";
        let lines: Vec<usize> = recovered(source).iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [1, 1, 2]);
    }

    #[test]
    fn a_valid_template_or_a_lexer_error_recovers_as_before() {
        let custom = CustomDirectives::new();
        let source = "@if(a){{ b }}@endif";
        assert_eq!(
            parse_recovering(source, &custom).unwrap(),
            parse(source).unwrap()
        );
        // The lexer can't split the rest into tokens, so its error is the only one.
        let errors = parse_recovering("{{ a }} {{ b", &custom).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            parse("{{ a }} {{ b").unwrap_err().message
        );
    }
}
