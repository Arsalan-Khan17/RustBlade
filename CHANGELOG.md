# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [Semantic Versioning](https://semver.org/); 0.x releases may change the public API.

## [Unreleased]

### Added

- Milestone 1, the minimal rendering engine:
  - `rustblade-core`: template lexer (text, `{{ }}`, `{!! !!}`, `{{-- --}}`); expression parser (variables, `.`, `[ ]`, literals, parentheses); evaluator with strict missing-value errors; `Value`, `Html`, HTML escaping, spans and diagnostics.
  - `rustblade`: the `RustBlade` engine and `Builder`, `render` and `render_source`; `Context` and `context!`; serde ingestion (`to_value`), which keeps `Html` trusted and reads serde_json `arbitrary_precision` numbers; `ViewName` validation matching Laravel Rust's finder; `FileSystemLoader` (multiple roots, namespaces with `vendor/` overrides, root containment, size limit) and `MemoryLoader`; located errors with source excerpts.
- Milestone 0 research, architecture, syntax, compatibility and security documents.
