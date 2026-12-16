//! Evaluates [`Expr`]essions (`docs/SYNTAX.md` §3.3–3.8).
//!
//! Missing data is an error (decision D-3): an undefined variable, a missing key, an index out
//! of range, or access through null. The exceptions are the left side of `??`, `?.` access, and
//! the conditions of `@isset` and `@empty`, which evaluate **leniently**: there, missing data
//! becomes null. Type errors are never hidden.
//!
//! Expressions read data. They can't assign, and they can only call helpers the host registered.

use std::cmp::Ordering;
use std::sync::Arc;

use crate::diagnostics::{Diagnostic, Span};
use crate::expression::{BinaryOp, Expr, Literal, UnaryOp};
use crate::{Map, Value};

/// Where variables are looked up.
pub trait Scope {
    /// The value of the variable `name`, or `None` when it isn't defined.
    fn lookup(&self, name: &str) -> Option<&Value>;
}

impl Scope for Map {
    fn lookup(&self, name: &str) -> Option<&Value> {
        self.get(name)
    }
}

/// The helpers templates may call, such as `upper(name)`.
pub trait Functions {
    /// Calls the helper `name`. Returns `None` when there's no such helper, and an error
    /// message when the helper fails.
    fn call(&self, name: &str, args: &[Value]) -> Option<Result<Value, String>>;

    /// The helpers' names, for messages.
    fn names(&self) -> Vec<String>;
}

/// No helpers at all.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoFunctions;

impl Functions for NoFunctions {
    fn call(&self, _name: &str, _args: &[Value]) -> Option<Result<Value, String>> {
        None
    }

    fn names(&self) -> Vec<String> {
        Vec::new()
    }
}

/// What an expression is evaluated against.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    /// The variables.
    pub scope: &'a dyn Scope,
    /// The helpers.
    pub functions: &'a dyn Functions,
}

/// Evaluates `expr` strictly: missing data is an error.
///
/// # Errors
///
/// Fails with a [render](crate::DiagnosticKind::Render) diagnostic when data is missing or has
/// the wrong type, or a helper fails.
pub fn evaluate(expr: &Expr, env: Env<'_>) -> Result<Value, Diagnostic> {
    Evaluator { env }.eval(expr, false)
}

/// Evaluates `expr` leniently: missing data becomes null, as on the left of `??`. Used for
/// `@isset` and `@empty`.
///
/// # Errors
///
/// Fails on type errors and helper failures, which leniency never hides.
pub fn evaluate_lenient(expr: &Expr, env: Env<'_>) -> Result<Value, Diagnostic> {
    Evaluator { env }.eval(expr, true)
}

/// Orders two values for `<`, `<=`, `>` and `>=`. Numbers compare numerically and strings by
/// Unicode scalar values; `None` means unordered (a NaN).
///
/// # Errors
///
/// Returns the two type names when the values can't be compared.
#[allow(clippy::cast_precision_loss)]
pub fn compare(a: &Value, b: &Value) -> Result<Option<Ordering>, (&'static str, &'static str)> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Ok(Some(a.cmp(b))),
        (Value::Int(a), Value::Float(b)) => Ok((*a as f64).partial_cmp(b)),
        (Value::Float(a), Value::Int(b)) => Ok(a.partial_cmp(&(*b as f64))),
        (Value::Float(a), Value::Float(b)) => Ok(a.partial_cmp(b)),
        _ => match (a.as_text(), b.as_text()) {
            (Some(a), Some(b)) => Ok(Some(a.cmp(b))),
            _ => Err((a.type_name(), b.type_name())),
        },
    }
}

fn article(type_name: &str) -> String {
    match type_name {
        "null" => "null".to_owned(),
        "int" | "html" => format!("an {type_name}"),
        _ => format!("a {type_name}"),
    }
}

struct Evaluator<'a> {
    env: Env<'a>,
}

