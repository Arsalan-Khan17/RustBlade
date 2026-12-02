# RustBlade Progress Log

## Milestone 1 — Minimal rendering engine

**Date:** 2026-12-02
**Status:** Complete. All checks pass locally in a Linux container and in GitHub Actions [run 46938589952](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46938589952). All 7 jobs passed: fmt, clippy, docs, MSRV 1.85, and tests on Ubuntu, Windows and macOS.

### Implemented

- Cargo workspace (resolver 3, edition 2024, MSRV 1.85) with `rustblade-core` and `rustblade`. `rustblade-laravel` waits for M5, so the spec's "don't create every crate up front" rule holds.
- **`rustblade-core`**:
  - template lexer for text, `{{ }}`, `{!! !!}` and `{{-- --}}`; string- and bracket-aware, byte-offset based;
  - parser and AST (`Node::Text`, `Node::Echo`);
  - expression lexer and parser: variables, `.`, `[ ]`, string/int/float/bool/null literals, negative number literals, parentheses, 128-level nesting cap. M2 operators are recognised and reported as "not supported yet";
  - evaluator with strict missing-value errors (D-3) and the `length` pseudo-property;
  - `Value`, `Html` (trusted markup), `escape_html`;
  - `Span`, `Location`, `Diagnostic`, and an optional `serde` feature for `Serialize` impls.
- **`rustblade`**:
  - `RustBlade` engine and `Builder` (roots, namespaces, custom loader, `RawOutput`, `Escape`, output and template size limits);
  - `render(name, &ctx)` and `render_source(src, &ctx)`;
  - `Context` and `context!`;
  - `to_value` serde serializer, which keeps `Html` trusted and parses serde_json `arbitrary_precision` numbers (RESEARCH trap 1);
  - `ViewName`, with the same rules as Laravel Rust's `ViewFinder`;
  - `FileSystemLoader` (ordered roots, `vendor/<ns>` overrides, canonical-path root containment, 8 MiB file cap) and `MemoryLoader`;
  - `Error` with kind, template, path, line, column, help, and a source excerpt with a caret.
- CI workflow (`.github/workflows/ci.yml`): fmt, clippy `-D warnings`, build and test on Linux, Windows and macOS, docs `-D warnings`, MSRV 1.85.
- `CONTRIBUTING.md`, `CHANGELOG.md`.

### Acceptance (spec §19, M1)

| Required | Result | Test |
|---|---|---|
| Render `<h1>Hello, {{ user.name }}</h1>` | Pass | `rendering.rs::renders_the_milestone_one_template` |
| Correct variable output | Pass | `rendering.rs` (`prints_each_kind_of_value`, `renders_nested_views_with_indexes_and_comments`, …) |
| HTML escaping | Pass | `security.rs` (5 payloads × element, double-quoted and single-quoted attribute), `properties.rs` |
| Missing variables | Pass: located error with help | `rendering.rs::missing_variables_are_located_errors`, `missing_keys_are_located_errors` |
| Invalid syntax | Pass: 7 malformed cases with exact line and column | `rendering.rs::invalid_syntax_is_a_located_error` |
| Template loading | Pass | `loading.rs` (12 tests) |
| Extension recognition | Pass: `.blade.rs` only; `.blade.php` and `.html` never load | `loading.rs::blade_php_and_html_files_are_never_loaded` |

### Tests added

90 in total:

- `rustblade-core` unit tests: 29 (lexer 8, expression 7, evaluator 5, parser 4, diagnostics 3, html 2);
- `rustblade` unit tests: 6;
- integration tests: context 8, loading 12, properties 3 (512 cases each), rendering 21, security 8, the last including 2 Unix-only symlink tests;
- doc tests: 3.

### Commands executed

All commands ran in the `rust:1` (1.100.1) container, plus `rust:1.85` (1.85.1) for the MSRV job:

```bash
cargo fmt --all -- --check                                            # pass
cargo clippy --workspace --all-targets --all-features -- -D warnings  # pass
cargo test --workspace                                                # 90 passed, 0 failed
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps            # pass
cargo check -p rustblade-core -p rustblade --lib    # on 1.85.1, RUSTFLAGS=-D warnings: pass
```

### Bugs found and fixed (each with a regression test)

1. The lexer panicked on non-ASCII characters inside an echo (`{{ é }}`): it sliced the `str` at a byte offset inside a character. Found by the property tests. Fixed by comparing bytes. Regression test: `lexer::tests::multibyte_characters_inside_echoes_do_not_panic`.
2. A negative index (`users[-1]`, specified in SYNTAX §3.5) failed to parse, because unary minus is M2 grammar. A `-` directly before a number literal is now a negative literal. Tests: `expression::tests::parses_literals`, and the `users[-1]` fixture.

### Known limitations

