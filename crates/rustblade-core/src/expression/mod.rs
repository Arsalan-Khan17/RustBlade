//! The expression language: literals, variables, `.` property access, `[ ]` indexing and
//! parentheses.
//!
//! The rest of the grammar in `docs/SYNTAX.md` §3 (operators, `??`, `?.`, helper calls, list
//! and map literals) arrives in Milestone 2. Until then those operators are recognised and
//! reported as unsupported rather than as unexpected characters.

use std::fmt;

use crate::diagnostics::{Diagnostic, Span};

/// The deepest nesting of parentheses and brackets an expression may have.
pub const MAX_NESTING: usize = 128;

/// A literal value written in a template.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer such as `42`.
    Int(i64),
    /// A float such as `1.5`.
    Float(f64),
    /// A string such as `'Guest'`.
    Str(String),
}

/// An expression.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Expr {
    /// A literal value.
    Literal {
        /// The value.
        value: Literal,
        /// Where it is written.
        span: Span,
    },
    /// A variable from the context, such as `user`.
    Var {
        /// The variable's name.
        name: String,
        /// Where it is written.
        span: Span,
    },
    /// Property access, `object.key`.
    Get {
        /// The value whose key is read.
        object: Box<Expr>,
        /// The key.
        key: String,
        /// The whole expression.
        span: Span,
    },
    /// Indexing, `object[index]`.
    Index {
        /// The list or map being indexed.
        object: Box<Expr>,
        /// The index or key.
        index: Box<Expr>,
        /// The whole expression.
        span: Span,
    },
}

impl Expr {
    /// The source range of the whole expression.
    #[must_use]
    pub const fn span(&self) -> Span {
        match self {
            Self::Literal { span, .. }
            | Self::Var { span, .. }
            | Self::Get { span, .. }
            | Self::Index { span, .. } => *span,
        }
    }
}

/// Displays an expression in normalised form, such as `user.profile[0]`, for messages.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Literal { value, .. } => match value {
                Literal::Null => f.write_str("null"),
                Literal::Bool(value) => write!(f, "{value}"),
                Literal::Int(value) => write!(f, "{value}"),
                Literal::Float(value) => write!(f, "{value:?}"),
                Literal::Str(value) => write!(f, "{value:?}"),
            },
            Self::Var { name, .. } => f.write_str(name),
            Self::Get { object, key, .. } => write!(f, "{object}.{key}"),
            Self::Index { object, index, .. } => write!(f, "{object}[{index}]"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    Dot,
    LBracket,
    RBracket,
    LParen,
    RParen,
    /// An operator or punctuation mark that is valid RustBlade but not supported yet.
    Unsupported(&'static str),
}

/// Operators that later milestones add, longest first so that `==` is not read as `=`.
const UNSUPPORTED: &[&str] = &[
    "??", "?.", "==", "!=", "<=", ">=", "&&", "||", "=>", "<", ">", "!", "-", "+", "*", "/", "%",
    ",", ":", "{", "}", "?", "=",
];

struct Lexer<'a> {
    source: &'a str,
    pos: usize,
    end: usize,
}

