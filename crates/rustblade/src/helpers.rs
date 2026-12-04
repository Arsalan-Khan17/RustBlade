//! Helper functions that templates call, such as `upper(name)`.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use rustblade_core::Value;
use rustblade_core::evaluator::Functions;
use rustblade_core::json::to_json;

/// A helper: takes the call's arguments, returns a value or an error message.
pub type HelperFn = dyn Fn(&[Value]) -> Result<Value, String> + Send + Sync;

/// The directives an application registers (decision R-6): their names for the parser, and
/// what each does.
#[derive(Clone, Default)]
pub(crate) struct Directives {
    pub(crate) names: rustblade_core::directives::CustomDirectives,
    /// `Builder::directive`: the function whose result `@name(…)` prints.
    pub(crate) output: HashMap<String, Arc<HelperFn>>,
    /// `Builder::assign_directive`: the variable `@name(value)` sets.
    pub(crate) assign: HashMap<String, Arc<str>>,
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
