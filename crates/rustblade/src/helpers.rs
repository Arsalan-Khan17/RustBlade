//! Helper functions that templates call, such as `upper(name)`.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use rustblade_core::Value;
use rustblade_core::evaluator::Functions;
use rustblade_core::json::to_json;

/// A helper: takes the call's arguments, returns a value or an error message.
///
/// ```
/// use std::sync::Arc;
/// use rustblade::{HelperFn, RustBlade, Value};
///
/// let upper: Arc<HelperFn> = Arc::new(|args: &[Value]| match args {
///     [Value::Str(text)] => Ok(Value::from(text.to_uppercase())),
///     _ => Err("upper(text) takes a string".to_owned()),
/// });
/// let helper = Arc::clone(&upper);
/// let engine = RustBlade::builder()
///     .helper("shout", move |args: &[Value]| helper(args))
///     .build();
/// ```
pub type HelperFn = dyn Fn(&[Value]) -> Result<Value, String> + Send + Sync;

/// A custom condition (`Builder::if_directive`): takes the directive's arguments.
pub(crate) type ConditionFn = dyn Fn(&[Value]) -> Result<bool, String> + Send + Sync;

/// The directives an application registers (decision R-6): their names for the parser, and
/// what each does.
#[derive(Clone, Default)]
pub(crate) struct Directives {
    pub(crate) names: rustblade_core::directives::CustomDirectives,
    /// `Builder::directive`: the function whose result `@name(…)` prints.
    pub(crate) output: HashMap<String, Arc<HelperFn>>,
    /// `Builder::assign_directive`: the variable `@name(value)` sets.
    pub(crate) assign: HashMap<String, Arc<str>>,
    /// `Builder::if_directive`: the test `@name(…)` … `@endname` makes.
    pub(crate) condition: HashMap<String, Arc<ConditionFn>>,
}

impl Directives {
    /// Forgets what `name` did before it is registered again, as one kind or another.
    pub(crate) fn forget(&mut self, name: &str) {
        self.output.remove(name);
        self.assign.remove(name);
        self.condition.remove(name);
    }
}

impl fmt::Debug for Directives {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Directives")
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}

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

impl Default for Helpers {
    /// The built-in helpers: `format` (Rust's `format!` at render time) and `json`. String,
    /// number and list operations are Rust std methods on the values themselves (D-10).
    fn default() -> Self {
        let mut helpers = Self(HashMap::new());
        helpers.insert("json", |args: &[Value]| {
            arity("json", args, 1)?;
            Ok(Value::from(to_json(&args[0], false)))
        });
        helpers.insert("format", crate::format::helper);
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
    /// For `@env` and `@production`.
    pub(crate) environment: &'a str,
    /// For custom conditions (`Builder::if_directive`).
    pub(crate) conditions: &'a HashMap<String, Arc<ConditionFn>>,
    /// The gate `@can`, `@auth` and the rest test: the one in the render's shared data, which
    /// only the application sets (`RenderRequest::gate`, or the Laravel Rust adapter's
    /// `share_gate`). A `__gate` in the template's data, or in an `@include` map, could come
    /// from user input, so it is never used.
    pub(crate) gate: Value,
}

/// The internal `@if` call a custom condition parses to: the condition's name, then the
/// directive's arguments.
fn condition(
    args: &[Value],
    conditions: &HashMap<String, Arc<ConditionFn>>,
) -> Result<Value, String> {
    let Some((Value::Str(name), args)) = args.split_first() else {
        return Err("a custom condition needs its name".to_owned());
    };
    let Some(condition) = conditions.get(&**name) else {
        return Err(format!("`@{name}` has no condition registered"));
    };
    condition(args)
        .map(Value::Bool)
        .map_err(|message| format!("`@{name}`: {message}"))
}

/// Laravel's `Str::is`: `*` matches any text, everything else matches itself.
pub(crate) fn str_is(pattern: &str, value: &str) -> bool {
    if pattern == "*" || pattern == value {
        return true;
    }
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = value.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        // No `*`, and not equal.
        return false;
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// `app()->environment(...$patterns)`: the patterns as arguments, or one list of them.
fn environment(args: &[Value], environment: &str) -> Result<Value, String> {
    let patterns: Vec<&Value> = match args {
        [Value::List(items), ..] => items.iter().collect(),
        _ => args.iter().collect(),
    };
    let mut matched = false;
    for pattern in patterns {
        let Value::Str(pattern) = pattern else {
            return Err(format!(
                "`@env` takes environment names, not {}",
                pattern.type_name()
            ));
        };
        matched |= str_is(pattern, environment);
    }
    Ok(Value::Bool(matched))
}

impl Functions for Layered<'_> {
    fn call(&self, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
        if name == "@env" {
            return Some(environment(args, self.environment));
        }
        if name == "@gate" {
            // The parser passes `__gate ?? null` second; replace it with the trusted gate.
            let mut args = args.to_vec();
            if let Some(gate) = args.get_mut(1) {
                *gate = self.gate.clone();
            }
            return Some(crate::gate::test(&args));
        }
        if name == "@if" {
            return Some(condition(args, self.conditions));
        }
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
