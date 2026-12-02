//! Property tests: the engine never panics on arbitrary input, and escaped data never
//! produces markup.

use proptest::prelude::*;
use rustblade::{RustBlade, context};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn arbitrary_templates_never_panic(source in "\\PC*") {
        let _ = RustBlade::builder().build().render_source(&source, &context! { a => 1 });
    }

    #[test]
    fn templates_made_of_delimiters_never_panic(
        source in proptest::collection::vec(
            prop_oneof![
                Just("{{"), Just("}}"), Just("{!!"), Just("!!}"), Just("{{--"), Just("--}}"),
                Just("'"), Just("\""), Just("\\"), Just("a"), Just("."), Just("["), Just("]"),
                Just("("), Just(")"), Just(" "), Just("é"), Just("\n"), Just("0"),
            ],
            0..40,
        ).prop_map(|parts| parts.concat())
    ) {
        let _ = RustBlade::builder().build().render_source(&source, &context! { a => 1 });
    }

    #[test]
    fn escaped_data_never_contains_markup_characters(text in "\\PC*") {
        let html = RustBlade::builder()
            .build()
            .render_source("{{ text }}", &context! { text })
            .unwrap();
        prop_assert!(!html.contains(['<', '>', '"', '\'']));
    }
}
