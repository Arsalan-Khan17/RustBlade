# RustBlade roadmap: to 1.0

**First written:** 2026-12-03, the day 0.1.0 was published. **Updated:** 2026-12-25, for the 1.0.0-rc.1 release candidate (the template language is frozen).
**Status:** a plan, not a commitment.
- Each release lists acceptance tests. A release ships only when they pass.
- Owner decisions carry a recommendation. Until the owner decides, the plan follows the recommendation.
- Effort is a rough size: **S** is days, **M** is one to two weeks, **L** is several weeks. These sizes are estimates, not measurements.

---

## 1. Where 0.7.0 stands

These are measured facts. The sources are in `docs/PROGRESS.md`.

| Area | State |
|---|---|
| Releases | 0.1.0 (2026-12-03), 0.2.0 and 0.2.1 (2026-12-03), 0.3.0 (2026-12-04), 0.4.0 (2026-12-05), 0.5.0 (2026-12-06), 0.6.0 (2026-12-09), 0.7.0 (2026-12-16), 0.7.1 (2026-12-23, security fixes), 0.8.0 (2026-12-25, the 0.8 cycle), 1.0.0-rc.1 (2026-12-25, release candidate; the language is frozen). Seven crates on crates.io; at the candidate `rustblade`/`rustblade-core`/`rustblade-macros`/`rustblade-cli` are 1.0.0-rc.1 and the adapters are 0.9.0 (R-3, R-4). |
| Two template modes | **Runtime templates** (the default): interpreted, with hot reload and framework view loading. **Compiled templates** (0.3, opt-in): `view!` and `#[derive(Template)]` turn a template into Rust at build time, so `{{ }}` takes any Rust expression (R-8, `docs/COMPILED.md`). |
| Tests | 668 Rust tests in `cargo test --workspace`, doctests included; browser tests on 241 pages (726 checks) in Chromium, Firefox and WebKit; 7 fuzz targets, one of them on the compiled translation. CI runs on every push on 3 operating systems. A scheduled workflow runs fuzzing nightly, and the Laravel comparison and a build against the newest Laravel Rust weekly. |
| Blade parity | 523 cases rendered by Laravel 13.46 and by RustBlade (latest 2026-12-25): **505 byte-identical**, 12 refused by both engines, and 6 documented differences that protect against injection (`docs/COMPATIBILITY.md` §4a). Since 2026-12-25 the comparison also covers `route()`, `@csrf`, `@error`, `@session`, `old()` and `@fragment`. Only `@vite` stays Rust-only (its output needs a build manifest). |
| Migration on real views | laravel.io (136 files, commit `8a95a7a`), with its four custom directives named: `rustblade report` gives **594** items needing manual work (597 at 0.4.0, 793 at 0.3.0); `--compiled` gives **383**. The "337 at 0.4.0" was a mid-0.4-development snapshot (the figure moved 573→569→337 as the tool evolved); the released v0.4.0 tool already gave 383 on these views, confirmed by building it (2026-12-25) — so there was no regression. |
| What blocks migration most | Counted at 0.4.0 across laravel.io and the owner's two projects, not re-counted since:<br>- method calls on application data (256);<br>- `route('name')` (145);<br>- class components (111);<br>- `@can`/`@auth` (85);<br>- `@component` directives (66);<br>- the ternary operator (42). |
| Performance | Last measured on one machine on 2026-12-05, during 0.5 (`benchmarks/README.md`): **runtime templates** took 0.98–1.49× MiniJinja's time on warm pages; **compiled templates** took 15–55%. Not re-measured on 0.7's code; CI's ratio check against the baseline (fails above 1.35×) passed for 0.7.0. |
| API stability | `docs/API.md` lists every public item; CI fails if a listing is stale. `cargo semver-checks` runs against the latest release. `Map` is RustBlade's own type. |
| Security | A self-review of everything added since 0.1 (2026-12-14): 14 findings, 8 fixed with regression tests, 6 documented (`docs/SECURITY.md` §15). **No independent review yet.** |
| Real use | None yet outside tests and the trials on laravel.io and the owner's projects. |

## 2. What 1.0 means

1.0 is a promise: code written against `rustblade` 1.x and templates written for it keep working until 2.0. So 1.0 needs evidence in five areas, not more features for their own sake. Each criterion below has a check.

