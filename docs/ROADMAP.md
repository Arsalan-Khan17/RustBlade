# RustBlade roadmap: 0.1.0 to 1.0

**Written:** 2026-12-03, the day 0.1.0 was published.
**Status:** a plan, not a commitment.
- Each release lists acceptance tests. A release ships only when they pass.
- Owner decisions are marked **Decision** and carry a recommendation. Until the owner decides, the plan follows the recommendation.
- Effort is a rough size: **S** is days, **M** is one to two weeks, **L** is several weeks. These sizes are estimates, not measurements.

---

## 1. Where 0.1.0 stands

These are measured facts from the 0.1.0 work. The sources are in `docs/PROGRESS.md`.

| Area | State |
|---|---|
| Tests | 310 Rust tests, plus Playwright escaping tests in Chromium, Firefox and WebKit, 6 fuzz targets, and 13 CI jobs on 3 operating systems. |
| Blade parity | On 15 pages, Laravel 13.45 and RustBlade produce the same HTML, apart from 3 documented decisions (`tests/laravel-conformance`). `number_format` matches PHP 8.5 on 4,440 cases. |
| Migration on real views | laravel.io (136 files): 1,132 constructs convert automatically and 794 need manual work. |
| What blocks migration most | Counted across three real codebases:<br>- method calls on application data (256);<br>- `route('name')` (145);<br>- class components (111 in laravel.io);<br>- `@can`/`@auth` (85);<br>- `@component` directives (66). |
| Performance | Measured on one machine with warm templates. RustBlade is slower than MiniJinja in every scenario:<br>- 7–29% slower on small pages;<br>- 2.1–2.7× its time on loops, includes and components (`benchmarks/README.md`). |
| API stability | Public enums are `#[non_exhaustive]`, but their variants' fields are not; adding the `@extends` data field was a breaking change for code that matched `Node::Extends`. The public API exposes `indexmap`, `serde`, and in the adapters axum 0.8, actix-web 4 and laravel-rust 0.1. |
| Real use | None yet outside tests and the trial on laravel.io and the owner's projects. |

## 2. What 1.0 means

1.0 is a promise: code written against `rustblade` 1.x and templates written for it keep working until 2.0. So 1.0 needs evidence in five areas, not more features for their own sake. Each criterion below has a check.

| # | Criterion | How it's checked |
|---|---|---|
| C1 | **The template language is settled.** Every Blade construct in `COMPATIBILITY.md` is either supported or rejected for a stated reason. No entry says "planned" or "initially". | Review of `COMPATIBILITY.md`, where every row has a test or a reason. |
| C2 | **The public API is reviewed and can grow without breaking.** | `cargo semver-checks` in CI from 0.2 on, with a documented list of every public item. |
| C3 | **It matches Laravel where it claims to.** | `tests/laravel-conformance` covers every supported row of `COMPATIBILITY.md`, runs in CI on a schedule, and has no unexplained differences. |
| C4 | **It is safe by default and has been looked at from outside.** | All `docs/SECURITY.md` controls tested, fuzzing run continuously for a release cycle with no open findings, and an independent review (§5, 0.6). |
| C5 | **Someone other than the authors has used it.** | At least one real application in production use, plus a written report of what went wrong. |

Performance is **not** a 1.0 criterion. It is a goal with measured targets (0.4). A slow but correct 1.0 is acceptable; a fast but unstable one is not.

## 3. Decisions the owner needs to make

