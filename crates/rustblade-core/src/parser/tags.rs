//! Reads the attributes of component and slot tags.

use crate::ast::{Attr, Interp};
use crate::diagnostics::{Diagnostic, Span};
use std::cell::RefCell;

use crate::expression::{Expr, Literal, parse_expression};

/// Errors recorded while recovering (`parse_recovering`), if the parser is.
type Sink<'a> = Option<&'a RefCell<Vec<Diagnostic>>>;

/// Parses an attribute's expression. While recovering, an error is recorded and a null
/// placeholder stands in, so the tag (and the component it opens) still parses.
fn expression(source: &str, span: Span, sink: Sink<'_>) -> Result<Expr, Diagnostic> {
    match (parse_expression(source, span), sink) {
        (Err(error), Some(errors)) => {
            errors.borrow_mut().push(error);
            Ok(Expr::Literal {
                value: Literal::Null,
                span,
            })
        }
        (result, _) => result,
    }
}
use crate::lexer::{Token, find_close};

/// A component or slot tag, as written.
pub(super) struct Tag {
    pub(super) closing: bool,
    pub(super) self_closing: bool,
    /// The name after `x-`, such as `alert`, `forms.input` or `slot:title`.
    pub(super) name: String,
    pub(super) attrs: Vec<Attr>,
    pub(super) span: Span,
}

fn valid_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '@' | ':'))
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '@'))
}

pub(super) fn parse_tag(source: &str, token: &Token, sink: Sink<'_>) -> Result<Tag, Diagnostic> {
    let span = token.span;
    let bytes = source.as_bytes();
    let closing = source[span.start..].starts_with("</");
    let name = source[token.inner.start..token.inner.end].to_owned();

    // The attributes lie between the name and `>`, or `/>` for a self-closing tag.
    let mut end = span.end - 1;
    let mut back = end;
    while back > token.inner.end && bytes[back - 1].is_ascii_whitespace() {
        back -= 1;
    }
    let self_closing = !closing && back > token.inner.end && bytes[back - 1] == b'/';
    if self_closing {
        end = back - 1;
    }

    let attrs = parse_attrs(source, token.inner.end, end, sink)?;
    if closing && !attrs.is_empty() {
        return Err(Diagnostic::syntax(
            format!("the closing tag `</x-{name}>` can't have attributes"),
            span,
        ));
    }
    Ok(Tag {
        closing,
        self_closing,
        name,
        attrs,
        span,
    })
}

fn parse_attrs(
    source: &str,
    start: usize,
    end: usize,
    sink: Sink<'_>,
) -> Result<Vec<Attr>, Diagnostic> {
    let bytes = source.as_bytes();
    let mut attrs = Vec::new();
    let mut pos = start;
    loop {
        while pos < end && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= end {
            return Ok(attrs);
        }

        // `{{ attributes }}`: forwarding.
        if bytes[pos..end].starts_with(b"{{") {
            let close = find_close(source, pos + 2, "}}").ok_or_else(|| {
                Diagnostic::syntax("unclosed `{{` in tag", Span::new(pos, pos + 2))
            })??;
            let span = Span::new(pos, close + 2);
            attrs.push(Attr::Forward {
                expr: expression(source, Span::new(pos + 2, close), sink)?,
                span,
            });
            pos = close + 2;
            continue;
        }

        let name_start = pos;
        while pos < end && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'=' {
            pos += 1;
        }
        let name = &source[name_start..pos];
        if !valid_name(name) {
            return Err(Diagnostic::syntax(
                format!("`{name}` isn't a valid attribute name"),
                Span::new(name_start, pos),
            ));
        }

        let mut look = pos;
        while look < end && bytes[look].is_ascii_whitespace() {
            look += 1;
        }
        let value = if look < end && bytes[look] == b'=' {
            look += 1;
            while look < end && bytes[look].is_ascii_whitespace() {
                look += 1;
            }
            let quote = bytes
                .get(look)
                .copied()
                .filter(|b| matches!(b, b'"' | b'\''));
            let Some(quote) = quote else {
                return Err(Diagnostic::syntax(
                    format!("the value of `{name}` must be quoted"),
                    Span::new(name_start, look.min(end)),
                ));
            };
            let close = bytes[look + 1..end]
                .iter()
                .position(|&b| b == quote)
                .map(|offset| look + 1 + offset)
                .ok_or_else(|| {
                    Diagnostic::syntax(
                        format!("the value of `{name}` is never closed"),
                        Span::new(name_start, end),
                    )
                })?;
            pos = close + 1;
            Some(Span::new(look + 1, close))
        } else {
            None
        };
        let span = Span::new(name_start, pos);

        if let Some(passthrough) = name.strip_prefix("::") {
            attrs.push(Attr::Literal {
                name: format!(":{passthrough}"),
                value: value
                    .map(|value| interpolate(source, value, sink))
                    .transpose()?,
                span,
            });
        } else if let Some(bound) = name.strip_prefix(':') {
            let Some(value) = value else {
                return Err(Diagnostic::syntax(
                    format!("`{name}` needs an expression: `{name}=\"…\"`"),
                    span,
                ));
            };
            attrs.push(Attr::Bound {
                name: bound.to_owned(),
                expr: expression(source, value, sink)?,
                span,
            });
        } else {
            attrs.push(Attr::Literal {
                name: name.to_owned(),
                value: value
                    .map(|value| interpolate(source, value, sink))
                    .transpose()?,
                span,
            });
        }
    }
}

/// Splits a literal attribute value into text and `{{ … }}` echoes.
fn interpolate(source: &str, value: Span, sink: Sink<'_>) -> Result<Vec<Interp>, Diagnostic> {
    let mut parts = Vec::new();
    let mut pos = value.start;
    while let Some(found) = source[pos..value.end].find("{{") {
        let open = pos + found;
        if open > pos {
            parts.push(Interp::Text(Span::new(pos, open)));
        }
        let close = match find_close(source, open + 2, "}}") {
            Some(Ok(close)) if close + 2 <= value.end => close,
            Some(Err(error)) => return Err(error),
            _ => {
                return Err(Diagnostic::syntax(
                    "unclosed `{{` in attribute value",
                    Span::new(open, open + 2),
                ));
            }
        };
        let inner = Span::new(open + 2, close);
        if source[inner.start..inner.end].trim().is_empty() {
            return Err(Diagnostic::syntax(
                "empty `{{ }}`: expected an expression",
                Span::new(open, close + 2),
            ));
        }
        parts.push(Interp::Echo(expression(source, inner, sink)?));
        pos = close + 2;
    }
    if pos < value.end {
        parts.push(Interp::Text(Span::new(pos, value.end)));
    }
    Ok(parts)
}