| # | Criterion | How it's checked | State at 0.7.0 |
|---|---|---|---|
| C1 | **The template language is settled.** Every Blade construct in `COMPATIBILITY.md` is supported, or rejected for a stated reason, in both modes. No entry says "planned" or "initially". | Review of `COMPATIBILITY.md` and `COMPILED.md`, where every row has a test or a reason. | **met.** Every row is supported, differs with a reason, or isn't supported with a reason (translations, decided 2026-12-15). The template language was **frozen at 1.0.0-rc.1** (2026-12-25): only bug fixes until 1.0.0, new syntax waits for 1.1. |
| C2 | **The public API is reviewed and can grow without breaking.** | `cargo semver-checks` in CI, and a generated list of every public item. | **in place** since 0.2 |
| C3 | **It matches Laravel where it claims to.** | `tests/laravel-conformance` covers every supported row of `COMPATIBILITY.md` and runs on a schedule. Compiled-mode equivalence tests cover every compiled construct. | **met** (`@vite` excepted). The comparison runs weekly (`scheduled.yml`, Mondays). Latest run (2026-12-25): 523 cases, 505 byte-identical, 12 refused by both engines, 6 documented differences, none unexpected. The request-bound helpers `route()`, `@csrf`, `old()`, `@error` and `@session`, and `@fragment`, are cross-checked (2026-12-25); only `@vite` stays Rust-only (its output needs a build manifest). The compiled-mode equivalence audit (2026-12-25) added the gaps it found — `@verbatim`, `@@`, `@{{ }}`, `{{-- --}}`, `@selected`/`@required`/`@readonly`, and `@prependOnce` (`compiled.rs::verbatim_escapes_boolean_attributes_and_prepends_match_the_runtime_engine`); every other construct already had an equivalence test. |
| C4 | **It is safe by default and has been looked at from outside.** | Every `docs/SECURITY.md` control is tested; fuzzing runs for a release cycle with no open findings; an independent review covers both modes (0.7). | **not met.** Self-review done (14 findings: 8 fixed, 6 documented); 7 fuzz targets nightly, and the release cycle of clean runs started on 2026-12-15; no independent review yet. |
| C5 | **Someone other than the authors has used it.** | At least one real application in production use, plus a written report of what went wrong. | not met |

Performance is **not** a 1.0 criterion. It is a goal with measured targets (0.5). A slow but correct 1.0 is acceptable; a fast but unstable one is not.

## 3. Decisions

| ID | Question | Recommendation, or the decision | State |
|---|---|---|---|
| D-10 | Functions on values: PHP's names or Rust's? | **Rust's** std methods and `format!`; `rustblade migrate` converts PHP functions to them. | **decided by the owner, shipped in 0.2.0** |
| R-3 | Is `rustblade-core` public API? | **Internal**, versioned in lock-step with `rustblade`. | **done in 0.2** (ARCHITECTURE A9) |
| R-4 | Adapter versions | **Adapters stay 0.x and follow their framework**; `rustblade` and `rustblade-cli` go to 1.0. | **done in 0.2** (A10) |
| R-5 | MSRV policy | **Six months of stable Rust**, raised only in minor releases. | **done in 0.2** (A11) |
| R-8 | Arbitrary Rust in `{{ }}`, as Blade allows any PHP | **Compiled templates, opt-in.** The owner added `view!` as the Blade-like way in. | **decided by the owner, shipped in 0.3.0** (A14) |
| R-1 | Arithmetic and string concatenation in runtime templates | Left out at first: across the three codebases, arithmetic appeared 0 times and concatenation 6 times. **The owner decided (2026-12-15) to add them:** `+ - * / %` as Rust computes them, and `+` on two strings; no PHP `.` (D-2 revised). | **decided by the owner, shipped in 0.7.0** |
| R-2 | The ternary `a ? b : c` in runtime templates (42 uses) | **Add it in 0.4**, with PHP's precedence. Compiled templates use Rust's `if … { } else { }` expression. | **done in 0.4.0** |
| R-6 | Custom directives (`Blade::directive`, 47 uses in laravel.io) | **In 0.4, limited:** a directive registered in Rust maps `@name(args)` to a helper or a component, in both modes. The owner chose (2026-12-04) to also support directives that set a variable, which is what laravel.io's own `@title`, `@canonical` and `@shareImage` do. | **done in 0.4.0**, runtime templates only; `Blade::if` **done in 0.5** (`Builder::if_directive`) |
| R-7 | `route('name')` (145 uses); Laravel Rust keeps route-name lookup internal | **Both:** let applications register a route map with the adapter in 0.4, and ask Laravel Rust upstream for a public lookup. | route map **done in 0.4.0**; the upstream lookup was proposed as laravel/rust-framework#901 and **closed without merging** (2026-12-05), so the route map stays the way in |
| R-9 | Should `rustblade migrate` produce compiled templates? Method calls on models (256 uses) and class components (111) are the biggest blockers, and compiled templates can call methods. | **Yes, as an option:** `rustblade migrate --compiled` keeps method calls (`$user->fullName()` → `user.full_name()`) and leaves checking them to the compiler. Runtime output stays the default. | **decided by the owner, 2026-12-04; done in 0.4.0** |

