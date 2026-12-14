//! Compiled RustBlade templates (decision R-8): `view!` and `#[derive(Template)]` turn a
//! `.blade.rs` template into Rust at build time, so `{{ }}` and directive arguments are **Rust**,
//! checked by the compiler.
//!
//! Use them through the `rustblade` crate (feature `derive`). The template is read with
//! RustBlade's own lexer, so its syntax and the whitespace rule (D-8) match runtime templates.
//! `docs/COMPILED.md` describes what each construct compiles to.

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

// The translation itself, in a module of its own that uses only `proc_macro2`, so the
// `compiled` fuzz target can include it (`fuzz/fuzz_targets/compiled.rs`).
mod expand;

use expand::{ViewArgs, expand_derive, expand_view};

/// Renders a template to a `String`, like Blade's `view('users.index', compact('users'))`:
///
/// ```ignore
/// let html = rustblade::view!("users.index", users = &users, title);
/// ```
///
/// - The first argument is a view name under `resources/views` (`users.index` is
///   `users/index.blade.rs`), or `source = "…"` for an inline template.
/// - `name = expr` and `name` (shorthand for `name = name`) are the template's variables; their
///   types are inferred.
/// - `root = "dir"` reads views from another directory of the crate; `fragment = "name"` renders
///   only that `@fragment`.
#[proc_macro]
pub fn view(input: TokenStream) -> TokenStream {
    let args = parse_macro_input!(input as ViewArgs);
    match expand_view(args) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Implements `rustblade::compiled::Template` for a struct whose fields are the template's
/// variables: `#[template(path = "users/index.blade.rs")]` (under `resources/views`, or
/// `root = "…"`), or `#[template(source = "…")]`.
#[proc_macro_derive(Template, attributes(template))]
pub fn derive_template(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand_derive(&input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