- No caching: every `render` reads and parses the template again. That gives correct reload behaviour, at a parsing cost per render. The cache arrives in M3.
- No directives (`@if`, `@foreach`, …), so `@` text passes through unchanged. Echo escapes (`@{{`) also arrive in M2.
- No operators, `??`, `?.`, helpers, or list/map literals in expressions (M2).
- Windows is tested only in CI (passing). Smart App Control blocks locally built binaries on the development machine, so local runs use a Linux container.

### Remaining work

Milestone 2: lexer and parser for directives, the full expression grammar, conditionals, loops with `loop` metadata, `@class`/`@style`/`@checked`…, `@json`/`@js`, verbatim and escapes, and the whitespace rule (D-8).

### Deviations from the architecture

- Test sources live in `crates/rustblade/tests/`; the root `tests/fixtures/` holds the shared fixtures. A virtual workspace can't own test targets, so the spec's root `tests/{parser,rendering,…}` folders map to per-crate test files.
- `Serialize` for `Value` and `Html` lives in `rustblade-core` behind its `serde` feature, because of Rust's orphan rule.
- `rustblade::Error` boxes its contents, keeping `Result` small (clippy `result_large_err`).
- Development environment: Smart App Control on the Windows machine blocks `cargo`. Builds run in Docker (`rust:1`), as documented in CONTRIBUTING.md.

---

## Milestone 0 — Research and architecture

**Date:** 2026-12-02
**Status:** Complete. **Approved by the project owner on 2026-12-02** with the recommended decisions, except that D-6 (methods) and D-9 (prop naming) follow Blade exactly (SYNTAX §9).

### Delivered

- `docs/RESEARCH.md`: source-level review of Laravel Rust, Laravel Blade, rustlavel-view, zeno-rs and blade-parser.rs; licences; candidate dependencies.
- `docs/ARCHITECTURE.md`: crates, MSRV split, pipeline, value model, loader/cache, Laravel adapter design, ADRs, risks, milestone plan.
- `docs/SYNTAX.md`: proposed grammar and semantics, with decisions D-1 to D-9.
- `docs/COMPATIBILITY.md`: planned Blade compatibility matrix (no feature marked supported).
- `docs/SECURITY.md`: threat model, controls, planned tests.
- Repository basics: `README.md`, `LICENSE-MIT`, `LICENSE-APACHE` (canonical text from apache.org), `.gitignore`, `.gitattributes`.

### Acceptance criteria (spec §19, M0)

| Criterion | Result |
|---|---|
| Existing projects inspected | Done: source and tests read (RESEARCH §0 lists revisions) |
| Licences verified | Done: blade-parser.rs has **no licence** |
| Existing parsers evaluated | Done: none reusable; written from scratch (ADR A3) |
| Syntax documented | Done; D-1…D-9 approved |
| Architecture established | Done (draft) |
| Laravel Rust API verified | Done, by reading source of `laravel-rust` 0.1.4 / `rust-framework@a748eb4f` |
| `.blade.rs` resolution documented | Done. It works by code reading (`finder.rs:234`); end-to-end proof is the M5 gate (risk R1) |
| Risks identified | Done (ARCHITECTURE §7) |

### Commands executed

- `git clone --depth 1` of `laravel/rust`, `laravel/rust-framework`, `nextcore/zeno-rs`, `ryangjchandler/blade-parser.rs`, `advancedynamic/rustlavel`, and a sparse clone of `laravel/framework` (`src/Illuminate/View`).
- Downloaded crate tarballs `laravel-rust-0.1.4.crate` and `rustlavel-view-0.9.1.crate` from static.crates.io.
- crates.io API queries for versions, licences and MSRV of candidate dependencies, and for name availability: `rustblade`, `rustblade-core`, `rustblade-laravel`, `rustblade-axum` and `rustblade-cli` were all **unregistered** on 2026-12-02.

### Tests

None. Milestone 0 is documentation only. **No project was built and no tests were run.** Rust (`cargo`/`rustc`) is not installed on this machine; it must be installed (rustup, stable plus 1.85 and 1.99 toolchains) before Milestone 1.

### Known limitations of this research

- All behavioural findings come from reading source, not from execution. Several competitor bugs are marked "inferred" in RESEARCH.md.
- Competitor test counts come from `grep` for `#[test]`, not from running the tests.
- The `serde` MSRV lookup failed (network timeout); recheck in M1.

### Remaining work

- An owner-supplied security contact address for the root `SECURITY.md`.
- Then Milestone 1.

### Deviations from the specified architecture

- Planned: MSRV split (1.85 core / 1.99 adapter), which the spec does not mention. It is forced by `laravel-rust`'s MSRV.
- Planned: no `notify` dependency (mtime polling); the spec's technology table lists `notify`.
- Root `CONTRIBUTING.md`, `CHANGELOG.md` and `SECURITY.md` are deferred to M1 (CONTRIBUTING, CHANGELOG) and M8 (SECURITY contact).
