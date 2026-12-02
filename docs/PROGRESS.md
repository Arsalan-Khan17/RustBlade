# RustBlade Progress Log

## Milestone 2 — Lexer, parser and expressions

**Date:** 2026-12-03
**Status:** Complete, pending the GitHub Actions run after push. All checks pass locally: Rust in the `rust:1` container, and browsers in the `mcr.microsoft.com/playwright:v1.65.2-noble` container.

### Implemented

- **Lexer:**
  - directives with Blade's argument rules: optional whitespace before `(`; string- and bracket-aware argument scanning; no arguments for `@else` and its kind;
  - escapes `@@name`, `@{{ … }}` and `@{!! … !!}`, and `@verbatim … @endverbatim`;
  - the D-8 whitespace rule: lines holding only structural directives disappear;
  - a directive registry (`rustblade-core::directives`). Planned directives (`@include`, `@extends`, …) fail with "not supported yet", and `@php`, `@inject` and `@use` fail with "not supported: RustBlade templates don't run PHP". Unknown `@words` (CSS `@media`, Alpine `@click`) stay text.
- **Parser:** a real block tree for `@if/@elseif/@else`, `@unless`, `@isset`, `@empty(…)`, `@switch/@case/@default` (no fall-through, D-7), `@foreach`, `@forelse/@empty` and `@break`/`@continue` (with optional conditions; validated to be inside a loop or switch). Unclosed blocks point at their opener; mismatched closers name the block that is still open and its line.
- **Expressions:** the full SYNTAX §3 grammar, a precedence-climbing parser covering:
  - `??` (right-associative), `||`, `&&`, `==`/`!=` and ordering operators (non-associative), `!`, unary `-`;
  - `.`, `?.`, `[ ]`, helper calls, list and map literals;
  - clear errors for `+ * / % ~ ? = & |`.
- **Evaluator:**
  - strict missing-value errors (D-3), with lenient evaluation for `??`, `?.`, `@isset` and `@empty`;
  - truthiness (D-5), with `"0"` truthy;
  - structural equality without coercion;
  - ordering refuses mixed types with an error instead of returning `false`;
  - helpers in their own namespace; methods on application data are errors (D-6).
- **Renderer:**
  - loops over lists and maps (`key => value`), with Blade's full `loop` (`index`, `iteration`, `remaining`, `count`, `first`, `last`, `even`, `odd`, `depth`, `parent`); loop variables don't leak;
  - `@class`, `@style`, `@checked`, `@selected`, `@disabled`, `@readonly`, `@required`, `@json` (script-safe), `@js` (Laravel Rust's format) and `@method`;
  - a per-render loop-iteration budget (default 1,000,000).
- **Helpers:** `Builder::helper(name, f)`, plus the built-in `json`, `length`, `lower` and `upper`.
- **Browser security tests (new):** Playwright in Chromium, Firefox and WebKit (`tests/browser`), with a CI job.
- **Snapshot tests (new):** insta snapshots of the user-listing fixture (`tests/fixtures/listing`).

### Acceptance (spec §19, M2)

| Required | Result |
|---|---|
| Render a realistic user listing with nested conditions and loops | Pass. `snapshots.rs::user_listing` uses `@forelse`, nested `@foreach` with `@continue`, `@switch` with shared cases, `@unless`, `@isset`, `@empty`/`@else`, `@class`, `@checked`, `@disabled`, `loop.parent` and `@json`. The snapshot was reviewed line by line. |
| Malformed templates produce useful errors | Pass. `directives.rs::malformed_directives_are_located_errors` (10 cases with exact line and column), `mismatched_closers_say_what_is_open`, and the core parser tests. |

### Tests

- **Rust:** 169 in total, 0 failing.
  - `rustblade-core` unit tests: 75 (lexer 20, parser 16, evaluator 14, expression 12, json 6, diagnostics 3, directives 2, html 2);
  - `rustblade` unit tests: 6;
  - integration tests: directives 29, rendering 21, loading 12, context 8, security 8, properties 3, snapshots 2, browser_pages 1;
  - doc tests: 4.
- **Browsers:** 98 checks × 3 browsers = 294 passed, 0 failed (25 s). 12 payloads × 8 contexts, plus one page asserting the documented unquoted-attribute limitation, plus a manifest check.
- **Negative control** (run once, not committed): 3 unescaped pages × 3 browsers; all 9 were detected as executing. This shows the browser suite can fail.

### Commands executed

```bash
# rust:1 (1.100.1)
cargo fmt --all -- --check                                            # pass
cargo clippy --workspace --all-targets --all-features -- -D warnings  # pass
cargo test --workspace                                                # 169 passed
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps            # pass
RUSTBLADE_BROWSER_PAGES=/pages cargo test -p rustblade --test browser_pages
# rust:1.85 (1.85.1)
cargo check -p rustblade-core -p rustblade --lib                      # pass
# mcr.microsoft.com/playwright:v1.65.2-noble (Node 26.14.0)
npm install && npx playwright test                                    # 294 passed
```

### Bugs found and fixed (each with a regression test)

1. **Stack overflow on deep nesting.** The milestone's own limit tests overflowed: parsing 64 nested blocks plus 63 parentheses needs 1438 KiB in a debug build.
   - Fixed by moving binary expressions to precedence climbing (fewer frames per level), measuring the real stack cost by binary search (SECURITY.md §6), and setting both nesting limits to 32.
   - Tests on 1 MiB threads now prove the limits: `nesting_at_the_limit_parses_on_a_small_stack`, `deeply_nested_templates_render_on_a_small_stack` and `deep_nesting_is_an_error_not_a_stack_overflow`.
2. **Wrong claim about `@json`.** SYNTAX §5.5 said `@json` is safe in quoted attributes. It is not safe in **double-quoted** ones, because its own `"` ends the attribute. The docs are corrected; the browser suite tests `@json` only in single-quoted attributes and `@js` in a double-quoted event attribute.

### Deviations and limitations

- **Nesting limits:** 32 blocks and 32 expression levels, where M0 proposed 256 and 128 before measuring. Shrinking stack frames to raise them is listed for M8.
- **Glued directives:** a directive glued to a word (`yes@endif`) is text. This matches Blade's `\B@` rule; it is documented and tested.
- **`@continue` inside `@switch`** continues the enclosing loop, whereas PHP's `continue` in a `switch` acts like `break`. This is documented.
- **Development hazard:** the session's editing tools turned `\uXXXX` text into the character it names in three files. Each case was caught (two by the compiler, one by a doc review) and fixed. Tests now build such escapes at runtime.
- **Still no template cache** (M3). Every render reads and parses its template.

### Remaining work

Milestone 3: includes, layout inheritance (`@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing`), stacks (`@push`, `@prepend`, `@stack`, `@once`), recursion protection, and the template cache with development reload.

---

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
