# RustBlade Progress Log

## Milestone 0 — Research and architecture

**Date:** 2026-12-02
**Status:** Complete, **awaiting project-owner review**. Milestone 1 does not start without approval (spec §24).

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
| Syntax documented | Done (draft, pending D-1…D-9) |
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

- Owner decisions D-1…D-9 (SYNTAX §9) and sign-off of ADRs A1…A8.
- An owner-supplied security contact address for the root `SECURITY.md`.
- Then Milestone 1.

### Deviations from the specified architecture

- Planned: MSRV split (1.85 core / 1.99 adapter), which the spec does not mention. It is forced by `laravel-rust`'s MSRV.
- Planned: no `notify` dependency (mtime polling); the spec's technology table lists `notify`.
- Root `CONTRIBUTING.md`, `CHANGELOG.md` and `SECURITY.md` are deferred to M1 (CONTRIBUTING, CHANGELOG) and M8 (SECURITY contact).
