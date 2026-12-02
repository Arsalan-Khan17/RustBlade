//! The lexer and parser must reject bad input with an error, never panic or overflow.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    let _ = rustblade_core::parser::parse(source);
});