| ID | Question | Options | Recommendation | Needed by |
|---|---|---|---|---|
| R-1 | **Arithmetic and string concatenation** (D-2 left them out of 0.1). | (a) keep them out; (b) add `+ - * / %` and `~` for concatenation; (c) add arithmetic only. | **(a) for now.** Across laravel.io and the owner's two projects, arithmetic appears 0 times and concatenation 6 times among the manual items, so there's no evidence of need. Adding either later is backwards-compatible. Revisit if real use (C5) shows demand. | review at 0.3 |
| R-2 | **Ternary `a ? b : c`.** 42 occurrences across the three codebases (34 in laravel.io). | add it, or keep `@if`/`??`. | **Add it in 0.3**, with the same precedence as PHP's (non-associative, as PHP 8 requires parentheses for nesting). | 0.3 |
| R-3 | **Is `rustblade-core` public API?** It is published so `rustblade` can depend on it, and documented as internal. | (a) keep it internal and stop promising its API; (b) stabilise the AST for tools. | **(a) for 1.0.** Mark it `#[doc(hidden)]`-internal, version it in lock-step with `rustblade`, and say so in its description. Stabilising the AST would freeze every parser change. | 0.2 |
| R-4 | **Adapter versions.** axum, actix-web and laravel-rust are pre-1.0 or change major versions. | (a) the adapters reach 1.0 with the engine; (b) the adapters stay 0.x and follow their framework. | **(b).** `rustblade` and `rustblade-cli` go to 1.0. Each adapter keeps a 0.x version that tracks its framework's breaking changes, so a laravel-rust 0.2 doesn't force a RustBlade 2.0. | 0.2 |
| R-5 | **MSRV policy.** | fixed per release, or "latest stable minus N". | **"Six months of stable releases"** for `rustblade` and `rustblade-cli`, raised only in minor versions and noted in the changelog. Adapters follow their framework's MSRV. | 0.2 |
| R-6 | **Custom directives.** Blade's `Blade::directive` has no equivalent; laravel.io has 47 uses (`@title`, `@svg`). | (a) never; (b) Rust-registered directives that expand to a helper call or a component. | **(b) in 0.3, limited:** a directive registered in Rust maps `@name(args)` to a helper (inline output) or a component (block). There is no access to the parser and no PHP-style string compilation. | 0.3 |
| R-8 | **Arbitrary Rust in `{{ }}`**, as Blade allows any PHP. | (a) no; (b) compiled templates; (c) an embedded scripting language. | **(b), opt-in, decided by the owner 2026-12-04, and done (unreleased).** `view!` (Blade-style, variables inferred) and `#[derive(Template)]` cover expressions, control flow, loops, includes, layouts, components, stacks, `@class`/`@style`/`@json`, `@switch` and fragments (`docs/COMPILED.md`). An LSP can help write compiled templates later, but can't run Rust at render time. | — |
| R-7 | **`route('name')`.** It's the second biggest migration blocker (145). Laravel Rust keeps route-name lookup internal. | (a) open an upstream issue or PR asking for a public lookup by name; (b) let applications register a route map with the adapter. | **Both.** Do (b) in 0.3 so users aren't blocked, and open (a) upstream. If upstream adds it, the adapter switches over without a template change. | 0.3 |

## 4. Releases

### 0.2: API hardening and the release process (M)

The goal is for later releases to add features without breaking anything.

**Status (2026-12-03): done, unreleased.** Each item below, with where it lives:

| Item | Done as |
|---|---|
| Public API review | `docs/API.md` and the generated listings in `docs/api/`; CI job `public-api` fails if they are out of date. |
| Variant fields | Reviewed: public enums are `#[non_exhaustive]`; `LoadError`'s variant fields stay constructible on purpose, because custom loaders build them (`docs/API.md`). |
| R-3 | `rustblade-core` is documented as internal (crate docs, `docs/API.md`, ARCHITECTURE A9). |
| `cargo semver-checks` | CI job `semver`. Run locally against 0.1.0, it reports no Rust API break for `rustblade`. A probe confirmed it detects a renamed method. |
| `Map` | Now RustBlade's own struct (ARCHITECTURE A13); this break is listed by hand in the changelog. |
| Release process | `RELEASING.md`, the CI job `publish-dry-run`, and the `Release` workflow that creates GitHub releases from the changelog. |
| Scheduled CI | `.github/workflows/scheduled.yml`: conformance weekly, fuzzing nightly for 10 minutes per target, opening an issue on a crash. |
| R-4, R-5 | ARCHITECTURE A10 and A11. |
| Contributor setup | issue templates for bugs and Blade compatibility gaps. |

