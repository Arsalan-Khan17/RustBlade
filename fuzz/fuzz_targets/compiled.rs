//! The compiled-template translation (`view!`, `#[derive(Template)]`) must turn any template
//! into either an error or Rust that parses, never panic. It runs inside the compiler, so this
//! target includes the macro crate's translation module directly.
#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/rustblade-macros/src/expand.rs"]
#[allow(dead_code, unused_imports)]
mod expand;

/// The compiled test templates: layouts, includes and components for templates to use.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates/rustblade/tests/compiled");

fuzz_target!(|source: &str| {
    let root = std::path::PathBuf::from(ROOT);
    if let Ok(tokens) = expand::expand_source(source, &["user", "items", "title"], root) {
        // An accepted template becomes a Rust block expression.
        if let Err(error) = syn::parse2::<syn::Expr>(tokens.clone()) {
            panic!("the translation of {source:?} isn't Rust: {error}\n{tokens}");
        }
    }
});