## 4. Releases

### Done: 0.1 to 0.7

- **0.1.0** (2026-12-03): the runtime engine, the Laravel Rust, Axum and Actix adapters, and the migration tool.
- **0.2.0** (2026-12-03):
  - D-10, Rust's functions on values;
  - `Map` as RustBlade's own type;
  - `docs/API.md` with generated listings, and `cargo semver-checks` in CI;
  - the release process (`RELEASING.md`, a publish dry run in CI, GitHub releases from the changelog);
  - scheduled fuzzing and Laravel comparison.

  **0.2.1** (2026-12-03): a README for each crate.
- **0.3.0** (2026-12-04): compiled templates (R-8).
  - `view!` and `#[derive(Template)]`.
  - Coverage: expressions, conditions, `@switch` with Rust patterns, loops, includes, layouts, stacks, `@class`/`@style`, `@json`/`@js`, fragments, and components with compile-time isolation.
  - Equivalence tests compare the output with the runtime engine.

- **0.4.0** (2026-12-05): closing the migration gaps, below.
- **0.5.0** (2026-12-06): performance, benchmarks in CI, and `Blade::if`, below.
- **0.6.0** (2026-12-09): `check` reports every error, a VS Code extension, clearer compile errors, the guide, and an example on every public item, below.
- **0.7.0** (2026-12-16): output aligned with Laravel's byte for byte, `@code`/`@for`/`@while`, the security self-review and fuzzing of compiled templates, below. The independent review and the release candidate moved to 0.8.

### 0.4: closing the migration gaps (L) — released as 0.4.0

The goal is to cut the "manual work" count on real views. The baseline is laravel.io: 793 manual items.

