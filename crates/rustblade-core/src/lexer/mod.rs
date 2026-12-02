//! Splits a template into text, echoes and comments.
//!
//! The lexer works on byte offsets. Every delimiter it looks for is ASCII, so it never splits
//! a multi-byte character. Inside echoes it is string- and bracket-aware, so `{{ '}}' }}` and
//! `{{ {a: {b: 1}} }}` end at the right place.

use crate::diagnostics::{Diagnostic, Span};

/// What a [`Token`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// Literal text, copied to the output.
    Text,
    /// `{{ expression }}`.
    Echo,
    /// `{!! expression !!}`.
    RawEcho,
    /// `{{-- comment --}}`.
    Comment,
}

/// A piece of a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// What the token is.
    pub kind: TokenKind,
    /// The whole token, including delimiters.
    pub span: Span,
    /// The token's contents without delimiters: the expression of an echo, or the text of a
    /// comment. Equal to `span` for text.
    pub inner: Span,
}

/// Splits `source` into tokens.
///
/// # Errors
///
/// Fails on an unclosed echo, comment or string literal.
pub fn tokenize(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut text_start = 0;
    let mut pos = 0;

    while pos < bytes.len() {
        if bytes[pos] != b'{' {
            pos += 1;
            continue;
        }
        let rest = &source[pos..];

        if rest.starts_with("{{--") {
            push_text(&mut tokens, text_start, pos);
            let inner_start = pos + 4;
            let Some(close) = source[inner_start..].find("--}}") else {
                return Err(Diagnostic::syntax(
                    "unclosed comment: `{{--` has no matching `--}}`",
                    Span::new(pos, inner_start),
                ));
            };
            let inner_end = inner_start + close;
            let end = inner_end + 4;
            tokens.push(Token {
                kind: TokenKind::Comment,
                span: Span::new(pos, end),
                inner: Span::new(inner_start, inner_end),
            });
            pos = end;
            text_start = end;
            continue;
        }

        let delimiters = if rest.starts_with("{!!") {
            Some((TokenKind::RawEcho, "{!!", "!!}"))
        } else if rest.starts_with("{{") {
            Some((TokenKind::Echo, "{{", "}}"))
        } else {
            None
        };

        if let Some((kind, open, close)) = delimiters {
            push_text(&mut tokens, text_start, pos);
            let opener = Span::new(pos, pos + open.len());
            let inner_start = opener.end;
            let inner_end = find_close(source, inner_start, close, opener, open)?;
            let end = inner_end + close.len();
            tokens.push(Token {
                kind,
                span: Span::new(pos, end),
                inner: Span::new(inner_start, inner_end),
            });
            pos = end;
            text_start = end;
            continue;
        }

        pos += 1;
    }

    push_text(&mut tokens, text_start, bytes.len());
    Ok(tokens)
}

fn push_text(tokens: &mut Vec<Token>, start: usize, end: usize) {
    if start < end {
        let span = Span::new(start, end);
        tokens.push(Token {
            kind: TokenKind::Text,
            span,
            inner: span,
        });
    }
}

