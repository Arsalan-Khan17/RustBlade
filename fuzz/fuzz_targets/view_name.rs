//! A view name that parses never resolves outside its root.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rustblade::ViewName;

fuzz_target!(|name: &str| {
    if let Ok(view) = ViewName::parse(name) {
        let path = view.relative_path();
        assert!(!path.starts_with('/'), "{name:?} -> {path:?}");
        let backslash = char::from(92u8);
        let nul = char::from(0u8);
        assert!(
            !path.contains(|c: char| c == backslash || c == ':' || c == nul),
            "{name:?} -> {path:?}"
        );
        assert!(
            path.split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.')),
            "{name:?} -> {path:?}"
        );
    }
});
