//! Translates the subset of PHP expressions that has a RustBlade equivalent.
//!
//! Two targets ([`Target`]): runtime templates take RustBlade's expression language; compiled
//! templates (decision R-9) take Rust, so method calls, arithmetic, concatenation (as
//! `format!`) and the ternary operator (as `if … else …`) convert too, and every translation
//! is checked by parsing it as a Rust expression.
//!
//! Anything else is refused with a reason, never guessed: string concatenation, arithmetic,
//! ternaries, method calls on application data, static calls, closures, string interpolation,
//! casts, and functions without a RustBlade helper. Every translation is checked by parsing it
//! with RustBlade's own expression parser.

use rustblade_core::diagnostics::Span;
use rustblade_core::expression::parse_expression;

use crate::migrate::Target;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Var(String),
    Ident(String),
    Num(String),
    Str(String),
    Punct(&'static str),
}

const PUNCTUATION: &[&str] = &[
    "===", "!==", "?->", "<=>", "**", "??", "?:", "->", "=>", "::", "==", "!=", "<>", "<=", ">=",
    "&&", "||", "++", "--", "<", ">", "!", "?", ":", "(", ")", "[", "]", "{", "}", ",", ".", "+",
    "-", "*", "/", "%", "=", "&", "|", "^", "~", "@",
];

/// Why an expression can't be translated.
pub(crate) type Refusal = String;

fn tokenize(source: &str) -> Result<Vec<Tok>, Refusal> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '$' {
            let start = i + 1;
            let mut end = start;
            while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
                end += 1;
            }
            if end == start {
                return Err(
                    "variable variables (`$$x`, `${…}`) have no RustBlade equivalent".into(),
                );
            }
            tokens.push(Tok::Var(chars[start..end].iter().collect()));
            i = end;
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '\\' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '\\')
            {
                i += 1;
            }
            tokens.push(Tok::Ident(chars[start..i].iter().collect()));
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_')
            {
                // `1.5` is a number; `1 . 'a'` is concatenation, which has spaces.
                if chars[i] == '.' && !chars.get(i + 1).is_some_and(char::is_ascii_digit) {
                    break;
                }
                i += 1;
            }
            tokens.push(Tok::Num(
                chars[start..i].iter().collect::<String>().replace('_', ""),
            ));
            continue;
        }
        if c == '\'' || c == '"' {
            let quote = c;
            let mut value = String::new();
            i += 1;
            loop {
                let Some(&next) = chars.get(i) else {
                    return Err("an unterminated string".into());
                };
                i += 1;
                if next == quote {
                    break;
                }
                if next == '\\' {
                    let Some(&escaped) = chars.get(i) else {
                        return Err("an unterminated string".into());
                    };
                    i += 1;
                    match (quote, escaped) {
                        (_, '\\') => value.push('\\'),
                        ('\'', '\'') => value.push('\''),
                        ('"', '"') => value.push('"'),
                        ('"', 'n') => value.push('\n'),
                        ('"', 't') => value.push('\t'),
                        ('"', 'r') => value.push('\r'),
                        ('"', '$') => value.push('$'),
                        ('\'', other) => {
                            value.push('\\');
                            value.push(other);
                        }
                        (_, other) => {
                            return Err(format!(
                                "the escape `\\{other}` in a double-quoted PHP string"
                            ));
                        }
                    }
                    continue;
                }
                if quote == '"' && next == '$' {
                    return Err(
                        "string interpolation (`\"…$var…\"`) has no RustBlade equivalent".into(),
                    );
                }
                value.push(next);
            }
            tokens.push(Tok::Str(value));
            continue;
        }
        let rest: String = chars[i..chars.len().min(i + 3)].iter().collect();
        let Some(&op) = PUNCTUATION.iter().find(|op| rest.starts_with(**op)) else {
            return Err(format!("the character `{c}`"));
        };
        tokens.push(Tok::Punct(op));
        i += op.chars().count();
    }
    Ok(tokens)
}

/// RustBlade's string literal for `value`.
fn quote(value: &str) -> String {
    let mut out = String::from("'");
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// A Rust string literal for `value`.
fn rust_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The text of a literal written by [`rust_string`], or `None` for any other expression.
fn rust_string_text(expr: &str) -> Option<String> {
    let inner = expr.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return None,
            '\\' => match chars.next()? {
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '0' => out.push('\0'),
                'u' => {
                    let code: String = chars.by_ref().take_while(|&c| c != '}').collect();
                    let code = code.strip_prefix('{')?;
                    out.push(char::from_u32(u32::from_str_radix(code, 16).ok()?)?);
                }
                _ => return None,
            },
            c => out.push(c),
        }
    }
    Some(out)
}

/// PHP's `a . b . c` as Rust: `format!("{}{}{}", a, b, c)`, with literal parts written into the
/// format string.
fn concat(parts: Vec<String>) -> String {
    let mut format = String::new();
    let mut text = String::new();
    let mut args = Vec::new();
    for part in parts {
        match rust_string_text(&part) {
            Some(literal) => {
                format.push_str(&literal.replace('{', "{{").replace('}', "}}"));
                text.push_str(&literal);
            }
            None => {
                format.push_str("{}");
                args.push(part);
            }
        }
    }
    if args.is_empty() {
        return rust_string(&text);
    }
    format!("format!({}, {})", rust_string(&format), args.join(", "))
}

/// Rust keywords that can be written as raw identifiers (`r#type`).
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "fn",
    "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "static", "struct", "trait", "type", "unsafe", "use", "where", "while", "abstract",
    "become", "box", "do", "final", "gen", "macro", "override", "priv", "try", "typeof", "unsized",
    "virtual", "yield",
];

/// A field or method name after `.`: a Rust keyword is written raw (`post.r#type`).
fn member(name: &str) -> String {
    if KEYWORDS.contains(&name) {
        format!("r#{name}")
    } else {
        name.to_owned()
    }
}

/// `fullName` → `full_name`, `getURL` → `get_url`: PHP's camelCase method names in Rust's
/// spelling.
pub(crate) fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let previous = i.checked_sub(1).map(|j| chars[j]);
            let next = chars.get(i + 1).copied();
            let boundary = previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit())
                || (previous.is_some_and(char::is_uppercase)
                    && next.is_some_and(char::is_lowercase));
            if boundary {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Checks that `expr` parses as a Rust expression, as the `view!` macro will read it: names
/// that are Rust keywords (`loop`, `type`) are taken as raw identifiers first.
fn check_rust(expr: &str) -> Result<(), String> {
    fn raw_keywords(tokens: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
        use proc_macro2::{Group, Ident, TokenTree};
        tokens
            .into_iter()
            .map(|tree| match tree {
                TokenTree::Group(group) => {
                    let mut new = Group::new(group.delimiter(), raw_keywords(group.stream()));
                    new.set_span(group.span());
                    TokenTree::Group(new)
                }
                // `if`/`else` are the ternary's translation.
                TokenTree::Ident(ident)
                    if KEYWORDS.contains(&ident.to_string().as_str())
                        && !matches!(ident.to_string().as_str(), "if" | "else") =>
                {
                    TokenTree::Ident(Ident::new_raw(&ident.to_string(), ident.span()))
                }
                other => other,
            })
            .collect()
    }
    let tokens: proc_macro2::TokenStream = expr.parse().map_err(|error| format!("{error}"))?;
    syn::parse2::<syn::Expr>(raw_keywords(tokens))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// How a PHP array with keys translates in a compiled template, which has no map literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keyed {
    /// Refused: build the map or struct in Rust.
    Refuse,
    /// `[("key", value)]`, as attribute-bag methods take.
    Tuples,
    /// `{ key: value }`, as `@include` data.
    Fields,
    /// `route()`'s parameters in a compiled template, as Laravel Rust's `url::route` takes
    /// them: keys as `[("key", value)]`, a list as a tuple `(a, b)`.
    Route,
}

/// Helpers with the same name and meaning: RustBlade's `json` and the framework helpers the
/// Laravel Rust adapter registers.
fn helper(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "json_encode" => "json",
        "url" => "url",
        "old" => "old",
        "csrf_token" => "csrf_token",
        "csrf_field" => "csrf_field",
        "session" => "session",
        "vite" => "vite",
        "csp_nonce" => "csp_nonce",
        "asset" => "asset",
        "config" => "config",
        "route" => "route",
        _ => return None,
    })
}

