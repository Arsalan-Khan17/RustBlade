//! Rust standard-library methods on template values (decision D-10).
//!
//! `name.to_uppercase()` in a template is `str::to_uppercase`, `items.len()` is `Vec::len`,
//! and so on: each method below calls the std method it is named after, so templates behave as
//! the same code would in Rust. Only pure methods on RustBlade's own value types are offered;
//! application data still has no methods of its own (D-6).
//!
//! Where Rust would not compile, the template fails with a located error instead: calling
//! `round()` on an integer, or `contains` on a list with an argument of another type.

use crate::value::Value;

/// The methods each value type has, for error messages.
pub(crate) fn names(value: &Value) -> &'static [&'static str] {
    match value {
        value if value.as_text().is_some() => &[
            "contains",
            "ends_with",
            "is_empty",
            "len",
            "replace",
            "starts_with",
            "to_ascii_lowercase",
            "to_ascii_uppercase",
            "to_lowercase",
            "to_string",
            "to_uppercase",
            "trim",
            "trim_end",
            "trim_start",
        ],
        Value::Int(_) => &["abs", "max", "min", "pow", "signum", "to_string"],
        Value::Float(_) => &[
            "abs",
            "ceil",
            "floor",
            "fract",
            "max",
            "min",
            "round",
            "signum",
            "to_string",
            "trunc",
        ],
        Value::List(_) => &[
            "contains", "first", "get", "is_empty", "join", "last", "len",
        ],
        Value::Map(_) => &["contains_key", "get", "is_empty", "len"],
        _ => &[],
    }
}

/// The Rust type a value stands for, as error messages name it.
pub(crate) fn rust_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "i64",
        Value::Float(_) => "f64",
        Value::Str(_) => "str",
        Value::Html(html) if html.is_escaped_text() => "str",
        Value::List(_) => "Vec",
        Value::Map(_) => "map",
        Value::Html(_) => "trusted HTML",
        Value::Attributes(_) => "attribute bag",
        Value::Slot(_) => "slot",
    }
}

fn arity(name: &str, args: &[Value], expected: usize) -> Result<(), String> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "`{name}` takes {expected} argument{}, not {}",
            if expected == 1 { "" } else { "s" },
            args.len()
        ))
    }
}

fn str_arg<'a>(name: &str, args: &'a [Value], index: usize) -> Result<&'a str, String> {
    match args.get(index) {
        Some(value) if value.as_text().is_some() => Ok(value.as_text().unwrap_or_default()),
        Some(other) => Err(format!("`{name}` expects a str, not {}", rust_type(other))),
        None => Err(format!("`{name}` needs an argument")),
    }
}

fn int_arg(name: &str, args: &[Value], index: usize) -> Result<i64, String> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        Some(other) => Err(format!("`{name}` expects an i64, not {}", rust_type(other))),
        None => Err(format!("`{name}` needs an argument")),
    }
}

fn float_arg(name: &str, args: &[Value], index: usize) -> Result<f64, String> {
    match args.get(index) {
        Some(Value::Float(value)) => Ok(*value),
        Some(other) => Err(format!("`{name}` expects an f64, not {}", rust_type(other))),
        None => Err(format!("`{name}` needs an argument")),
    }
}

/// `Option<&Value>` as a template value: `None` is null.
fn option(value: Option<&Value>) -> Value {
    value.cloned().unwrap_or(Value::Null)
}

/// Calls the std method `name` on `receiver`. `None` means the type has no such method.
pub(crate) fn call(receiver: &Value, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    // A quoted component attribute is a string in Blade (`Html::escaped_text`).
    if let Some(text) = receiver.as_text() {
        return str_method(text, name, args);
    }
    match receiver {
        Value::Int(value) => int_method(*value, name, args),
        Value::Float(value) => float_method(*value, name, args),
        Value::List(items) => list_method(items, name, args),
        Value::Map(map) => map_method(map, name, args),
        _ => None,
    }
}

fn len(n: usize) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

fn str_method(text: &str, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let result = (|| -> Result<Value, String> {
        Ok(match name {
            "len" => {
                arity(name, args, 0)?;
                len(text.len())
            }
            "is_empty" => {
                arity(name, args, 0)?;
                Value::Bool(text.is_empty())
            }
            "to_uppercase" => {
                arity(name, args, 0)?;
                Value::from(text.to_uppercase())
            }
            "to_lowercase" => {
                arity(name, args, 0)?;
                Value::from(text.to_lowercase())
            }
            "to_ascii_uppercase" => {
                arity(name, args, 0)?;
                Value::from(text.to_ascii_uppercase())
            }
            "to_ascii_lowercase" => {
                arity(name, args, 0)?;
                Value::from(text.to_ascii_lowercase())
            }
            "trim" => {
                arity(name, args, 0)?;
                Value::from(text.trim())
            }
            "trim_start" => {
                arity(name, args, 0)?;
                Value::from(text.trim_start())
            }
            "trim_end" => {
                arity(name, args, 0)?;
                Value::from(text.trim_end())
            }
            "to_string" => {
                arity(name, args, 0)?;
                Value::from(text)
            }
            "starts_with" => {
                arity(name, args, 1)?;
                Value::Bool(text.starts_with(str_arg(name, args, 0)?))
            }
            "ends_with" => {
                arity(name, args, 1)?;
                Value::Bool(text.ends_with(str_arg(name, args, 0)?))
            }
            "contains" => {
                arity(name, args, 1)?;
                Value::Bool(text.contains(str_arg(name, args, 0)?))
            }
            "replace" => {
                arity(name, args, 2)?;
                Value::from(text.replace(str_arg(name, args, 0)?, str_arg(name, args, 1)?))
            }
            _ => return Err(String::new()),
        })
    })();
    match result {
        Err(message) if message.is_empty() => None,
        other => Some(other),
    }
}

