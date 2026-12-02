//! Evaluates [`Expr`]essions against a [`Scope`].
//!
//! Missing data is an error (decision D-3 in `docs/SYNTAX.md`): an undefined variable, a
//! missing map key, a list index out of range, and property access on null all fail with a
//! diagnostic that names the expression. Expressions cannot call code or change data.

use std::sync::Arc;

use crate::diagnostics::Diagnostic;
use crate::expression::{Expr, Literal};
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

/// Evaluates `expr`.
///
/// # Errors
///
/// Fails with a [render](crate::DiagnosticKind::Render) diagnostic when data is missing or has
/// the wrong type.
pub fn evaluate(expr: &Expr, scope: &dyn Scope) -> Result<Value, Diagnostic> {
    match expr {
        Expr::Literal { value, .. } => Ok(match value {
            Literal::Null => Value::Null,
            Literal::Bool(value) => Value::Bool(*value),
            Literal::Int(value) => Value::Int(*value),
            Literal::Float(value) => Value::Float(*value),
            Literal::Str(value) => Value::Str(Arc::from(value.as_str())),
        }),
        Expr::Var { name, span } => scope.lookup(name).cloned().ok_or_else(|| {
            Diagnostic::render(format!("undefined variable `{name}`"), *span).with_help(format!(
                "pass `{name}` in the template's context, or check its spelling"
            ))
        }),
        Expr::Get { object, key, span } => {
            let value = evaluate(object, scope)?;
            match &value {
                Value::Map(map) => match map.get(key.as_str()) {
                    Some(found) => Ok(found.clone()),
                    None if key == "length" => Ok(length(map.len())),
                    None => Err(Diagnostic::render(
                        format!("`{object}` has no key `{key}`"),
                        *span,
                    )),
                },
                Value::List(list) if key == "length" => Ok(length(list.len())),
                Value::Str(text) if key == "length" => Ok(length(text.chars().count())),
                Value::Null => Err(Diagnostic::render(
                    format!("can't read `{key}` because `{object}` is null"),
                    *span,
                )),
                Value::List(_) => Err(Diagnostic::render(
                    format!("can't read `{key}` of `{object}`, which is a list"),
                    *span,
                )
                .with_help(format!(
                    "index lists with brackets, such as `{object}[0].{key}`"
                ))),
                other => Err(Diagnostic::render(
                    format!(
                        "can't read `{key}` of `{object}`, which is {}",
                        article(other.type_name())
                    ),
                    *span,
                )),
            }
        }
        Expr::Index {
            object,
            index,
            span,
        } => {
            let value = evaluate(object, scope)?;
            let key = evaluate(index, scope)?;
            match (&value, &key) {
                (Value::Map(map), Value::Str(name)) => map.get(&**name).cloned().ok_or_else(|| {
                    Diagnostic::render(format!("`{object}` has no key `{name}`"), *span)
                }),
                (Value::List(list), Value::Int(position)) => {
                    let len = list.len();
                    let resolved = if *position < 0 {
                        usize::try_from(position.unsigned_abs())
                            .ok()
                            .and_then(|back| len.checked_sub(back))
                    } else {
                        usize::try_from(*position).ok().filter(|&at| at < len)
                    };
                    resolved.map(|at| list[at].clone()).ok_or_else(|| {
                        Diagnostic::render(
                            format!(
                                "index {position} is out of range for `{object}`, which has {len} item{}",
                                if len == 1 { "" } else { "s" }
                            ),
                            *span,
                        )
                    })
                }
                (Value::Null, _) => Err(Diagnostic::render(
                    format!("can't index `{object}` because it is null"),
                    *span,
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
                    *span,
                )),
            }
        }
    }
}

fn length(len: usize) -> Value {
    Value::Int(i64::try_from(len).unwrap_or(i64::MAX))
}

fn article(type_name: &str) -> String {
    match type_name {
        "null" => "null".to_owned(),
        "int" | "html" => format!("an {type_name}"),
        _ => format!("a {type_name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Span;
    use crate::expression::parse_expression;

    fn scope() -> Map {
        let mut user = Map::new();
        user.insert("name".into(), Value::from("Ada"));
        user.insert("nickname".into(), Value::Null);
        let users = Value::from(vec![Value::from(user.clone()), Value::from("second")]);
        let mut scope = Map::new();
        scope.insert("user".into(), Value::from(user));
        scope.insert("users".into(), users);
        scope.insert("count".into(), Value::from(3));
        scope.insert("title".into(), Value::from("héllo"));
        scope
    }

    fn eval(source: &str) -> Result<Value, Diagnostic> {
        evaluate(
            &parse_expression(source, Span::new(0, source.len())).unwrap(),
            &scope(),
        )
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
    fn length_is_a_pseudo_property() {
        assert_eq!(eval("users.length").unwrap(), Value::Int(2));
        assert_eq!(eval("user.length").unwrap(), Value::Int(2));
        assert_eq!(eval("title.length").unwrap(), Value::Int(5));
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
    }

    #[test]
    fn errors_point_at_the_failing_expression() {
        let source = "users[0].email";
        let error = eval(source).unwrap_err();
        assert_eq!(error.span, Span::new(0, source.len()));
        let error = eval("  nobody ").unwrap_err();
        assert_eq!(error.span, Span::new(2, 8));
    }
}