impl Lexer<'_> {
    fn tokens(mut self) -> Result<Vec<(Tok, Span)>, Diagnostic> {
        let mut tokens = Vec::new();
        while let Some(token) = self.next_token()? {
            tokens.push(token);
        }
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.source[self.pos..self.end].chars().next()
    }

    fn next_token(&mut self) -> Result<Option<(Tok, Span)>, Diagnostic> {
        while let Some(c) = self.peek() {
            if !c.is_whitespace() {
                break;
            }
            self.pos += c.len_utf8();
        }
        let start = self.pos;
        let Some(c) = self.peek() else {
            return Ok(None);
        };

        let token = match c {
            'a'..='z' | 'A'..='Z' | '_' => {
                let len = self.source[start..self.end]
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(self.end - start);
                self.pos += len;
                Tok::Ident(self.source[start..self.pos].to_owned())
            }
            '0'..='9' => self.number()?,
            '\'' | '"' => self.string(c)?,
            '.' => self.single(Tok::Dot),
            '[' => self.single(Tok::LBracket),
            ']' => self.single(Tok::RBracket),
            '(' => self.single(Tok::LParen),
            ')' => self.single(Tok::RParen),
            _ => {
                let rest = &self.source[start..self.end];
                if let Some(&op) = UNSUPPORTED.iter().find(|op| rest.starts_with(**op)) {
                    self.pos += op.len();
                    Tok::Unsupported(op)
                } else {
                    return Err(Diagnostic::syntax(
                        format!("unexpected character `{c}` in expression"),
                        Span::new(start, start + c.len_utf8()),
                    ));
                }
            }
        };
        Ok(Some((token, Span::new(start, self.pos))))
    }

    fn single(&mut self, token: Tok) -> Tok {
        self.pos += 1;
        token
    }

    fn digits(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn number(&mut self) -> Result<Tok, Diagnostic> {
        let start = self.pos;
        self.digits();
        let mut float = false;

        let rest = &self.source[self.pos..self.end];
        if rest.starts_with('.') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
            float = true;
            self.pos += 1;
            self.digits();
        }
        let rest = &self.source[self.pos..self.end];
        if rest.starts_with(['e', 'E']) {
            let sign = usize::from(rest[1..].starts_with(['+', '-']));
            if rest[1 + sign..].starts_with(|c: char| c.is_ascii_digit()) {
                float = true;
                self.pos += 1 + sign;
                self.digits();
            }
        }

        let span = Span::new(start, self.pos);
        let text: String = self.source[start..self.pos]
            .chars()
            .filter(|&c| c != '_')
            .collect();
        if float {
            text.parse()
                .map(Tok::Float)
                .map_err(|_| Diagnostic::syntax("invalid number", span))
        } else {
            text.parse().map(Tok::Int).map_err(|_| {
                Diagnostic::syntax("integer literal is too large for a 64-bit integer", span)
            })
        }
    }

    fn string(&mut self, quote: char) -> Result<Tok, Diagnostic> {
        let start = self.pos;
        self.pos += 1;
        let mut value = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(Diagnostic::syntax(
                    "unterminated string literal",
                    Span::new(start, start + 1),
                ));
            };
            self.pos += c.len_utf8();
            if c == quote {
                return Ok(Tok::Str(value));
            }
            if c != '\\' {
                value.push(c);
                continue;
            }
            let escape_start = self.pos - 1;
            let Some(escaped) = self.peek() else {
                continue;
            };
            self.pos += escaped.len_utf8();
            match escaped {
                '\\' | '\'' | '"' => value.push(escaped),
                'n' => value.push('\n'),
                'r' => value.push('\r'),
                't' => value.push('\t'),
                '0' => value.push('\0'),
                'u' => value.push(self.unicode_escape(escape_start)?),
                other => {
                    return Err(Diagnostic::syntax(
                        format!("unknown escape `\\{other}` in string"),
                        Span::new(escape_start, self.pos),
                    )
                    .with_help(r#"valid escapes are \\ \' \" \n \r \t \0 and \u{…}"#));
                }
            }
        }
    }

    fn unicode_escape(&mut self, escape_start: usize) -> Result<char, Diagnostic> {
        let invalid = |end| {
            Diagnostic::syntax(
                "invalid unicode escape: expected `\\u{…}` with 1 to 6 hex digits",
                Span::new(escape_start, end),
            )
        };
        let rest = &self.source[self.pos..self.end];
        let Some(body) = rest.strip_prefix('{') else {
            return Err(invalid(self.pos));
        };
        let Some(close) = body.find('}') else {
            return Err(invalid(self.pos));
        };
        let hex = &body[..close];
        self.pos += close + 2;
        if hex.is_empty() || hex.len() > 6 {
            return Err(invalid(self.pos));
        }
        u32::from_str_radix(hex, 16)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| invalid(self.pos))
    }
}

struct Parser {
    tokens: Vec<(Tok, Span)>,
    pos: usize,
    end: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&(Tok, Span)> {
        self.tokens.get(self.pos)
    }

    /// The span of the next token, or the empty position at the end of the expression.
    fn here(&self) -> Span {
        self.peek().map_or_else(
            || {
                let start = self.tokens.last().map_or(self.end, |(_, span)| span.end);
                Span::new(start, self.end)
            },
            |(_, span)| *span,
        )
    }

    fn unsupported(op: &str, span: Span) -> Diagnostic {
        Diagnostic::syntax(
            format!("`{op}` is not supported in expressions yet"),
            span,
        )
        .with_help("this version supports variables, `.` property access, `[ ]` indexing, literals and parentheses")
    }

