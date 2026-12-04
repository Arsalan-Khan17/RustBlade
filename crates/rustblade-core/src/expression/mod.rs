//! The expression language (`docs/SYNTAX.md` §3).
//!
//! ```text
//! expression = conditional
//! conditional = coalesce ( "?" expression ":" coalesce | "?" ":" coalesce )*
//!              PHP 8's rules: `a ?: b ?: c` chains; `a ? b : c ? d : e` needs parentheses
//! coalesce   = or ( "??" coalesce )?            right-associative
//! or         = and ( "||" and )*
//! and        = equality ( "&&" equality )*
//! equality   = comparison ( ("==" | "!=") comparison )?      non-associative
//! comparison = unary ( ("<" | "<=" | ">" | ">=") unary )?    non-associative
//! unary      = ("!" | "-") unary | postfix
//! postfix    = primary ( "." ident | "?." ident | "[" expression "]" | "(" args ")" )*
//! primary    = literal | ident | "(" expression ")" | list | map
//! ```
//!
//! There is no arithmetic or string concatenation (decision D-2), no assignment, and calls are
//! limited to registered helpers. The conditional operator follows PHP's (decision R-2).

use std::fmt;

use crate::diagnostics::{Diagnostic, Span};

/// The deepest nesting of parentheses, brackets, braces and unary operators an expression may
/// have. See `parser::MAX_NESTING` for the measured stack cost.
pub const MAX_NESTING: usize = 32;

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

/// A prefix operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    /// `!`, logical not.
    Not,
    /// `-`, numeric negation.
    Neg,
}

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    /// `??`
    Coalesce,
    /// `||`
    Or,
    /// `&&`
    And,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
}

impl BinaryOp {
    /// The operator as written.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Coalesce => "??",
            Self::Or => "||",
            Self::And => "&&",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
        }
    }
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
    /// A variable, such as `user`.
    Var {
        /// The variable's name.
        name: String,
        /// Where it is written.
        span: Span,
    },
    /// Property access, `object.key`, or optional access, `object?.key`.
    Get {
        /// The value whose key is read.
        object: Box<Expr>,
        /// The key.
        key: String,
        /// Whether this is `?.`.
        optional: bool,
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
    /// A helper call, `name(args)`.
    Call {
        /// The helper's name.
        name: String,
        /// The arguments.
        args: Vec<Expr>,
        /// The whole expression.
        span: Span,
    },
    /// A method call on a value, `object.name(args)`.
    Method {
        /// The receiver.
        object: Box<Expr>,
        /// The method's name.
        name: String,
        /// The arguments.
        args: Vec<Expr>,
        /// The whole expression.
        span: Span,
    },
    /// A prefix operator.
    Unary {
        /// The operator.
        op: UnaryOp,
        /// The operand.
        expr: Box<Expr>,
        /// The whole expression.
        span: Span,
    },
    /// A binary operator.
    Binary {
        /// The operator.
        op: BinaryOp,
        /// The left operand.
        lhs: Box<Expr>,
        /// The right operand.
        rhs: Box<Expr>,
        /// The whole expression.
        span: Span,
    },
    /// The conditional operator: `condition ? then : otherwise`, or `condition ?: otherwise`
    /// (`then` is `None`: the condition's value when it is truthy), as in PHP.
    Conditional {
        /// The condition.
        condition: Box<Expr>,
        /// The value when the condition is truthy; `None` for `?:`.
        then: Option<Box<Expr>>,
        /// The value when it isn't.
        otherwise: Box<Expr>,
        /// The whole expression.
        span: Span,
    },
    /// A list literal, `[a, b]`.
    List {
        /// The items.
        items: Vec<Expr>,
        /// The whole expression.
        span: Span,
    },
    /// A map literal, `{ key: value, 'other key': value }`.
    Map {
        /// The entries, in source order.
        entries: Vec<(String, Expr)>,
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
            | Self::Index { span, .. }
            | Self::Call { span, .. }
            | Self::Method { span, .. }
            | Self::Unary { span, .. }
            | Self::Binary { span, .. }
            | Self::Conditional { span, .. }
            | Self::List { span, .. }
            | Self::Map { span, .. } => *span,
        }
    }
}