- **Language** (R-2): **done in 0.4.0.** `a ? b : c` and `a ?: b` with PHP 8's rules; `rustblade migrate` converts them; the Laravel conformance page is byte-identical. Review R-1 against any real-use evidence.
- **Custom directives** (R-6): **done in 0.4.0**, for runtime templates. `Builder::directive` (prints) and `Builder::assign_directive` (sets a variable, as laravel.io's `@title` does); `migrate --directive NAME`. On laravel.io, 38 of the 46 uses of its four directives convert. Not done: compiled templates (they call Rust functions instead). `Blade::if` followed in 0.5.
- **`route()`** (R-7): **done in 0.4.0**. The upstream half wasn't taken: see "Laravel Rust's route lookup" under 0.5. `Routes` in `rustblade` (any framework) and `BladeEngine::routes` in the adapter; a port of Laravel's `RouteUrlGenerator`, matching Laravel 13.45 on 43 cases.
  - Measured on laravel.io: runtime `report` went from 793 manual items (0.3.0) to 719 with `route()`, and 688 with the conditional too. Most of the remaining `route()` calls pass a method call (`$article->slug()`), which runtime templates don't run (D-6).
- **Migration to compiled templates** (R-9): **done in 0.4.0.** `rustblade migrate --compiled` and `report --compiled` write templates for `view!`: method calls, arithmetic, concatenation, the ternary operator and `@isset` convert to Rust (`docs/MIGRATION.md`).
  - Measured on laravel.io: 793 manual items with `report`, **573** with `report --compiled`. The largest remaining groups are `route()` (154) and class components (111).
  - Validated end to end: `crates/rustblade/tests/migrated` converts Blade views, renders them with `view!`, and matches Laravel 13.45's HTML apart from whitespace.
  - Found on the way and fixed: compiled templates dropped a `@push` outside the sections of a template that uses `@extends`.
- **Blade coverage:**
  - `@each`: **done in 0.4.0**, both modes; conformance page `each-env` is byte-identical with Laravel.
  - `@env`/`@production`: **done in 0.4.0**, both modes, through the adapter's `app.env`; same conformance page.
  - `@lang`/`@choice`/`__()`: **not built.** Checked: Laravel Rust 0.1.4 has no localisation (no translator, no locale API) to connect to, which was this item's condition; 0.2.0 doesn't either (checked 2026-12-05).
  - `@stop`/`@append`/`@overwrite`: **done in 0.4.0.** laravel.io doesn't use them, but they are Blade, so they follow Laravel's `ManagesLayouts`; conformance page `section-ends`. Compiled templates take `@stop` only.
- **Compiled-mode gaps:** `@aware` and slot attributes **done in 0.4.0**, each checked against the runtime engine, and the runtime against Laravel (page `aware-slots`). Dynamic components **rejected with a reason**: a compiled component is type-checked at build time, so it must be known then (`docs/COMPILED.md`).
- **`@auth`/`@can`:** the owner chose (2026-12-05) to support them. Laravel Rust's policies are typed and asynchronous, so templates don't call them: the application asks before rendering and passes a `Gate`; **done in 0.4.0**, both modes; the `gate` conformance page is byte-identical with Laravel.
- **`@component`/`@slot`** (52 uses on laravel.io; added by the owner's choice, 2026-12-05): **done in 0.4.0**, both modes.
- **`route()` and Laravel Rust's handlers** (the owner asked to follow Laravel Rust's routing): Blade names map to handlers, so URLs come from Laravel Rust's route table; and compiled templates take `route()`. **Done in 0.4.0.**

**Acceptance:**
- each new construct has conformance cases against Laravel, and an equivalence test in compiled mode: **met** for `@each`, `@env`, section endings, `@aware`, slot attributes and the conditional operator; `route()` is checked against Laravel on 43 cases; custom directives and `route()` are runtime-only, so they have no compiled equivalence test.
- `rustblade report` on laravel.io (the same pinned commit) shows **fewer than 500** manual items, a target down from 793: **met with `--compiled` (337); not met by runtime `report` (597).** Runtime templates don't call methods on application data (D-6), and that's most of what remains there; with `--compiled`, the largest group left is class components (111).
- the owner's projects convert with no TODO other than class components and method calls on data, or with none at all under `--compiled`: **not checked** in this step; the projects aren't in this environment.

### 0.5: performance (M–L) — done, released as 0.5.0 (2026-12-06)

Planned 2026-12-05, after 0.4.0. Every speed claim comes from a measurement on the same machine, before and after; none is made in advance.

1. **Baseline on 0.4.0, with compiled templates.** **Done:** compiled templates (`view!`) are a fourth engine in the Criterion benchmarks, the same seven pages, and the tests check that all four engines render the same page. The numbers are in `benchmarks/README.md`: compiled templates take 15–55% of MiniJinja's time in every warm scenario; runtime templates take 2.16–2.51× MiniJinja's time on loops, includes and components, and 1.02–1.29× on the small pages.
2. **Profile runtime templates** on the scenarios furthest from MiniJinja (loops, includes, components), with a profiler rather than guesses. Each optimisation is kept only if it measurably helps, and the security, conformance and equivalence tests stay unchanged. **Done** (`docs/PROGRESS.md`): `perf` showed the time going to the `loop` variable, per-include view lookups and per-component maps, not to the candidates listed beforehand (cloning the data map, scope lookup, attribute bags). Measured in one run: runtime `loop` takes 1.13× MiniJinja's time, `includes` 1.36× and `components` 1.49×, down from 2.16–2.51×.
3. **Benchmarks in CI,** with a stored baseline and a regression threshold chosen after measuring how noisy the runners are. **Done** (`benchmarks/README.md`, "Benchmarks in CI"):
   - the check compares each engine's ratio to MiniJinja, from the same run, with a baseline of eight runners' medians;
   - it fails at 1.35× the baseline, above the largest rise measured from runner noise (1.29×).

**Carried over from 0.4** (small):
- **Laravel Rust's route lookup:** **closed upstream.**
  - **What happened:** laravel/rust-framework#901 was closed without merging on 2026-12-05, with no comment or review.
  - **The context:** it was one of 99 pull requests closed that day, 2 of them merged. The bug fixes each got a short reason; the three feature PRs, this one included, got none.
  - **The decision:** `RouteHandlers` stays the supported way to use `route()` in Laravel Rust, not a stopgap.
  - **Not planned:** we don't resubmit the PR. Revisit only if Laravel Rust makes name-based route lookup public by its own choice; the weekly build against its newest release would be the place to notice.
- **A scheduled build against the newest `laravel-rust`,** so its breaking changes show up before a release (the risk below). **Done:** weekly, in `scheduled.yml`; it opens an issue if the adapter fails. First run (by hand, 2026-12-06): passed.
- **syn 3** for `rustblade-macros`: a decision for the owner. syn 2 still works, and both support Rust 1.71+. Not decided for 0.5.0, which stays on syn 2.
- **`Blade::if` custom conditionals,** the one `Blade::directive` form 0.4 didn't build. **Done:** `Builder::if_directive` and `migrate --if-directive NAME`, with the four directives Laravel's `Blade::if` makes.

**Acceptance:**
- runtime loop and component scenarios within **1.5×** of MiniJinja's median on the same machine, a target down from 2.16–2.51× (measured on 0.4.0): **met** on 2026-12-05 (1.13×, 1.36× and 1.49× for `loop`, `includes` and `components`), `components` with little margin.
  - **On GitHub's runners** (eight-run median, 2026-12-06), `components` was first 1.65×, missing the target on that hardware.
  - After a per-render cache for component views, it is 1.18× on the development machine and 1.33× on the runners (1.29–1.41× across eight). `loop` is 1.05× and `includes` 1.17× on the runners.
  - So the target is **met on both**;
- compiled templates measured and documented: **done**;
- all security, conformance and equivalence tests unchanged.

### 0.6: tooling and diagnostics (M) — done, released as 0.6.0 (2026-12-09)

Planned 2026-12-07, after 0.5.0. Each step starts from what exists today, measured, and ends with a test that shows the result.

1. **`rustblade check` reports every error in a file.** **Done** (2026-12-07): the five-error test file gives five errors and nothing else; `check` takes `--directive`/`--if-directive`.
   - **Today:** it stops at the first parse error, because the parser returns one diagnostic. It also ignores custom directives, so a project using `@title` or `@disk` gets false "isn't a RustBlade directive" warnings; `report` and `migrate` take `--directive`/`--if-directive`, `check` doesn't.
   - **The work:** parser error recovery, as a separate entry point so normal rendering keeps stopping at the first error.
     - A bad expression or argument list is recorded and replaced with a placeholder, so its block still parses and its `@end…` isn't reported as a second error.
     - Other directive and tag errors are recorded, and parsing continues with the next token.
     - `check` gains `--directive`/`--if-directive`.
   - **What stays a single error:** lexer errors (an unterminated `{{` or string), because they leave the rest of the file's structure unknown. Any knock-on errors that remain are listed in `docs/SYNTAX.md`.
2. **Editor support.** **Done** (2026-12-08): `editors/vscode`, tested in CI against every README example; publishing to the Marketplace is the owner's decision.
   - **Today:** none.
   - **The work:**
     - a TextMate grammar for `.blade.rs`, packaged as a VS Code extension;
     - grammar tests run in CI;
     - a `.gitattributes` line for applications, so GitHub highlights `.blade.rs` as Blade.
3. **Errors in compiled templates point at the template.** **Done** (2026-12-08), measured. The location can't move on stable Rust; the message for an unprintable value is fixed. See `docs/COMPILED.md`, "Compile errors".
   - **First, measure:** where rustc points today for a type error in a `view!` template (a wrong method, a wrong type in `@if`).
   - **Then the work:** improve what the compiler allows. On stable Rust a procedural macro can't make a span in another file, so the likely improvement is the message (naming `template:line`), not the location. The step reports which.
4. **Documentation.** **Done** (2026-12-08): `docs/GUIDE.md`, and examples on 198 of 198 public items of `rustblade` (13 before), checked in CI.
   - **Today:** every public item is documented; CI denies `missing_docs`.
   - **The work:**
     - a guide covering both modes, Laravel Rust, Axum and migration;
     - examples on the public items of `rustblade` that have none, counted first, so the change is measurable.

**Carried over** (small): **syn 3** for `rustblade-macros`, a decision for the owner. syn 2 still works.

**Acceptance:**
- `check` reports all five independent syntax errors in a test file that has five, with no knock-on errors;
- the grammar's tests cover every construct in the README examples;
- step 3's measurement and result are recorded, whichever way it goes;
- the guide exists, and every public item of `rustblade` has an example.

### 0.7: security review and Blade alignment (M) — released as 0.7.0 (2026-12-16)

Planned 2026-12-14, after 0.6.0. Each step starts from what exists today, measured.

**What shipped in 0.7.0:** step 1; the compiled fuzz target of step 3; the translations decision of step 4; and, added on the way, the alignment of output with Laravel (D-4, D-5, D-7 and D-8 revised; 504 comparison cases) and `@code`, `@for` and `@while`. **Steps 2, 3's release cycle and 4 moved to 0.8**, with their acceptance criteria, below.

1. **`docs/SECURITY.md` covers what RustBlade is today, and every control has a test.** **Done** (2026-12-14): 14 findings, 8 fixed with regression tests, 6 documented (`docs/SECURITY.md` §15).
   - **Today:** it was last reviewed at 0.1 (2026-12-03, §13). Compiled templates (0.3), Rust and anonymous components with attribute bags and slots, `@can`/`@auth`, `route()`, custom directives and `Blade::if` (0.4–0.5) came later, and none of them are in it.
   - **The work:**
     - list every feature added since 0.1, with its threat, its control and the test that proves the control;
     - write the tests that are missing;
     - review the code of each new area with reviewers who didn't write it and aren't handed this list's conclusions, and fix or document what they find.
   - **What this isn't:** the independent review of step 2. The same people (and the same AI) wrote and reviewed the code, so this step prepares that review and doesn't replace it.
2. **An independent security review** of both modes, by someone who didn't write the code: escaping, raw output, the attribute bags, component isolation, and path handling in the macros and the loader.
   - **Today:** none.
   - **The work:** a review packet (scope, threat model, where each control lives, how to run the tests), and the review itself. Who reviews is **the owner's decision**.
   - **Packet:** done (2026-12-14), `docs/SECURITY-REVIEW.md`. The owner is asking a reviewer. The brief asks the reviewer to say which findings a person confirmed, because the reviewer may use AI tools, like those that wrote the code. Findings are recorded in `docs/SECURITY.md` and fixed or documented.
3. **Fuzzing for a release cycle.**
   - **Today:** six targets run nightly; every nightly run since 2026-12-04 has passed. Compiled templates aren't fuzzed: their translation runs inside the macro.
   - **The work:** fuzz the compiled translation, then keep a release cycle of nightly runs with no open finding.
   - **Compiled translation fuzzed:** done (2026-12-15). A `compiled` target, run nightly with the other six. Its first run found a panic, now fixed. The release cycle of clean nightly runs starts here.
4. **Freeze the template language and publish `1.0.0-rc.1`.**
   - **Today:** C1 has one open row, translations (`@lang`, `@choice`, `__()`), which needs a decision: supported, or rejected for a stated reason.
   - **Translations decided** (2026-12-15, the owner): not in 1.0. `docs/COMPATIBILITY.md` gives the reason and the workaround: a `__` helper the application registers. The `@lang` error says the same. They may come after 1.0.
   - **The work:** decide translations, freeze the language (after 0.7, only bug fixes; anything new waits for 1.1), publish `1.0.0-rc.1`, and invite migration of at least one real application (C5, **the owner's**).

### 0.8: independent review, the last Blade gaps, and the release candidate (M) — next

Planned 2026-12-16, after 0.7.0. Fixes that don't break anything may ship as 0.7.x patches on the way; the phase ends with 0.8.0 and then `1.0.0-rc.1`.

1. **The security review** (0.7 step 2). The packet is ready (`docs/SECURITY-REVIEW.md`). Findings go in `docs/SECURITY.md` and are fixed or documented.
   - **Owner decision, 2026-12-25:** no independent human reviewer is available, so the two AI review rounds (`docs/SECURITY.md` §15, §16) stand as this step for now. This is accepted as sufficient to proceed, **not** as independent: the code and the reviews share an author and so share blind spots. The step stays open — if a reviewer who didn't write RustBlade becomes available before 1.0, it should still happen, and C4 is not fully met until it does.
2. **A release cycle of clean fuzzing** (0.7 step 3): nightly runs of the 7 targets, started 2026-12-15, with no open finding at 0.8.0.
3. **C3: cover every supported row in the Laravel comparison.**
   - ~~`route()`, `@csrf`, `@error`, `@session`, `old()` and `@fragment`~~ **done (2026-12-25):** the Laravel side of `tests/laravel-conformance` now sets up named routes, a session (fixed CSRF token, `status`, old input) and an error bag; the RustBlade side registers the same routes and matching helpers. 19 new cases (`routes--*`, `forms--*`, `fragments--*`), all byte-identical. `@fragment` is compared through `View::fragment` / `RenderRequest::fragment`, selected by a `__fragment` key.
   - **`@vite` stays Rust-only:** its output needs a build manifest and depends on it, so a byte-for-byte comparison would track the manifest, not the engine. Documented in `COMPATIBILITY.md`.
   - ~~Compiled-mode equivalence audit~~ **done (2026-12-25):** every compiled construct now has a compiled-vs-runtime equivalence test. The audit found gaps for `@verbatim`, `@@`, `@{{ }}`, `{{-- --}}`, `@selected`/`@required`/`@readonly` and `@prependOnce`, now covered by `extras.blade.rs` and `verbatim_escapes_boolean_attributes_and_prepends_match_the_runtime_engine`. (Noted on the way, not fixed: directives jammed with no separator, e.g. `@endPushOnce@prependOnce`, make the compiled macro error where the runtime is more lenient — pathological input, loud failure, left as a follow-up.)
4. **The remaining differences from Blade: support each, or keep it with a stated reason** (C1). From the 2026-12-16 review:
   - ~~`attributes.prepends(…)` in compiled templates~~ **done (2026-12-25):** compiled `Attributes` has `prepends`, mirroring the runtime engine; chain `merge` to combine a prepended default with plain ones (a Rust array is one type). `compiled.rs::prepends_appends_to_a_default_in_compiled_templates`.
   - ~~`rustblade migrate`'s `@lang` message~~ **done (2026-12-25):** it now points at the `__` helper, matching the engine's parse error.
   - ~~`@json(value, flags, depth)`~~ **decided (2026-12-25): keep refusing flags/depth.** The script-safe escaping (`JSON_HEX_*`) is always on, so there is nothing to pass, and `JSON_PRETTY_PRINT`/depth aren't supported — pretty-printed JSON embedded in HTML is rare, and no PHP constants exist in RustBlade. Extra arguments now give a clear error instead of "unexpected `,`" (`parser::json_and_js_take_one_value_and_no_flags`); `COMPATIBILITY.md` §4 item 9.
   - ~~an included view that `@extends` a layout~~ **decided (2026-12-25): keep the error.** Blade allows it but its behaviour is fragile — the included page shares the render's section state, so with sections on both sides Blade itself produces inconsistent output (verified against Laravel 13.46). RustBlade refuses with a clear error rather than replicate that. `COMPATIBILITY.md` §4 item 10; `layouts.rs::a_view_that_extends_a_layout_cannot_be_included`.
   - `attributes.filter(…)` needs closures in the expression language, which runtime templates don't have: likely stays unsupported (keep documented).
   - a class listed both with and without a key prints once, because a map literal can't hold a key twice: stays documented unless `@class` takes a list form.
5. **Measure again:**
   - ~~Re-run the benchmarks on 0.7's code~~ **done (2026-12-25):** the 0.5 baseline was stale. A fresh 8-runner `noise` baseline (`benchmarks/baseline.json`, commit `05d5933`) shows 0.7's Blade-alignment work raised the warm runtime ratios (`warm/includes` 1.17→1.39, `warm/components` 1.33→1.52, `warm/plain` 1.31→1.48) in exchange for byte-for-byte correctness, while `cold/conditionals` fell to 0.94; compiled templates barely moved. The regression check now compares against current reality.
   - ~~Find why laravel.io's `--compiled` count "rose" 337→383, and re-count what blocks migration~~ **done (2026-12-25).** No rise: building the v0.4.0 tool and running it on the same pinned views gives 383, identical to now (the 337 was a mid-0.4-development snapshot, not the released tool). The 383 compiled blockers break down as: ~120 class components (111 "probably a class component" + 9 namespaced), 87 static access to PHP classes, 52 runtime-only Laravel helpers (`asset()` and similar), 46 custom-directive uses (compiled templates can't call them), 21 PHP functions with no Rust std equivalent, 11 `@php`, 10 that need an `Option` unwrapped, and smaller groups (assignment, `number_format`, operators). Compiled mode avoids runtime's single biggest group — 342 method calls on data (D-6) — because its `{{ }}` is Rust, which is why 383 ≪ runtime's 594.
6. ~~**Freeze the template language and publish `1.0.0-rc.1`**~~ **done (2026-12-25):** the language is frozen (only bug fixes until 1.0.0; new syntax waits for 1.1), and 1.0.0-rc.1 is published. **Remaining for 1.0.0:** run the candidate on at least one real application for four weeks (C5, **the owner's**), ideally with the independent human review (step 1), then publish 1.0.0.

**Acceptance:**
- every security finding is closed;
- the Laravel comparison covers every supported row of `COMPATIBILITY.md`, or the row says why it can't;
- the release candidate is in use in one application for at least four weeks with no breaking change needed;
- C1–C5 are all met.

### 1.0.0

- `rustblade`, `rustblade-macros` and `rustblade-cli` go to 1.0.0. `rustblade-core` follows as an internal dependency (R-3). The adapters stay 0.x (R-4).
- The statuses in `COMPATIBILITY.md` and `COMPILED.md` become final.
- From here, breaking changes need 2.0, and deprecations get at least one minor release of warning.

## 5. Work in every release

- **Conformance:** the suite grows with each supported construct, and nothing is called supported without a test there. Compiled constructs also get an equivalence test against the runtime engine.
- **Measurement:** `rustblade report` is re-run on laravel.io at the pinned commit, and the counts go in `docs/PROGRESS.md`, so progress is measured rather than claimed.
- **Releases** follow `RELEASING.md`.
- **Checks:** `cargo deny`, the MSRV checks, the public-API listings and `cargo semver-checks` stay green.
- **Decisions** go in `docs/ARCHITECTURE.md` §6 when they are made.

## 6. Risks

| Risk | Effect | Mitigation |
|---|---|---|
| Two template modes drift apart | the same template renders differently in each mode | equivalence tests for every compiled construct; both modes share the lexer, the whitespace rule and the output helpers (`@json`, attribute printing) |
| Laravel Rust changes its view API (it is pre-1.0; the adapter supports 0.2 and 0.3) | the adapter breaks | R-4: the adapter is versioned separately. CI builds against the version in `Cargo.lock`, and a weekly scheduled build against the newest laravel-rust opens an issue if the adapter fails |
| No real user before 1.0 (C5) | API mistakes surface after the promise | run the release candidate on the owner's own projects; don't ship 1.0 on test evidence alone |
| Performance work makes the code unsafe or complex | regressions in escaping or limits | security, conformance and equivalence tests are acceptance criteria for 0.5, not just speed |
| Scope creep toward full PHP Blade | 1.0 never arrives | the "Not supported, by design" list in `COMPATIBILITY.md` stays: no PHP execution, no unbounded loops, and in runtime templates no methods on application data (D-6) |
| A single maintainer | slow reviews, and a bus factor of one | CONTRIBUTING, issue templates, and a tagged "good first issue" list |

## 7. Not planned for 1.0

- Running PHP. `@php` is `@code` (0.7), which holds RustBlade's expressions, or Rust in compiled templates.
- Calling methods on application data in **runtime** templates (D-6). Compiled templates can.
- Translations (`@lang`, `@choice`, `__()`), decided 2026-12-15: register a `__` helper instead (`docs/COMPATIBILITY.md`). They may come after 1.0.
- Templates written by end users (CMS-style) as a supported use. This needs a sandbox review of its own.
- A language server (LSP). It's possible after 1.0, building on 0.6's diagnostics, and would help most with compiled templates: completion and type errors inside `{{ }}`.
