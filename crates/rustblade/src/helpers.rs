//! Helper functions that templates call, such as `upper(name)`.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use rustblade_core::Value;
use rustblade_core::evaluator::Functions;
use rustblade_core::json::to_json;

/// A helper: takes the call's arguments, returns a value or an error message.
pub type HelperFn = dyn Fn(&[Value]) -> Result<Value, String> + Send + Sync;

/// The helpers an engine offers templates.
#[derive(Clone)]
pub(crate) struct Helpers(HashMap<String, Arc<HelperFn>>);

impl fmt::Debug for Helpers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&String> = self.0.keys().collect();
        names.sort();
        f.debug_tuple("Helpers").field(&names).finish()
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

fn string<'v>(name: &str, value: &'v Value) -> Result<&'v str, String> {
    match value {
        Value::Str(text) => Ok(text),
        Value::Html(html) => Ok(html.as_str()),
        other => Err(format!(
            "`{name}` expects a string, not {}",
            other.type_name()
        )),
    }
}

impl Default for Helpers {
    /// The built-in helpers: `json`, `length`, `lower`, `number_format` and `upper`.
    fn default() -> Self {
        let mut helpers = Self(HashMap::new());
        helpers.insert("json", |args: &[Value]| {
            arity("json", args, 1)?;
            Ok(Value::from(to_json(&args[0], false)))
        });
        helpers.insert("length", |args: &[Value]| {
            arity("length", args, 1)?;
            let len = match &args[0] {
                Value::Str(text) => text.chars().count(),
                Value::List(items) => items.len(),
                Value::Map(map) => map.len(),
                other => {
                    return Err(format!(
                        "`length` expects a string, list or map, not {}",
                        other.type_name()
                    ));
                }
            };
            Ok(Value::Int(i64::try_from(len).unwrap_or(i64::MAX)))
        });
        helpers.insert("number_format", crate::number_format::helper);
        helpers.insert("lower", |args: &[Value]| {
            arity("lower", args, 1)?;
            Ok(Value::from(string("lower", &args[0])?.to_lowercase()))
        });
        helpers.insert("upper", |args: &[Value]| {
            arity("upper", args, 1)?;
            Ok(Value::from(string("upper", &args[0])?.to_uppercase()))
        });
        helpers
    }
}

impl Helpers {
    /// No helpers, not even the built-in ones: for per-render helpers layered over an engine's.
    pub(crate) fn empty() -> Self {
        Self(HashMap::new())
    }

    pub(crate) fn insert(
        &mut self,
        name: &str,
        helper: impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    ) {
        self.0.insert(name.to_owned(), Arc::new(helper));
    }
}

/// Per-render helpers over an engine's helpers: the render's win.
pub(crate) struct Layered<'a> {
    pub(crate) render: Helpers,
    pub(crate) engine: &'a Helpers,
}

impl Functions for Layered<'_> {
    fn call(&self, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
        self.render
            .call(name, args)
            .or_else(|| self.engine.call(name, args))
    }

    fn names(&self) -> Vec<String> {
        let mut names = self.render.names();
        names.extend(self.engine.names());
        names.sort();
        names.dedup();
        names
    }
}

impl Functions for Helpers {
    fn call(&self, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
        self.0.get(name).map(|helper| helper(args))
    }

    fn names(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}

/// Whether `name` is a valid helper name: an identifier that isn't `true`, `false` or `null`.
pub(crate) fn is_helper_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !matches!(name, "true" | "false" | "null")
}