The first scheduled runs and the first `Release` run happen on GitHub after this is pushed; their results go in `docs/PROGRESS.md`.

**Decision D-10** (owner, 2026-12-03). Functions on values are Rust's:
- Rust std methods on strings, numbers, lists and maps;
- `format` as Rust's `format!`;
- `rustblade migrate` converts PHP functions to their Rust form, warns where Rust differs, and marks a TODO where Rust std has none.

It is a breaking change from 0.1, which is why it belongs in 0.2 rather than in a 0.1.x patch.

- **Public API review.**
  - List every public item of `rustblade` and the adapters in `docs/API.md`.
  - Make variant fields that may grow `#[non_exhaustive]`, or switch those variants to structs with constructors.
  - Apply R-3: mark `rustblade-core` internal.
- **`cargo semver-checks` in CI**, run against the previous release.
- **`Map`:** decide whether to keep `indexmap` in the public API (it is 2.x and stable) or wrap it in a RustBlade type. Recommendation: wrap it, so the dependency can change.
- **Release process:**
  - a `RELEASING.md` checklist;
  - a CI job that runs `cargo publish --dry-run` for the whole workspace;
  - GitHub releases created from the changelog.

  This release's lessons go in: a fresh build directory for packaging, `CARGO_HTTP_MULTIPLEXING=false` if uploads drop, and crates.io's rate limit on new crates.
- **Scheduled CI:**
  - the Laravel conformance run (`tests/laravel-conformance/run.sh`) weekly;
  - fuzzing for 10 minutes per target nightly, with any crash input filed as an issue.
- Apply R-4 and R-5, and write the decisions in `docs/ARCHITECTURE.md`.

**Acceptance:**
- `cargo semver-checks` passes against 0.1.0, with every break listed in the changelog;
- the conformance and fuzz jobs run on schedule and pass;
- `docs/API.md` covers every public item.

### 0.3: closing the migration gaps (L)

The goal is to cut the "manual work" count on real views. The baseline is laravel.io: 794 manual items.

- **Language** (R-2):
  - the ternary operator, with SYNTAX and the grammar tests updated;
  - `rustblade migrate` converts it;
  - review R-1 (arithmetic) against any real-use evidence.
- **Custom directives** (R-6), with `rustblade migrate` mapping registered ones.
- **`route()`** (R-7):
  - `rustblade-laravel` accepts a route-name map, and `route('name', params)` builds URLs from it;
  - an upstream issue is filed with Laravel Rust.
- **Blade coverage:**
  - `@each`;
  - `@env`/`@production`, through the adapter;
  - `@lang`/`@choice`/`__()`, through a translator trait that the adapter connects to Laravel Rust's localisation if it has one, which needs checking first;
  - `@stop`, `@append`, `@overwrite` added if the conformance suite shows real use, or else rejected permanently with a reason.
- **`@auth`/`@can`:** keep them out of the template language. Add an adapter helper `can('ability', subject)` only if Laravel Rust exposes authorization publicly, which needs checking first.
- **Migration tool:**
  - `@component('mail::message')` markdown mail becomes the equivalent `<x-mail::message>` components, if Laravel Rust's mail views can render them;
  - report class components with a generated `Component` skeleton for each.

**Acceptance:**
- each new construct has conformance cases against Laravel;
- `rustblade report` on laravel.io (the same pinned commit) shows **fewer than 500** manual items (a target, from 794);
- the owner's projects convert with no TODO other than class components and method calls on data.

### 0.4: performance (M–L)

The goal is to close the gap to MiniJinja where it is largest, without giving up any safety check.

- **Profile first.** The loop and component benchmarks are 2.1–2.7× MiniJinja's time, and the cause hasn't been measured beyond the 0.1 loop fix. Candidates to *measure*, not assume:
  - cloning the data `Map` for every render (`RenderRequest::data` takes a `Map` by value);
  - scope lookup;
  - building attribute bags.