    fn expression(&mut self) -> Result<Expr, Diagnostic> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(Diagnostic::syntax(
                format!("expression is nested more than {MAX_NESTING} levels deep"),
                self.here(),
            ));
        }
        let expr = self.postfix();
        self.depth -= 1;
        expr
    }

    fn postfix(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.primary()?;
        loop {
            match self.peek() {
                Some((Tok::Dot, _)) => {
                    self.pos += 1;
                    match self.peek().cloned() {
                        Some((Tok::Ident(key), key_span)) => {
                            self.pos += 1;
                            let span = expr.span().join(key_span);
                            expr = Expr::Get {
                                object: Box::new(expr),
                                key,
                                span,
                            };
                        }
                        Some((Tok::Int(index), span)) => {
                            return Err(Diagnostic::syntax(
                                format!("expected a name after `.`, found `{index}`"),
                                span,
                            )
                            .with_help(format!("index lists with brackets: `{expr}[{index}]`")));
                        }
                        _ => {
                            return Err(Diagnostic::syntax(
                                "expected a name after `.`",
                                self.here(),
                            ));
                        }
                    }
                }
                Some((Tok::LBracket, _)) => {
                    self.pos += 1;
                    let index = self.expression()?;
                    let close = self.expect(&Tok::RBracket, "`]`")?;
                    let span = expr.span().join(close);
                    expr = Expr::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                        span,
                    };
                }
                _ => return Ok(expr),
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, Diagnostic> {
        let Some((token, span)) = self.peek().cloned() else {
            return Err(Diagnostic::syntax("expected an expression", self.here()));
        };
        self.pos += 1;
        let literal = |value| Ok(Expr::Literal { value, span });
        match token {
            Tok::Ident(name) => match name.as_str() {
                "null" => literal(Literal::Null),
                "true" => literal(Literal::Bool(true)),
                "false" => literal(Literal::Bool(false)),
                _ => Ok(Expr::Var { name, span }),
            },
            Tok::Int(value) => literal(Literal::Int(value)),
            Tok::Float(value) => literal(Literal::Float(value)),
            Tok::Str(value) => literal(Literal::Str(value)),
            Tok::LParen => {
                let inner = self.expression()?;
                self.expect(&Tok::RParen, "`)`")?;
                Ok(inner)
            }
            // A minus sign directly before a number is a negative literal, as in `items[-1]`.
            // General unary minus arrives with the rest of the operators.
            Tok::Unsupported("-") => match self.peek().cloned() {
                Some((Tok::Int(value), number)) => {
                    self.pos += 1;
                    Ok(Expr::Literal {
                        value: Literal::Int(-value),
                        span: span.join(number),
                    })
                }
                Some((Tok::Float(value), number)) => {
                    self.pos += 1;
                    Ok(Expr::Literal {
                        value: Literal::Float(-value),
                        span: span.join(number),
                    })
                }
                _ => Err(Self::unsupported("-", span)),
            },
            Tok::Unsupported(op) => Err(Self::unsupported(op, span)),
            Tok::Dot | Tok::RBracket | Tok::RParen | Tok::LBracket => Err(Diagnostic::syntax(
                format!("expected an expression, found `{}`", describe(&token)),
                span,
            )),
        }
    }

    fn expect(&mut self, expected: &Tok, name: &str) -> Result<Span, Diagnostic> {
        match self.peek() {
            Some((token, span)) if token == expected => {
                let span = *span;
                self.pos += 1;
                Ok(span)
            }
            Some((Tok::Unsupported(op), span)) => Err(Self::unsupported(op, *span)),
            _ => Err(Diagnostic::syntax(format!("expected {name}"), self.here())),
        }
    }
}

fn describe(token: &Tok) -> String {
    match token {
        Tok::Ident(name) => name.clone(),
        Tok::Int(value) => value.to_string(),
        Tok::Float(value) => value.to_string(),
        Tok::Str(value) => format!("{value:?}"),
        Tok::Dot => ".".to_owned(),
        Tok::LBracket => "[".to_owned(),
        Tok::RBracket => "]".to_owned(),
        Tok::LParen => "(".to_owned(),
        Tok::RParen => ")".to_owned(),
        Tok::Unsupported(op) => (*op).to_owned(),
    }
}

/// Parses the expression in `region` of `source`. Spans in the result and in errors are
/// offsets into `source`.
///
/// # Errors
///
/// Fails with a syntax diagnostic when the region isn't a valid expression.
pub fn parse_expression(source: &str, region: Span) -> Result<Expr, Diagnostic> {
    let tokens = Lexer {
        source,
        pos: region.start,
        end: region.end,
    }
    .tokens()?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        end: region.end,
        depth: 0,
    };
    let expr = parser.expression()?;
    match parser.peek() {
        None => Ok(expr),
        Some((Tok::Unsupported(op), span)) => Err(Parser::unsupported(op, *span)),
        Some((token, span)) => Err(Diagnostic::syntax(
            format!("unexpected `{}` after the expression", describe(token)),
            *span,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<Expr, Diagnostic> {
        parse_expression(source, Span::new(0, source.len()))
    }

    fn shown(source: &str) -> String {
        parse(source).unwrap().to_string()
    }

    #[test]
    fn parses_paths_and_indexes() {
        assert_eq!(shown("user"), "user");
        assert_eq!(shown(" user.profile.avatar "), "user.profile.avatar");
        assert_eq!(shown("users[0].name"), "users[0].name");
        assert_eq!(shown("map['a key'][\"b\"]"), r#"map["a key"]["b"]"#);
        assert_eq!(shown("matrix[i][j]"), "matrix[i][j]");
        assert_eq!(shown("(user).name"), "user.name");
    }

    #[test]
    fn parses_literals() {
        assert_eq!(shown("null"), "null");
        assert_eq!(shown("true"), "true");
        assert_eq!(shown("1_000"), "1000");
        assert_eq!(shown("-3"), "-3");
        assert_eq!(shown("- 1.5"), "-1.5");
        assert_eq!(shown("items[-1]"), "items[-1]");
        assert_eq!(shown("1.5"), "1.5");
        assert_eq!(shown("2e3"), "2000.0");
        assert_eq!(shown(r"'it\'s'"), r#""it's""#);
        assert_eq!(shown(r#""tab\there""#), r#""tab\there""#);
        assert_eq!(shown(r"'\u{1F600}'"), "\"\u{1F600}\"");
    }

    #[test]
    fn spans_cover_whole_expressions() {
        let source = "  users[0].name ";
        let expr = parse(source).unwrap();
        assert_eq!(expr.span(), Span::new(2, 15));
    }

    #[test]
    fn keywords_may_be_keys() {
        assert_eq!(shown("item.null"), "item.null");
    }

    #[test]
    fn reports_unsupported_operators() {
        for (source, op) in [
            ("a && b", "&&"),
            ("a ?? 'x'", "??"),
            ("a?.b", "?."),
            ("!a", "!"),
            ("a == b", "=="),
            ("a - 1", "-"),
            ("-a", "-"),
            ("[1, 2]", "["),
        ] {
            let error = parse(source).unwrap_err();
            assert!(error.message.contains(op), "{source}: {error}");
        }
    }

    #[test]
    fn reports_malformed_expressions() {
        assert_eq!(
            parse("user.").unwrap_err().message,
            "expected a name after `.`"
        );
        let error = parse("users.0").unwrap_err();
        assert_eq!(
            error.help.as_deref(),
            Some("index lists with brackets: `users[0]`")
        );
        assert_eq!(parse("users[0").unwrap_err().message, "expected `]`");
        assert_eq!(parse("(a").unwrap_err().message, "expected `)`");
        assert_eq!(
            parse("a b").unwrap_err().message,
            "unexpected `b` after the expression"
        );
        assert_eq!(
            parse("a #").unwrap_err().message,
            "unexpected character `#` in expression"
        );
        assert_eq!(
            parse("'abc").unwrap_err().message,
            "unterminated string literal"
        );
        assert!(
            parse(r"'\q'")
                .unwrap_err()
                .message
                .contains("unknown escape")
        );
        assert!(parse(r"'\u{110000}'").is_err());
        assert!(
            parse("99999999999999999999")
                .unwrap_err()
                .message
                .contains("too large")
        );
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_stack_overflow() {
        let source = format!("{}a{}", "(".repeat(10_000), ")".repeat(10_000));
        let error = parse(&source).unwrap_err();
        assert!(error.message.contains("nested more than"), "{error}");
    }
}
