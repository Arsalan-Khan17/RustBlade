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
        helpers.insert("number_format", number_format);
        helpers.insert("round", round);
        helpers
    }
}

/// A number argument, as PHP's `int|float` parameters take it.
fn number(name: &str, value: &Value) -> Result<f64, String> {
    match value {
        #[allow(clippy::cast_precision_loss)]
        Value::Int(value) => Ok(*value as f64),
        Value::Float(value) => Ok(*value),
        other => Err(format!(
            "`{name}` expects a number, not {}",
            other.type_name()
        )),
    }
}

fn places(name: &str, value: Option<&Value>) -> Result<i32, String> {
    match value {
        None => Ok(0),
        Some(Value::Int(places)) => {
            Ok(i32::try_from(*places).unwrap_or(if *places < 0 { i32::MIN } else { i32::MAX }))
        }
        Some(other) => Err(format!(
            "`{name}`'s number of decimals must be an integer, not {}",
            other.type_name()
        )),
    }
}

/// PHP's `number_format(number, decimals = 0, decimal_separator = '.', thousands_separator =
/// ',')`, with PHP's rounding (halves away from zero).
fn number_format(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() || args.len() > 4 {
        return Err(format!(
            "`number_format` takes 1 to 4 arguments, not {}",
            args.len()
        ));
    }
    let separator = |index: usize, default: &'static str| match args.get(index) {
        None | Some(Value::Null) => Ok(default.to_owned()),
        Some(Value::Str(text)) => Ok(text.to_string()),
        Some(other) => Err(format!(
            "`number_format`'s separators are strings, not {}",
            other.type_name()
        )),
    };
    let decimals = places("number_format", args.get(1))?;
    let (point, thousands) = (separator(2, ".")?, separator(3, ",")?);
    // An integer keeps all its digits, as PHP formats one without converting it to a float.
    if let (Value::Int(value), true) = (&args[0], decimals >= 0) {
        let mut text = String::new();
        let digits = value.unsigned_abs().to_string();
        if *value < 0 {
            text.push('-');
        }
        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index) % 3 == 0 {
                text.push_str(&thousands);
            }
            text.push(digit);
        }
        if decimals > 0 {
            text.push_str(&point);
            text.extend(std::iter::repeat_n('0', decimals.unsigned_abs() as usize));
        }
        return Ok(Value::from(text));
    }
    let value = number("number_format", &args[0])?;
    Ok(Value::from(rustblade_core::number::number_format(
        value, decimals, &point, &thousands,
    )))
}

/// PHP's `round(number, precision = 0)`: halves away from zero, as PHP 8.4 and later round.
/// Like PHP's, the result is a float.
fn round(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() || args.len() > 2 {
        return Err(format!(
            "`round` takes 1 or 2 arguments, not {}",
            args.len()
        ));
    }
    let value = number("round", &args[0])?;
    let places = places("round", args.get(1))?;
    Ok(Value::Float(rustblade_core::number::php_round(
        value, places,
    )))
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
