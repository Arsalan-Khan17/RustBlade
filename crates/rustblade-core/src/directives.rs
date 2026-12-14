//! The directives RustBlade knows.
//!
//! An `@word` is a directive only when `word` is listed here. Anything else, such as CSS
//! `@media` or Alpine's `@click`, is plain text. Directives that later releases add, and those
//! RustBlade will never support, are listed too, so that they fail with a clear error instead
//! of being printed as text.

/// Whether a directive takes `(arguments)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Args {
    /// Never: `@else`. Parentheses after it are text.
    None,
    /// Always: `@if(condition)`.
    Required,
    /// Sometimes: `@break` or `@break(condition)`.
    Optional,
}

/// Whether RustBlade supports a directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Supported.
    Yes,
    /// Planned for a later release.
    Later,
    /// Deliberately unsupported, such as `@php`.
    Never,
}

/// What RustBlade knows about a directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// The name, without `@`.
    pub name: &'static str,
    /// Whether it takes arguments.
    pub args: Args,
    /// Whether it only structures the template, producing no output of its own. A line that
    /// holds nothing but structural directives and whitespace is removed from the output
    /// (decision D-8).
    pub structural: bool,
    /// Whether it is supported.
    pub support: Support,
}

const fn spec(name: &'static str, args: Args, structural: bool, support: Support) -> Spec {
    Spec {
        name,
        args,
        structural,
        support,
    }
}

use Args::{None as N, Optional as O, Required as R};
use Support::{Later, Never, Yes};

/// Every directive RustBlade recognises.
pub const DIRECTIVES: &[Spec] = &[
    // Conditionals.
    spec("if", R, true, Yes),
    spec("elseif", R, true, Yes),
    spec("else", N, true, Yes),
    spec("endif", N, true, Yes),
    spec("unless", R, true, Yes),
    spec("endunless", N, true, Yes),
    spec("isset", R, true, Yes),
    spec("endisset", N, true, Yes),
    spec("empty", O, true, Yes),
    spec("endempty", N, true, Yes),
    spec("switch", R, true, Yes),
    spec("case", R, true, Yes),
    spec("default", N, true, Yes),
    spec("endswitch", N, true, Yes),
    // Loops.
    spec("foreach", R, true, Yes),
    spec("endforeach", N, true, Yes),
    spec("forelse", R, true, Yes),
    spec("endforelse", N, true, Yes),
    spec("break", O, true, Yes),
    spec("continue", O, true, Yes),
    // Attributes and data.
    spec("class", R, false, Yes),
    spec("style", R, false, Yes),
    spec("checked", R, false, Yes),
    spec("selected", R, false, Yes),
    spec("disabled", R, false, Yes),
    spec("readonly", R, false, Yes),
    spec("required", R, false, Yes),
    spec("json", R, false, Yes),
    spec("js", R, false, Yes),
    spec("method", R, false, Yes),
    // Raw text. The lexer handles these itself.
    spec("verbatim", N, false, Yes),
    spec("endverbatim", N, false, Yes),
    // Includes.
    spec("include", R, false, Yes),
    // Blade's directive form of components (0.4).
    spec("component", R, false, Yes),
    spec("endcomponent", N, false, Yes),
    spec("componentFirst", R, false, Yes),
    spec("endComponentFirst", N, false, Yes),
    spec("slot", R, true, Yes),
    spec("endslot", N, true, Yes),
    spec("includeIf", R, false, Yes),
    spec("includeWhen", R, false, Yes),
    spec("includeUnless", R, false, Yes),
    spec("includeFirst", R, false, Yes),
    // Layouts.
    spec("extends", R, true, Yes),
    spec("section", R, true, Yes),
    spec("endsection", N, true, Yes),
    spec("show", N, true, Yes),
    spec("yield", R, false, Yes),
    spec("parent", N, false, Yes),
    spec("hasSection", R, true, Yes),
    spec("sectionMissing", R, true, Yes),
    // Stacks.
    spec("push", R, true, Yes),
    spec("endpush", N, true, Yes),
    spec("prepend", R, true, Yes),
    spec("endprepend", N, true, Yes),
    spec("pushOnce", R, true, Yes),
    spec("endPushOnce", N, true, Yes),
    spec("prependOnce", R, true, Yes),
    spec("endPrependOnce", N, true, Yes),
    spec("pushIf", R, true, Yes),
    spec("endPushIf", N, true, Yes),
    spec("stack", R, false, Yes),
    spec("once", N, true, Yes),
    spec("endonce", N, true, Yes),
    // Later milestones: components, framework helpers.
    spec("each", R, false, Yes),
    spec("stop", N, true, Yes),
    spec("append", N, true, Yes),
    spec("overwrite", N, true, Yes),
    spec("props", R, true, Yes),
    spec("aware", R, true, Yes),
    spec("fragment", R, true, Yes),
    spec("endfragment", N, true, Yes),
    // Framework helpers: they call helpers the host registers (`csrf_field`, `vite`, `error`,
    // `session`); the Laravel Rust adapter registers them.
    spec("csrf", N, false, Yes),
    spec("error", R, true, Yes),
    spec("enderror", N, true, Yes),
    spec("session", R, true, Yes),
    spec("endsession", N, true, Yes),
    spec("vite", R, false, Yes),
    spec("env", R, true, Yes),
    spec("endenv", N, true, Yes),
    spec("production", N, true, Yes),
    spec("endproduction", N, true, Yes),
    spec("auth", O, true, Yes),
    spec("elseauth", O, true, Yes),
    spec("endauth", N, true, Yes),
    spec("guest", O, true, Yes),
    spec("elseguest", O, true, Yes),
    spec("endguest", N, true, Yes),
    spec("can", R, true, Yes),
    spec("elsecan", R, true, Yes),
    spec("endcan", N, true, Yes),
    spec("cannot", R, true, Yes),
    spec("elsecannot", R, true, Yes),
    spec("endcannot", N, true, Yes),
    spec("canany", R, true, Yes),
    spec("elsecanany", R, true, Yes),
    spec("endcanany", N, true, Yes),
    // 0.7: `@code` (RustBlade's `@php`), and `@for` with Rust's syntax, and `@while`.
    spec("code", O, true, Yes),
    spec("endcode", N, true, Yes),
    spec("for", R, true, Yes),
    spec("endfor", N, true, Yes),
    spec("while", R, true, Yes),
    spec("endwhile", N, true, Yes),
    spec("lang", O, false, Later),
    spec("choice", O, false, Later),
    // Never: RustBlade doesn't run PHP.
    spec("php", O, false, Never),
    spec("endphp", N, false, Never),
    spec("inject", O, false, Never),
    spec("use", O, false, Never),
];