- **Compile templates to a lower-level form** (resolved variable slots, pre-split static text) only if profiling shows interpretation itself is the cost.
- **Benchmarks in CI:** run Criterion with a stored baseline, and fail on a regression above a set threshold. Runners vary, so choose the threshold after measuring the noise.

**Acceptance:**
- loop and component scenarios within **1.5×** of MiniJinja's median on the same machine (a target, from 2.1–2.7×);
- small pages no slower than in 0.1.0;
- all security tests unchanged.

### 0.5: tooling and diagnostics (M)

- **`rustblade check`** reports every error in a file, not only the first. This needs parser error recovery; today `docs/SYNTAX.md` §8 says "one error per file".
- **Editor support:**
  - a TextMate grammar and a VS Code extension for `.blade.rs` (risk R6 in ARCHITECTURE.md);
  - a `.gitattributes` template so GitHub doesn't count templates as Rust.
- **Optional compile-time checking:** a build-script helper that runs `check` on `resources/views` during `cargo build`, so template errors fail the build.
- **Documentation:**
  - a guide (getting started, Laravel Rust, Axum, migration), published as a site or on docs.rs;
  - every public item documented with an example.

**Acceptance:**
- `check` reports at least all independent syntax errors in a test file with five unrelated errors;
- the extension highlights every construct in the README examples;
- `cargo doc` has no undocumented public items (`missing_docs` is already denied).

### 0.6: security review and release candidate (M)

- **Independent security review** of the escaping, raw output, component attribute and path code, by someone who didn't write it. Findings are recorded in `docs/SECURITY.md` and fixed or documented.
- **Fuzzing:** a full release cycle of nightly runs with no open finding.
- **Freeze the template language:** after 0.6 only bug fixes, and anything new waits for 1.1.
- **Publish `1.0.0-rc.1`** and invite migration of at least one real application (C5).

**Acceptance:**
- every security finding is closed;
- the release candidate is in use in one application for at least four weeks with no breaking change needed;
- C1–C5 are all checked off.

### 1.0.0

- `rustblade` and `rustblade-cli` go to 1.0.0. `rustblade-core` follows as an internal dependency (R-3). The adapters stay 0.x (R-4).
- The `COMPATIBILITY.md` statuses become final.
- From here, breaking changes need 2.0. Deprecations get at least one minor release of warning.

## 5. Work in every release

- The conformance suite grows with each supported construct, and nothing is called supported without a test there.
- `rustblade report` is re-run on laravel.io at the pinned commit, and the counts go in `docs/PROGRESS.md`, so progress is measured rather than claimed.
- Dependency review (`cargo deny`) and MSRV checks stay green.
- Each owner decision goes in `docs/ARCHITECTURE.md` §6 when it is made.

## 6. Risks

| Risk | Effect | Mitigation |
|---|---|---|
| Laravel Rust changes its view API (it is 0.1.x) | the adapter breaks | R-4: the adapter is versioned separately; CI runs against the latest laravel-rust weekly |
| No real user before 1.0 (C5) | API mistakes surface after the promise | run the release candidate on the owner's own projects; don't ship 1.0 on test evidence alone |
| Performance work makes the code unsafe or complex | regressions in escaping or limits | security and conformance tests are acceptance criteria for 0.4, not just speed |
| Scope creep toward full PHP Blade | the 1.0 never arrives | the "Not supported, by design" list in `COMPATIBILITY.md` stays: no PHP execution, no methods on application data (D-6), no unbounded loops |
| A single maintainer | slow reviews, a bus factor of one | CONTRIBUTING, issue templates and a tagged "good first issue" list from 0.2 |

## 7. Not planned for 1.0

- Running PHP, `@php`, or calling methods on application data (by design, D-6).
- `@for` and `@while` (templates can't loop without a bound).
- Templates written by end users (CMS-style) as a supported use. This needs a sandbox review of its own.
- A language server (LSP). Possible after 1.0, building on 0.5's diagnostics.
