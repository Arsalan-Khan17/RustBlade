//! Translates the subset of PHP expressions that has a RustBlade equivalent.
//!
//! Anything else is refused with a reason, never guessed: string concatenation, arithmetic,
//! ternaries, method calls on application data, static calls, closures, string interpolation,
//! casts, and functions without a RustBlade helper. Every translation is checked by parsing it
//! with RustBlade's own expression parser.

use rustblade_core::diagnostics::Span;
use rustblade_core::expression::parse_expression;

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

/// Takes the warnings recorded since the last call.
pub(crate) fn take_warnings() -> Vec<String> {
    WARNINGS.with(|warnings| std::mem::take(&mut *warnings.borrow_mut()))
}

/// `expr` as a method receiver: parenthesised unless it is a plain path such as `user.name`.
fn receiver(expr: &str) -> String {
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
    expr.strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .filter(|text| !text.contains(['\\', '\'']))
}

/// PHP functions with a Rust std method or `format!` of the same meaning (decision D-10).
/// `None`: no Rust equivalent.
fn rust_equivalent(name: &str, args: &[String]) -> Option<Result<String, Refusal>> {
    let lower = name.to_ascii_lowercase();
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
                Ok(format!("{}.join('')", receiver(list)))
            }
            _ => Err(format!("`{name}()` with {} arguments has no Rust equivalent", args.len())),
        },
        "abs" => one("abs"),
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
                Ok(format!("format('{{:.{decimals}}}', {number})"))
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
            "+" | "-" | "*" | "/" | "%" | "**" => {
                format!("arithmetic (`{op}`) has no RustBlade equivalent (decision D-2)")
            }
            "?" | "?:" => {
                "the ternary operator has no RustBlade equivalent; use `@if` or `??`".into()
            }
            "::" => "static access (`::`) reaches PHP classes, which RustBlade can't".into(),
            "=" => "assignment in a template has no RustBlade equivalent".into(),
            "instanceof" => "`instanceof` has no RustBlade equivalent".into(),
            _ => format!("the operator `{op}` has no RustBlade equivalent"),
        }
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
            "." | "+" | "-" | "*" | "/" | "%" | "**" | "?" | "?:" | "=" | "<=>" | "&" | "|"
            | "^" | "instanceof" => (op, 6),
            _ => return None,
        })
    }

    fn expression(&mut self, min: u8) -> Result<String, Refusal> {
        let mut lhs = self.unary()?;
        while let Some((op, precedence)) = self.binary() {
            if precedence < min {
                break;
            }
            if precedence == 6 {
                return Err(Self::refuse_operator(op));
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
        if let Some(op @ ("?" | "?:")) = self.punct() {
            return Err(Self::refuse_operator(op));
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<String, Refusal> {
        if self.eat("!") {
            return Ok(format!("!{}", self.unary()?));
        }
        if self.eat("-") {
            let operand = self.unary()?;
            return if operand.chars().all(|c| c.is_ascii_digit() || c == '.') {
                Ok(format!("-{operand}"))
            } else {
                Err(Self::refuse_operator("-"))
            };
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
                        receiver = None;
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
            Tok::Str(value) => (quote(&value), None),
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
                    let args = self.arguments()?;
                    if let Some(translation) = rust_equivalent(&word, &args) {
                        return Ok((translation?, None));
                    }
                    let Some(helper) = helper(&word) else {
                        return Err(format!(
                            "the PHP function `{word}()` has no Rust std equivalent or RustBlade helper; compute the value in Rust, or register a helper"
                        ));
                    };
                    (format!("{helper}({})", args.join(", ")), None)
                }
            },
            Tok::Punct("(") => {
                let inner = self.expression(1)?;
                self.expect(")")?;
                (format!("({inner})"), None)
            }
            Tok::Punct("[") => (self.array()?, None),
            Tok::Punct(op) => return Err(Self::refuse_operator(op)),
        })
    }

    /// `[…]`: a list, or a map when every entry has a key. In `@class`/`@style`, entries
    /// without keys are always on.
    fn array(&mut self) -> Result<String, Refusal> {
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
        let mut parts = Vec::new();
        for (key, value) in entries {
            match key {
                Some(key) => {
                    if !(key.starts_with('\'') && key.ends_with('\'')) {
                        return Err(
                            "array keys must be literal strings to become a RustBlade map".into(),
                        );
                    }
                    parts.push(format!("{key}: {value}"));
                }
                None => {
                    if !(value.starts_with('\'') && value.ends_with('\'')) {
                        return Err(
                            "`@class`/`@style` entries without keys must be literal strings".into(),
                        );
                    }
                    parts.push(format!("{value}: true"));
                }
            }
        }
        Ok(format!("{{ {} }}", parts.join(", ")))
    }
}

fn finish(parser: &Parser, translated: String) -> Result<String, Refusal> {
    if parser.pos < parser.tokens.len() {
        return Err(match &parser.tokens[parser.pos] {
            Tok::Punct(op) => Parser::refuse_operator(op),
            other => format!("unexpected {other:?} in the expression"),
        });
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
pub(crate) fn translate(source: &str) -> Result<String, Refusal> {
    translate_with(source, false)
}

/// Translates a PHP expression where keyless array entries mean "always on", as in `@class`.
pub(crate) fn translate_css(source: &str) -> Result<String, Refusal> {
    translate_with(source, true)
}

fn translate_with(source: &str, css_arrays: bool) -> Result<String, Refusal> {
    let mut parser = Parser {
        tokens: tokenize(source)?,
        pos: 0,
        css_arrays,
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
    split_arguments(source)?
        .into_iter()
        .map(|argument| translate(&argument))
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
            ("round($price)", "price.round()", true),
            ("max($a, $b)", "a.max(b)", true),
            ("count($a ?? [])", "(a ?? []).len()", false),
            (
                "number_format($total, 2, '.', '')",
                "format('{:.2}', total)",
                true,
            ),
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
            ("$a + 1", "arithmetic"),
            ("$a ? 'x' : 'y'", "ternary"),
            ("$a ?: 'x'", "ternary"),
            ("$user->fullName()", "method call"),
            ("Str::upper($x)", "static access"),
            ("\"Hi $name\"", "interpolation"),
            ("(int) $x", "casts"),
            (
                "route('home')",
                "`route()` has no Rust std equivalent or RustBlade helper",
            ),
            ("__('Welcome')", "`__()` has no Rust std equivalent"),
            ("number_format($total, 2)", "thousands separators"),
            ("number_format($total)", "thousands separators"),
            ("round($x, 2)", "number of places"),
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