impl Evaluator<'_> {
    /// `Ok(Value::Null)` when lenient, otherwise the error.
    fn missing(lenient: bool, error: Diagnostic) -> Result<Value, Diagnostic> {
        if lenient { Ok(Value::Null) } else { Err(error) }
    }

    /// Blade's `attributes.merge({ 'data-x': attributes.prepends('a') })`: a default written
    /// as `prepends(value)` on an attribute bag is appended to, as `class` is, instead of
    /// replaced. `None` when no default is written that way.
    fn merge_prepending(
        &self,
        bag: &crate::component::AttributeBag,
        entries: &[(String, Expr)],
        lenient: bool,
    ) -> Result<Option<Value>, Diagnostic> {
        fn prepends(expr: &Expr) -> Option<(&Expr, &Expr)> {
            match expr {
                Expr::Method {
                    object, name, args, ..
                } if name == "prepends" && args.len() == 1 => Some((object, &args[0])),
                _ => None,
            }
        }
        if !entries.iter().any(|(_, expr)| prepends(expr).is_some()) {
            return Ok(None);
        }
        let mut defaults = Map::new();
        let mut prepended = Vec::new();
        for (key, expr) in entries {
            let value = match prepends(expr) {
                Some((object, value))
                    if matches!(self.eval(object, lenient)?, Value::Attributes(_)) =>
                {
                    prepended.push(key.clone());
                    self.eval(value, lenient)?
                }
                _ => self.eval(expr, lenient)?,
            };
            defaults.insert(Arc::from(key.as_str()), value);
        }
        Ok(Some(Value::Attributes(Arc::new(
            bag.merge_prepending(&defaults, &prepended),
        ))))
    }

    fn eval(&self, expr: &Expr, lenient: bool) -> Result<Value, Diagnostic> {
        match expr {
            Expr::Literal { value, .. } => Ok(match value {
                Literal::Null => Value::Null,
                Literal::Bool(value) => Value::Bool(*value),
                Literal::Int(value) => Value::Int(*value),
                Literal::Float(value) => Value::Float(*value),
                Literal::Str(value) => Value::Str(Arc::from(value.as_str())),
            }),
            Expr::Var { name, span } => match self.env.scope.lookup(name) {
                Some(value) => Ok(value.clone()),
                None => Self::missing(
                    lenient,
                    Diagnostic::render(format!("undefined variable `{name}`"), *span).with_help(
                        format!(
                            "pass `{name}` in the template's context, check its spelling, or write `{name} ?? default`"
                        ),
                    ),
                ),
            },
            Expr::Get {
                object,
                key,
                optional,
                span,
            } => {
                let value = self.eval(object, lenient)?;
                self.get(&value, object, key, *optional || lenient, *span)
            }
            Expr::Index {
                object,
                index,
                span,
            } => {
                let value = self.eval(object, lenient)?;
                let key = self.eval(index, lenient)?;
                self.index(&value, object, &key, index, lenient, *span)
            }
            Expr::Call { name, args, span } => {
                // A helper gets a quoted component attribute as the string it is in Blade.
                let args = args
                    .iter()
                    .map(|arg| {
                        self.eval(arg, lenient).map(|value| match value {
                            Value::Html(html) if html.is_escaped_text() => {
                                Value::from(html.as_str())
                            }
                            value => value,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if let Some(Value::Attributes(bag)) = self.env.scope.lookup(name) {
                    if self.env.functions.call(name, &[]).is_none() {
                        return bag.call("merge", &args).map_err(|message| {
                            Diagnostic::render(format!("`{name}(…)` failed: {message}"), *span)
                        });
                    }
                }
                match self.env.functions.call(name, &args) {
                    Some(Ok(value)) => Ok(value),
                    // An internal function (`@gate`, `@env`, `@if`: names templates can't
                    // write) stands for a directive, and its message names that directive.
                    Some(Err(message)) if name.starts_with('@') => {
                        Err(Diagnostic::render(message, *span))
                    }
                    Some(Err(message)) => Err(Diagnostic::render(
                        format!("`{name}(…)` failed: {message}"),
                        *span,
                    )),
                    None => {
                        let mut names = self.env.functions.names();
                        names.sort();
                        // Helpers that RustBlade 0.1 had and Rust std methods replaced (D-10).
                        let replaced = match name.as_str() {
                            "upper" => Some("`value.to_uppercase()`"),
                            "lower" => Some("`value.to_lowercase()`"),
                            "length" => Some("`value.len()` (bytes for a str)"),
                            _ => None,
                        };
                        let help = if let Some(method) = replaced {
                            format!("`{name}` was replaced by the Rust form {method} in RustBlade 0.2")
                        } else if names.is_empty() {
                            "no helpers are registered".to_owned()
                        } else {
                            format!("the registered helpers are {}", names.join(", "))
                        };
                        Err(Diagnostic::render(format!("unknown helper `{name}`"), *span)
                            .with_help(help))
                    }
                }
            }
            Expr::Method {
                object,
                name,
                args,
                span,
            } => {
                let receiver = self.eval(object, lenient)?;
                if let (Value::Attributes(bag), "merge", [Expr::Map { entries, .. }]) =
                    (&receiver, name.as_str(), args.as_slice())
                {
                    if let Some(merged) = self.merge_prepending(bag, entries, lenient)? {
                        return Ok(merged);
                    }
                }
                let args = args
                    .iter()
                    .map(|arg| self.eval(arg, lenient))
                    .collect::<Result<Vec<_>, _>>()?;
                let result = match &receiver {
                    // Blade's own methods, with Blade's names (D-6).
                    Value::Attributes(bag) => bag.call(name, &args),
                    Value::Slot(slot) => slot.call(name, &args),
                    // Rust std methods on plain values (D-10).
                    other => match crate::std_methods::call(other, name, &args) {
                        Some(result) => result,
                        None => {
                            let methods = crate::std_methods::names(other);
                            let help = if methods.is_empty() {
                                "values of this type have no methods; compute the value in Rust and pass it in the context".to_owned()
                            } else {
                                format!(
                                    "its Rust std methods here are {}; anything else is computed in Rust and passed in the context",
                                    methods.join(", ")
                                )
                            };
                            let kind = match crate::std_methods::rust_type(other) {
                                "null" => "null".to_owned(),
                                kind @ ("i64" | "f64") => format!("an {kind}"),
                                kind => format!("a {kind}"),
                            };
                            return Err(Diagnostic::render(
                                format!("`{object}` is {kind}, which has no method `{name}`"),
                                *span,
                            )
                            .with_help(help));
                        }
                    },
                };
                result.map_err(|message| {
                    Diagnostic::render(format!("`{object}.{name}(…)` failed: {message}"), *span)
                })
            }
            Expr::Unary { op, expr, span } => {
                let value = self.eval(expr, lenient)?;
                match op {
                    UnaryOp::Not => Ok(Value::Bool(!value.is_truthy())),
                    UnaryOp::Neg => match value {
                        Value::Int(number) => number.checked_neg().map(Value::Int).ok_or_else(|| {
                            Diagnostic::render(format!("`{expr}` can't be negated: it overflows"), *span)
                        }),
                        Value::Float(number) => Ok(Value::Float(-number)),
                        other => Err(Diagnostic::render(
                            format!(
                                "can't negate `{expr}`, which is {}",
                                article(other.type_name())
                            ),
                            *span,
                        )),
                    },
                }
            }
            Expr::Binary { op, lhs, rhs, span } => self.binary(*op, lhs, rhs, lenient, *span),
            // PHP's conditional: only the chosen branch is evaluated.
            Expr::Conditional {
                condition,
                then,
                otherwise,
                ..
            } => {
                let value = self.eval(condition, lenient)?;
                if value.is_truthy() {
                    match then {
                        Some(then) => self.eval(then, lenient),
                        None => Ok(value),
                    }
                } else {
                    self.eval(otherwise, lenient)
                }
            }
            Expr::List { items, .. } => Ok(Value::from(
                items
                    .iter()
                    .map(|item| self.eval(item, lenient))
                    .collect::<Result<Vec<_>, _>>()?,
            )),
            Expr::Map { entries, .. } => {
                let mut map = Map::with_capacity(entries.len());
                for (key, value) in entries {
                    map.insert(Arc::from(key.as_str()), self.eval(value, lenient)?);
                }
                Ok(Value::from(map))
            }
        }
    }

    fn get(
        &self,
        value: &Value,
        object: &Expr,
        key: &str,
        lenient: bool,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match value {
            Value::Map(map) => match map.get(key) {
                Some(found) => Ok(found.clone()),
                None => Self::missing(
                    lenient,
                    Diagnostic::render(format!("`{object}` has no key `{key}`"), span)
                        .with_help(format!("write `{object}?.{key}` or `{object}.{key} ?? default` if it may be missing")),
                ),
            },
            Value::Attributes(bag) => match bag.get(key) {
                Some(found) => Ok(found.clone()),
                None => Self::missing(
                    lenient,
                    Diagnostic::render(format!("`{object}` has no attribute `{key}`"), span)
                        .with_help(format!("write `{object}.get('{key}')` to get null instead")),
                ),
            },
            Value::Slot(slot) if key == "attributes" => {
                Ok(Value::Attributes(Arc::new(slot.attributes().clone())))
            }
            // RustBlade 0.1's `.length` pseudo-property became Rust's `.len()` (D-10).
            Value::List(_) | Value::Str(_) if key == "length" => Err(Diagnostic::render(
                format!("`{object}` has no `length`"),
                span,
            )
            .with_help(format!(
                "use Rust's `{object}.len()` (for a str, that counts bytes, as Rust does)"
            ))),
            Value::Null => Self::missing(
                lenient,
                Diagnostic::render(
                    format!("can't read `{key}` because `{object}` is null"),
                    span,
                )
                .with_help(format!("write `{object}?.{key}` to get null instead")),
            ),
            Value::List(_) => Err(Diagnostic::render(
                format!("can't read `{key}` of `{object}`, which is a list"),
                span,
            )
            .with_help(format!(
                "index lists with brackets, such as `{object}[0].{key}`"
            ))),
            other => Err(Diagnostic::render(
                format!(
                    "can't read `{key}` of `{object}`, which is {}",
                    article(other.type_name())
                ),
                span,
            )),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn index(
        &self,
        value: &Value,
        object: &Expr,
        key: &Value,
        index: &Expr,
        lenient: bool,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        // A quoted component attribute used as a key is the string it holds.
        let textual;
        let key = match key {
            Value::Html(html) if html.is_escaped_text() => {
                textual = Value::from(html.as_str());
                &textual
            }
            key => key,
        };
        match (value, key) {
            (Value::Attributes(bag), Value::Str(name)) => match bag.get(name) {
                Some(found) => Ok(found.clone()),
                None => Self::missing(
                    lenient,
                    Diagnostic::render(format!("`{object}` has no attribute `{name}`"), span),
                ),
            },
            (Value::Map(map), Value::Str(name)) => match map.get(name) {
                Some(found) => Ok(found.clone()),
                None => Self::missing(
                    lenient,
                    Diagnostic::render(format!("`{object}` has no key `{name}`"), span),
                ),
            },
            (Value::List(list), Value::Int(position)) => {
                let len = list.len();
                let resolved = if *position < 0 {
                    usize::try_from(position.unsigned_abs())
                        .ok()
                        .and_then(|back| len.checked_sub(back))
                } else {
                    usize::try_from(*position).ok().filter(|&at| at < len)
                };
                match resolved {
                    Some(at) => Ok(list[at].clone()),
                    None => Self::missing(
                        lenient,
                        Diagnostic::render(
                            format!(
                                "index {position} is out of range for `{object}`, which has {len} item{}",
                                if len == 1 { "" } else { "s" }
                            ),
                            span,
                        ),
                    ),
                }
            }
            (Value::Null, _) | (_, Value::Null) if lenient => Ok(Value::Null),
            (Value::Null, _) => Err(Diagnostic::render(
                format!("can't index `{object}` because it is null"),
                span,
            )),
            (Value::Map(_), other) => Err(Diagnostic::render(
                format!(
                    "maps are indexed by strings, but `{index}` is {}",
                    article(other.type_name())
                ),
                index.span(),
            )),
            (Value::List(_), other) => Err(Diagnostic::render(
                format!(
                    "lists are indexed by integers, but `{index}` is {}",
                    article(other.type_name())
                ),
                index.span(),
            )),
            (other, _) => Err(Diagnostic::render(
                format!(
                    "can't index `{object}`, which is {}",
                    article(other.type_name())
                ),
                span,
            )),
        }
    }

    fn binary(
        &self,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        lenient: bool,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match op {
            BinaryOp::Coalesce => {
                let left = self.eval(lhs, true)?;
                if left.is_null() {
                    self.eval(rhs, lenient)
                } else {
                    Ok(left)
                }
            }
            BinaryOp::And => Ok(Value::Bool(
                self.eval(lhs, lenient)?.is_truthy() && self.eval(rhs, lenient)?.is_truthy(),
            )),
            BinaryOp::Or => Ok(Value::Bool(
                self.eval(lhs, lenient)?.is_truthy() || self.eval(rhs, lenient)?.is_truthy(),
            )),
            BinaryOp::Eq | BinaryOp::Ne => {
                let equal = self.eval(lhs, lenient)?.equals(&self.eval(rhs, lenient)?);
                Ok(Value::Bool(equal == (op == BinaryOp::Eq)))
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let left = self.eval(lhs, lenient)?;
                let right = self.eval(rhs, lenient)?;
                let ordering = compare(&left, &right).map_err(|(a, b)| {
                    Diagnostic::render(
                        format!(
                            "can't compare `{lhs}` ({a}) with `{rhs}` ({b}) using `{}`",
                            op.symbol()
                        ),
                        span,
                    )
                    .with_help("only two numbers or two strings can be ordered")
                })?;
                Ok(Value::Bool(ordering.is_some_and(|ordering| match op {
                    BinaryOp::Lt => ordering.is_lt(),
                    BinaryOp::Le => ordering.is_le(),
                    BinaryOp::Gt => ordering.is_gt(),
                    _ => ordering.is_ge(),
                })))
            }
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => {
                let left = self.eval(lhs, lenient)?;
                let right = self.eval(rhs, lenient)?;
                arithmetic(op, &left, &right).map_err(|message| {
                    Diagnostic::render(format!("`{lhs} {} {rhs}`: {message}", op.symbol()), span)
                })
            }
        }
    }
}

/// `+`, `-`, `*`, `/` and `%` as Rust computes them (0.7): two integers give an integer, with
/// overflow and division by zero as errors and `/` truncating; two floats give a float; two
/// strings joined with `+` give their concatenation. As in Rust, an integer and a float don't
/// mix: write `2.0`, not `2`, beside a float.
///
/// ```
/// use rustblade_core::{Value, evaluator::arithmetic, expression::BinaryOp};
///
/// assert_eq!(arithmetic(BinaryOp::Div, &Value::Int(7), &Value::Int(2)), Ok(Value::Int(3)));
/// assert_eq!(arithmetic(BinaryOp::Mul, &Value::Float(1.5), &Value::Float(2.0)), Ok(Value::Float(3.0)));
/// assert_eq!(arithmetic(BinaryOp::Add, &Value::from("a"), &Value::from("b")), Ok(Value::from("ab")));
/// assert!(arithmetic(BinaryOp::Add, &Value::Int(1), &Value::Float(1.0)).is_err());
/// ```
///
/// # Errors
///
/// Fails on overflow, division by zero, mixed or unsupported types, and for an operator that
/// isn't arithmetic.
pub fn arithmetic(op: BinaryOp, left: &Value, right: &Value) -> Result<Value, String> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => {
            let (a, b) = (*a, *b);
            let result = match op {
                BinaryOp::Add => a.checked_add(b),
                BinaryOp::Sub => a.checked_sub(b),
                BinaryOp::Mul => a.checked_mul(b),
                BinaryOp::Div | BinaryOp::Rem if b == 0 => {
                    return Err("division by zero".to_owned());
                }
                BinaryOp::Div => a.checked_div(b),
                BinaryOp::Rem => a.checked_rem(b),
                _ => return Err(format!("`{}` isn't arithmetic", op.symbol())),
            };
            result
                .map(Value::Int)
                .ok_or_else(|| "the result overflows an i64".to_owned())
        }
        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(match op {
            BinaryOp::Add => a + b,
            BinaryOp::Sub => a - b,
            BinaryOp::Mul => a * b,
            BinaryOp::Div => a / b,
            BinaryOp::Rem => a % b,
            _ => return Err(format!("`{}` isn't arithmetic", op.symbol())),
        })),
        (Value::Int(_), Value::Float(_)) | (Value::Float(_), Value::Int(_)) => Err(
            "Rust doesn't mix an integer and a float: write `2.0`, not `2`, beside a float"
                .to_owned(),
        ),
        _ => match (op, left.as_text(), right.as_text()) {
            (BinaryOp::Add, Some(a), Some(b)) => Ok(Value::from(format!("{a}{b}"))),
            _ => Err(format!(
                "`{}` takes two numbers of the same type{}, not {} and {}",
                op.symbol(),
                if op == BinaryOp::Add {
                    " or two strings"
                } else {
                    ""
                },
                left.type_name(),
                right.type_name()
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression::parse_expression;

    fn scope() -> Map {
        let mut user = Map::new();
        user.insert("name", Value::from("Ada"));
        user.insert("nickname", Value::Null);
        user.insert("active", Value::Bool(true));
        user.insert("role", Value::from("admin"));
        let users = Value::from(vec![Value::from(user.clone()), Value::from("second")]);
        let mut scope = Map::new();
        scope.insert("user", Value::from(user));
        scope.insert("users", users);
        scope.insert("count", Value::from(3));
        scope.insert("ratio", Value::from(0.5));
        scope.insert("title", Value::from("héllo"));
        scope.insert("zero", Value::from("0"));
        scope.insert("empty", Value::from(""));
        scope
    }

    struct Upper;
    impl Functions for Upper {
        fn call(&self, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
            match (name, args) {
                ("upper", [Value::Str(text)]) => Some(Ok(Value::from(text.to_uppercase()))),
                ("upper", _) => Some(Err("expected one string".into())),
                _ => None,
            }
        }
        fn names(&self) -> Vec<String> {
            vec!["upper".into()]
        }
    }

    fn eval(source: &str) -> Result<Value, Diagnostic> {
        let scope = scope();
        let expr = parse_expression(source, Span::new(0, source.len())).unwrap();
        evaluate(
            &expr,
            Env {
                scope: &scope,
                functions: &Upper,
            },
        )
    }

    fn yes(source: &str) -> bool {
        match eval(source) {
            Ok(Value::Bool(value)) => value,
            other => panic!("{source}: {other:?}"),
        }
    }

    fn message(source: &str) -> String {
        eval(source).unwrap_err().message
    }

    #[test]
    fn reads_variables_properties_and_indexes() {
        assert_eq!(eval("user.name").unwrap(), Value::from("Ada"));
        assert_eq!(eval("users[0].name").unwrap(), Value::from("Ada"));
        assert_eq!(eval("users[-1]").unwrap(), Value::from("second"));
        assert_eq!(eval("user['name']").unwrap(), Value::from("Ada"));
        assert_eq!(eval("user.nickname").unwrap(), Value::Null);
        assert_eq!(eval("42").unwrap(), Value::Int(42));
    }

    #[test]
    fn len_is_rusts_and_length_points_to_it() {
        assert_eq!(eval("users.len()").unwrap(), Value::Int(2));
        assert_eq!(eval("user.len()").unwrap(), Value::Int(4));
        // `str::len` counts bytes, as in Rust.
        let Value::Str(title) = eval("title").unwrap() else {
            panic!("title is a str")
        };
        assert_eq!(
            eval("title.len()").unwrap(),
            Value::Int(i64::try_from(title.len()).unwrap())
        );
        assert!(
            eval("users.length")
                .unwrap_err()
                .help
                .unwrap()
                .contains("users.len()")
        );
    }

    #[test]
    fn missing_data_is_an_error_that_names_the_expression() {
        assert_eq!(message("nobody"), "undefined variable `nobody`");
        assert_eq!(message("user.email"), "`user` has no key `email`");
        assert_eq!(message("users[0].email"), "`users[0]` has no key `email`");
        assert_eq!(
            message("user.nickname.first"),
            "can't read `first` because `user.nickname` is null"
        );
        assert_eq!(
            message("users[2]"),
            "index 2 is out of range for `users`, which has 2 items"
        );
        assert_eq!(
            message("users[-3]"),
            "index -3 is out of range for `users`, which has 2 items"
        );
        assert_eq!(message("user['email']"), "`user` has no key `email`");
    }

    #[test]
    fn type_errors_are_reported() {
        assert_eq!(
            message("count.name"),
            "can't read `name` of `count`, which is an int"
        );
        assert_eq!(
            message("users.name"),
            "can't read `name` of `users`, which is a list"
        );
        assert_eq!(message("count[0]"), "can't index `count`, which is an int");
        assert_eq!(
            message("users['a']"),
            "lists are indexed by integers, but `\"a\"` is a string"
        );
        assert_eq!(
            message("user[0]"),
            "maps are indexed by strings, but `0` is an int"
        );
        assert_eq!(
            message("user.nickname[0]"),
            "can't index `user.nickname` because it is null"
        );
        assert_eq!(message("-title"), "can't negate `title`, which is a string");
    }

    #[test]
    fn coalesce_and_optional_access_turn_missing_data_into_defaults() {
        assert_eq!(eval("nobody ?? 'Guest'").unwrap(), Value::from("Guest"));
        assert_eq!(eval("user.email ?? 'none'").unwrap(), Value::from("none"));
        assert_eq!(
            eval("user.nickname ?? user.name").unwrap(),
            Value::from("Ada")
        );
        assert_eq!(eval("user.nickname.first.x ?? 1").unwrap(), Value::Int(1));
        assert_eq!(eval("users[9].name ?? 'n/a'").unwrap(), Value::from("n/a"));
        assert_eq!(eval("nobody.a[nobody] ?? 2").unwrap(), Value::Int(2));
        assert_eq!(eval("user.name ?? 'x'").unwrap(), Value::from("Ada"));
        assert_eq!(
            eval("empty ?? 'x'").unwrap(),
            Value::from(""),
            "only null is replaced"
        );
        assert_eq!(eval("user?.email").unwrap(), Value::Null);
        assert_eq!(eval("user.nickname?.first").unwrap(), Value::Null);
        // `?.` doesn't excuse an undefined variable, and `??` doesn't hide type errors.
        assert_eq!(message("nobody?.name"), "undefined variable `nobody`");
        assert_eq!(
            message("count.name ?? 1"),
            "can't read `name` of `count`, which is an int"
        );
        // The right side of `??` is strict again.
        assert_eq!(message("nobody ?? other"), "undefined variable `other`");
    }

    #[test]
    fn truthiness_follows_php() {
        assert!(yes("!!user"));
        assert!(!yes("!!zero"), "the string \"0\" is falsy, as in PHP");
        assert!(!yes("!!empty"));
        assert!(!yes("!!user.nickname"));
        assert!(!yes("!!0"));
        assert!(!yes("!![]"));
        assert!(!yes("!!{}"));
        assert!(yes("!![0]"));
    }

    #[test]
    fn logic_short_circuits_and_returns_booleans() {
        assert!(yes("user.active && user.role == 'admin'"));
        assert!(!yes("false && nobody"), "the right side isn't evaluated");
        assert!(yes("true || nobody"));
        assert_eq!(eval("count && 'x'").unwrap(), Value::Bool(true));
        assert_eq!(message("true && nobody"), "undefined variable `nobody`");
    }

    #[test]
    fn equality_is_strict_but_numeric() {
        assert!(yes("count == 3"));
        assert!(yes("count == 3.0"));
        assert!(!yes("zero == 0"), "no coercion between strings and numbers");
        assert!(yes("user.nickname == null"));
        assert!(yes("[1, 'a'] == [1, 'a']"));
        assert!(yes("{ a: 1, b: 2 } == { b: 2, a: 1 }"));
        assert!(yes("user.role != 'guest'"));
    }

    #[test]
    fn ordering_needs_two_numbers_or_two_strings() {
        assert!(yes("count > 2"));
        assert!(yes("ratio < count"));
        assert!(yes("count >= 3.0"));
        assert!(yes("'apple' < 'banana'"));
        assert!(yes("'Z' < 'a'"), "strings order by Unicode scalar value");
        assert_eq!(
            message("count < '5'"),
            "can't compare `count` (int) with `\"5\"` (string) using `<`"
        );
        assert_eq!(
            message("user.nickname > 1"),
            "can't compare `user.nickname` (null) with `1` (int) using `>`"
        );
    }

    #[test]
    fn helpers_are_called_and_unknown_ones_are_errors() {
        assert_eq!(eval("upper(user.name)").unwrap(), Value::from("ADA"));
        assert_eq!(
            message("upper(1)"),
            "`upper(…)` failed: expected one string"
        );
        let error = eval("shout(user.name)").unwrap_err();
        assert_eq!(error.message, "unknown helper `shout`");
        assert_eq!(
            error.help.as_deref(),
            Some("the registered helpers are upper")
        );
    }

    #[test]
    fn plain_values_have_only_rust_std_methods() {
        let error = eval("user.name.toUpperCase()").unwrap_err();
        assert_eq!(
            error.message,
            "`user.name` is a str, which has no method `toUpperCase`"
        );
        assert!(error.help.as_deref().unwrap().contains("to_uppercase"));
    }

    #[test]
    fn literals_build_lists_and_maps() {
        let Value::Map(map) = eval("{ a: user.name, 'b c': [1, -2] }").unwrap() else {
            panic!()
        };
        assert_eq!(map["a"], Value::from("Ada"));
        assert_eq!(map["b c"], Value::from(vec![Value::Int(1), Value::Int(-2)]));
    }

    #[test]
    fn errors_point_at_the_failing_expression() {
        let source = "users[0].email";
        assert_eq!(eval(source).unwrap_err().span, Span::new(0, source.len()));
        assert_eq!(eval("  nobody ").unwrap_err().span, Span::new(2, 8));
    }

    #[test]
    fn lenient_evaluation_is_available_for_isset_and_empty() {
        let scope = scope();
        let source = "user.email.domain";
        let expr = parse_expression(source, Span::new(0, source.len())).unwrap();
        let env = Env {
            scope: &scope,
            functions: &NoFunctions,
        };
        assert_eq!(evaluate_lenient(&expr, env).unwrap(), Value::Null);
        assert!(evaluate(&expr, env).is_err());
    }
}