fn int_method(value: i64, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let result = (|| -> Result<Value, String> {
        Ok(match name {
            // Rust panics on overflow in debug builds and wraps in release; a template fails.
            "abs" => {
                arity(name, args, 0)?;
                Value::Int(
                    value
                        .checked_abs()
                        .ok_or_else(|| format!("`{value}.abs()` overflows i64"))?,
                )
            }
            "signum" => {
                arity(name, args, 0)?;
                Value::Int(value.signum())
            }
            "pow" => {
                arity(name, args, 1)?;
                let exponent = u32::try_from(int_arg(name, args, 0)?)
                    .map_err(|_| "`pow` expects a u32 exponent".to_owned())?;
                Value::Int(
                    value
                        .checked_pow(exponent)
                        .ok_or_else(|| format!("`{value}.pow({exponent})` overflows i64"))?,
                )
            }
            "min" => {
                arity(name, args, 1)?;
                Value::Int(value.min(int_arg(name, args, 0)?))
            }
            "max" => {
                arity(name, args, 1)?;
                Value::Int(value.max(int_arg(name, args, 0)?))
            }
            "to_string" => {
                arity(name, args, 0)?;
                Value::from(value.to_string())
            }
            _ => return Err(String::new()),
        })
    })();
    match result {
        Err(message) if message.is_empty() => None,
        other => Some(other),
    }
}

fn float_method(value: f64, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let result = (|| -> Result<Value, String> {
        let unary = |f: fn(f64) -> f64| -> Result<Value, String> {
            arity(name, args, 0)?;
            Ok(Value::Float(f(value)))
        };
        Ok(match name {
            "abs" => unary(f64::abs)?,
            "round" => unary(f64::round)?,
            "floor" => unary(f64::floor)?,
            "ceil" => unary(f64::ceil)?,
            "trunc" => unary(f64::trunc)?,
            "fract" => unary(f64::fract)?,
            "signum" => unary(f64::signum)?,
            "min" => {
                arity(name, args, 1)?;
                Value::Float(value.min(float_arg(name, args, 0)?))
            }
            "max" => {
                arity(name, args, 1)?;
                Value::Float(value.max(float_arg(name, args, 0)?))
            }
            "to_string" => {
                arity(name, args, 0)?;
                Value::from(value.to_string())
            }
            _ => return Err(String::new()),
        })
    })();
    match result {
        Err(message) if message.is_empty() => None,
        other => Some(other),
    }
}

fn list_method(items: &[Value], name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let result = (|| -> Result<Value, String> {
        Ok(match name {
            "len" => {
                arity(name, args, 0)?;
                len(items.len())
            }
            "is_empty" => {
                arity(name, args, 0)?;
                Value::Bool(items.is_empty())
            }
            "first" => {
                arity(name, args, 0)?;
                option(items.first())
            }
            "last" => {
                arity(name, args, 0)?;
                option(items.last())
            }
            "get" => {
                arity(name, args, 1)?;
                let index = int_arg(name, args, 0)?;
                option(
                    usize::try_from(index)
                        .ok()
                        .and_then(|index| items.get(index)),
                )
            }
            // `PartialEq`: an i64 never equals an f64, as in Rust.
            "contains" => {
                arity(name, args, 1)?;
                Value::Bool(items.contains(&args[0]))
            }
            // `[String]::join`: every item must be a string.
            "join" => {
                arity(name, args, 1)?;
                let separator = str_arg(name, args, 0)?;
                let mut parts = Vec::with_capacity(items.len());
                for item in items {
                    match item.as_text() {
                        Some(text) => parts.push(text),
                        None => {
                            return Err(format!(
                                "`join` needs a list of str, but it holds {}",
                                rust_type(item)
                            ));
                        }
                    }
                }
                Value::from(parts.join(separator))
            }
            _ => return Err(String::new()),
        })
    })();
    match result {
        Err(message) if message.is_empty() => None,
        other => Some(other),
    }
}

