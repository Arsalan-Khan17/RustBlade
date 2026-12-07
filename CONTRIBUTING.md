# Contributing to RustBlade

Thank you for helping. RustBlade values correctness, security, diagnostics and tests over the number of features.

## Before you start

- Read `docs/ARCHITECTURE.md`, `docs/SYNTAX.md` and `docs/SECURITY.md`.
- Changes to expression syntax, the public API, component semantics, compatibility, security or crate boundaries need an issue and a maintainer decision first.
- Templates and examples always use the `.blade.rs` extension.

## Rules

1. Every feature ships with tests. A feature is not "supported" in `docs/COMPATIBILITY.md` until a test covers it.
2. Every bug fix starts with a regression test that reproduces the bug.
3. No regular expressions in the template parser, no PHP execution, and no reflection. Values have only Rust's std methods (D-10, `docs/SYNTAX.md` §3.8), each calling the std method it is named after; application code is never called from a template.
4. Keep framework-specific code out of `rustblade-core` and `rustblade`.
5. Report limitations honestly in the docs.

## Checks

CI runs these, and so should you before opening a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
```

Changes to escaping or output contexts must also pass the browser tests; see `tests/browser/README.md`.

Changes to a ```` ```blade ```` example in `README.md`, or to the directives in `crates/rustblade-core/src/directives.rs`, also need the editor grammar's tests updated; see `editors/vscode/README.md`. Snapshot changes are reviewed with `cargo insta review`.

Changes to the parser, the renderer or the migration tool should also get a short fuzzing run; see `fuzz/README.md`. Changes that may affect performance can be measured with `cargo bench -p rustblade-benchmarks`; see `benchmarks/README.md`. Never state a performance claim that isn't backed by a measurement recorded there.

Dependency changes must pass `cargo deny check` (advisories, licenses and sources; `deny.toml`).

A change to a public item must update its listing in `docs/api/` (CI checks it; `docs/API.md` shows how to regenerate). Breaking changes, including template-language changes that `cargo semver-checks` can't see, go under "Changed (breaking)" in `CHANGELOG.md`.

Changes to Blade compatibility should add a page to `tests/laravel-conformance/corpus.txt`, and run `tests/laravel-conformance/run.sh`, which compares with real Laravel.

Minimum supported Rust versions:
- 1.85 for `rustblade-core`, `rustblade`, `rustblade-axum` and `rustblade-cli`;
- 1.89 for `rustblade-actix`;
- 1.99 for `rustblade-laravel`.

### Building in Docker

If your machine can't run locally built binaries (for example, Windows with Smart App Control on), run the same commands in a container:

```bash
docker run --rm -v "$PWD":/work -w /work \
  -v rustblade-cargo:/usr/local/cargo/registry -v rustblade-target:/work/target \
  rust:1 bash -c "rustup component add clippy rustfmt && cargo test --workspace"
```

## Licence

By contributing, you agree that your contributions are dual-licensed under MIT OR Apache-2.0, as described in `README.md`.