/// Looks up a directive by name. Names are case-sensitive, as in Blade.
#[must_use]
pub fn lookup(name: &str) -> Option<&'static Spec> {
    DIRECTIVES.iter().find(|spec| spec.name == name)
}

/// What a directive the host registers does (decision R-6): the two ways applications use
/// Laravel's `Blade::directive`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CustomKind {
    /// `@name` or `@name(args)` prints what the host's function returns, as `{{ }}` prints a
    /// value: escaped, unless it is trusted HTML.
    Output,
    /// `@name(value)` sets a variable and prints nothing, as
    /// `Blade::directive('title', fn ($e) => "<?php \$title = $e ?>")` does. The rest of the
    /// template, its layout and the views it includes afterwards see the variable.
    Assign,
    /// `@name(args)` … `@endname` is an `@if` on what the host's function returns, as
    /// Laravel's `Blade::if('name', …)` makes it. Registering `name` also makes
    /// `@unlessname`, `@elsename` and `@endname` directives.
    Condition,
}

/// Which of the directives a [`CustomKind::Condition`] named `name` makes a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConditionForm {
    /// `@name(args)`: opens the block.
    If,
    /// `@unlessname(args)`: opens it with the test negated.
    Unless,
    /// `@elsename(args)`: another branch, as `@elseif`.
    Else,
    /// `@endname`: closes it.
    End,
}

/// The directives a host registers, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomDirectives {
    directives: std::collections::BTreeMap<String, CustomKind>,
}

impl CustomDirectives {
    /// No custom directives.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `@name`.
    ///
    /// # Errors
    ///
    /// When `name` isn't a name (a letter or `_`, then letters, digits and `_`, as Blade
    /// requires `\w+`), or is one of Blade's own directives, which RustBlade knows (`lookup`).
    pub fn insert(&mut self, name: &str, kind: CustomKind) -> Result<(), String> {
        let valid = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(format!("`{name}` isn't a valid directive name"));
        }
        if lookup(name).is_some() {
            return Err(format!(
                "`@{name}` is one of Blade's own directives and can't be registered"
            ));
        }
        if kind == CustomKind::Condition {
            for prefix in ["unless", "else", "end"] {
                let derived = format!("{prefix}{name}");
                if lookup(&derived).is_some() {
                    return Err(format!(
                        "a condition named `{name}` would make `@{derived}`, which is one of Blade's own directives"
                    ));
                }
            }
        }
        self.directives.insert(name.to_owned(), kind);
        Ok(())
    }

    /// For a token named `name`, the condition it belongs to and which of its directives it
    /// is. A directive registered under the exact name wins over a derived one.
    #[must_use]
    pub fn condition_form<'n>(&self, name: &'n str) -> Option<(&'n str, ConditionForm)> {
        if let Some(kind) = self.get(name) {
            return (kind == CustomKind::Condition).then_some((name, ConditionForm::If));
        }
        [
            ("unless", ConditionForm::Unless),
            ("else", ConditionForm::Else),
            ("end", ConditionForm::End),
        ]
        .into_iter()
        .find_map(|(prefix, form)| {
            let base = name.strip_prefix(prefix)?;
            (self.get(base) == Some(CustomKind::Condition)).then_some((base, form))
        })
    }

    /// Whether `@name` is a directive the host registered, or one a condition makes.
    #[must_use]
    pub fn recognises(&self, name: &str) -> bool {
        self.get(name).is_some() || self.condition_form(name).is_some()
    }

    /// What `@name` does, if it's registered.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<CustomKind> {
        self.directives.get(name).copied()
    }

    /// Whether none are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.directives.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        let mut names: Vec<&str> = DIRECTIVES.iter().map(|spec| spec.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }

    #[test]
    fn css_and_javascript_at_rules_are_not_directives() {
        for word in [
            "media",
            "font",
            "keyframes",
            "supports",
            "import",
            "layer",
            "container",
            "page",
            "charset",
            "click",
            "submit",
            "keyup",
            "IF",
            "If",
        ] {
            assert!(lookup(word).is_none(), "{word}");
        }
    }
}