thread_local! {
    /// Warnings from the last translation: it converted, but Rust's method differs from PHP's
    /// function on some inputs. `migrate` reports them at the construct.
    static WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn warn(message: impl Into<String>) {
    WARNINGS.with(|warnings| warnings.borrow_mut().push(message.into()));
}

/// Records a warning for the construct being migrated to a compiled template.
pub(crate) fn warn_compiled(message: &str) {
    warn(message);
}

/// Takes the warnings recorded since the last call.
pub(crate) fn take_warnings() -> Vec<String> {
    WARNINGS.with(|warnings| std::mem::take(&mut *warnings.borrow_mut()))
}

/// `expr` as a method receiver: parenthesised unless it is a plain path such as `user.name`.
pub(crate) fn receiver(expr: &str) -> String {
    let plain = !expr.is_empty()
        && !expr.starts_with('-')
        && expr.chars().all(|c| {
            c.is_alphanumeric() || matches!(c, '_' | '.' | '[' | ']' | '\'' | '?' | '(' | ')')
        });
    if plain {
        expr.to_owned()
    } else {
        format!("({expr})")
    }
}

/// A PHP string literal's translation, `'text'`, as its text.
fn literal_text(expr: &str) -> Option<&str> {
    ['\'', '"'].into_iter().find_map(|quote| {
        expr.strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
            .filter(|text| !text.contains(['\\', '\'', '"']))
    })
}

/// PHP functions with a Rust std method or `format!` of the same meaning (decision D-10).
/// `None`: no Rust equivalent.
fn rust_equivalent(name: &str, args: &[String], target: Target) -> Option<Result<String, Refusal>> {
    let lower = name.to_ascii_lowercase();
    let compiled = target == Target::Compiled;
    let one = |method: &str| -> Result<String, Refusal> {
        match args {
            [arg] => Ok(format!("{}.{method}()", receiver(arg))),
            _ => Err(format!(
                "`{name}()` with {} arguments has no Rust std equivalent",
                args.len()
            )),
        }
    };
    let two = |method: &str| -> Result<String, Refusal> {
        match args {
            [subject, argument] => Ok(format!("{}.{method}({argument})", receiver(subject))),
            _ => Err(format!(
                "`{name}()` takes 2 arguments here, not {}",
                args.len()
            )),
        }
    };
    const NOT_FOR_INTEGERS: &str = "Rust's `round`, `floor` and `ceil` are f64 methods: if the value is an integer, the template fails with an error";
    Some(match lower.as_str() {
        // Exact equivalents.
        "count" | "strlen" => one("len"),
        "strtoupper" => one("to_ascii_uppercase"),
        "strtolower" => one("to_ascii_lowercase"),
        "mb_strtoupper" => one("to_uppercase"),
        "mb_strtolower" => one("to_lowercase"),
        "str_contains" => two("contains"),
        "str_starts_with" => two("starts_with"),
        "str_ends_with" => two("ends_with"),
        // `in_array($needle, $haystack)` → `haystack.contains(&needle)`, in compiled templates
        // only: the runtime expression language has no `contains` on lists. PHP's optional
        // third `$strict` argument changes the comparison, so a 3-argument call stays manual.
        "in_array" if compiled => match args {
            [needle, haystack] => Ok(format!("{}.contains(&{needle})", receiver(haystack))),
            _ => Err(format!(
                "`in_array()` converts with two arguments (Rust's `contains` compares strictly); `in_array()` with {} needs manual work",
                args.len()
            )),
        },
        "str_replace" => match args {
            [search, replace, subject] if literal_text(search).is_some_and(|t| !t.is_empty()) => {
                Ok(format!("{}.replace({search}, {replace})", receiver(subject)))
            }
            [_, _, _] => Err(
                "`str_replace()` with arrays or a computed search string has no exact Rust equivalent (Rust's `replace` treats an empty search differently); replace in Rust".to_owned(),
            ),
            _ => Err(format!("`str_replace()` with {} arguments has no Rust equivalent", args.len())),
        },
        // Equivalent on most inputs: converted, with a warning.
        "trim" | "ltrim" | "rtrim" => {
            let method = match lower.as_str() {
                "trim" => "trim",
                "ltrim" => "trim_start",
                _ => "trim_end",
            };
            if args.len() == 2 {
                return Some(Err(format!(
                    "`{name}()` with a character list has no Rust std equivalent; trim in Rust"
                )));
            }
            let result = one(method);
            if result.is_ok() {
                warn(format!("PHP's `{name}` removes spaces, tabs, line breaks, NUL and vertical tabs; Rust's `{method}` removes all Unicode white space (also non-breaking spaces) but not NUL"));
            }
            result
        }
        "implode" | "join" => match args {
            [separator, list] => {
                warn("Rust's `join` needs a list of str; PHP also joined numbers");
                Ok(format!("{}.join({separator})", receiver(list)))
            }
            [list] => {
                warn("Rust's `join` needs a list of str; PHP also joined numbers");
                Ok(format!(
                    "{}.join({})",
                    receiver(list),
                    if compiled { "\"\"" } else { "''" }
                ))
            }
            _ => Err(format!("`{name}()` with {} arguments has no Rust equivalent", args.len())),
        },
        "abs" => one("abs"),
        // RustBlade's `round` and `number_format` helpers are PHP's (runtime templates).
        "round" | "number_format" if !compiled => {
            let max = if lower == "round" { 2 } else { 4 };
            if args.is_empty() || args.len() > max {
                return Some(Err(format!(
                    "`{name}()` takes 1 to {max} arguments, not {}",
                    args.len()
                )));
            }
            Ok(format!("{lower}({})", args.join(", ")))
        }
        "round" | "floor" | "ceil" => {
            if lower == "round" && args.len() == 2 {
                return Some(Err("`round()` to a number of places has no Rust std method; print it with `format(\"{:.2}\", x)`, or round in Rust".to_owned()));
            }
            let result = one(&lower);
            if result.is_ok() {
                warn(NOT_FOR_INTEGERS);
            }
            result
        }
        "max" | "min" => {
            let result = two(&lower);
            if result.is_ok() {
                warn(format!("Rust's `{lower}` compares two values of the same type (two i64 or two f64); PHP also compared mixed types"));
            }
            result
        }
        "number_format" => match args {
            [number, decimals, point, thousands]
                if literal_text(point) == Some(".")
                    && literal_text(thousands) == Some("")
                    && decimals.parse::<u16>().is_ok() =>
            {
                warn("Rust's `format!` rounds the exact binary value, halves to even: 2.675 prints 2.67 and 2.5 prints 2 with `{:.0}` (PHP: 2.68 and 3)");
                Ok(if compiled {
                    format!("format!(\"{{:.{decimals}}}\", {number})")
                } else {
                    format!("format('{{:.{decimals}}}', {number})")
                })
            }
            _ => Err("`number_format()` adds thousands separators (`1,234.50`), and Rust's `format!` has none: format the number in Rust or with a registered helper, or use `format('{:.2}', x)` if the value never reaches 1,000".to_owned()),
        },
        _ => return None,
    })
}

/// Variables whose methods RustBlade has, with Blade's names.
const RECEIVERS: &[&str] = &["attributes", "slot"];

/// Attribute-bag methods that return a bag, so a chain such as
/// `$attributes->class([...])->merge([...])` continues on the bag.
const BAG_RETURNING: &[&str] = &[
    "merge",
    "class",
    "style",
    "only",
    "except",
    "onlyProps",
    "exceptProps",
    "whereStartsWith",
    "whereDoesntStartWith",
    "thatStartWith",
];

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
    /// For `@class`/`@style`: list entries without keys mean "always on".
    css_arrays: bool,
    /// What the translation is for.
    target: Target,
    /// Compiled templates: how the next array with keys translates.
    keyed: Keyed,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn punct(&self) -> Option<&'static str> {
        match self.peek() {
            Some(Tok::Punct(op)) => Some(op),
            _ => None,
        }
    }

    fn eat(&mut self, op: &str) -> bool {
        if self.punct() == Some(op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, op: &str) -> Result<(), Refusal> {
        if self.eat(op) {
            Ok(())
        } else {
            Err(format!("expected `{op}`"))
        }
    }

    fn refuse_operator(op: &str) -> Refusal {
        match op {
            "." => "string concatenation (`.`) has no RustBlade equivalent (decision D-2)".into(),
            "**" => "`**` has no RustBlade operator: compute the power in Rust".into(),
            "?" | "?:" => {
                "the ternary operator has no RustBlade equivalent; use `@if` or `??`".into()
            }
            "::" => "static access (`::`) reaches PHP classes, which RustBlade can't".into(),
            "=" => "assignment in a template has no RustBlade equivalent".into(),
            "instanceof" => "`instanceof` has no RustBlade equivalent".into(),
            _ => format!("the operator `{op}` has no RustBlade equivalent"),
        }
    }

    /// Why an operator has no translation in a compiled template.
    fn compiled_refusal(op: &str) -> Refusal {
        match op {
            "??" => "`??` has no Rust operator: for an `Option`, write `value.unwrap_or(default)` (`.as_deref().unwrap_or(\"…\")` for text)".into(),
            "?:" => "`?:` has no Rust operator; write `if … { … } else { … }`".into(),
            "**" => "`**`: write `x.pow(n)` or `x.powf(y)`".into(),
            "<=>" => "`<=>`: write `a.cmp(&b)`".into(),
            // Only reached before an operand: PHP's spread, `...$args`.
            "." => "the spread operator `...` has no Rust equivalent; pass the values one by one".into(),
            "&" | "|" | "^" => format!("the bitwise operator `{op}`: PHP's and Rust's differ on mixed types; write it in Rust"),
            other => Self::refuse_operator(other),
        }
    }

    fn refusal(&self, op: &str) -> Refusal {
        if self.target == Target::Compiled {
            Self::compiled_refusal(op)
        } else {
            Self::refuse_operator(op)
        }
    }

    /// Binary operators for compiled templates, by PHP 8 precedence (loosest first); `0`
    /// means refused. `?` is the ternary, handled by [`Self::compiled_expression`].
    fn compiled_binary(&self) -> Option<(&'static str, u8)> {
        let op = match self.peek()? {
            Tok::Punct(op) => *op,
            Tok::Ident(word) => match word.to_ascii_lowercase().as_str() {
                "or" => "||",
                "and" => "&&",
                "instanceof" => "instanceof",
                _ => return None,
            },
            _ => return None,
        };
        Some(match op {
            "||" => ("||", 2),
            "&&" => ("&&", 3),
            "==" | "===" => ("==", 4),
            "!=" | "!==" | "<>" => ("!=", 4),
            "<" | "<=" | ">" | ">=" => (op, 5),
            "." => (".", 6),
            "+" | "-" => (op, 7),
            "*" | "/" | "%" => (op, 8),
            "??" | "**" | "?:" | "=" | "<=>" | "&" | "|" | "^" | "instanceof" => (op, 0),
            _ => return None,
        })
    }

    /// An expression in a compiled template: Rust's operators, `.` as `format!`, and the
    /// ternary as `if … { … } else { … }`.
    fn compiled_expression(&mut self, min: u8) -> Result<String, Refusal> {
        let mut lhs = self.unary()?;
        while let Some((op, precedence)) = self.compiled_binary() {
            if precedence == 0 {
                return Err(Self::compiled_refusal(op));
            }
            if precedence < min {
                break;
            }
            self.pos += 1;
            if op == "." {
                let mut parts = vec![lhs, self.compiled_expression(precedence + 1)?];
                while self.compiled_binary().is_some_and(|(op, _)| op == ".") {
                    self.pos += 1;
                    parts.push(self.compiled_expression(precedence + 1)?);
                }
                warn(
                    "`.` became `format!`: values print with Rust's `Display`, so `true` prints `true` (PHP: `1`) and an `Option` doesn't print at all",
                );
                lhs = concat(parts);
                continue;
            }
            if op == "/" {
                warn(
                    "PHP's `/` on two integers can give a float (`7 / 2` is 3.5); Rust's integer division gives 3",
                );
            }
            let rhs = self.compiled_expression(precedence + 1)?;
            lhs = format!("{lhs} {op} {rhs}");
        }
        if min <= 1 && self.eat("?") {
            let then = self.compiled_expression(1)?;
            self.expect(":")?;
            let otherwise = self.compiled_expression(1)?;
            lhs = format!("if {lhs} {{ {then} }} else {{ {otherwise} }}");
        }
        Ok(lhs)
    }

    /// Binary operators by precedence (loosest first), in RustBlade spelling.
    fn binary(&self) -> Option<(&'static str, u8)> {
        let op = match self.peek()? {
            Tok::Punct(op) => *op,
            Tok::Ident(word) => match word.to_ascii_lowercase().as_str() {
                "or" => "||",
                "and" => "&&",
                "instanceof" => "instanceof",
                _ => return None,
            },
            _ => return None,
        };
        Some(match op {
            "??" => ("??", 1),
            "||" => ("||", 2),
            "&&" => ("&&", 3),
            "==" | "===" => ("==", 4),
            "!=" | "!==" | "<>" => ("!=", 4),
            "<" | "<=" | ">" | ">=" => (op, 5),
            // Arithmetic (0.7), with Rust's precedence, which PHP's matches for these.
            "+" | "-" => (op, 6),
            "*" | "/" | "%" => (op, 7),
            "." | "**" | "=" | "<=>" | "&" | "|" | "^" | "instanceof" => (op, 6),
            _ => return None,
        })
    }

    fn expression(&mut self, min: u8) -> Result<String, Refusal> {
        if self.target == Target::Compiled {
            return self.compiled_expression(min);
        }
        let mut lhs = self.unary()?;
        while let Some((op, precedence)) = self.binary() {
            if precedence < min {
                break;
            }
            if precedence >= 6 && !matches!(op, "+" | "-" | "*" | "/" | "%") {
                return Err(Self::refuse_operator(op));
            }
            if op == "/" {
                warn(
                    "`/` divides as Rust does: two integers give an integer, truncated (`7 / 2` is 3; PHP gives 3.5), and an integer and a float don't mix",
                );
            }
            self.pos += 1;
            let next = if op == "??" {
                precedence
            } else {
                precedence + 1
            };
            let rhs = self.expression(next)?;
            lhs = format!("{lhs} {op} {rhs}");
        }
        // PHP's conditional (decision R-2), looser than `??`. RustBlade's parser applies PHP 8's
        // rule that `a ? b : c ? d : e` needs parentheses when `finish` checks the result.
        if min <= 1 {
            // `?:`, or `? :` with a space, which PHP also reads as the short form.
            let spaced = self.punct() == Some("?")
                && self.tokens.get(self.pos + 1) == Some(&Tok::Punct(":"));
            if spaced {
                self.pos += 2;
            }
            if spaced || self.eat("?:") {
                let otherwise = self.expression(1)?;
                return Ok(format!("{lhs} ?: {otherwise}"));
            }
            if self.eat("?") {
                let then = self.expression(1)?;
                self.expect(":")?;
                let otherwise = self.expression(1)?;
                return Ok(format!("{lhs} ? {then} : {otherwise}"));
            }
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<String, Refusal> {
        if self.eat("!") {
            return Ok(format!("!{}", self.unary()?));
        }
        if self.eat("-") {
            let operand = self.unary()?;
            return Ok(format!("-{operand}"));
        }
        if self.punct() == Some("(") {
            // A cast such as `(int) $x`?
            if let (Some(Tok::Ident(word)), Some(Tok::Punct(")"))) =
                (self.tokens.get(self.pos + 1), self.tokens.get(self.pos + 2))
            {
                if matches!(
                    word.to_ascii_lowercase().as_str(),
                    "int"
                        | "integer"
                        | "float"
                        | "double"
                        | "string"
                        | "bool"
                        | "boolean"
                        | "array"
                        | "object"
                ) {
                    return Err("casts such as `(int)` have no RustBlade equivalent".into());
                }
            }
        }
        if self.eat("@") {
            return Err("the error-suppression operator `@` has no RustBlade equivalent".into());
        }
        self.postfix()
    }

    fn arguments(&mut self) -> Result<Vec<String>, Refusal> {
        let mut args = Vec::new();
        if self.eat(")") {
            return Ok(args);
        }
        loop {
            args.push(self.expression(1)?);
            if self.eat(")") {
                return Ok(args);
            }
            self.expect(",")?;
            if self.eat(")") {
                return Ok(args);
            }
        }
    }

    fn postfix(&mut self) -> Result<String, Refusal> {
        let (mut expr, mut receiver) = self.primary()?;
        loop {
            match self.punct() {
                Some(arrow @ ("->" | "?->")) => {
                    self.pos += 1;
                    let Some(Tok::Ident(name)) = self.peek().cloned() else {
                        return Err("dynamic property access has no RustBlade equivalent".into());
                    };
                    self.pos += 1;
                    if self.target == Target::Compiled {
                        if arrow == "?->" {
                            return Err("`?->`: in Rust the value is an `Option`; write `value.as_ref().map(|v| …)`, or unwrap it in Rust".into());
                        }
                        if self.eat("(") {
                            let on_attributes = receiver.as_deref() == Some("attributes");
                            let saved = (self.css_arrays, self.keyed);
                            self.css_arrays =
                                on_attributes && matches!(name.as_str(), "class" | "style");
                            self.keyed = if on_attributes {
                                Keyed::Tuples
                            } else {
                                Keyed::Refuse
                            };
                            let args = self.arguments();
                            (self.css_arrays, self.keyed) = saved;
                            expr = format!(
                                "{expr}.{}({})",
                                member(&snake_case(&name)),
                                args?.join(", ")
                            );
                            receiver = (on_attributes && BAG_RETURNING.contains(&name.as_str()))
                                .then(|| "attributes".to_owned());
                        } else {
                            expr = format!("{expr}.{}", member(&name));
                            receiver = None;
                        }
                        continue;
                    }
                    if self.eat("(") {
                        let is_engine_value =
                            receiver.as_deref().is_some_and(|r| RECEIVERS.contains(&r));
                        if !is_engine_value {
                            return Err(format!(
                                "the method call `{expr}{arrow}{name}()` runs PHP on application data; compute the value in Rust (decision D-6)"
                            ));
                        }
                        // `$attributes->class([...])` takes `@class`'s arrays, as in Blade.
                        let css = self.css_arrays;
                        self.css_arrays = receiver.as_deref() == Some("attributes")
                            && matches!(name.as_str(), "class" | "style");
                        let args = self.arguments();
                        self.css_arrays = css;
                        expr = format!("{expr}.{name}({})", args?.join(", "));
                        receiver = (receiver.as_deref() == Some("attributes")
                            && BAG_RETURNING.contains(&name.as_str()))
                        .then(|| "attributes".to_owned());
                    } else {
                        let dot = if arrow == "?->" { "?." } else { "." };
                        expr = format!("{expr}{dot}{name}");
                        // A slot's `attributes` (`$header->attributes`) is an attribute bag,
                        // with the same methods as `$attributes`.
                        receiver = (name == "attributes").then(|| "attributes".to_owned());
                    }
                }
                Some("[") => {
                    self.pos += 1;
                    if self.eat("]") {
                        return Err("`[]` appends, which has no RustBlade equivalent".into());
                    }
                    let index = self.expression(1)?;
                    self.expect("]")?;
                    expr = format!("{expr}[{index}]");
                    receiver = None;
                }
                Some("::") => return Err(Self::refuse_operator("::")),
                Some("(") => {
                    return Err(format!(
                        "`{expr}(…)`: calling a value has no RustBlade equivalent"
                    ));
                }
                _ => return Ok(expr),
            }
        }
    }

    /// A primary expression, and the variable it names when it's a plain variable.
    fn primary(&mut self) -> Result<(String, Option<String>), Refusal> {
        let Some(token) = self.peek().cloned() else {
            return Err("an empty expression".into());
        };
        self.pos += 1;
        Ok(match token {
            Tok::Var(name) if name == "this" => {
                return Err(
                    "`$this` refers to a PHP class component, which RustBlade can't run".into(),
                );
            }
            Tok::Var(name) => (name.clone(), Some(name)),
            Tok::Num(number) => (number, None),
            Tok::Str(value) if self.target == Target::Compiled => (rust_string(&value), None),
            Tok::Str(value) => (quote(&value), None),
            Tok::Ident(word)
                if self.target == Target::Compiled && word.eq_ignore_ascii_case("null") =>
            {
                ("None".to_owned(), None)
            }
            Tok::Ident(word)
                if self.target == Target::Compiled
                    && matches!(word.to_ascii_lowercase().as_str(), "isset" | "empty") =>
            {
                self.expect("(")?;
                let args = self.arguments()?;
                if args.is_empty() {
                    return Err(format!("`{word}()` needs an argument"));
                }
                if word.eq_ignore_ascii_case("empty") {
                    let [arg] = args.as_slice() else {
                        return Err("`empty()` takes one argument".into());
                    };
                    warn(
                        "`empty()` became `.is_empty()`, which Rust has for text and collections; PHP's is also true for 0, \"0\", false and null",
                    );
                    (format!("{}.is_empty()", receiver(arg)), None)
                } else {
                    let tests: Vec<String> = args
                        .iter()
                        .map(|arg| format!("{}.is_some()", receiver(arg)))
                        .collect();
                    (tests.join(" && "), None)
                }
            }
            Tok::Ident(word) => match word.to_ascii_lowercase().as_str() {
                "true" | "false" | "null" => (word.to_ascii_lowercase(), None),
                "new" | "fn" | "function" | "match" | "static" | "self" | "clone" | "print"
                | "list" | "array" => {
                    return Err(format!("`{word}` has no RustBlade equivalent"));
                }
                "isset" | "empty" => {
                    self.expect("(")?;
                    let args = self.arguments()?;
                    if args.is_empty() {
                        return Err(format!("`{word}()` needs an argument"));
                    }
                    if word.eq_ignore_ascii_case("empty") {
                        // `@empty`'s test: missing, null or falsy.
                        let [arg] = args.as_slice() else {
                            return Err("`empty()` takes one argument".into());
                        };
                        (format!("!({arg} ?? null)"), None)
                    } else {
                        // Defined and not null, for each argument.
                        let tests: Vec<String> = args
                            .iter()
                            .map(|arg| format!("({arg} ?? null) != null"))
                            .collect();
                        (format!("({})", tests.join(" && ")), None)
                    }
                }
                _ => {
                    if self.punct() == Some("::") {
                        return Err(Self::refuse_operator("::"));
                    }
                    if !self.eat("(") {
                        return Err(format!(
                            "the constant `{word}` reaches PHP, which RustBlade can't"
                        ));
                    }
                    let is_route =
                        self.target == Target::Compiled && word.eq_ignore_ascii_case("route");
                    let saved = self.keyed;
                    if is_route {
                        self.keyed = Keyed::Route;
                    }
                    let args = self.arguments();
                    self.keyed = saved;
                    let args = args?;
                    if is_route {
                        // `route(…)` in a compiled template (decision R-7).
                        if !(1..=3).contains(&args.len()) {
                            return Err("`route()` takes 1 to 3 arguments".to_owned());
                        }
                        if let Some(parameter) = args.get(1) {
                            let plain = parameter
                                .chars()
                                .all(|c| c.is_alphanumeric() || c == '_' || c == '.');
                            if plain && parameter.chars().next().is_some_and(char::is_alphabetic) {
                                warn(
                                    "`route()`'s parameter in a compiled template: a string or a number fills the placeholder; for a model, pass its field (`article.slug`) or `rustblade::compiled::model(&article)`",
                                );
                            }
                        }
                        return Ok((format!("route({})", args.join(", ")), None));
                    }
                    if let Some(translation) = rust_equivalent(&word, &args, self.target) {
                        return Ok((translation?, None));
                    }
                    if self.target == Target::Compiled {
                        return Err(if helper(&word).is_some() {
                            format!(
                                "Laravel's `{word}()` helper exists only in runtime templates (the Laravel Rust adapter); compute the value in Rust and pass it in"
                            )
                        } else {
                            format!(
                                "the PHP function `{word}()` has no Rust std equivalent; compute the value in Rust and pass it in, or call your own Rust function"
                            )
                        });
                    }
                    let Some(helper) = helper(&word) else {
                        return Err(format!(
                            "the PHP function `{word}()` has no Rust std equivalent or RustBlade helper; compute the value in Rust, or register a helper"
                        ));
                    };
                    let mut args = args;
                    // `route('name', $model)`: Laravel wraps a value that isn't an array
                    // (`Arr::wrap`), and RustBlade takes a list for positional parameters.
                    if helper == "route"
                        && args
                            .get(1)
                            .is_some_and(|arg| !arg.starts_with('[') && !arg.starts_with('{'))
                    {
                        let literal = args[1].starts_with('\'')
                            || args[1]
                                .chars()
                                .all(|c| c.is_ascii_digit() || c == '.' || c == '-');
                        if !literal {
                            warn(
                                "`route()`'s parameters: a value that isn't an array literal is one parameter, such as a model or an id, as in Laravel; if it holds an array of parameters, remove the `[ ]` around it",
                            );
                        }
                        args[1] = format!("[{}]", args[1]);
                    }
                    (format!("{helper}({})", args.join(", ")), None)
                }
            },
            Tok::Punct("(") => {
                let inner = self.expression(1)?;
                self.expect(")")?;
                (format!("({inner})"), None)
            }
            Tok::Punct("[") => (self.array()?, None),
            Tok::Punct(op) => return Err(self.refusal(op)),
        })
    }

    /// `[…]`: a list, or a map when every entry has a key. In `@class`/`@style`, entries
    /// without keys are always on.
    fn array(&mut self) -> Result<String, Refusal> {
        if self.target == Target::Compiled {
            return self.compiled_array();
        }
        let mut entries: Vec<(Option<String>, String)> = Vec::new();
        loop {
            if self.eat("]") {
                break;
            }
            let first = self.expression(1)?;
            if self.eat("=>") {
                let value = self.expression(1)?;
                entries.push((Some(first), value));
            } else {
                entries.push((None, first));
            }
            if self.eat("]") {
                break;
            }
            self.expect(",")?;
        }
        let keyed = entries.iter().filter(|(key, _)| key.is_some()).count();
        if keyed == 0 && !self.css_arrays {
            let items: Vec<String> = entries.into_iter().map(|(_, value)| value).collect();
            return Ok(format!("[{}]", items.join(", ")));
        }
        if keyed < entries.len() && !self.css_arrays {
            return Err(
                "an array mixing keyed and unkeyed entries has no RustBlade equivalent".into(),
            );
        }
        // (key, value, always on). A map holds each key once, so a repeated key is merged as
        // PHP reads it: a later keyed entry replaces an earlier one, and in `@class`/`@style`
        // an entry without a key is always on, whatever a keyed entry of the same name says.
        let mut parts: Vec<(String, String, bool)> = Vec::new();
        for (key, value) in entries {
            let (key, value, always) = match key {
                Some(key) => {
                    if !(key.starts_with('\'') && key.ends_with('\'')) {
                        return Err(
                            "array keys must be literal strings to become a RustBlade map".into(),
                        );
                    }
                    (key, value, false)
                }
                None => {
                    if !(value.starts_with('\'') && value.ends_with('\'')) {
                        return Err(
                            "`@class`/`@style` entries without keys must be literal strings".into(),
                        );
                    }
                    (value, "true".to_owned(), true)
                }
            };
            match parts.iter_mut().find(|(seen, _, _)| *seen == key) {
                Some(part) if part.2 => {}
                Some(part) => *part = (key, value, always),
                None => parts.push((key, value, always)),
            }
        }
        let parts: Vec<String> = parts
            .into_iter()
            .map(|(key, value, _)| format!("{key}: {value}"))
            .collect();
        Ok(format!("{{ {} }}", parts.join(", ")))
    }
}

impl Parser {
    /// `[…]` in a compiled template: a list is a Rust array; an array with keys depends on
    /// where it is ([`Keyed`]); `@class`/`@style` entries are `("class", condition)` pairs.
    fn compiled_array(&mut self) -> Result<String, Refusal> {
        let (css, keyed) = (self.css_arrays, self.keyed);
        // Nested arrays are plain values.
        self.css_arrays = false;
        self.keyed = Keyed::Refuse;
        let entries = self.entries();
        (self.css_arrays, self.keyed) = (css, keyed);
        let entries = entries?;
        let with_keys = entries.iter().filter(|(key, _)| key.is_some()).count();
        if css {
            let pairs = entries
                .into_iter()
                .map(|(key, value)| match key {
                    Some(key) if rust_string_text(&key).is_some() => {
                        Ok(format!("({key}, {value})"))
                    }
                    None if rust_string_text(&value).is_some() => Ok(format!("({value}, true)")),
                    _ => Err(Refusal::from(
                        "`@class`/`@style` entries need literal class names",
                    )),
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(format!("[{}]", pairs.join(", ")));
        }
        if with_keys == 0 {
            let items: Vec<String> = entries.into_iter().map(|(_, value)| value).collect();
            if keyed == Keyed::Route {
                // Positional route parameters: one value, or a tuple in order.
                return Ok(match items.as_slice() {
                    [] => "()".to_owned(),
                    [one] => one.clone(),
                    _ => format!("({})", items.join(", ")),
                });
            }
            return Ok(format!("[{}]", items.join(", ")));
        }
        if with_keys < entries.len() {
            return Err("an array mixing keyed and unkeyed entries has no Rust equivalent".into());
        }
        match keyed {
            Keyed::Refuse => Err("a PHP array with keys has no single Rust equivalent: build a struct or a map in Rust and pass it in".into()),
            Keyed::Tuples | Keyed::Route => {
                let pairs = entries
                    .into_iter()
                    .map(|(key, value)| {
                        let key = key.expect("all entries have keys");
                        rust_string_text(&key)
                            .map(|_| format!("({key}, {value})"))
                            .ok_or_else(|| Refusal::from("array keys must be literal strings"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("[{}]", pairs.join(", ")))
            }
            Keyed::Fields => {
                let fields = entries
                    .into_iter()
                    .map(|(key, value)| {
                        let key = key.expect("all entries have keys");
                        let name = rust_string_text(&key).filter(|name| {
                            name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
                                && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                                && name != "self"
                        });
                        let Some(name) = name else {
                            return Err(format!(
                                "the include variable {key} isn't a Rust name; rename it"
                            ));
                        };
                        Ok(if value == name {
                            name
                        } else {
                            format!("{name}: {value}")
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("{{ {} }}", fields.join(", ")))
            }
        }
    }

    /// The entries of `[…]` after its `[`, with their keys.
    fn entries(&mut self) -> Result<Vec<(Option<String>, String)>, Refusal> {
        let mut entries = Vec::new();
        loop {
            if self.eat("]") {
                return Ok(entries);
            }
            let first = self.expression(1)?;
            if self.eat("=>") {
                let value = self.expression(1)?;
                entries.push((Some(first), value));
            } else {
                entries.push((None, first));
            }
            if self.eat("]") {
                return Ok(entries);
            }
            self.expect(",")?;
        }
    }
}

fn finish(parser: &Parser, translated: String) -> Result<String, Refusal> {
    if parser.pos < parser.tokens.len() {
        return Err(match &parser.tokens[parser.pos] {
            Tok::Punct(op) => parser.refusal(op),
            other => format!("unexpected {other:?} in the expression"),
        });
    }
    if parser.target == Target::Compiled {
        // Belt and braces: the translation must be a Rust expression.
        // Include data is read as a struct literal's fields.
        let code = if parser.keyed == Keyed::Fields && translated.starts_with('{') {
            format!("Data {translated}")
        } else {
            translated.clone()
        };
        check_rust(&code).map_err(|error| {
            format!("the translation `{translated}` isn't a Rust expression: {error}")
        })?;
        return Ok(translated);
    }
    // Belt and braces: the translation must be valid RustBlade.
    parse_expression(&translated, Span::new(0, translated.len())).map_err(|error| {
        format!(
            "the translation `{translated}` isn't valid RustBlade: {}",
            error.message
        )
    })?;
    Ok(translated)
}

/// Translates one PHP expression.
///
/// # Errors
///
/// Returns why the expression has no RustBlade equivalent.
/// Splits PHP code at `;` outside strings and brackets.
fn statements(code: &str) -> Vec<&str> {
    let bytes = code.as_bytes();
    let (mut parts, mut start, mut depth, mut pos) = (Vec::new(), 0, 0usize, 0);
    while pos < bytes.len() {
        match bytes[pos] {
            quote @ (b'\'' | b'"') => {
                pos += 1;
                while pos < bytes.len() && bytes[pos] != quote {
                    pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => {
                parts.push(code[start..pos].trim());
                start = pos + 1;
            }
            _ => {}
        }
        pos += 1;
    }
    parts.push(code[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

/// A PHP variable at the start of `text` (`$total`): its name and what follows.
fn variable(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('$')?;
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| (&rest[..end], rest[end..].trim_start()))
}

/// `@php`'s statements as `@code`'s (0.7): `$x = …`, `$x += …` and the other arithmetic
/// assignments, `$x++` and `$x--`. Anything else is refused.
pub(crate) fn php_statements(code: &str) -> Result<Vec<String>, Refusal> {
    let mut out = Vec::new();
    for statement in statements(code) {
        let increment = |name: &str, op: &str| format!("{name} {op}= 1");
        if let Some(name) = statement
            .strip_prefix("++")
            .and_then(|s| variable(s.trim()))
        {
            if name.1.is_empty() {
                out.push(increment(name.0, "+"));
                continue;
            }
        }
        if let Some(name) = statement
            .strip_prefix("--")
            .and_then(|s| variable(s.trim()))
        {
            if name.1.is_empty() {
                out.push(increment(name.0, "-"));
                continue;
            }
        }
        let Some((name, rest)) = variable(statement) else {
            return Err(format!(
                "`{statement}` isn't an assignment to a variable, which is all `@code` holds; move the logic to Rust"
            ));
        };
        match rest {
            "++" => out.push(increment(name, "+")),
            "--" => out.push(increment(name, "-")),
            _ => {
                let op = ["+=", "-=", "*=", "/=", "%=", "="]
                    .into_iter()
                    .find(|op| rest.starts_with(op) && !rest.starts_with("=="))
                    .ok_or_else(|| {
                        if rest.starts_with(".=") {
                            "`.=` appends with PHP's string conversion, which RustBlade has no operator for (decision D-2)".to_owned()
                        } else {
                            format!("`{statement}` isn't an assignment `@code` can hold")
                        }
                    })?;
                let value = translate(&rest[op.len()..])?;
                out.push(format!("{name} {op} {value}"));
            }
        }
    }
    Ok(out)
}

/// Blade's `@for($i = A; $i < B; $i++)` as Rust's `@for(i in A..B)` (0.7): counting up with
/// `<` or `<=` and `++` or `+= N`, or down with `>` or `>=` and `--` or `-= N`.
pub(crate) fn php_for(args: &str, target: Target) -> Result<String, Refusal> {
    let parts = statements(args);
    let unsupported = || {
        "this `@for` has no Rust range: write `@for(i in a..b)`, or loop over a list with `@foreach`"
            .to_owned()
    };
    // `statements` drops empty parts, so `for(;;)` has fewer than three.
    let [init, condition, step] = parts.as_slice() else {
        return Err(unsupported());
    };
    let (name, rest) = variable(init).ok_or_else(unsupported)?;
    let start = rest
        .strip_prefix('=')
        .filter(|r| !r.starts_with('='))
        .ok_or_else(unsupported)?;
    let start = translate_for(start, target)?;
    let (cond_name, rest) = variable(condition).ok_or_else(unsupported)?;
    let (comparison, bound) = ["<=", ">=", "<", ">"]
        .into_iter()
        .find_map(|op| rest.strip_prefix(op).map(|bound| (op, bound)))
        .ok_or_else(unsupported)?;
    let bound = translate_for(bound, target)?;
    let (step_name, rest) = variable(step)
        .map(|(name, rest)| (name, rest.to_owned()))
        .or_else(|| {
            ["++", "--"].into_iter().find_map(|op| {
                step.strip_prefix(op)
                    .and_then(|s| variable(s.trim()))
                    .map(|(name, _)| (name, op.to_owned()))
            })
        })
        .ok_or_else(unsupported)?;
    if cond_name != name || step_name != name {
        return Err(unsupported());
    }
    let (up, by) = match rest.as_str() {
        "++" => (true, 1),
        "--" => (false, 1),
        other => {
            let (up, amount) = if let Some(amount) = other.strip_prefix("+=") {
                (true, amount)
            } else if let Some(amount) = other.strip_prefix("-=") {
                (false, amount)
            } else {
                return Err(unsupported());
            };
            let by: i64 = amount.trim().parse().map_err(|_| unsupported())?;
            if by <= 0 {
                return Err(unsupported());
            }
            (up, by)
        }
    };
    let range = match (up, comparison) {
        (true, "<") => format!("{start}..{bound}"),
        (true, "<=") => format!("{start}..={bound}"),
        (false, ">") => match bound.parse::<i64>() {
            Ok(bound) => format!("{}..={start}", bound + 1),
            Err(_) => format!("{bound} + 1..={start}"),
        },
        (false, ">=") => format!("{bound}..={start}"),
        _ => return Err(unsupported()),
    };
    Ok(match (up, by) {
        (true, 1) => format!("@for({name} in {range})"),
        (true, by) => format!("@for({name} in ({range}).step_by({by}))"),
        (false, 1) => format!("@for({name} in ({range}).rev())"),
        (false, by) => format!("@for({name} in ({range}).rev().step_by({by}))"),
    })
}

pub(crate) fn translate(source: &str) -> Result<String, Refusal> {
    translate_with(source, false, Target::Runtime, Keyed::Refuse)
}

/// Translates one PHP expression for `target`.
pub(crate) fn translate_for(source: &str, target: Target) -> Result<String, Refusal> {
    translate_with(source, false, target, Keyed::Refuse)
}

/// Translates a PHP expression where keyless array entries mean "always on", as in `@class`.
#[cfg(test)]
fn translate_css(source: &str) -> Result<String, Refusal> {
    translate_with(source, true, Target::Runtime, Keyed::Refuse)
}

/// [`translate_css`] for `target`.
pub(crate) fn translate_css_for(source: &str, target: Target) -> Result<String, Refusal> {
    translate_with(source, true, target, Keyed::Refuse)
}

/// A PHP array with keys as a compiled template's `[("key", value)]`, as attribute bags and
/// `@slot`'s attributes take.
pub(crate) fn translate_pairs(source: &str) -> Result<String, Refusal> {
    translate_with(source, false, Target::Compiled, Keyed::Tuples)
}

/// An `@include`'s data array as a compiled template's `{ name: value }`.
pub(crate) fn translate_include_data(source: &str) -> Result<String, Refusal> {
    let translated = translate_with(source, false, Target::Compiled, Keyed::Fields)?;
    if !translated.starts_with('{') {
        return Err("an include's data must be a literal array with keys".into());
    }
    Ok(translated)
}

fn translate_with(
    source: &str,
    css_arrays: bool,
    target: Target,
    keyed: Keyed,
) -> Result<String, Refusal> {
    let mut parser = Parser {
        tokens: tokenize(source)?,
        pos: 0,
        css_arrays,
        target,
        keyed,
    };
    let translated = parser.expression(1)?;
    finish(&parser, translated)
}

/// Splits a directive's argument list at its top-level commas and translates each argument.
///
/// # Errors
///
/// Returns why an argument has no RustBlade equivalent.
pub(crate) fn translate_arguments(source: &str) -> Result<Vec<String>, Refusal> {
    translate_arguments_for(source, Target::Runtime)
}

/// [`translate_arguments`] for `target`.
pub(crate) fn translate_arguments_for(
    source: &str,
    target: Target,
) -> Result<Vec<String>, Refusal> {
    split_arguments(source)?
        .into_iter()
        .map(|argument| translate_for(&argument, target))
        .collect()
}

/// Splits PHP source at top-level commas, respecting strings and brackets.
pub(crate) fn split_arguments(source: &str) -> Result<Vec<String>, Refusal> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in source.chars() {
        if let Some(q) = quote {
            current.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                current.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    if quote.is_some() {
        return Err("an unterminated string".into());
    }
    // PHP allows a trailing comma (`[ 'a', 'b', ]`, `f($a, )`): it adds no entry.
    if !current.trim().is_empty() {
        parts.push(current);
    }
    Ok(parts
        .into_iter()
        .map(|part| part.trim().to_owned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_the_common_subset() {
        for (php, rust) in [
            ("$user->name", "user.name"),
            ("$user?->profile->avatar", "user?.profile.avatar"),
            ("$users[0]['name']", "users[0]['name']"),
            ("$user->nickname ?? 'Guest'", "user.nickname ?? 'Guest'"),
            ("$a && !$b || $c", "a && !b || c"),
            ("$a and $b or $c", "a && b || c"),
            (
                "$attributes->class(['badge', 'warn' => $tone === 'warn'])",
                "attributes.class({ 'badge': true, 'warn': tone == 'warn' })",
            ),
            ("$role === 'admin'", "role == 'admin'"),
            ("$x !== null", "x != null"),
            ("$x <> 1", "x != 1"),
            ("count($items) > 0", "items.len() > 0"),
            ("route('home')", "route('home')"),
            ("$a ? 'x' : 'y'", "a ? 'x' : 'y'"),
            ("$a ?: 'x'", "a ?: 'x'"),
            ("$a ? : 'x'", "a ?: 'x'"),
            ("$n > 1 ? 'many' : 'one'", "n > 1 ? 'many' : 'one'"),
            ("$a ?? $b ? 'x' : 'y'", "a ?? b ? 'x' : 'y'"),
            ("$a ? ($b ? 1 : 2) : 3", "a ? (b ? 1 : 2) : 3"),
            (
                "route('articles', ['tag' => $tag])",
                "route('articles', { 'tag': tag })",
            ),
            (
                "route('articles.show', $article)",
                "route('articles.show', [article])",
            ),
            (
                "route('articles.show', 5, false)",
                "route('articles.show', [5], false)",
            ),
            (
                "route('users.posts', [$user, $post])",
                "route('users.posts', [user, post])",
            ),
            ("TRUE", "true"),
            ("-1", "-1"),
            ("['a' => 1, 'b' => $c]", "{ 'a': 1, 'b': c }"),
            ("[1, 2, 3]", "[1, 2, 3]"),
            (
                "$attributes->merge(['class' => 'btn'])",
                "attributes.merge({ 'class': 'btn' })",
            ),
            ("$slot->isEmpty()", "slot.isEmpty()"),
            ("$loop->first", "loop.first"),
            ("\"plain \\\"text\\\"\"", "'plain \"text\"'"),
            ("'it\\'s'", "'it\\'s'"),
            ("old('email', $user->email)", "old('email', user.email)"),
            ("asset('images/logo.svg')", "asset('images/logo.svg')"),
            (
                "config('app.name', 'Laravel')",
                "config('app.name', 'Laravel')",
            ),
            ("($a ?? $b) && $c", "(a ?? b) && c"),
            ("isset($x)", "((x ?? null) != null)"),
            ("!isset($x->y)", "!((x.y ?? null) != null)"),
            (
                "isset($a, $b) && $a",
                "((a ?? null) != null && (b ?? null) != null) && a",
            ),
            ("empty($items)", "!(items ?? null)"),
            ("['a', 'b',]", "['a', 'b']"),
            ("old('email', )", "old('email')"),
            (
                "$attributes->class(['a', 'b' => $on])->merge(['role' => 'alert'])",
                "attributes.class({ 'a': true, 'b': on }).merge({ 'role': 'alert' })",
            ),
            (
                "$attributes->only(['a'])->merge(['x' => 1])->get('x')",
                "attributes.only(['a']).merge({ 'x': 1 }).get('x')",
            ),
            (
                "$header->attributes->class(['h', 'big' => $on])",
                "header.attributes.class({ 'h': true, 'big': on })",
            ),
            (
                "$footer->attributes->get('id')",
                "footer.attributes.get('id')",
            ),
        ] {
            assert_eq!(translate(php).as_deref(), Ok(rust), "{php}");
        }
    }

    #[test]
    fn css_arrays_treat_unkeyed_entries_as_always_on() {
        assert_eq!(
            translate_css("['p-4', 'font-bold' => $active, 'text-gray' => !$active]").as_deref(),
            Ok("{ 'p-4': true, 'font-bold': active, 'text-gray': !active }")
        );
    }

    #[test]
    fn css_arrays_merge_repeated_names_as_php_reads_them() {
        // An entry without a key is always on; a later keyed entry replaces an earlier one.
        for (php, rust) in [
            ("['a', 'a' => $on]", "{ 'a': true }"),
            ("['a' => $on, 'a']", "{ 'a': true }"),
            ("['a' => $x, 'b', 'a' => $y]", "{ 'a': y, 'b': true }"),
        ] {
            assert_eq!(translate_css(php).as_deref(), Ok(rust), "{php}");
        }
    }

    #[test]
    fn php_functions_become_rust_std_methods() {
        for (php, rust, warns) in [
            ("count($user->posts)", "user.posts.len()", false),
            ("strlen($name)", "name.len()", false),
            ("strtoupper($name)", "name.to_ascii_uppercase()", false),
            ("mb_strtolower($name)", "name.to_lowercase()", false),
            (
                "strtoupper(trim($name))",
                "name.trim().to_ascii_uppercase()",
                true,
            ),
            (
                "str_contains($title, 'Rust')",
                "title.contains('Rust')",
                false,
            ),
            (
                "str_starts_with($path, '/')",
                "path.starts_with('/')",
                false,
            ),
            (
                "str_replace('-', ' ', $slug)",
                "slug.replace('-', ' ')",
                false,
            ),
            ("implode(', ', $tags)", "tags.join(', ')", true),
            ("abs($delta)", "delta.abs()", false),
            ("round($price)", "round(price)", false),
            ("round($price, 2)", "round(price, 2)", false),
            ("max($a, $b)", "a.max(b)", true),
            ("count($a ?? [])", "(a ?? []).len()", false),
            (
                "number_format($total, 2, '.', '')",
                "number_format(total, 2, '.', '')",
                false,
            ),
            ("number_format($total)", "number_format(total)", false),
            ("number_format($total, 2)", "number_format(total, 2)", false),
            ("json_encode($data)", "json(data)", false),
            ("asset('logo.svg')", "asset('logo.svg')", false),
        ] {
            take_warnings();
            assert_eq!(translate(php).as_deref(), Ok(rust), "{php}");
            assert_eq!(!take_warnings().is_empty(), warns, "{php}: warnings");
        }
    }

    #[test]
    fn refuses_what_has_no_equivalent() {
        for (php, reason) in [
            ("'Hello ' . $name", "string concatenation"),
            ("$a ** 2", "`**`"),
            ("$user->fullName()", "method call"),
            ("Str::upper($x)", "static access"),
            ("\"Hi $name\"", "interpolation"),
            ("(int) $x", "casts"),
            ("$a ? 1 : $b ? 2 : 3", "needs parentheses"),
            (
                "now()",
                "`now()` has no Rust std equivalent or RustBlade helper",
            ),
            ("__('Welcome')", "`__()` has no Rust std equivalent"),
            ("trim($s, '/')", "character list"),
            ("str_replace($a, $b, $s)", "computed search"),
            ("ucfirst($s)", "no Rust std equivalent"),
            ("$this->title", "`$this`"),
            ("fn($x) => $x", "`fn`"),
            ("$attributes->get('x')->merge([])", "method call"),
            ("PHP_EOL", "constant"),
            ("['a', 'b' => 1]", "mixing keyed"),
            ("$x = 1", "assignment"),
        ] {
            let error = translate(php).unwrap_err();
            assert!(error.contains(reason), "{php}: {error}");
        }
    }

    #[test]
    fn splits_arguments() {
        assert_eq!(
            split_arguments("'a', ['x' => 'y, z'], foo(1, 2)").unwrap(),
            ["'a'", "['x' => 'y, z']", "foo(1, 2)"]
        );
        assert_eq!(split_arguments("").unwrap(), Vec::<String>::new());
        assert_eq!(split_arguments("'a', 'b',\n").unwrap(), ["'a'", "'b'"]);
    }
}

#[cfg(test)]
mod compiled_tests {
    use super::*;

    fn rust(php: &str) -> Result<String, Refusal> {
        take_warnings();
        translate_for(php, Target::Compiled)
    }

    #[test]
    fn translates_php_to_rust() {
        for (php, expected) in [
            ("$user->name", "user.name"),
            ("$user->fullName()", "user.full_name()"),
            ("$user->getURL()", "user.get_url()"),
            ("$post->excerpt(100)", "post.excerpt(100)"),
            ("$post->type", "post.r#type"),
            ("$post->type()", "post.r#type()"),
            ("$loop->iteration", "loop.iteration"),
            (r#"'it\'s "x"'"#, r#""it's \"x\"""#),
            ("$a === 'b' && !$c", r#"a == "b" && !c"#),
            ("$a + $b * 2 - -$c", "a + b * 2 - -c"),
            ("count($items) > 0", "items.len() > 0"),
            ("strtoupper($role)", "role.to_ascii_uppercase()"),
            (
                "$n === 1 ? 'post' : 'posts'",
                r#"if n == 1 { "post" } else { "posts" }"#,
            ),
            ("'Hi ' . $name . '!'", r#"format!("Hi {}!", name)"#),
            ("'{a}' . $b", r#"format!("{{a}}{}", b)"#),
            ("'a' . 'b'", r#""ab""#),
            ("$x . 'y' === 'zy'", r#"format!("{}y", x) == "zy""#),
            ("[1, 2, 3]", "[1, 2, 3]"),
            ("$x === null", "x == None"),
            ("isset($nick)", "nick.is_some()"),
            ("empty($items)", "items.is_empty()"),
            ("number_format($x, 2, '.', '')", r#"format!("{:.2}", x)"#),
            ("implode(', ', $tags)", r#"tags.join(", ")"#),
            ("in_array($id, $selectedTags)", "selectedTags.contains(&id)"),
            (
                "in_array($tag->id(), $selected)",
                "selected.contains(&tag.id())",
            ),
            (
                "$attributes->class(['badge', 'warn' => $tone === 'warn'])->merge(['role' => 'alert'])",
                r#"attributes.class([("badge", true), ("warn", tone == "warn")]).merge([("role", "alert")])"#,
            ),
            ("$attributes->get('id')", r#"attributes.get("id")"#),
            ("route('home')", r#"route("home")"#),
            (
                "route('articles', ['tag' => $tag])",
                r#"route("articles", [("tag", tag)])"#,
            ),
            (
                "route('articles.show', $article->slug())",
                r#"route("articles.show", article.slug())"#,
            ),
            (
                "route('archive', [$year, $month], false)",
                r#"route("archive", (year, month), false)"#,
            ),
            ("route('archive', [$year])", r#"route("archive", year)"#),
        ] {
            assert_eq!(rust(php).as_deref(), Ok(expected), "{php}");
        }
    }

    #[test]
    fn refuses_what_has_no_rust_equivalent() {
        for (php, reason) in [
            ("$a ?? 'x'", "`??` has no Rust operator"),
            ("$a ?: 'x'", "`?:` has no Rust operator"),
            ("$user?->name", "`?->`"),
            ("url('/home')", "exists only in runtime templates"),
            ("now()", "has no Rust std equivalent"),
            ("url('/')", "exists only in runtime templates"),
            ("Str::limit($a, 3)", "static access"),
            ("$this->title", "`$this`"),
            ("['a' => 1]", "a PHP array with keys"),
            ("$user->update(['a' => 1])", "a PHP array with keys"),
            ("2 ** 3", "`**`"),
            (r#""Hi $name""#, "string interpolation"),
            ("(int) $x", "casts"),
        ] {
            let refusal = rust(php).expect_err(php);
            assert!(refusal.contains(reason), "{php}: {refusal}");
        }
    }

    #[test]
    fn warns_where_rust_behaves_differently() {
        for (php, warning) in [
            ("$a / $b", "integer division"),
            ("'n: ' . $n", "Display"),
            ("empty($s)", r#""0""#),
        ] {
            rust(php).unwrap();
            let warnings = take_warnings();
            assert!(
                warnings.iter().any(|w| w.contains(warning)),
                "{php}: {warnings:?}"
            );
        }
    }

    #[test]
    fn include_data_becomes_fields() {
        assert_eq!(
            translate_include_data("['user' => $user, 'hasShadow' => true]").as_deref(),
            Ok("{ user, hasShadow: true }")
        );
        assert!(translate_include_data("['data-x' => 1]").is_err());
        // A keyword key is fine: the macro writes it raw.
        assert_eq!(
            translate_include_data("['type' => 1]").as_deref(),
            Ok("{ type: 1 }")
        );
        assert!(translate_include_data("$data").is_err());
    }

    #[test]
    fn rust_strings_round_trip() {
        for text in [
            "",
            "plain",
            "q\"uote",
            "back\\slash",
            "line\nbreak",
            "\u{1}ctl",
            "{}",
        ] {
            assert_eq!(rust_string_text(&rust_string(text)).as_deref(), Some(text));
        }
        assert_eq!(rust_string_text(r#""a" == "b""#), None);
        assert_eq!(snake_case("fullName"), "full_name");
        assert_eq!(snake_case("isHTML5"), "is_html5");
        assert_eq!(snake_case("already_snake"), "already_snake");
    }
}