/// Finds the offset of `close` at bracket depth zero, skipping string literals.
fn find_close(
    source: &str,
    start: usize,
    close: &str,
    opener: Span,
    open: &str,
) -> Result<usize, Diagnostic> {
    let bytes = source.as_bytes();
    let mut depth = 0usize;
    let mut pos = start;

    while pos < bytes.len() {
        // Compare bytes, not `&str` slices: `pos` steps through bytes and may sit inside a
        // multi-byte character, where slicing the `str` would panic.
        if depth == 0 && bytes[pos..].starts_with(close.as_bytes()) {
            return Ok(pos);
        }
        match bytes[pos] {
            quote @ (b'\'' | b'"') => {
                pos = skip_string(bytes, pos, quote)?;
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        pos += 1;
    }

    Err(Diagnostic::syntax(
        format!("unclosed `{open}`: expected `{close}`"),
        opener,
    ))
}

/// Returns the offset just past the string literal that starts at `start`.
fn skip_string(bytes: &[u8], start: usize, quote: u8) -> Result<usize, Diagnostic> {
    let mut pos = start + 1;
    while pos < bytes.len() {
        match bytes[pos] {
            b'\\' => pos += 2,
            byte if byte == quote => return Ok(pos + 1),
            _ => pos += 1,
        }
    }
    Err(Diagnostic::syntax(
        "unterminated string literal",
        Span::new(start, start + 1),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<(TokenKind, &str)> {
        tokenize(source)
            .unwrap()
            .into_iter()
            .map(|token| (token.kind, &source[token.inner.start..token.inner.end]))
            .collect()
    }

    #[test]
    fn splits_text_echoes_raw_echoes_and_comments() {
        assert_eq!(
            kinds("<h1>{{ user.name }}</h1>{!! body !!}{{-- note --}}end"),
            vec![
                (TokenKind::Text, "<h1>"),
                (TokenKind::Echo, " user.name "),
                (TokenKind::Text, "</h1>"),
                (TokenKind::RawEcho, " body "),
                (TokenKind::Comment, " note "),
                (TokenKind::Text, "end"),
            ]
        );
    }

    #[test]
    fn plain_text_and_single_braces_stay_text() {
        assert_eq!(kinds("a { b } c"), vec![(TokenKind::Text, "a { b } c")]);
        assert_eq!(kinds(""), vec![]);
    }

    #[test]
    fn delimiters_inside_strings_do_not_close_an_echo() {
        assert_eq!(
            kinds(r#"{{ '}}' }}{{ "a\"}}" }}"#),
            vec![
                (TokenKind::Echo, " '}}' "),
                (TokenKind::Echo, r#" "a\"}}" "#)
            ]
        );
    }

    #[test]
    fn nested_braces_do_not_close_an_echo() {
        assert_eq!(
            kinds("{{ {a: {b: 1}} }}x"),
            vec![(TokenKind::Echo, " {a: {b: 1}} "), (TokenKind::Text, "x")]
        );
    }

    #[test]
    fn comments_may_contain_echo_delimiters() {
        assert_eq!(
            kinds("{{-- {{ x }} --}}"),
            vec![(TokenKind::Comment, " {{ x }} ")]
        );
    }

    #[test]
    fn unclosed_constructs_point_at_their_opener() {
        let error = tokenize("ab {{ x").unwrap_err();
        assert_eq!(error.message, "unclosed `{{`: expected `}}`");
        assert_eq!(error.span, Span::new(3, 5));

        let error = tokenize("{!! x }}").unwrap_err();
        assert_eq!(error.message, "unclosed `{!!`: expected `!!}`");

        let error = tokenize("x {{-- note").unwrap_err();
        assert_eq!(error.span, Span::new(2, 6));

        let error = tokenize("{{ 'abc }}").unwrap_err();
        assert_eq!(error.message, "unterminated string literal");
        assert_eq!(error.span, Span::new(3, 4));
    }

    /// Regression: `find_close` sliced the source at byte offsets inside multi-byte characters
    /// and panicked (found by the `properties` proptest).
    #[test]
    fn multibyte_characters_inside_echoes_do_not_panic() {
        assert_eq!(kinds("{{ é }}"), vec![(TokenKind::Echo, " é ")]);
        assert_eq!(kinds("{!! ண !!}"), vec![(TokenKind::RawEcho, " ண ")]);
        assert!(tokenize("{{ é").is_err());
        assert!(tokenize("{{ ண!").is_err());
    }

    #[test]
    fn multibyte_text_is_preserved() {
        assert_eq!(
            kinds("héllo {{ x }} wörld"),
            vec![
                (TokenKind::Text, "héllo "),
                (TokenKind::Echo, " x "),
                (TokenKind::Text, " wörld")
            ]
        );
    }
}
