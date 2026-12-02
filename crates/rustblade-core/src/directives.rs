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
    // Later milestones: includes, layouts, stacks, components, framework helpers.
    spec("include", O, false, Later),
    spec("includeIf", O, false, Later),
    spec("includeWhen", O, false, Later),
    spec("includeUnless", O, false, Later),
    spec("includeFirst", O, false, Later),
    spec("each", O, false, Later),
    spec("extends", O, true, Later),
    spec("section", O, true, Later),
    spec("endsection", N, true, Later),
    spec("yield", O, false, Later),
    spec("show", N, true, Later),
    spec("parent", N, false, Later),
    spec("hasSection", O, true, Later),
    spec("sectionMissing", O, true, Later),
    spec("stop", N, true, Later),
    spec("append", N, true, Later),
    spec("overwrite", N, true, Later),
    spec("push", O, true, Later),
    spec("endpush", N, true, Later),
    spec("prepend", O, true, Later),
    spec("endprepend", N, true, Later),
    spec("pushOnce", O, true, Later),
    spec("endPushOnce", N, true, Later),
    spec("prependOnce", O, true, Later),
    spec("endPrependOnce", N, true, Later),
    spec("pushIf", O, true, Later),
    spec("endPushIf", N, true, Later),
    spec("stack", O, false, Later),
    spec("once", N, true, Later),
    spec("endonce", N, true, Later),
    spec("props", O, true, Later),
    spec("aware", O, true, Later),
    spec("fragment", O, true, Later),
    spec("endfragment", N, true, Later),
    spec("csrf", N, false, Later),
    spec("error", O, true, Later),
    spec("enderror", N, true, Later),
    spec("session", O, true, Later),
    spec("endsession", N, true, Later),
    spec("vite", O, false, Later),
    spec("env", O, true, Later),
    spec("endenv", N, true, Later),
    spec("production", N, true, Later),
    spec("endproduction", N, true, Later),
    spec("auth", O, true, Later),
    spec("endauth", N, true, Later),
    spec("guest", O, true, Later),
    spec("endguest", N, true, Later),
    spec("can", O, true, Later),
    spec("endcan", N, true, Later),
    spec("cannot", O, true, Later),
    spec("endcannot", N, true, Later),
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
