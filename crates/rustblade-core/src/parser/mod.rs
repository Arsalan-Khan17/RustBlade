//! Builds the [`Node`] tree from the lexer's tokens.

use crate::ast::Node;
use crate::diagnostics::{Diagnostic, Span};
use crate::expression::parse_expression;
use crate::lexer::{TokenKind, tokenize};

/// Parses a template.
///
/// # Errors
///
/// Fails with a [syntax](crate::DiagnosticKind::Syntax) diagnostic at the first error.
pub fn parse(source: &str) -> Result<Vec<Node>, Diagnostic> {
    let mut nodes = Vec::new();
    for token in tokenize(source)? {
        match token.kind {
            TokenKind::Text => nodes.push(Node::Text(token.span)),
            TokenKind::Comment => {}
            TokenKind::Echo | TokenKind::RawEcho => {
                let raw = token.kind == TokenKind::RawEcho;
                let inner = &source[token.inner.start..token.inner.end];
                if inner.trim().is_empty() {
                    let echo = if raw { "{!! !!}" } else { "{{ }}" };
                    return Err(Diagnostic::syntax(
                        format!("empty `{echo}`: expected an expression"),
                        token.span,
                    ));
                }
                let expr = parse_expression(source, token.inner)?;
                nodes.push(Node::Echo {
                    expr,
                    raw,
                    span: token.span,
                });
            }
        }
    }
    Ok(nodes)
}

/// The text a span covers.
#[must_use]
pub fn text(source: &str, span: Span) -> &str {
    &source[span.start..span.end]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression::Expr;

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
    fn raw_echoes_are_marked_raw() {
        let nodes = parse("{!! body !!}").unwrap();
        assert!(matches!(&nodes[0], Node::Echo { raw: true, .. }));
    }

    #[test]
    fn empty_echoes_are_errors() {
        let error = parse("a {{   }}").unwrap_err();
        assert_eq!(error.message, "empty `{{ }}`: expected an expression");
        assert_eq!(error.span, Span::new(2, 9));
        let error = parse("{!!!!}").unwrap_err();
        assert_eq!(error.message, "empty `{!! !!}`: expected an expression");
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
}
