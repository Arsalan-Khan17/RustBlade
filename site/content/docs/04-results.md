---
title: Results & evidence
description: The measured outcomes — Blade conformance, benchmarks, migration coverage, security and fuzzing.
group: Start here
---

RustBlade is evidence-led: claims are backed by tests that run on every change or on a schedule. Every figure here is **measured**, not estimated.

## Blade conformance — ~99% byte-identical

A conformance suite renders the same views with a real Laravel app (`laravel/framework` 13.46.0) and with RustBlade, then compares the bytes. Latest run 2026-12-25.

| Outcome | Cases | Share |
|---|---|---|
| **Byte-identical** to Laravel | 505 | 96.6% |
| Refused by both engines (same behaviour) | 12 | 2.3% |
| Documented differences (deliberate) | 6 | 1.1% |
| **Unexpected differences** | **0** | **0%** |
| **Total** | **523** | |

Counting "refused by both" as the same behaviour, RustBlade matches Laravel on **98.9%** of cases.

> **What "~99%" means.** This is output fidelity on a representative corpus, not a universal constant. It says: when RustBlade supports a Blade construct, it renders Laravel's exact bytes almost always. It does not mean 99% of a PHP app ports automatically — that's the migration number below.

## Performance — benchmarks

Criterion benchmarks compare RustBlade to [MiniJinja](https://github.com/mitsuhiko/minijinja) using each engine's **ratio to MiniJinja in the same run** (which cancels out runner speed). Lower is faster.

| Scenario | Runtime ÷ MiniJinja | Compiled ÷ MiniJinja |
|---|---|---|
| Warm, plain text | ~1.48× | ~0.27× |
| Warm, interpolation | ~1.03× | ~0.58× |
| Warm, conditionals | ~1.15× | ~0.30× |
| Warm, loop | ~1.07× | ~0.26× |
| Warm, layout | ~1.27× | ~0.54× |
| Warm, includes | ~1.39× | ~0.20× |
| Warm, components | ~1.52× | ~0.18× |

**Compiled templates are 3–5× faster than MiniJinja** (they compile to Rust). **Runtime templates** are roughly MiniJinja's speed to ~1.5× it — the cost of matching Blade's exact whitespace and semantics.

## Migration coverage

`rustblade report` on [laravel.io](https://github.com/laravelio/laravel.io)'s 136 real views:

| Target | Auto-converts | Needs manual work |
|---|---|---|
| Runtime templates | ~70% (1378 constructs) | ~30% (594) |
| Compiled templates | ~81% (1589 constructs) | ~19% (383) |

Compiled does better because its `{{ }}` is Rust, so it absorbs the biggest blocker — 342 method calls on data. The remaining manual work is genuine PHP: class components (~120), static access (87), runtime-only helpers (52), custom directives (46), PHP functions (21). See [Migrating from Blade](/docs/migrating-from-blade).

## Security

- **Controls** are documented, each with a test: `{{ }}` escapes; `{!! !!}` takes only trusted HTML; no code execution, reflection, filesystem, process, network or clock access; resource limits fail loudly.
- **Escaping verified in real browsers** — Chromium, Firefox and WebKit (Playwright), **729 checks**, including documented limitations shown to stay injectable so the warnings remain true.
- **Two AI review rounds** found and fixed issues; two were disclosed as advisories and fixed in 0.7.1. An independent human review is still outstanding before 1.0.

## Fuzzing

Seven fuzz targets run nightly (and a full pass before each release): `parse`, `expression`, `escape`, `render`, `migrate`, `view_name`, and `compiled` (the macro translation). The latest release checkpoint was clean across all seven.
