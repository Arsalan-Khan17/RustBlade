//! Splits a template into text, echoes, comments and directives.
//!
//! The lexer works on byte offsets. Every delimiter it looks for is ASCII, so it never splits a
//! multi-byte character. Inside echoes and directive arguments it is string- and bracket-aware,
//! so `{{ '}}' }}` and `@if(name == ')')` end at the right place.
//!
//! After lexing, the line break right after a directive or a component tag is removed, as PHP
//! removes the line break after Blade's compiled `?>` (decision D-8, revised in 0.7 to match
//! Blade byte for byte; `docs/SYNTAX.md` §6).

use crate::diagnostics::{Diagnostic, Span};
use crate::directives::{self, Args, CustomDirectives};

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
    /// `@name` or `@name(arguments)`.
    Directive,
    /// A component or slot tag: `<x-name …>`, `<x-name … />` or `</x-name>`. The parser reads
    /// its attributes.
    Tag,
}

/// A piece of a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// What the token is.
    pub kind: TokenKind,
    /// The whole token, including delimiters.
    pub span: Span,
    /// The contents without delimiters: an echo's expression, a comment's text, or a
    /// directive's name, or a tag's name after `x-`. Equal to `span` for text.
    pub inner: Span,
    /// A directive's arguments, without the parentheses, when it has them.
    pub args: Option<Span>,
}

impl Token {
    fn text(span: Span) -> Self {
        Self {
            kind: TokenKind::Text,
            span,
            inner: span,
            args: None,
        }
    }
}

/// Splits `source` into tokens and applies the whitespace rule.
///
/// # Errors
///
/// Fails on an unclosed echo, comment, string literal, directive argument list or
/// `@verbatim`, and on a directive that requires arguments but has none.
pub fn tokenize(source: &str) -> Result<Vec<Token>, Diagnostic> {
    tokenize_with(source, &CustomDirectives::new())
}

/// [`tokenize`] with the host's custom directives (decision R-6): `@name` is a directive
/// when it is one of Blade's or one of `custom`, and text otherwise, as in Blade.
///
/// # Errors
///
/// As [`tokenize`].
pub fn tokenize_with(source: &str, custom: &CustomDirectives) -> Result<Vec<Token>, Diagnostic> {
    let tokens = Lexer {
        source,
        bytes: source.as_bytes(),
        tokens: Vec::new(),
        text_start: 0,
        custom,
    }
    .run()?;
    Ok(remove_line_breaks(source, tokens))
}

/// Whether `source` ends with a directive or component tag that Blade compiles to PHP ending
/// in `?>`, with nothing after it, not even a line break. Blade appends a layout's render to
/// an extending template after a line break, which PHP drops after `?>`: so the line break
/// shows unless the template ends this way.
///
/// ```
/// use rustblade_core::{directives::CustomDirectives, lexer::ends_with_directive};
///
/// let custom = CustomDirectives::new();
/// assert!(ends_with_directive("@section('a') x @endsection", &custom));
/// assert!(!ends_with_directive("@section('a') x @endsection\n", &custom));
/// assert!(!ends_with_directive("text", &custom));
/// ```
#[must_use]
pub fn ends_with_directive(source: &str, custom: &CustomDirectives) -> bool {
    let tokens = Lexer {
        source,
        bytes: source.as_bytes(),
        tokens: Vec::new(),
        text_start: 0,
        custom,
    }
    .run();
    tokens.is_ok_and(|tokens| {
        tokens
            .last()
            .is_some_and(|token| token.span.end == source.len() && ends_with_php_tag(source, token))
    })
}

struct Lexer<'a> {
    source: &'a str,
    custom: &'a CustomDirectives,
    bytes: &'a [u8],
    tokens: Vec<Token>,
    text_start: usize,
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

