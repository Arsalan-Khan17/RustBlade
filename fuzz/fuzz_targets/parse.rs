//! The lexer and parser must reject bad input with an error, never panic or overflow, and so
//! must the recovering parser that `rustblade check` uses.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rustblade_core::directives::CustomDirectives;
use rustblade_core::parser::{parse, parse_recovering};

fuzz_target!(|source: &str| {
    let first = parse(source);
    let all = parse_recovering(source, &CustomDirectives::new());
    // Both accept the same templates, and the same tree.
    match (first, all) {
        (Ok(nodes), Ok(recovered)) => assert_eq!(nodes, recovered),
        (Err(_), Err(errors)) => assert!(!errors.is_empty()),
        (first, all) => panic!("parse: {first:?}, parse_recovering: {all:?}"),
    }
});