fn write_list(f: &mut fmt::Formatter<'_>, items: &[Expr]) -> fmt::Result {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            f.write_str(", ")?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}

fn write_operand(f: &mut fmt::Formatter<'_>, expr: &Expr) -> fmt::Result {
    if matches!(expr, Expr::Binary { .. } | Expr::Conditional { .. }) {
        write!(f, "({expr})")
    } else {
        write!(f, "{expr}")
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
            Self::Get {
                object,
                key,
                optional,
                ..
            } => write!(f, "{object}{}{key}", if *optional { "?." } else { "." }),
            Self::Index { object, index, .. } => write!(f, "{object}[{index}]"),
            Self::Call { name, args, .. } => {
                write!(f, "{name}(")?;
                write_list(f, args)?;
                f.write_str(")")
            }
            Self::Method {
                object, name, args, ..
            } => {
                write!(f, "{object}.{name}(")?;
                write_list(f, args)?;
                f.write_str(")")
            }
            Self::Unary { op, expr, .. } => {
                f.write_str(match op {
                    UnaryOp::Not => "!",
                    UnaryOp::Neg => "-",
                })?;
                write_operand(f, expr)
            }
            Self::Binary { op, lhs, rhs, .. } => {
                write_operand(f, lhs)?;
                write!(f, " {} ", op.symbol())?;
                write_operand(f, rhs)
            }
            Self::Conditional {
                condition,
                then,
                otherwise,
                ..
            } => {
                write_operand(f, condition)?;
                match then {
                    Some(then) => write!(f, " ? {then} : ")?,
                    None => f.write_str(" ?: ")?,
                }
                write_operand(f, otherwise)
            }
            Self::List { items, .. } => {
                f.write_str("[")?;
                write_list(f, items)?;
                f.write_str("]")
            }
            Self::Map { entries, .. } => {
                f.write_str("{")?;
                for (index, (key, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, " {key:?}: {value}")?;
                }
                f.write_str(" }")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    /// Operators and punctuation.
    Punct(&'static str),
    /// Valid-looking operators RustBlade deliberately doesn't have.
    Unsupported(&'static str),
}

/// Punctuation, longest first so that `==` is not read as `=`.
const PUNCTUATION: &[&str] = &[
    "??", "?.", "==", "!=", "<=", ">=", "&&", "||", "=>", "<", ">", "!", "-", ".", ",", ":", "(",
    ")", "[", "]", "{", "}", "?",
];

const UNSUPPORTED: &[&str] = &["+", "*", "/", "%", "=", "~", "|", "&"];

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
            _ => {
                let rest = &self.source[start..self.end];
                if let Some(&op) = PUNCTUATION.iter().find(|op| rest.starts_with(**op)) {
                    self.pos += op.len();
                    Tok::Punct(op)
                } else if let Some(&op) = UNSUPPORTED.iter().find(|op| rest.starts_with(**op)) {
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

const KEYWORDS: &[&str] = &["null", "true", "false"];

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

    fn peek_punct(&self) -> Option<&'static str> {
        match self.peek() {
            Some((Tok::Punct(op), _)) => Some(op),
            _ => None,
        }
    }

    fn eat(&mut self, punct: &str) -> Option<Span> {
        match self.peek() {
            Some((Tok::Punct(op), span)) if *op == punct => {
                let span = *span;
                self.pos += 1;
                Some(span)
            }
            _ => None,
        }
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
        let what = match op {
            "+" | "*" | "/" | "%" | "~" => {
                "RustBlade expressions have no arithmetic or string concatenation"
            }
            "=" => "RustBlade expressions can't assign; did you mean `==`?",
            "|" | "&" => "did you mean `||` or `&&`?",
            _ => "RustBlade doesn't have this operator",
        };
        Diagnostic::syntax(format!("`{op}` is not supported: {what}"), span)
            .with_help("compute the value in Rust and pass it in the template's context")
    }

    fn enter(&mut self) -> Result<(), Diagnostic> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(Diagnostic::syntax(
                format!("expression is nested more than {MAX_NESTING} levels deep"),
                self.here(),
            ));
        }
        Ok(())
    }

    fn expect(&mut self, punct: &str) -> Result<Span, Diagnostic> {
        if let Some(span) = self.eat(punct) {
            return Ok(span);
        }
        match self.peek() {
            Some((Tok::Unsupported(op), span)) => Err(Self::unsupported(op, *span)),
            _ => Err(Diagnostic::syntax(
                format!("expected `{punct}`"),
                self.here(),
            )),
        }
    }

    fn expression(&mut self) -> Result<Expr, Diagnostic> {
        self.enter()?;
        let expr = self.conditional();
        self.depth -= 1;
        expr
    }

    /// `a ? b : c` and `a ?: b`, with PHP 8's associativity: `?:` chains to the left, the
    /// middle operand may be any expression, and a conditional as the last operand of another
    /// needs parentheses (PHP: "Unparenthesized `a ? b : c ? d : e` is not supported").
    fn conditional(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.coalesce()?;
        let mut previous: Option<bool> = None;
        while self.eat("?").is_some() {
            let elvis = self.eat(":").is_some();
            if let Some(previous_elvis) = previous {
                // PHP allows `a ?: b ?: c`; any other unparenthesised chain is an error.
                if !(previous_elvis && elvis) {
                    return Err(Diagnostic::syntax(
                        "a conditional (`? :`) directly after another needs parentheses, as in PHP 8",
                        self.here(),
                    )
                    .with_help("write `a ? b : (c ? d : e)`"));
                }
            }
            let then = if elvis {
                None
            } else {
                let then = self.expression()?;
                self.expect(":")?;
                Some(Box::new(then))
            };
            self.enter()?;
            let otherwise = self.coalesce();
            self.depth -= 1;
            let otherwise = otherwise?;
            let span = expr.span().join(otherwise.span());
            expr = Expr::Conditional {
                condition: Box::new(expr),
                then,
                otherwise: Box::new(otherwise),
                span,
            };
            previous = Some(elvis);
        }
        Ok(expr)
    }

    fn binary(op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
        let span = lhs.span().join(rhs.span());
        Expr::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span,
        }
    }

    /// The binary operator at the cursor and its precedence, loosest first: `??` 1, `||` 2,
    /// `&&` 3, equality 4, ordering 5.
    fn binary_op(&self) -> Option<(BinaryOp, u8)> {
        Some(match self.peek_punct()? {
            "??" => (BinaryOp::Coalesce, 1),
            "||" => (BinaryOp::Or, 2),
            "&&" => (BinaryOp::And, 3),
            "==" => (BinaryOp::Eq, 4),
            "!=" => (BinaryOp::Ne, 4),
            "<" => (BinaryOp::Lt, 5),
            "<=" => (BinaryOp::Le, 5),
            ">" => (BinaryOp::Gt, 5),
            ">=" => (BinaryOp::Ge, 5),
            _ => return None,
        })
    }

    fn coalesce(&mut self) -> Result<Expr, Diagnostic> {
        self.binary_expression(1)
    }

    /// Precedence climbing: one recursive function for every binary level keeps the stack
    /// shallow on deeply nested input.
    fn binary_expression(&mut self, min: u8) -> Result<Expr, Diagnostic> {
        let mut lhs = self.unary()?;
        while let Some((op, precedence)) = self.binary_op() {
            if precedence < min {
                break;
            }
            self.pos += 1;
            // `??` is right-associative; the others are left-associative or non-associative.
            let next = if op == BinaryOp::Coalesce {
                precedence
            } else {
                precedence + 1
            };
            self.enter()?;
            let rhs = self.binary_expression(next);
            self.depth -= 1;
            lhs = Self::binary(op, lhs, rhs?);

            if precedence >= 4 {
                if let Some((chained, same)) = self.binary_op() {
                    if same == precedence {
                        let help = if precedence == 5 {
                            "write `a < b && b < c` instead"
                        } else {
                            "add parentheses to say which comparison comes first"
                        };
                        return Err(Diagnostic::syntax(
                            format!(
                                "`{}` and `{}` can't be chained",
                                op.symbol(),
                                chained.symbol()
                            ),
                            self.here(),
                        )
                        .with_help(help));
                    }
                }
            }
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr, Diagnostic> {
        let op = match self.peek_punct() {
            Some("!") => UnaryOp::Not,
            Some("-") => UnaryOp::Neg,
            _ => return self.postfix(),
        };
        let start = self.here();
        self.pos += 1;
        self.enter()?;
        let operand = self.unary();
        self.depth -= 1;
        let operand = operand?;

        // Fold `-` into number literals so that `-1` is one literal, as in `items[-1]`.
        if op == UnaryOp::Neg {
            if let Expr::Literal { value, span } = &operand {
                let span = start.join(*span);
                match value {
                    Literal::Int(value) => {
                        return Ok(Expr::Literal {
                            value: Literal::Int(-value),
                            span,
                        });
                    }
                    Literal::Float(value) => {
                        return Ok(Expr::Literal {
                            value: Literal::Float(-value),
                            span,
                        });
                    }
                    _ => {}
                }
            }
        }
        let span = start.join(operand.span());
        Ok(Expr::Unary {
            op,
            expr: Box::new(operand),
            span,
        })
    }

    fn arguments(&mut self) -> Result<(Vec<Expr>, Span), Diagnostic> {
        let mut args = Vec::new();
        loop {
            if let Some(close) = self.eat(")") {
                return Ok((args, close));
            }
            args.push(self.expression()?);
            if let Some(close) = self.eat(")") {
                return Ok((args, close));
            }
            self.expect(",")?;
        }
    }

    fn postfix(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.primary()?;
        loop {
            match self.peek_punct() {
                Some(dot @ ("." | "?.")) => {
                    self.pos += 1;
                    let optional = dot == "?.";
                    let (key, key_span) = match self.peek().cloned() {
                        Some((Tok::Ident(key), span)) => {
                            self.pos += 1;
                            (key, span)
                        }
                        Some((Tok::Int(index), span)) => {
                            return Err(Diagnostic::syntax(
                                format!("expected a name after `{dot}`, found `{index}`"),
                                span,
                            )
                            .with_help(format!("index lists with brackets: `{expr}[{index}]`")));
                        }
                        _ => {
                            return Err(Diagnostic::syntax(
                                format!("expected a name after `{dot}`"),
                                self.here(),
                            ));
                        }
                    };
                    if !optional && self.peek_punct() == Some("(") {
                        self.pos += 1;
                        self.enter()?;
                        let arguments = self.arguments();
                        self.depth -= 1;
                        let (args, close) = arguments?;
                        let span = expr.span().join(close);
                        expr = Expr::Method {
                            object: Box::new(expr),
                            name: key,
                            args,
                            span,
                        };
                        continue;
                    }
                    let span = expr.span().join(key_span);
                    expr = Expr::Get {
                        object: Box::new(expr),
                        key,
                        optional,
                        span,
                    };
                }
                Some("[") => {
                    self.pos += 1;
                    let index = self.expression()?;
                    let close = self.expect("]")?;
                    let span = expr.span().join(close);
                    expr = Expr::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                        span,
                    };
                }
                Some("(") => {
                    let Expr::Var { name, span: start } = expr else {
                        return Err(Diagnostic::syntax(
                            format!("`{expr}` can't be called"),
                            self.here(),
                        )
                        .with_help(
                            "only helpers, such as `format('{:.2}', price)`, can be called",
                        ));
                    };
                    self.pos += 1;
                    self.enter()?;
                    let arguments = self.arguments();
                    self.depth -= 1;
                    let (args, close) = arguments?;
                    expr = Expr::Call {
                        name,
                        args,
                        span: start.join(close),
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
        let literal = |value| -> Result<Expr, Diagnostic> { Ok(Expr::Literal { value, span }) };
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
            Tok::Punct("(") => {
                self.enter()?;
                let inner = self.conditional();
                self.depth -= 1;
                let inner = inner?;
                self.expect(")")?;
                Ok(inner)
            }
            Tok::Punct("[") => {
                self.enter()?;
                let items = self.list(span);
                self.depth -= 1;
                items
            }
            Tok::Punct("{") => {
                self.enter()?;
                let map = self.map(span);
                self.depth -= 1;
                map
            }
            Tok::Unsupported(op) => Err(Self::unsupported(op, span)),
            Tok::Punct(op) => Err(Diagnostic::syntax(
                format!("expected an expression, found `{op}`"),
                span,
            )),
        }
    }

    fn list(&mut self, open: Span) -> Result<Expr, Diagnostic> {
        let mut items = Vec::new();
        loop {
            if let Some(close) = self.eat("]") {
                return Ok(Expr::List {
                    items,
                    span: open.join(close),
                });
            }
            items.push(self.conditional()?);
            if let Some(close) = self.eat("]") {
                return Ok(Expr::List {
                    items,
                    span: open.join(close),
                });
            }
            self.expect(",")?;
        }
    }

    fn map(&mut self, open: Span) -> Result<Expr, Diagnostic> {
        let mut entries = Vec::new();
        loop {
            if let Some(close) = self.eat("}") {
                return Ok(Expr::Map {
                    entries,
                    span: open.join(close),
                });
            }
            let key = match self.peek().cloned() {
                Some((Tok::Ident(key) | Tok::Str(key), _)) => {
                    self.pos += 1;
                    key
                }
                _ => {
                    return Err(Diagnostic::syntax(
                        "expected a map key: a name or a quoted string",
                        self.here(),
                    ));
                }
            };
            self.expect(":")?;
            entries.push((key, self.conditional()?));
            if let Some(close) = self.eat("}") {
                return Ok(Expr::Map {
                    entries,
                    span: open.join(close),
                });
            }
            self.expect(",")?;
        }
    }

    fn finish(&self) -> Result<(), Diagnostic> {
        match self.peek() {
            None => Ok(()),
            Some((Tok::Unsupported(op), span)) => Err(Self::unsupported(op, *span)),
            Some((token, span)) => Err(Diagnostic::syntax(
                format!("unexpected `{}` after the expression", describe(token)),
                *span,
            )),
        }
    }

    fn name(&mut self, role: &str) -> Result<(String, Span), Diagnostic> {
        match self.peek().cloned() {
            Some((Tok::Ident(name), span)) => {
                self.pos += 1;
                if KEYWORDS.contains(&name.as_str()) || name == "loop" {
                    return Err(Diagnostic::syntax(
                        format!("`{name}` can't be used as {role}: it is reserved"),
                        span,
                    ));
                }
                Ok((name, span))
            }
            _ => Err(Diagnostic::syntax(format!("expected {role}"), self.here())),
        }
    }
}

fn describe(token: &Tok) -> String {
    match token {
        Tok::Ident(name) => name.clone(),
        Tok::Int(value) => value.to_string(),
        Tok::Float(value) => value.to_string(),
        Tok::Str(value) => format!("{value:?}"),
        Tok::Punct(op) | Tok::Unsupported(op) => (*op).to_owned(),
    }
}

fn parser(source: &str, region: Span) -> Result<Parser, Diagnostic> {
    let tokens = Lexer {
        source,
        pos: region.start,
        end: region.end,
    }
    .tokens()?;
    Ok(Parser {
        tokens,
        pos: 0,
        end: region.end,
        depth: 0,
    })
}

/// Parses the expression in `region` of `source`. Spans in the result and in errors are
/// offsets into `source`.
///
/// # Errors
///
/// Fails with a syntax diagnostic when the region isn't a valid expression.
pub fn parse_expression(source: &str, region: Span) -> Result<Expr, Diagnostic> {
    let mut parser = parser(source, region)?;
    let expr = parser.expression()?;
    parser.finish()?;
    Ok(expr)
}

/// Parses a comma-separated list of expressions, such as the arguments of
/// `@include('name', { data })`. A trailing comma is allowed.
///
/// # Errors
///
/// Fails when an argument isn't a valid expression or the separators are wrong.
pub fn parse_arguments(source: &str, region: Span) -> Result<Vec<Expr>, Diagnostic> {
    let mut parser = parser(source, region)?;
    let mut args = Vec::new();
    while parser.peek().is_some() {
        args.push(parser.expression()?);
        if parser.peek().is_some() {
            parser.expect(",")?;
        }
    }
    Ok(args)
}

/// The head of a `@foreach`: `items as item` or `items as key => value`.
#[derive(Clone, Debug, PartialEq)]
pub struct ForeachHead {
    /// The list or map to loop over.
    pub subject: Expr,
    /// The name bound to each key, in the `key => value` form.
    pub key: Option<String>,
    /// The name bound to each value.
    pub value: String,
}

/// Parses the arguments of `@foreach` or `@forelse`.
///
/// # Errors
///
/// Fails when the region isn't `expression as name` or `expression as key => value`.
pub fn parse_foreach(source: &str, region: Span) -> Result<ForeachHead, Diagnostic> {
    let mut parser = parser(source, region)?;
    let subject = parser.expression()?;
    match parser.peek() {
        Some((Tok::Ident(word), _)) if word == "as" => parser.pos += 1,
        _ => {
            return Err(Diagnostic::syntax(
                "expected `as` after the expression to loop over",
                parser.here(),
            )
            .with_help("write `@foreach(users as user)` or `@foreach(map as key => value)`"));
        }
    }
    let (first, _) = parser.name("a loop variable name")?;
    let head = if parser.eat("=>").is_some() {
        let (value, _) = parser.name("a loop variable name")?;
        ForeachHead {
            subject,
            key: Some(first),
            value,
        }
    } else {
        ForeachHead {
            subject,
            key: None,
            value: first,
        }
    };
    parser.finish()?;
    Ok(head)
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
        assert_eq!(shown("user?.profile?.name"), "user?.profile?.name");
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
    fn parses_lists_maps_and_calls() {
        assert_eq!(shown("[1, 'a', [], ]"), r#"[1, "a", []]"#);
        assert_eq!(
            shown("{ 'p-4': true, active: user.active, }"),
            r#"{ "p-4": true, "active": user.active }"#
        );
        assert_eq!(shown("{}"), "{ }");
        assert_eq!(shown("upper(user.name, 'x')"), r#"upper(user.name, "x")"#);
        assert_eq!(shown("now()"), "now()");
        assert_eq!(
            shown("attributes.merge({ class: 'a' })"),
            r#"attributes.merge({ "class": "a" })"#
        );
    }

    #[test]
    fn conditionals_follow_php() {
        assert_eq!(shown("a ? b : c"), "a ? b : c");
        assert_eq!(shown("a ?: b"), "a ?: b");
        assert_eq!(shown("a ? : b"), "a ?: b");
        // Looser than `??` and `||`, as in PHP.
        assert_eq!(shown("a ?? b ? c : d"), "(a ?? b) ? c : d");
        assert_eq!(shown("a || b ? c ?? d : e"), "(a || b) ? c ?? d : e");
        // `?:` chains to the left; the middle operand may be a conditional.
        assert_eq!(shown("a ?: b ?: c"), "(a ?: b) ?: c");
        assert_eq!(shown("a ? b ? c : d : e"), "a ? b ? c : d : e");
        assert_eq!(shown("a ? b : (c ? d : e)"), "a ? b : (c ? d : e)");
        // PHP 8 rejects these without parentheses.
        for source in ["a ? b : c ? d : e", "a ?: b ? c : d", "a ? b : c ?: d"] {
            let error = parse(source).unwrap_err();
            assert!(
                error.message.contains("needs parentheses"),
                "{source}: {error:?}"
            );
        }
        assert!(parse("a ? b").is_err());
        // `?.` is still optional access.
        assert_eq!(shown("a?.b ? 1 : 2"), "a?.b ? 1 : 2");
    }

    #[test]
    fn precedence_follows_the_specification() {
        // Tightest first: postfix, unary, comparison, equality, &&, ||, ??.
        assert_eq!(shown("!a.b"), "!a.b");
        assert_eq!(shown("a || b && c"), "a || (b && c)");
        assert_eq!(shown("a && b || c"), "(a && b) || c");
        assert_eq!(shown("a == b && c != d"), "(a == b) && (c != d)");
        assert_eq!(shown("a < b == c > d"), "(a < b) == (c > d)");
        assert_eq!(shown("a ?? b || c"), "a ?? (b || c)");
        assert_eq!(shown("a ?? b ?? c"), "a ?? (b ?? c)");
        assert_eq!(shown("!(a && b)"), "!(a && b)");
        assert_eq!(shown("-x.y"), "-x.y");
        assert_eq!(shown("(a ?? b) || c"), "(a ?? b) || c");
    }

    #[test]
    fn spans_cover_whole_expressions() {
        let source = "  users[0].name ";
        assert_eq!(parse(source).unwrap().span(), Span::new(2, 15));
        let source = "a && upper(b)";
        assert_eq!(parse(source).unwrap().span(), Span::new(0, source.len()));
    }

    #[test]
    fn keywords_may_be_keys() {
        assert_eq!(shown("item.null"), "item.null");
    }

    #[test]
    fn rejects_chained_comparisons() {
        let error = parse("a < b < c").unwrap_err();
        assert_eq!(error.message, "`<` and `<` can't be chained");
        assert!(parse("a == b != c").is_err());
        assert!(parse("(a == b) != c").is_ok());
    }

    #[test]
    fn reports_operators_rustblade_does_not_have() {
        for (source, message) in [
            (
                "a + 1",
                "`+` is not supported: RustBlade expressions have no arithmetic or string concatenation",
            ),
            (
                "'a' ~ b",
                "`~` is not supported: RustBlade expressions have no arithmetic or string concatenation",
            ),
            (
                "a = 1",
                "`=` is not supported: RustBlade expressions can't assign; did you mean `==`?",
            ),
            ("a & b", "`&` is not supported: did you mean `||` or `&&`?"),
        ] {
            assert_eq!(parse(source).unwrap_err().message, message, "{source}");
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
        assert_eq!(parse("f(a b)").unwrap_err().message, "expected `,`");
        assert_eq!(parse("{ a 1 }").unwrap_err().message, "expected `:`");
        assert_eq!(
            parse("{ 1: a }").unwrap_err().message,
            "expected a map key: a name or a quoted string"
        );
        assert_eq!(
            parse("users[0](b)").unwrap_err().message,
            "`users[0]` can't be called"
        );
        assert_eq!(
            parse("'text'()").unwrap_err().message,
            "`\"text\"` can't be called"
        );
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
        assert_eq!(parse("").unwrap_err().message, "expected an expression");
        assert_eq!(
            parse("&&").unwrap_err().message,
            "expected an expression, found `&&`"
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
        // On a 1 MiB stack: half of what test threads and Tokio workers get.
        std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                for source in [
                    format!("{}a{}", "(".repeat(10_000), ")".repeat(10_000)),
                    format!("{}a", "!".repeat(10_000)),
                    format!("{}{}", "[".repeat(10_000), "]".repeat(10_000)),
                    format!("{}a", "a ?? ".repeat(10_000)),
                    format!("{}a{}", "f(".repeat(10_000), ")".repeat(10_000)),
                    format!("{}a", "{ k: ".repeat(10_000)),
                ] {
                    let error = parse(&source).unwrap_err();
                    assert!(error.message.contains("nested more than"), "{error}");
                }
                let limit = MAX_NESTING - 1;
                parse(&format!("{}a{}", "(".repeat(limit), ")".repeat(limit))).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    fn foreach(source: &str) -> Result<ForeachHead, Diagnostic> {
        parse_foreach(source, Span::new(0, source.len()))
    }

    #[test]
    fn parses_foreach_heads() {
        let head = foreach("users as user").unwrap();
        assert_eq!(head.subject.to_string(), "users");
        assert_eq!((head.key, head.value.as_str()), (None, "user"));

        let head = foreach("settings.all as key => value").unwrap();
        assert_eq!(head.subject.to_string(), "settings.all");
        assert_eq!(
            (head.key.as_deref(), head.value.as_str()),
            (Some("key"), "value")
        );
    }

    #[test]
    fn rejects_malformed_foreach_heads() {
        assert_eq!(
            foreach("users").unwrap_err().message,
            "expected `as` after the expression to loop over"
        );
        assert_eq!(
            foreach("users as").unwrap_err().message,
            "expected a loop variable name"
        );
        assert_eq!(
            foreach("users as loop").unwrap_err().message,
            "`loop` can't be used as a loop variable name: it is reserved"
        );
        assert_eq!(
            foreach("users as a b").unwrap_err().message,
            "unexpected `b` after the expression"
        );
        assert_eq!(
            foreach("m as k =>").unwrap_err().message,
            "expected a loop variable name"
        );
    }
}