impl Lexer<'_> {
    fn flush(&mut self, end: usize) {
        if self.text_start < end {
            self.tokens
                .push(Token::text(Span::new(self.text_start, end)));
        }
    }

    fn name_end(&self, start: usize) -> usize {
        let mut end = start;
        while end < self.bytes.len() && is_name_byte(self.bytes[end]) {
            end += 1;
        }
        end
    }

    fn run(mut self) -> Result<Vec<Token>, Diagnostic> {
        let mut pos = 0;
        while pos < self.bytes.len() {
            pos = match self.bytes[pos] {
                b'{' => self.brace(pos)?,
                b'@' => self.at(pos)?,
                b'<' => self.tag(pos)?,
                _ => pos + 1,
            };
        }
        self.flush(self.bytes.len());
        Ok(self.tokens)
    }

    /// Handles `{{--`, `{!!` and `{{` at `pos`. Returns where to continue.
    fn brace(&mut self, pos: usize) -> Result<usize, Diagnostic> {
        let rest = &self.bytes[pos..];
        if rest.starts_with(b"{{--") {
            self.flush(pos);
            let inner_start = pos + 4;
            let Some(close) = self.source[inner_start..].find("--}}") else {
                return Err(Diagnostic::syntax(
                    "unclosed comment: `{{--` has no matching `--}}`",
                    Span::new(pos, inner_start),
                ));
            };
            let inner_end = inner_start + close;
            let end = inner_end + 4;
            self.tokens.push(Token {
                kind: TokenKind::Comment,
                span: Span::new(pos, end),
                inner: Span::new(inner_start, inner_end),
                args: None,
            });
            self.text_start = end;
            return Ok(end);
        }

        let (kind, open, close) = if rest.starts_with(b"{!!") {
            (TokenKind::RawEcho, "{!!", "!!}")
        } else if rest.starts_with(b"{{") {
            (TokenKind::Echo, "{{", "}}")
        } else {
            return Ok(pos + 1);
        };

        self.flush(pos);
        let opener = Span::new(pos, pos + open.len());
        let inner_end = find_close(self.source, opener.end, close).ok_or_else(|| {
            Diagnostic::syntax(format!("unclosed `{open}`: expected `{close}`"), opener)
        })??;
        let end = inner_end + close.len();
        self.tokens.push(Token {
            kind,
            span: Span::new(pos, end),
            inner: Span::new(opener.end, inner_end),
            args: None,
        });
        self.text_start = end;
        Ok(end)
    }

    /// Handles `@` at `pos`: escapes, `@verbatim`, and directives. Returns where to continue.
    fn at(&mut self, pos: usize) -> Result<usize, Diagnostic> {
        let rest = &self.bytes[pos + 1..];

        // `@{{ … }}` and `@{!! … !!}` print the echo literally, for JavaScript frameworks.
        for (open, close) in [("{{", "}}"), ("{!!", "!!}")] {
            if rest.starts_with(open.as_bytes()) {
                let after = pos + 1 + open.len();
                if let Some(found) = self.source[after..].find(close) {
                    self.flush(pos);
                    self.text_start = pos + 1;
                    return Ok(after + found + close.len());
                }
                // Unclosed: keep `@{{` and what follows as plain text.
                return Ok(after);
            }
        }

        // An `@` right after an ASCII letter, digit or `_` is part of a word, as in an email
        // address: Blade's `\B@` rule. After anything else, `.` and non-ASCII letters
        // included, it starts a directive, as in Laravel (checked in tests/laravel-conformance).
        if pos > 0 && is_name_byte(self.bytes[pos - 1]) {
            return Ok(pos + 1);
        }

        // `@@name` prints `@name`.
        if rest.first() == Some(&b'@') && rest.get(1).copied().is_some_and(is_name_start) {
            self.flush(pos);
            self.text_start = pos + 1;
            return Ok(self.name_end(pos + 2));
        }

        if !rest.first().copied().is_some_and(is_name_start) {
            return Ok(pos + 1);
        }
        let name = Span::new(pos + 1, self.name_end(pos + 1));
        let text = &self.source[name.start..name.end];
        let (spec_name, spec_args) = match directives::lookup(text) {
            Some(spec) => (spec.name, spec.args),
            // A custom directive takes arguments or not, as in Blade.
            None if self.custom.recognises(text) => (text, Args::Optional),
            // Not a directive: CSS `@media`, Alpine `@click`, and so on.
            None => return Ok(name.end),
        };

        if spec_name == "verbatim" {
            return self.verbatim(pos, name);
        }

        let mut end = name.end;
        let mut args = None;
        if spec_args != Args::None {
            let mut open = name.end;
            while open < self.bytes.len() && matches!(self.bytes[open], b' ' | b'\t') {
                open += 1;
            }
            if self.bytes.get(open) == Some(&b'(') {
                let opener = Span::new(open, open + 1);
                let close = find_close(self.source, open + 1, ")").ok_or_else(|| {
                    Diagnostic::syntax(
                        format!("unclosed `(` after `@{spec_name}`: expected `)`"),
                        opener,
                    )
                })??;
                args = Some(Span::new(open + 1, close));
                end = close + 1;
            } else if spec_args == Args::Required {
                return Err(Diagnostic::syntax(
                    format!("`@{spec_name}` needs arguments in parentheses"),
                    Span::new(pos, name.end),
                )
                .with_help(format!("write `@{spec_name}(…)`")));
            }
        }

        // `@code … @endcode`: the code is read as it is, like `@verbatim`'s content, and
        // becomes the directive's arguments, as in `@code(…)`.
        if spec_name == "code" && args.is_none() {
            let Some(found) = self.source[end..].find("@endcode") else {
                return Err(Diagnostic::syntax(
                    "`@code` is never closed: expected `@endcode`",
                    Span::new(pos, name.end),
                ));
            };
            args = Some(Span::new(end, end + found));
            end += found + "@endcode".len();
        }

        self.flush(pos);
        self.tokens.push(Token {
            kind: TokenKind::Directive,
            span: Span::new(pos, end),
            inner: name,
            args,
        });
        self.text_start = end;
        Ok(end)
    }

    /// Handles `<` at `pos`: a component or slot tag (`<x-name`, `</x-name`, or Blade's other
    /// spelling, `<x:name`), or text.
    fn tag(&mut self, pos: usize) -> Result<usize, Diagnostic> {
        let rest = &self.bytes[pos..];
        let name_start = if rest.starts_with(b"</x-") || rest.starts_with(b"</x:") {
            pos + 4
        } else if rest.starts_with(b"<x-") || rest.starts_with(b"<x:") {
            pos + 3
        } else {
            return Ok(pos + 1);
        };
        if !self
            .bytes
            .get(name_start)
            .is_some_and(u8::is_ascii_alphabetic)
        {
            return Ok(pos + 1);
        }
        let mut name_end = name_start;
        while name_end < self.bytes.len()
            && (is_name_byte(self.bytes[name_end])
                || matches!(self.bytes[name_end], b'-' | b'.' | b':'))
        {
            name_end += 1;
        }

        // Find the closing `>`, skipping quoted attribute values and `{{ … }}`.
        let unclosed = || {
            Diagnostic::syntax(
                format!(
                    "unclosed tag `<{}`: expected `>`",
                    &self.source[pos + 1..name_end]
                ),
                Span::new(pos, name_end),
            )
        };
        let mut at = name_end;
        loop {
            let Some(&byte) = self.bytes.get(at) else {
                return Err(unclosed());
            };
            match byte {
                b'>' => break,
                quote @ (b'"' | b'\'') => {
                    // HTML attribute values have no backslash escapes.
                    let close = self.bytes[at + 1..]
                        .iter()
                        .position(|&b| b == quote)
                        .ok_or_else(unclosed)?;
                    at += close + 2;
                }
                b'{' if self.bytes[at..].starts_with(b"{{") => {
                    let close = find_close(self.source, at + 2, "}}").ok_or_else(unclosed)??;
                    at = close + 2;
                }
                _ => at += 1,
            }
        }
        let end = at + 1;
        self.flush(pos);
        self.tokens.push(Token {
            kind: TokenKind::Tag,
            span: Span::new(pos, end),
            inner: Span::new(name_start, name_end),
            args: None,
        });
        self.text_start = end;
        Ok(end)
    }

    fn verbatim(&mut self, pos: usize, name: Span) -> Result<usize, Diagnostic> {
        let Some(found) = self.source[name.end..].find("@endverbatim") else {
            return Err(Diagnostic::syntax(
                "`@verbatim` is never closed: expected `@endverbatim`",
                Span::new(pos, name.end),
            ));
        };
        self.flush(pos);
        // Blade copies a verbatim block as it is, line breaks included.
        let content = Span::new(name.end, name.end + found);
        if !content.is_empty() {
            self.tokens.push(Token::text(content));
        }
        let end = content.end + "@endverbatim".len();
        self.text_start = end;
        Ok(end)
    }
}

