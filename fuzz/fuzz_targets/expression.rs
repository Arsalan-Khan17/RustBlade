//! The expression parser must reject bad input with an error, never panic or overflow.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rustblade_core::Span;

fuzz_target!(|source: &str| {
    let _ = rustblade_core::expression::parse_expression(source, Span::new(0, source.len()));
    let _ = rustblade_core::expression::parse_foreach(source, Span::new(0, source.len()));
});
