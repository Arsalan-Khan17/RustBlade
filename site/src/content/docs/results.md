---
title: Results & evidence
description: The measured outcomes — Blade conformance, benchmarks, migration coverage, security review and fuzzing.
---

RustBlade is evidence-led: claims are backed by tests that run on every change or on a schedule. This page collects the measured numbers. Every figure here is **measured**, not estimated; the method and source are named with each.

## Blade conformance — ~99% byte-identical

A conformance suite renders the same views with a real Laravel app (`laravel/framework` 13.46.0) and with RustBlade, then compares the bytes. Source: `tests/laravel-conformance`; latest run 2026-12-25.

| Outcome | Cases | Share |
|---|---:|---:|
| **Byte-identical** to Laravel | 505 | 96.6% |
| Refused by both engines (same behaviour) | 12 | 2.3% |
| Documented differences (deliberate) | 6 | 1.1% |
| **Unexpected differences** | **0** | **0%** |
| **Total** | **523** | |

Counting "refused by both" as the same behaviour, RustBlade matches Laravel on **98.9%** of cases; the only renders that differ are the 6 deliberate security differences. The suite also migrates every view with `rustblade migrate` first, so it exercises the migration tool too. It covers echoes, expressions, conditionals, loops, attributes, escaping, JSON, numbers, includes, layouts, stacks, components, `@code`, and the request-bound helpers `route()`, `@csrf`, `old()`, `@error`, `@session` and `@fragment`.

:::note[What "~99%" means]
This is output fidelity on a representative corpus (single-construct cases plus real laravel.io views), not a universal constant. It says: *when RustBlade supports a Blade construct, it renders Laravel's exact bytes almost always.* It does **not** mean 99% of a PHP app ports automatically — that's a different number (see Migration).
:::

## Performance — benchmarks

Criterion benchmarks compare RustBlade to [MiniJinja](https://github.com/mitsuhiko/minijinja) and to rustlavel-view on GitHub's runners, using each engine's **ratio to MiniJinja in the same run** (which cancels out runner speed). Baseline refreshed 2026-12-25 for the current code. Lower is faster.

| Scenario | Runtime ÷ MiniJinja | Compiled ÷ MiniJinja |
|---|---:|---:|
| Warm, plain text | ~1.48× | ~0.27× |
| Warm, interpolation | ~1.03× | ~0.58× |
| Warm, conditionals | ~1.15× | ~0.30× |
| Warm, loop | ~1.07× | ~0.26× |
| Warm, layout | ~1.27× | ~0.54× |
| Warm, includes | ~1.39× | ~0.20× |
| Warm, components | ~1.52× | ~0.18× |

**Compiled templates are 3–5× faster than MiniJinja** on these scenarios (they compile to Rust). **Runtime templates** are roughly MiniJinja's speed to ~1.5× it, depending on the workload — the cost of matching Blade's exact whitespace and semantics. A CI check fails if any ratio regresses more than 1.35× its baseline.

## Migration coverage {#migration}

`rustblade report` run on [laravel.io](https://github.com/laravelio/laravel.io)'s 136 real `.blade.php` views (with its four custom directives named):

| Target | Auto-converts | Needs manual work |
|---|---:|---:|
| Runtime templates | ~70% (1378 constructs) | ~30% (594) |
| Compiled templates | ~81% (1589 constructs) | ~19% (383) |

Compiled does better because its `{{ }}` is Rust, so it absorbs the single biggest blocker — 342 method calls on data. The remaining manual work is genuine PHP that no migrator can convert: class components (~120), static class access (87), runtime-only helpers (52), custom directives (46), PHP functions (21). laravel.io is a PHP-heavy worst case; apps that lean on anonymous components migrate higher. See [Migrating from Blade](/guides/migrating-from-blade/).

## Security

- **Threat model and controls** are documented in `docs/SECURITY.md`, each with a test. `{{ }}` escapes; `{!! !!}` accepts only trusted HTML; no code execution, reflection, filesystem, process, network or clock access from templates; resource limits (loop iterations, output size, nesting) fail loudly.
- **Escaping is verified in real browsers** — Chromium, Firefox and WebKit (Playwright), **729 checks**, including the documented limitations (unquoted attributes and single-quoted `@js`) which are shown to *stay* injectable so the warnings remain true.
- **Two AI review rounds** (not yet an independent human review) found and fixed issues across runtime and compiled modes; two were disclosed as advisories and fixed in 0.7.1.

## Fuzzing

Seven fuzz targets run nightly (and a full pass before each release): `parse`, `expression`, `escape`, `render`, `migrate`, `view_name`, and `compiled` (the macro translation). The latest release checkpoint was clean across all seven. Findings over the project's history were fixed with regression tests.

## How to reproduce

Everything here is in the repository:

- Conformance: `tests/laravel-conformance/run.sh` (needs Docker).
- Benchmarks: `cargo bench -p rustblade-benchmarks`; comparison via `benchmarks/bench-report`.
- Migration: `cargo run -p rustblade-cli -- report [--compiled] <views>`.
- Browser tests: `tests/browser` (Playwright).
- Fuzzing: `fuzz/` (needs nightly + cargo-fuzz).
