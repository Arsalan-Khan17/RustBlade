//! The Blade reader and migrator must handle any input without panicking, and keep or convert
//! every construct: a migration with nothing to convert or mark leaves the text unchanged.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    let migration = rustblade_cli::migrate(source);
    if migration.converted == 0 && migration.issues.is_empty() {
        assert_eq!(migration.output, source);
    }
    let _ = rustblade_cli::check_source(&migration.output);
});