fn map_method(
    map: &crate::value::Map,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let result = (|| -> Result<Value, String> {
        Ok(match name {
            "len" => {
                arity(name, args, 0)?;
                len(map.len())
            }
            "is_empty" => {
                arity(name, args, 0)?;
                Value::Bool(map.is_empty())
            }
            "contains_key" => {
                arity(name, args, 1)?;
                Value::Bool(map.contains_key(str_arg(name, args, 0)?))
            }
            "get" => {
                arity(name, args, 1)?;
                option(map.get(str_arg(name, args, 0)?))
            }
            _ => return Err(String::new()),
        })
    })();
    match result {
        Err(message) if message.is_empty() => None,
        other => Some(other),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn s(text: &str) -> Value {
        Value::from(text)
    }

    fn ok(receiver: &Value, name: &str, args: &[Value]) -> Value {
        call(receiver, name, args)
            .expect("a method")
            .expect("succeeds")
    }

    #[test]
    fn string_methods_are_std() {
        // Each expected value is computed by the std method itself.
        let text = "  Straße Ünïcode ß  ";
        assert_eq!(ok(&s(text), "len", &[]), len(text.len()));
        assert_eq!(ok(&s(text), "to_uppercase", &[]), s(&text.to_uppercase()));
        assert_eq!(
            ok(&s(text), "to_ascii_uppercase", &[]),
            s(&text.to_ascii_uppercase())
        );
        assert_eq!(ok(&s(text), "to_lowercase", &[]), s(&text.to_lowercase()));
        assert_eq!(ok(&s(text), "trim", &[]), s(text.trim()));
        assert_eq!(ok(&s(text), "trim_start", &[]), s(text.trim_start()));
        assert_eq!(ok(&s(text), "trim_end", &[]), s(text.trim_end()));
        assert_eq!(
            ok(&s("a-b-c"), "replace", &[s("-"), s("+")]),
            s(&"a-b-c".replace('-', "+"))
        );
        assert_eq!(
            ok(&s("abc"), "replace", &[s(""), s("|")]),
            s(&"abc".replace("", "|"))
        );
        assert_eq!(ok(&s("abc"), "contains", &[s("")]), Value::Bool(true));
        assert_eq!(ok(&s("abc"), "starts_with", &[s("ab")]), Value::Bool(true));
        assert_eq!(ok(&s("abc"), "ends_with", &[s("bc")]), Value::Bool(true));
    }

    #[test]
    fn number_methods_are_std() {
        for value in [2.5, -2.5, 0.5, 1.4999999999999998, -0.0, 3.7] {
            let x = Value::Float(value);
            assert_eq!(ok(&x, "round", &[]), Value::Float(value.round()));
            assert_eq!(ok(&x, "floor", &[]), Value::Float(value.floor()));
            assert_eq!(ok(&x, "ceil", &[]), Value::Float(value.ceil()));
            assert_eq!(ok(&x, "trunc", &[]), Value::Float(value.trunc()));
            assert_eq!(ok(&x, "to_string", &[]), s(&value.to_string()));
        }
        assert_eq!(ok(&Value::Int(-7), "abs", &[]), Value::Int(7));
        assert_eq!(
            ok(&Value::Int(2), "pow", &[Value::Int(10)]),
            Value::Int(1024)
        );
        assert!(call(&Value::Int(i64::MIN), "abs", &[]).unwrap().is_err());
        assert!(
            call(&Value::Int(10), "pow", &[Value::Int(40)])
                .unwrap()
                .is_err()
        );
        // An integer has no `round`, as in Rust.
        assert!(call(&Value::Int(3), "round", &[]).is_none());
        // No implicit conversion between i64 and f64.
        assert!(
            call(&Value::Int(3), "min", &[Value::Float(1.0)])
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn list_and_map_methods_are_std() {
        let list = Value::from(vec![s("a"), s("b")]);
        assert_eq!(ok(&list, "len", &[]), Value::Int(2));
        assert_eq!(ok(&list, "first", &[]), s("a"));
        assert_eq!(ok(&list, "get", &[Value::Int(5)]), Value::Null);
        assert_eq!(ok(&list, "join", &[s(", ")]), s("a, b"));
        assert_eq!(ok(&list, "contains", &[s("b")]), Value::Bool(true));
        let numbers = Value::from(vec![Value::Int(1)]);
        assert_eq!(
            ok(&numbers, "contains", &[Value::Float(1.0)]),
            Value::Bool(false)
        );
        assert!(call(&numbers, "join", &[s(",")]).unwrap().is_err());

        let mut map = crate::value::Map::new();
        map.insert(Arc::from("k"), Value::Int(1));
        let map = Value::from(map);
        assert_eq!(ok(&map, "contains_key", &[s("k")]), Value::Bool(true));
        assert_eq!(ok(&map, "get", &[s("x")]), Value::Null);
        assert_eq!(ok(&map, "len", &[]), Value::Int(1));
    }
}