/// Finds the offset of `close` at bracket depth zero, skipping string literals. Returns `None`
/// when it never appears, and an error for an unterminated string.
pub(crate) fn find_close(
    source: &str,
    start: usize,
    close: &str,
) -> Option<Result<usize, Diagnostic>> {
    let bytes = source.as_bytes();
    let mut depth = 0usize;
    let mut pos = start;

    while pos < bytes.len() {
        // Compare bytes, not `&str` slices: `pos` steps through bytes and may sit inside a
        // multi-byte character, where slicing the `str` would panic.
        if depth == 0 && bytes[pos..].starts_with(close.as_bytes()) {
            return Some(Ok(pos));
        }
        match bytes[pos] {
            quote @ (b'\'' | b'"') => match skip_string(bytes, pos, quote) {
                Ok(next) => {
                    pos = next;
                    continue;
                }
                Err(error) => return Some(Err(error)),
            },
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        pos += 1;
    }
    None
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

/// Whether Blade compiles `token` to PHP that ends with `?>`, after which PHP drops one line
/// break. `@class` and `@style` end inside the attribute's quotes, `@extends` compiles to
/// nothing (its render goes at the end of the template), and an opening `<x-slot>` tag ends
/// with a space; everything else that Blade compiles does end with `?>`.
fn ends_with_php_tag(source: &str, token: &Token) -> bool {
    let name = &source[token.inner.start..token.inner.end];
    match token.kind {
        TokenKind::Directive => !matches!(name, "class" | "style" | "extends" | "extendsFirst"),
        TokenKind::Tag => {
            let text = &source[token.span.start..token.span.end];
            let opens_slot =
                !text.starts_with("</") && (name == "slot" || name.starts_with("slot:"));
            !(opens_slot && !text.ends_with("/>"))
        }
        _ => false,
    }
}

/// Decision D-8, as Blade does it: the line break right after a directive or a component tag
/// is removed, as PHP removes the line break that follows `?>`. Only a line break directly
/// after it: `@endif  ` followed by a line break keeps both. A comment in between is no text
/// (Blade removes comments after compiling directives), so `@endif{{-- note --}}` followed by
/// a line break loses it too. Indentation before a directive stays, as in Blade.
fn remove_line_breaks(source: &str, mut tokens: Vec<Token>) -> Vec<Token> {
    for index in 0..tokens.len() {
        if !ends_with_php_tag(source, &tokens[index]) {
            continue;
        }
        let mut end = tokens[index].span.end;
        let mut next = index + 1;
        while let Some(token) = tokens.get(next) {
            if token.kind != TokenKind::Comment || token.span.start != end {
                break;
            }
            end = token.span.end;
            next += 1;
        }
        let Some(token) = tokens.get_mut(next) else {
            continue;
        };
        if token.kind != TokenKind::Text || token.span.start != end {
            continue;
        }
        let text = &source[token.span.start..token.span.end];
        let skip = if text.starts_with("\r\n") {
            2
        } else if text.starts_with('\n') {
            1
        } else {
            0
        };
        token.span.start += skip;
        token.inner.start = token.span.start;
    }
    tokens.retain(|token| token.kind != TokenKind::Text || !token.span.is_empty());
    tokens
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

    /// The text the template prints, with each directive shown as `<name>`.
    fn shape(source: &str) -> String {
        tokenize(source)
            .unwrap()
            .into_iter()
            .map(|token| match token.kind {
                TokenKind::Text => source[token.span.start..token.span.end].to_owned(),
                TokenKind::Directive => {
                    format!("<{}>", &source[token.inner.start..token.inner.end])
                }
                TokenKind::Echo | TokenKind::RawEcho => "<echo>".to_owned(),
                TokenKind::Comment => String::new(),
                TokenKind::Tag => format!("[{}]", &source[token.inner.start..token.inner.end]),
            })
            .collect()
    }

    fn args(source: &str) -> Vec<Option<&str>> {
        tokenize(source)
            .unwrap()
            .into_iter()
            .filter(|token| token.kind == TokenKind::Directive)
            .map(|token| token.args.map(|span| &source[span.start..span.end]))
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
    fn comments_may_contain_echo_delimiters_and_directives() {
        assert_eq!(
            kinds("{{-- {{ x }} @if(a) --}}"),
            vec![(TokenKind::Comment, " {{ x }} @if(a) ")]
        );
    }

    #[test]
    fn unclosed_constructs_point_at_their_opener() {
        let error = tokenize("ab {{ x").unwrap_err();
        assert_eq!(error.message, "unclosed `{{`: expected `}}`");
        assert_eq!(error.span, Span::new(3, 5));
        assert_eq!(
            tokenize("{!! x }}").unwrap_err().message,
            "unclosed `{!!`: expected `!!}`"
        );
        assert_eq!(tokenize("x {{-- note").unwrap_err().span, Span::new(2, 6));
        let error = tokenize("{{ 'abc }}").unwrap_err();
        assert_eq!(error.message, "unterminated string literal");
        assert_eq!(error.span, Span::new(3, 4));
        let error = tokenize("@if(a && (b)").unwrap_err();
        assert_eq!(error.message, "unclosed `(` after `@if`: expected `)`");
        assert_eq!(error.span, Span::new(3, 4));
        assert_eq!(
            tokenize("@verbatim {{ x }}").unwrap_err().message,
            "`@verbatim` is never closed: expected `@endverbatim`"
        );
    }

    /// Regression: `find_close` sliced the source at byte offsets inside multi-byte characters
    /// and panicked (found by the `properties` proptest).
    #[test]
    fn multibyte_characters_inside_echoes_do_not_panic() {
        assert_eq!(kinds("{{ é }}"), vec![(TokenKind::Echo, " é ")]);
        assert_eq!(kinds("{!! ண !!}"), vec![(TokenKind::RawEcho, " ண ")]);
        assert_eq!(args("@if(ண)"), vec![Some("ண")]);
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

    #[test]
    fn recognises_directives_and_their_arguments() {
        assert_eq!(shape("a @if(x) b @endif c"), "a <if> b <endif> c");
        assert_eq!(
            args("@if(a && (b || c)) @endif"),
            vec![Some("a && (b || c)"), None]
        );
        assert_eq!(
            args("@if (x)"),
            vec![Some("x")],
            "spaces before ( are allowed"
        );
        assert_eq!(args("@if(name == ')')"), vec![Some("name == ')'")]);
        assert_eq!(args("@break @break(x)"), vec![None, Some("x")]);
    }

    #[test]
    fn directives_without_arguments_leave_parentheses_as_text() {
        assert_eq!(shape("@else (see above)"), "<else> (see above)");
    }

    #[test]
    fn a_line_break_before_parentheses_is_not_an_argument_list() {
        assert_eq!(args("@break\n(x)"), vec![None]);
    }

    #[test]
    fn required_arguments_are_enforced() {
        let error = tokenize("x @if y").unwrap_err();
        assert_eq!(error.message, "`@if` needs arguments in parentheses");
        assert_eq!(error.span, Span::new(2, 5));
    }

    #[test]
    fn unknown_at_words_are_text() {
        assert_eq!(
            shape("@media (x) { } @click=\"go\" @font-face"),
            "@media (x) { } @click=\"go\" @font-face"
        );
        assert_eq!(shape("@ifx @endifx"), "@ifx @endifx");
        assert_eq!(shape("@ alone @1"), "@ alone @1");
    }

    #[test]
    fn at_signs_inside_words_are_text() {
        assert_eq!(
            shape("mail me@if.com or a_@if(x)"),
            "mail me@if.com or a_@if(x)"
        );
        assert_eq!(shape("5@if(x)"), "5@if(x)");
    }

    #[test]
    fn at_signs_after_other_characters_start_directives() {
        // Blade's `\B@`: only an ASCII word character before `@` makes it text.
        assert_eq!(shape("a.@method('PUT')"), "a.<method>");
        assert_eq!(shape("é@method('PUT')"), "é<method>");
        assert_eq!(shape("a-@method('PUT')"), "a-<method>");
    }

    #[test]
    fn escapes_print_literally() {
        assert_eq!(shape("@@if(x) and @@foreach"), "@if(x) and @foreach");
        assert_eq!(
            shape("@{{ name }} and @{!! raw !!}"),
            "{{ name }} and {!! raw !!}"
        );
        assert_eq!(
            shape("@{{ unclosed"),
            "@{{ unclosed",
            "an unclosed escape is plain text"
        );
        assert_eq!(shape("@@ and @@1"), "@@ and @@1");
    }

    #[test]
    fn verbatim_content_is_not_parsed() {
        assert_eq!(
            shape("a @verbatim {{ x }} @if(y) @endverbatim b"),
            "a  {{ x }} @if(y)  b"
        );
        assert_eq!(shape("@verbatim@endverbatim"), "");
    }

    // Blade's whitespace (D-8, revised in 0.7): PHP drops the line break right after each
    // directive's `?>`. Checked against Laravel in tests/laravel-conformance.

    #[test]
    fn the_line_break_after_a_directive_goes() {
        let source =
            "<ul>\n    @foreach(items as item)\n    <li>{{ item }}</li>\n    @endforeach\n</ul>\n";
        assert_eq!(
            shape(source),
            "<ul>\n    <foreach>    <li><echo></li>\n    <endforeach></ul>\n"
        );
        assert_eq!(shape("  @if(a) yes @endif\n"), "  <if> yes <endif>");
        assert_eq!(shape("  @json(x)\n"), "  <json>", "output directives too");
        assert_eq!(shape("@if(x)\nyes\n@endif"), "<if>yes\n<endif>");
    }

    #[test]
    fn only_a_line_break_directly_after_the_directive_goes() {
        assert_eq!(
            shape("x\n  {{ a }}\n"),
            "x\n  <echo>\n",
            "echoes keep theirs"
        );
        assert_eq!(shape("a\r\n  @endif  \r\nb"), "a\r\n  <endif>  \r\nb");
        assert_eq!(shape("a\r\n@endif\r\nb"), "a\r\n<endif>b");
        assert_eq!(shape("@endif\n\nb"), "<endif>\nb", "one line break only");
        assert_eq!(shape("{{-- c --}}\nb"), "\nb", "comments keep theirs");
    }

    #[test]
    fn a_comment_after_a_directive_is_no_text() {
        assert_eq!(
            shape("a\n  @if(x) {{-- note --}} @foreach(y as z)\nb"),
            "a\n  <if>  <foreach>b"
        );
        assert_eq!(shape("@endif{{-- c --}}\nb"), "<endif>b");
    }

    #[test]
    fn class_style_and_extends_keep_the_line_break() {
        // `@class` and `@style` end inside the attribute's quotes; `@extends` compiles to
        // nothing.
        assert_eq!(shape("@class(['a'])\nb"), "<class>\nb");
        assert_eq!(shape("@style(['a'])\nb"), "<style>\nb");
        assert_eq!(shape("@extends('x')\nb"), "<extends>\nb");
    }

    #[test]
    fn ends_with_a_directive() {
        let custom = CustomDirectives::new();
        assert!(ends_with_directive("a @endsection", &custom));
        assert!(!ends_with_directive("a @endsection\n", &custom));
        assert!(!ends_with_directive("a @class(['x'])", &custom));
        assert!(ends_with_directive("<x-alert />", &custom));
    }

    #[test]
    fn recognises_component_tags() {
        assert_eq!(
            shape_tags(
                "a <x-alert type=\"x > y\" :user='u' {{ attributes }}>b</x-alert> <x-icon/> <xy> <x-1>"
            ),
            "a [alert]b[alert] [icon] <xy> <x-1>"
        );
        assert_eq!(
            shape_tags("<x-forms.input /><x-billing::invoice />"),
            "[forms.input][billing::invoice]"
        );
        let error = tokenize("<x-alert type=\"x").unwrap_err();
        assert_eq!(error.message, "unclosed tag `<x-alert`: expected `>`");
    }

    #[test]
    fn the_line_break_after_a_component_tag_goes() {
        // An opening `<x-slot>` compiles to `@slot(…)` followed by a space, so it keeps it.
        assert_eq!(
            shape_tags("<x-card>\n    <x-slot:title>\n    T\n    </x-slot>\n</x-card>\n"),
            "[card]    [slot:title]\n    T\n    [slot][card]"
        );
        assert_eq!(shape_tags("<x-a>b</x-a>\nc<x-i />\nd"), "[a]b[a]c[i]d");
    }

    fn shape_tags(source: &str) -> String {
        tokenize(source)
            .unwrap()
            .into_iter()
            .map(|token| match token.kind {
                TokenKind::Tag => format!("[{}]", &source[token.inner.start..token.inner.end]),
                _ => source[token.span.start..token.span.end].to_owned(),
            })
            .collect()
    }
}
