# RustBlade Progress Log

## Release 1.0.0-rc.1 (release candidate)

**Date:** 2026-12-25

**Status:** Published. **The template language is frozen for 1.0** — only bug fixes until 1.0.0; new syntax waits for 1.1.

- **crates.io:** published from a clean clone of `cca5453`. Versions (R-3, R-4):
  - `rustblade`, `rustblade-core`, `rustblade-macros`, `rustblade-cli` → **1.0.0-rc.1** (core is lock-step with `rustblade`);
  - `rustblade-axum`, `rustblade-actix`, `rustblade-laravel` → **0.9.0** (adapters stay 0.x), depending on `rustblade = "1.0.0-rc.1"`.
- **Tag:** `v1.0.0-rc.1`. The `Release` workflow created the GitHub release; it is marked **Pre-release**, so 0.8.0 stays "Latest".

**Licenses:** LICENSE-MIT, the LICENSE-APACHE appendix and the crate `authors` now name the copyright holder, **Arsalan Khan**, replacing the `The RustBlade Contributors` placeholder.

**Before publishing:** CI on the release commit was green (benchmark against the refreshed baseline, semver for the 0.8→1.0-rc major jump, public-API listings). A full scheduled run (7 fuzz targets, conformance, newest Laravel Rust) was clean on 2026-12-25. Checked in Docker: `--locked` tests (679), lockfile consistency, `cargo publish --dry-run` of all seven crates with the mixed versions.

**Checked from outside the repository:** a new project depending on `rustblade = "=1.0.0-rc.1"` (feature `derive`) rendered a runtime template (`<h1>&lt;x&gt;</h1>`) and a compiled one (`42`); `rustblade-axum = "=0.9.0"` resolved against `rustblade 1.0.0-rc.1` (the cross-dependency works).

**Template output is unchanged from 0.8.0.** The only code change since 0.8.0 is migrate's `in_array` conversion.

**Next (for 1.0.0):** revoke the crates.io token. Then run the candidate on at least one real application for four weeks (C5, **the owner's**), ideally with the independent human review (0.8 step 1), and publish 1.0.0.

---

## Release 0.8.0

**Date:** 2026-12-25

**Status:** Published.
- **crates.io:** all seven crates at 0.8.0, published from a clean clone of the merge commit `b5a788b`.
- **Tag:** `v0.8.0`. The `Release` workflow created the GitHub release from the changelog section.

**What the 0.8 cycle delivered** (all merged before the release):
- **C1 — the last Blade differences decided** (`docs/COMPATIBILITY.md` §4): compiled `attributes.prepends`; `rustblade migrate`'s `@lang` message points at the `__` helper; `@json`/`@js` give a clear error for flags/depth (unsupported, by decision); a view that `@extends` can't be `@included` (kept, Blade's own behaviour is fragile).
- **C3 — the Laravel comparison widened**: `route()`, `@csrf`, `old()`, `@error`, `@session` and `@fragment` are cross-checked (523 cases, 505 byte-identical); `@vite` stays Rust-only (needs a build manifest). Every compiled construct now has a compiled-vs-runtime equivalence test.
- **Step 5 — re-measured**: the benchmark baseline was refreshed on 0.7's code (the 0.5 baseline was stale; 0.7's Blade-correctness work cost ~13–19% on warm runtime paths). The laravel.io `--compiled` count was confirmed stable (383, no regression; the "337" was a mid-0.4-development figure).
- **Step 1 — review**: the owner accepted the AI review rounds for now; it is not independent (open until a human who didn't write RustBlade reviews both modes).

**Pre-release checkpoint:** the full scheduled run passed — 7/7 fuzz targets, the Laravel conformance comparison, and the build against the newest Laravel Rust. No open findings.

**Checked from outside the repository:** a new project depending on `rustblade = "=0.8.0"` (feature `derive`) rendered a runtime template (`<h1>&lt;x&gt;</h1>`) and the new compiled `attributes.prepends` (`<div data-controller="profile extra"></div>`).

**Template output is unchanged from 0.7.1.**

**Next:** revoke the crates.io token. Then `1.0.0-rc.1` — freeze the template language — when the owner decides.

---

## Release 0.7.1 (security)

**Date:** 2026-12-23

**Status:** Published.
- **crates.io:** all seven crates are at 0.7.1, published from a clean clone of the merge commit `2fdb763`.
- **Tag:** `v0.7.1`. The `Release` workflow created the GitHub release from the changelog section.
- **Advisories, published with patched version 0.7.1:**
  - GHSA-6cqp-w22f-j853 (medium, `rustblade` and `rustblade-core` 0.7.0): `@js` in single-quoted attributes;
  - GHSA-j48m-gcx9-f35p (low, `rustblade-macros` 0.3.0 to 0.7.0): `view!` reading the caller's locals that weren't passed.

**Where it came from:** the first round of the 0.8 review (`docs/SECURITY.md` §16). Each finding was re-checked against the published 0.7.0 crates before it was fixed.

**Fixes:** the `@js` docs, a `rustblade check` warning and a browser page that asserts the injection; mixed-site hygiene in `view!`; two more limitations documented in SECURITY.md §3.

**Before publishing:**
- in Docker: fmt, clippy, 673 tests (668 plus 5 new), `cargo doc -D warnings`, `cargo publish --dry-run`;
- the browser suite: 729 of 729 in Chromium, Firefox and WebKit;
- PR CI: 17 checks passed. **`test (macos-latest)` didn't run:** twice GitHub assigned no macOS runner, and cancelled the job after 15 minutes. The same happened on `main` after the 0.7.0 record. It ran on the next PR, which contains the release's code, and passed (2m 48s), so macOS is verified after publishing rather than before.

**Checked from outside the repository:** a new project depending on `rustblade = "=0.7.1"` (feature `derive`) rendered a runtime template (`<h1>Hi &lt;x&gt; & y</h1>`) and a compiled one (`<p>42</p>`). `view!(source = "{{ api_key }}")`, with `api_key` an unpassed local, failed with E0425. `rustblade-cli` 0.7.1's `check` warned about `onclick='go(@js(x))'`.

**Laravel:** Laravel 13.46's `Js::from` writes the same output. Laravel's security policy asks for private reports, so a report to its security team was drafted for the owner to send. No public issue or pull request.

**Next:**
- revoke the crates.io token;
- watch whether macOS runners go missing again;
- 0.8 step 1: the independent review by a person.

---

## Release 0.7.0

**Date:** 2026-12-23 (the changelog's release date, 2026-12-16, is when the release commit was prepared)

**Status:** Published.
- **crates.io:** all seven crates are at 0.7.0.
- **Tag:** `v0.7.0` points at the release commit `9c8af65`.
- **GitHub release:** the `Release` workflow created it from the changelog section, which has no cross-repository references.

**Before publishing:**
- CI was green on `9c8af65` (18 checks passed, 2 skipped).
- A full Scheduled run, started by hand, passed: the Laravel conformance comparison, the newest `laravel-rust` build, and all seven fuzz targets.
- `cargo publish --workspace --dry-run` packaged every crate.

**Publishing:** the first attempt failed with "403 Forbidden: authentication failed" on `rustblade-core`, so nothing was uploaded. The owner made a new token, and the second attempt published all seven crates in dependency order, with a fresh target directory.

**Checked from outside the repository:** a new project depending on `rustblade = "=0.7.0"` from crates.io rendered:
- a runtime template using the new several-value `@isset(a, b)`: `<h1>Hi &lt;x&gt; & y</h1>`;
- the same `@isset` compiled with `view!` (feature `derive`): `<p>42</p>`.

**Fixed after the release:** the fuzz and conformance-runner lock files still recorded the workspace crates at 0.6.0. The release commit missed them; they now record 0.7.0.

**Next:** revoke the publishing token. Then 0.8, step 1: the independent review (docs/ROADMAP.md).

---

## 0.7, step 3: fuzzing the compiled translation

**Date:** 2026-12-15

**Today, before the change:**
- six fuzz targets ran nightly, all on runtime code;
- compiled templates' translation runs inside `rustblade-macros`, a procedural-macro crate, which other crates can't call, so it wasn't fuzzed.

**Built:**
- **`rustblade-macros` is split in two.**
  - `lib.rs` holds only the two macro entry points.
  - `expand.rs` holds the translation. It uses `proc_macro2`, so it also runs outside the compiler.
  - `expand_source`, used only by the fuzz target, translates a template given as text, with a view directory given explicitly.
- **The `compiled` fuzz target.**
  - **How it gets the code:** it includes `expand.rs` with `#[path]`, so no new crate is published.
  - **What it reads:** views and components from `crates/rustblade/tests/compiled`.
  - **What it checks:** the translation never panics, and what it accepts parses as Rust.
  - **Seeds:** the 37 compiled test templates, copied at run time.
- **Nightly CI:** runs it for 10 minutes with the other six targets.

**Results:**
- **First run, 5 minutes: one panic.** A name that isn't a Rust identifier went straight to `Ident::new`, which panics. The input was an `@slot` named `t\0tle`. The same applied to props, `@aware` names, `@each` variables and named slots.
  - **Fix:** `name_ident` makes such a name a located error.
  - **Tests:** the input is a regression test in `expand.rs`, with tests of `name_ident`.
  - **Severity:** inside the compiler, a macro panic is only an unhelpful compile error. Template authors are trusted, so this was robustness, not security.
- **Second run, 5 minutes: 113,714 inputs, no failure.**
- **First CI run, 10 minutes: one more failure.** `@foreach(charts as c-hart/)` was emitted as `for c - hart / in`. Loop, `@if(let …)` and `@case` patterns were only split into tokens.
  - **Fix:** they are now parsed as Rust patterns (`rust_pattern`), and an invalid one is a located error. The input and two related ones are regression tests.
  - **The issue:** the run opened issue #1 automatically; it is closed with the fix.
  - **The next CI run:** all seven targets passed, 10 minutes each.
- **All tests:** 626 pass; clippy and fmt are clean.

**Next:** the release cycle of clean nightly runs, then step 4. Step 2, the independent review, is with the owner.

---

## 0.7, step 1: the security model brought up to date

**Date:** 2026-12-14

**Roadmap:** 0.7 is rewritten in four steps:
1. this one;
2. an independent review, whose reviewer is the owner's decision;
3. fuzzing the compiled translation for a release cycle;
4. deciding translations, freezing the language and `1.0.0-rc.1`.

**Today, before the change:**
- **`docs/SECURITY.md`** was last reviewed at 0.1. Nothing added since was in it: compiled templates, components' newer features, the gate, `route()`, custom directives.
- **The browser tests** rendered runtime templates only.
- **Nightly fuzzing** had passed every run since 2026-12-04.

**How:**
- the browser tests were extended to compiled templates;
- two adversarial reviews ran in parallel, one of compiled mode and one of the runtime features of 0.4–0.5. Each was given the code and the threat model, not conclusions;
- each finding was reproduced before it was acted on;
- each fix has a test that fails without it. The gate test was run against the code before the fix, and failed there.

**The reviews weren't independent:** they were instances of the same AI that wrote the code. Step 2 is the independent review.

**Results:**
- **Browser tests:** compiled templates render the same 12 payloads in the same 10 contexts. 241 pages, 726 of 726 checks pass in Chromium, Firefox and WebKit.
- **14 findings** (`docs/SECURITY.md` §15):
  - **two medium:**
    - a `__gate` key in untrusted data, or in an `@include` map, forged `@can`'s answers;
    - attribute names from a data map were printed raw;
  - **six low, all fixed:**
    - compiled bags dropped escaping when text met trusted markup;
    - compiled isolation was bypassable four ways;
    - `@stack` escaped the output limit (87.5 MB under a 1 MB limit);
    - `route()` was quadratic (2.74 s for 32,000 keys);
    - `last_error` was stale;
    - `assign_directive` took reserved names;
  - **six informational or accepted, documented.** One example: a route parameter containing `{x}` fails the render. Laravel 13.45 does the same, checked by running its `route()` in the conformance suite's Laravel app.
- **Tests added for controls that had none:** `route()` with hostile parameters, and view names from data (`@include(name)`, `@each`, `<x-dynamic-component>`).
- **`docs/SECURITY.md`:** a status line, the output-limit and data-depth facts in §6, the browser-test numbers in §10, and §15 with every post-0.1 control and its test.
- **`docs/COMPILED.md`:** "Safety" now says that `path =` and `root =` aren't confined, how isolation works, and that generated names aren't hygienic.

**Changed for applications:**
- a `__gate` in a template's data is ignored; the documented ways of passing the gate are unchanged;
- an invalid attribute name is a render error, where Blade prints it;
- `assign_directive` refuses reserved variables.

**Next:** step 2, the independent review: a review packet, and **the owner's choice of reviewer**.

---

## Release 0.6.0

**Date:** 2026-12-09

**Status:** Published.
- **crates.io:** all seven crates are at 0.6.0.
- **Tag:** `v0.6.0` points at the release commit `74b9fa1`.
- **GitHub release:** the `Release` workflow created it from the changelog section, which has no cross-repository references.

**Before publishing:**
- CI and Benchmarks were green on `74b9fa1`.
- A full Scheduled run (fuzzing, the Laravel conformance comparison and the newest `laravel-rust`) passed on the commit before it, which differs only in versions and documentation.

**Publishing:** in dependency order, with a fresh target directory. `rustblade-cli`'s build dependencies hit five TLS "unexpected eof" errors while downloading; cargo's retries got through, and the upload succeeded.

**Checked from outside the repository:** a new project depending on `rustblade = "=0.6.0"` (feature `derive`) from crates.io rendered a runtime template (`<p>&lt;Ada&gt;</p>`) and a compiled one (`<p>42</p>`).

**Also in the release commit:**
- the install snippets now say `0.6`;
- the adapters' version tables have rows for 0.5, missed in that release, and 0.6;
- the fuzz and conformance-runner lock files now record the workspace crates at 0.6.0.

---

## 0.6, step 4: documentation

**Date:** 2026-12-08

**Counted first.**
- **What counts as a public item:** everything reachable from `rustblade`'s root, including what it re-exports from `rustblade-core`. That covers modules, types, traits, functions, macros, constants, inherent methods and trait items. Hidden items, fields, variants and trait-impl methods aren't counted.
- **How it's counted:** a script reads rustdoc's JSON (`scripts/count-examples.py`). Rustdoc's own `missing_doc_code_examples` lint only checks items defined in public modules, so it saw 53 of the gaps.
- **Today:** 198 public items, 13 with an example, 185 without.

**Built:**
- **Examples on all 185:** 198 of 198 now have one, and all are doctests.
  - Most render a template and assert the output.
  - The constants show their value and how to change it.
  - Filesystem examples write to a temporary directory.
  - Compiled-template examples use five small components in `crates/rustblade/tests/compiled/docs`.
- **CI:** the `public-api` job, already on a pinned nightly, runs the script with `--check`, so an item without an example fails the build.
- **`docs/GUIDE.md`:** install; the two modes; a first runtime template; layouts and components; errors and reload; helpers and directives; compiled templates; Laravel Rust; Axum and Actix Web; migration; editor support.
  - Its 9 examples that use only `rustblade` run as doctests, through `include_str!` as the README's do.
  - The 2 framework examples are copies of the doctested ones in the adapters' READMEs. They are marked `ignore`, because `rustblade`'s doctests can't depend on the adapters.

**Found while writing the examples**, and corrected:
- **`Error`'s documented help text** was older than what RustBlade prints: "…or check its spelling" is now "…check its spelling, or write `usr ?? default`".
- **`Builder::max_depth`** didn't say that the template itself counts. Measured: `max_depth(3)` allows two nested blocks. The doc now says so.
- **Several first drafts were wrong in the same way.** They wrote `text@endif`, which, as in Blade, is text, because a letter comes before the `@`. The examples now put a space or a tag before the directive.
- **Behaviour the examples now show:**
  - an empty attribute bag leaves the template's space (`<span >`);
  - `merge`'s defaults come first, as in Laravel's `array_merge($defaults, $attributes)`;
  - one route parameter is a list of one;
  - compiled templates take `@env("local")` with a Rust string.

**Tests:**
- All 607 tests pass, up from 413: the 185 examples and the guide's 9 are new.
- The 2 framework examples in the guide are ignored, as intended.
- clippy and fmt are clean.

**0.6 is complete.** All four steps are done, and the acceptance criteria are met:
- `check` reports five errors in the five-error file;
- the grammar's tests cover the README's examples;
- step 3's measurement is recorded;
- the guide exists, and every public item of `rustblade` has an example.

**Next:** releasing 0.6.0, when the owner decides.

---

## 0.6, step 3: errors in compiled templates, measured

**Date:** 2026-12-08

**Measured first**, with Rust 1.100.1. A scratch crate had eight type errors in compiled templates:
- a misspelt field inside `@foreach`;
- a `usize` as an `@if` condition;
- a missing method, in a file and in an inline template;
- an echoed struct without `Display`;
- `usize + &str` in an `@include`d view;
- a missing method through `view!`, with a file and with inline source.

**Today, before the change:**
- **Location:**
  - every `#[derive(Template)]` error pointed at the `Template` in `#[derive(Template)]`, and the snippet showed only that line;
  - `view!` errors underlined the whole call;
  - nothing pointed into a `.blade.rs` file, including the error in the included view.
- **Messages:**
  - rustc's messages named the field, method or types, such as "no field `nmae` on type `&User`";
  - the exception was the unprintable value: "no method named `__rustblade_echo` found for reference `&&Echo<'_, Opaque>`", then RustBlade's internal traits `IsHtml`, `EchoHtml` and `EchoDisplay`.
  - `EchoDisplay` had an `on_unimplemented` message that never showed, because method lookup fails (E0599) before any trait bound is checked.

**Why the location can't move:** on stable Rust a procedural macro can only reuse its input tokens' locations; it can't make one in another file or inside a string literal. Two alternatives were rejected:
- generating Rust files to `include!`: it breaks sandboxed and parallel builds, and confuses rust-analyzer;
- pointing at the `path = "…"` literal: an error in an included view would then underline the wrong file.

**Built:**
- **`compiled::EchoFallback`**, hidden: a third echo trait. Its receiver is one dereference further than the other two, so method lookup finds it only when they don't apply.
- **Its method requires the never-implemented `compiled::Printable`.** That bound is checked only after the method is chosen, so rustc reports `Printable`'s message:

```
error[E0277]: `{{ … }}` can't print `Opaque`
   = note: an echoed value must implement `std::fmt::Display`, or be trusted HTML (`rustblade::Html`)
   = note: to print one of its fields, echo the field: `{{ value.name }}`
```

- Removed the `on_unimplemented` message on `EchoDisplay`, which never showed.

**Tests:**
- The `compile_fail` doctest for an unprintable value now expects E0277 instead of E0599.
- All 413 tests pass; clippy is clean; the MSRV 1.85 check passes.
- The public API listings don't change, because the new items are hidden.

**Docs:** `docs/COMPILED.md`, "Compile errors": where rustc points for each way of using a template, what the messages say, and why. Two statements were corrected:
- "located in the template", which is only true of syntax errors;
- "with the expression shown", which is only true of `view!` with inline source.

**Next:** step 4, documentation.

---

## 0.6, step 2: editor support

**Date:** 2026-12-08

**Today, before the change:**
- **VS Code** had no RustBlade support; it opened `.blade.rs` files as Rust.
- **GitHub:** this repository's `.gitattributes` already marks `*.blade.rs` as Blade. GitHub's languages API counts 28,326 bytes of Blade for the repository, so the line works. Applications weren't told about it.

**Built:**
- **`editors/vscode`**, a VS Code extension, version 0.1.0, versioned separately from the crates:
  - a TextMate grammar (`text.html.rustblade`) on top of VS Code's HTML grammar;
  - a language configuration: `{{-- --}}` comments, brackets, and auto-closing pairs.
- **What the grammar covers:**
  - echoes, raw echoes and comments, including inside HTML attribute values and tags;
  - expressions in echoes, directive arguments and bound component attributes;
  - every directive in `directives.rs`, including the six RustBlade recognises but doesn't support, which are marked invalid;
  - the lexer's rule that a word character or `.` before `@` makes it text;
  - `@@`, `@{{`, `@{!!` and `@verbatim`;
  - component and slot tags, and `:bound` and `::passthrough` attributes.
- **Not covered:** a custom directive without arguments. The grammar can't know which names an application registers, so only `@name(…)` is shown as a custom directive.
- **The `.vsix`:** CI builds it as an artifact. It isn't on the Marketplace, because publishing needs a publisher account; that is the owner's decision.
- **GitHub:** the README now shows the `.gitattributes` lines for applications.
- **File association:** VS Code's source picks the language with the longest matching extension, so `.blade.rs` opens as RustBlade rather than Rust. This is from `languagesAssociations.ts`, not tried in a running VS Code here.

**Tests**, run by `npm test` and by a new CI job, `editor`:
- **Unit tests:** 4 files with assertions on the scopes of each construct in the README examples, plus negative cases: an email address, `a.@if`, `me@include(x)`, CSS `@media`, Alpine `@click`, `@else (…)` whose parentheses are text, and `@ifx`.
- **Snapshot tests:** the 36 RustBlade examples in the README, tokenised and compared with reviewed snapshots. The one `.blade.php` example, a Laravel view shown as migration input, is skipped.
- **Sync checks:**
  - the grammar's directive lists must equal the 103 entries in `directives.rs`;
  - `test/readme/` must match the README.
- **Engine:** the tests use `vscode-tmgrammar-test` 0.1.3, which runs VS Code's `vscode-textmate`.
- **HTML grammar:** VS Code's, downloaded at a pinned commit and checked against its SHA-256.

**The tests catch real breakage.** Three deliberate breaks of the grammar each failed the tests:
- removing the word-character rule before `@`: 4 failing assertions;
- removing the `@verbatim` rule: 6;
- removing the injection that highlights inside HTML: 24.

**Next:** step 3, measuring where rustc points for errors in compiled templates.

---

## 0.6, step 1: `rustblade check` reports every error

**Date:** 2026-12-07

**Roadmap:** the 0.6 section is rewritten in ordered steps, each starting from a measured "today":
1. `check` reports every error;
2. editor support;
3. compiled-template errors, measured first;
4. documentation.

Two corrections to the old plan:
- "no undocumented public items" was already true, since CI denies `missing_docs`. The documentation step is now about examples and a guide.
- On stable Rust a procedural macro can't point an error into another file, so step 3 starts by measuring.

**Today, before the change:**
- **Errors:** on a file with five independent errors, `rustblade check` reported one, the first.
- **Custom directives:** `check` didn't take them, so `@title(…)` or `@disk(…)` in a project that registers them was warned about as text.

**Built:**
- **`parser::parse_recovering`** (in `rustblade-core`), a separate entry point; `parse` and rendering still stop at the first error.
  - A bad expression or argument list (in an echo, a directive, a `@foreach` head, a `@break` condition, or a component attribute) is recorded and replaced with a placeholder. So the block it opens still parses, and its `@end…` or closing tag isn't reported as well.
  - Any other bad directive or tag is recorded and skipped.
  - Errors come back in source order, without duplicates.
  - A lexer error stays the only error, because the rest of the file can't be tokenised.
- **`rustblade check`:**
  - uses it;
  - takes `--directive NAME` and `--if-directive NAME`;
  - is in the library as `check_source_with`/`check_dir_with`.

**Result:**
- **The five-error file:**
  - lines 1, 2, 5, 6 and 7: an empty `{{ }}`, `@if(user +)`, `@include()`, a bad `:title` attribute and a stray `@endforeach`;
  - nothing else: not the `@endif` of the bad `@if`, nor the `</x-card>`.
- **Still more than one error:**
  - a block that is never closed swallows the rest of the file;
  - a `@php` block also reports its `@endphp`.
  These are listed in `docs/SYNTAX.md`.

**Tests:**
- Four parser tests:
  - the five-error file;
  - bad block openers that still close;
  - nested and unclosed blocks;
  - component attributes;
  - that a valid template parses identically, and that a lexer error stays a single error.
- A `check` test for several errors and for registered directives.
- All 413 tests pass; clippy is clean.

**Fuzzing:** the `parse` fuzz target now also runs `parse_recovering` and checks that the two agree: the same tree for a valid template, at least one error for an invalid one. 5 minutes, 888,493 inputs, no failure.

**Next:** step 2, editor support.

---

## laravel/rust-framework#901 closed upstream

**Date:** 2026-12-06

**What happened:** the PR that would have made Laravel Rust's route lookup by name public (`url::route_named` and a public `Params` builder) was closed without merging by Taylor Otwell on 2026-12-05 at 21:01 UTC. There was no comment and no review; it had been labelled `enhancement` the day before.

**Read from GitHub's API, not from any statement by the maintainers:**
- 99 pull requests in the repository were closed that day, and 2 were merged.
- **Bug fixes:** each of the 96 PRs labelled `bug` got an automated review and a short reason. Examples: another PR covers it with a smaller change; "passing on fixes for narrow edge cases"; "higher-priority" work.
- **Features:** the three PRs labelled `enhancement` (this one, #889 and #770) were closed with no comment.
- **So:** the likely reading is that outside feature PRs aren't being taken now. That is an inference; no reason was given for this PR.

**Decision (the owner, 2026-12-06):** accept it.
- `RouteHandlers` stays the supported way to use `route()` in Laravel Rust.
- The PR isn't resubmitted.
- Nothing in RustBlade changes: `route()` already works through `RouteHandlers` and Laravel Rust's public `laravel::url::route`.

**Docs:** ROADMAP (R-7 and the 0.5 carry-over), ARCHITECTURE's known limitations, and the `rustblade-laravel` README, which now says why the mapping is needed.

---

## Release 0.5.0

**Date:** 2026-12-06

Followed `RELEASING.md`:
- **Before publishing, all green:**
  - CI on the release commit b2df981 (16 jobs), including semver against 0.4.0, the public API listings and the publish dry run;
  - the benchmark check;
  - a full scheduled run on 79bc1a4 (run 47562429568): six fuzz targets for 10 minutes each, the Laravel conformance comparison, and the build against the newest Laravel Rust.
- **Published** the seven crates in dependency order from a fresh target directory. Each succeeded on the first attempt, and crates.io lists all seven at 0.5.0.
- **Checked from outside the repository:** a new project depending on `rustblade = "=0.5.0"` (feature `derive`) from crates.io rendered a runtime template with `if_directive` and a compiled `view!` template.
- **Tagged** `v0.5.0` at b2df981. The Release workflow created the GitHub release from the changelog.

The crates.io token used was created 2026-12-03 with a seven-day expiry; revoke it, or let it expire.

---

## 0.5: `Blade::if` custom conditions (carried over from 0.4)

**Date:** 2026-12-06

**What Laravel does**, read from `BladeCompiler::if` in `laravel/framework` 13.45.0:
- `Blade::if('disk', $fn)` registers four directives:
  - `@disk(args)` compiles to `if (Blade::check('disk', args))`;
  - `@unlessdisk` compiles to `if (! …)`;
  - `@elsedisk` compiles to `elseif (…)`;
  - `@enddisk` compiles to `endif`.
- Without arguments, `check` gets none.

**Built:**
- **`Builder::if_directive(name, fn)`** with `fn(&[Value]) -> Result<bool, String>`.
- **Core:**
  - `CustomKind::Condition`, `ConditionForm` and `CustomDirectives::condition_form`/`recognises`;
  - the lexer recognises the four names;
  - the parser builds an `@if` whose tests call an internal `@if` function, as `@can` calls `@gate`.
- **Parser change:** block keys now borrow from the template source instead of being `'static`, so a custom `@elsedisk`/`@enddisk` can continue or close a block. Error messages name them (``expected `@enddisk` ``).
- **Registration:** a name that would make one of Blade's own directives is refused (`ComponentFirst` would make `@endComponentFirst`).
- **Errors from internal functions** (`@gate`, `@env`, `@if`) are now the directive's own message, without a `` `@gate(…)` failed: `` prefix.
- **`rustblade report`/`migrate --if-directive NAME`** keeps all four directives.

**Like Blade:**
- `@elseif` and `@else` work inside;
- a directive right after a word character stays text (`\B@`);
- lines holding only these directives disappear like `@if`'s (D-8).

**Unlike Blade:** `@endif` doesn't close `@disk`, as with the existing `@can` and `@auth`.

**Tests:**
- **Unit tests** in `custom_directives.rs` cover each form, nesting, no-argument conditions, the function's error, unclosed and stray directives, re-registration as another kind, and the refused name.
- **Laravel conformance:** a new `conditions` page renders byte-identical HTML in Laravel 13.45.0 and RustBlade (25 pages; 9 identical, 9 equal apart from whitespace, 3 equal as parsed HTML, 4 known differences).
- **The suite:** all 408 tests pass, including the `if_directive` doctest; clippy is clean; it builds on Rust 1.85.

**laravel/rust-framework#901**, checked 2026-12-06: open, no reviews or comments. Its CI run is `action_required`: GitHub waits for a maintainer to approve workflows from a first-time contributor. Nothing to do on our side until then.

**Next:** the 0.5 release, once the owner decides on syn 3 (the last open 0.5 item).

---

## 0.5, step 3: benchmarks in CI, the weekly Laravel Rust build, and components again

**Date:** 2026-12-06

**Measuring the noise first.**
- **The run:** a by-hand `Benchmarks` workflow ran the full benchmark on eight runners at once (run 47557200352).
- **The runners:** they got four CPU models: AMD EPYC 7763 (×3), 9V74 (×3) and 9V45 (×1), and an Intel Xeon 6975P-C (×1).
- **Absolute medians** had a coefficient of variation of 11–26%. The worst was 1.84× the eight-run median.
- **Each engine's ratio to MiniJinja**, from the same run, varied far less: 2–11% for runtime templates and 5–17% for compiled ones.
- **The remaining spread follows the CPU model:**
  - `includes` was 1.48× MiniJinja's time on the Xeon, against 1.07–1.32× on the AMD runners;
  - compiled templates were relatively fastest on the 9V45.

**The check:**
- **`bench-report`** (in `rustblade-benchmarks`) reads Criterion's results and computes the ratios. It can merge several runs (the median of each value) and check a run against a baseline. Four unit tests, one of them checking that a uniformly slower machine is not a regression.
- **`benchmarks/baseline.json`:** the merged eight runs.
- **The threshold is 1.35×.** The largest rise of a RustBlade ratio above the eight-run median was 1.29× (`includes`, on the Xeon).
- **What the check catches:** about a 35% relative slowdown or more, not smaller ones.
- **The risk:** a runner type not seen in the eight could fail it without a regression.
- **When it runs:** the `Benchmarks` workflow runs the check on pushes and pull requests that change the code.
- **A new baseline:** run the workflow by hand with mode `noise`. It produces a new baseline as an artifact.
- **Local check:** this machine's last run passes against the CI baseline.

**A finding against the 0.5 target.**
- **On the runners, `components` takes 1.65× MiniJinja's time** (eight-run median; 1.62–1.72× across runners).
- On the development machine it was 1.49×. So the 1.5× target is met on one machine and **not** on GitHub's hardware.
- `loop` (1.03×) and `includes` (1.15×) are within it on both.

**Weekly build against the newest Laravel Rust** (carried over from 0.4):
- **What it does:** a `scheduled.yml` job replaces the adapter's `0.2.0` requirement with the newest stable `laravel-rust` on crates.io, tests `rustblade-laravel` and its example, and opens an issue if they fail.
- **Manual runs:** the trigger now takes `all`, `fuzz`, `conformance` or `laravel-rust`.
- **First run:** by hand, it passed.

**Components again, after that finding:**
- **The profile:** profiled by inclusive time, each component resolved its view from scratch on every use: formatting the candidate names, `ViewName::parse` and the engine's cache. That was about 13% of the benchmark.
- **The change:** the renderer now keeps each component's view by name for the rest of the render, as it does for literal includes.
- **A new test** renders components in a loop (including a view found by the `index` fallback) and checks an error's note from a later iteration.
- **Measured:**
  - development machine, same run: `components` 2.96 → 2.44 ms, 1.18× MiniJinja's time;
  - runners, a second eight-run batch (run 47558699114): 1.33× (1.29–1.41×), against 1.65× before.
- **The target:** 1.5× is now met on both.

**The second batch also re-measured the noise:**
- the largest rise of a RustBlade ratio above its median was 1.25× (`includes` on the Xeon again), under the 1.35× threshold;
- its merged medians are the new `benchmarks/baseline.json`, so a slide back to 1.65× would fail the check.

**The first check against the new baseline failed without a regression.**
- **What happened:** run 47560489403, on commit a14ea9d, which changed only docs and the baseline. `warm/plain/rustblade-compiled` (about 100 ns) came out at 1.59× its baseline on an EPYC 7763; in the 16 noise runs it never rose more than 1.17× above its median.
- **The fix:** the check now skips benchmarks under 1 µs in the baseline (`--min-time 1000`). Those are the three `warm/plain` pages; they stay in the report. A unit test covers the rule.
- **What this shows:** the threshold was chosen from 16 runs and can still be crossed by noise. Any future failure should be re-run before it's believed.

**Checks:**
- all 402 tests pass;
- CI and the benchmark check passed on cdec1cc and c181794;
- on a14ea9d, the benchmark check failed as described above, and CI passed.

**Next:** the remaining carry-overs: `Blade::if`, and following up laravel/rust-framework#901.

---

## 0.5, step 2: includes and components

**Date:** 2026-12-05

**Profiling** (`perf` in Docker, as in step 1):
- **`includes`:**
  - the benchmark's loop body is an include, which may read `loop`, so `loop` was still built for every iteration;
  - building it (a ten-entry map, hashed with SipHash) was about 20% of the time;
  - each include also:
    - parsed its view name;
    - looked the view up in the engine's cache;
    - cloned the view's name onto the view stack;
    - formatted an error note in advance, scanning the source for the line number.
- **`components`:**
  - `malloc` and `free` were the largest costs (about 16%);
  - the attributes were converted to a map twice (for `@aware` and for the view's data), with `camel` run on each name each time;
  - the three candidate view names were formatted even when the first existed;
  - the same error-note formatting as for includes.

**Optimisations:**
1. **`loop` from a prepared map.** `loop` is cloned from a map whose keys are already hashed, and its values are filled in. This adds `Map::values_mut`.
2. **No work done in advance for errors.**
   - The view stack holds `Arc`s instead of cloned names.
   - The "included from" and "in `<x-…>` at" notes are built only when there is an error.
3. **Components:**
   - the view's data is a clone of the `@aware` map (keeping its hashes), with room reserved for the rest, which adds `Map::reserve`;
   - candidate view names are built one at a time;
   - the `attributes` and `slot` keys are allocated once.
4. **A per-render cache for `@include('literal')`.**
   - The first time an include runs, its view is loaded and checked as before. Each later run in the same render reuses it.
   - The cache is keyed by the include's address. The templates whose addresses are keys, here and in step 1's `loop` cache, are kept alive until the render ends, so no other template can take over an address.
   - With `reload` on, an edit made during a render shows from the next render, as it already did for every other view.

**Measured** (same setup; each ratio from one run):

| Warm | 0.4.0 | After step 1 | After step 2 | ÷ MiniJinja, same run |
|---|---:|---:|---:|---:|
| `loop` | 860 µs | 383 µs | 386 µs | 1.13× |
| `includes` | 1.17 ms | 1.15 ms | **585 µs** | 1.36× |
| `components` | 4.46 ms | 3.82 ms | **2.96 ms** | 1.49× |

- **By optimisation:**
  - the prepared `loop` map took `includes` to 884 µs;
  - optimisations 2 and 3 took `includes` to 812 µs and `components` to 3.11 ms;
  - the include cache took `includes` to 581 µs.
- **The target:** 0.5's target of 1.5× MiniJinja's time is met for all three, but `components` only just (1.49×). Noise between runs could put it on either side.
- **Not changed:** the small pages (0.98–1.31×) and compiled templates.

**Tests:**
- A new test renders an include repeated in a loop, with different data on each iteration and at a second call site, and checks the error and its note when a later iteration fails.
- All 397 tests pass, and the conformance, security and equivalence tests are unchanged.
- fmt and clippy are clean.

**Next:** step 3, benchmarks in CI: measure how noisy the runners are, then store a baseline and choose a threshold.

---

## 0.5, step 1: baseline with compiled templates, and the first optimisation

**Date:** 2026-12-05

**Roadmap:** the 0.5 section is rewritten: steps in order, starting from a new baseline, with the items carried over from 0.4 (the upstream PR, a scheduled build against the newest Laravel Rust, the syn 3 decision, `Blade::if`).

**Baseline on 0.4.0:**
- **Compiled templates** are a fourth engine in the Criterion benchmarks: the same seven pages in `benchmarks/templates/compiled/`, and the tests check that all four engines render the same page.
- **Measured** on the same machine and setup as the 2026-12-03 run (`benchmarks/README.md`):
  - compiled templates take 15–55% of MiniJinja's time in every warm scenario, and are the fastest of the four in each;
  - runtime templates take 1.02–1.29× MiniJinja's time on small pages, and 2.16–2.51× on `loop`, `includes` and `components`.

**Profiling** (`perf` in Docker, sampling the loop benchmark through Criterion's `--profile-time`):
- about 44% of the runtime engine's time went to building and dropping the `loop` variable for every iteration: a ten-entry map, hashed with SipHash;
- the benchmark's template doesn't use `loop` at all.

**Optimisation 1: build `loop` only when the body may read it.**
- A walker decides whether a loop body may read `loop`. It errs towards "yes":
  - unrecognised node and expression kinds count as reading it, and so do includes, since an included view sees the caller's variables, as in Blade;
  - component attributes, slot content and nested loops are checked.
- The result is memoised per body.
- Without `loop`, a placeholder keeps nested loops' depth right.
- **A new test checks** `loop` still reaches an included view, `loop.parent` in a nested loop, slot content, and `@if(loop.last)`.
- **Measured, same setup:**

  | Warm | Before | After |
  |---|---|---|
  | `loop` | 860 µs | **383 µs** (−55.6%), now 1.14× MiniJinja's time (target 1.5×) |
  | `components` | 4.46 ms | 3.82 ms (−14.2%), 1.91× |
  | `includes` | 1.17 ms | 1.15 ms, within noise (includes still build `loop`), 2.69× |

- **Noise:** MiniJinja's own `includes` moved 12.5% between runs with no change on its side, which is this setup's run-to-run noise for that scenario. Comparisons use the same run.

**Checks:** all tests pass; fmt and clippy are clean.

**Next:** profile `includes` and `components`, which are still 1.9–2.7× MiniJinja's time.

---

## Laravel Rust 0.2, dependencies, READMEs, and release 0.4.0

**Date:** 2026-12-05

**Laravel Rust 0.2.0:**
- `rustblade-laravel` and the example application now depend on `laravel-rust = "0.2.0"`.
- 0.2.0's upgrade guide lists one breaking change, the `migrations!` macro, which the adapter doesn't use. The adapter needed no code change.
- **Tests pass:** its 17 integration tests, the example's 4 and the doctests.
- **Checked in 0.2.0's source:**
  - it still has no localisation;
  - route-name lookup is still crate-private, which is the subject of the upstream PR, laravel/rust-framework#901.
- **Side effect:** 0.2.0 brings in `multer` 4.0.0-rc.1, a pre-release, through its own requirement.

**Every crate's dependencies,** checked against crates.io:
- every requirement already allows the newest release, except two:
  - MiniJinja 3.1.0: the benchmarks pin 2.24.0 deliberately, because Laravel Rust 0.2.0 still ships it;
  - syn 3.0.10: a major version, so a separate decision; it supports Rust 1.71+, as syn 2 does.
- `cargo update` took the compatible updates, including actix-web 4.21.0.
- **Security:** `cargo deny` then found RUSTSEC-2026-0009 (`time` 0.3.45) and RUSTSEC-2026-0385 (`ctutils` 0.4.2), both from actix-web and Laravel Rust.
  - `time` 0.3.47 needs Rust 1.88, so the workspace's 1.85-aware resolver kept 0.3.45. Both were set to their fixed versions with `--precise`.
  - `time` isn't in the tree of the crates checked on 1.85, and all three minimum-version checks still pass.
  - `cargo deny`: advisories, bans, licences and sources ok.

**READMEs**, all 11 read against the code:
- **The root README:**
  - no longer calls RustBlade "planned";
  - has tested examples for every 0.4 feature (the README test renders them);
  - has current laravel.io numbers, `view!` in the crate list, and SYNTAX no longer "proposed".
- **The crate READMEs:**
  - 0.4 features in the feature lists;
  - the Laravel adapter's compiled-template note (`route()` and the gate work there);
  - a fixed cross-reference;
  - the version tables.
- **The other READMEs:** benchmarks (MiniJinja is still the version Laravel Rust 0.2.0 uses), fuzz (the `migrate` target covers `--compiled`), and the conformance README (its setup, and the fourth known difference, rounding).

**Release 0.4.0:**
- version 0.4.0, the changelog (with "Changed (breaking)" and "Security"), release notes with upgrade steps, and the roadmap refreshed;
- global git identity set to the owner's address.

**Checks:**
- 395 Rust tests pass;
- fmt and clippy are clean;
- the minimum-version checks pass: 1.85, 1.89 (Actix) and 1.99 (Laravel);
- `cargo deny` is clean;
- the public-API listings are current.

**Published:**
- **CI:** green on the release commit `9f7ff68`, all 16 jobs, including semver, public-api and publish-dry-run.
- **Scheduled run:** dispatched before the release, it ran the Laravel conformance comparison and all 6 fuzz targets for 10 minutes each, 7 jobs, all green.
- **crates.io:** all seven crates at 0.4.0, in dependency order. `rustblade-core` and `rustblade-axum` each needed one retry after the usual TLS "unexpected eof"; each time, crates.io was checked before retrying.
- **Checked from outside the repository:** a fresh project with `rustblade = "0.4.0"` from crates.io rendered the conditional operator, `@each`, `route()` and `@can` with a `Gate` correctly.
- **Tag and release:** tag `v0.4.0` points at `9f7ff68`, and the `Release` workflow created the GitHub release.

---

## 0.4, step 5: `route()` through Laravel Rust's handlers, `@can`/`@auth`, `@component`

**Date:** 2026-12-05
**Status:** Done, unreleased. The owner asked for all three remaining options, and to check Laravel Rust's handlers and follow them.

**What Laravel Rust 0.1.4 allows, checked in its source:**
- **Routes are named by their handlers.** An outside engine can't reach the route table during a render:
  - `Context::part` comes from a trait the `laravel` crate doesn't export;
  - a `Template` doesn't carry the table;
  - `Application::routes()` is only reachable after `create()`, which apps that `.run()` never see.
- **The public way is `laravel::url::route(handler, params)`.** It builds the URL from the route table inside a request. `RouteParam` can be implemented for template values; positional parameters are a value or a tuple (at most 4), and named ones are pairs.
- **Authorization:** `request.can(PostPolicy::update, &post).await` is asynchronous and typed, and templates render synchronously, which is why Laravel Rust's own MiniJinja views have no `can()`.
- **`laravel::view::share`** is request-scoped.

**Built:**
- **`rustblade_laravel::RouteHandlers`:**
  - `.add("articles.show", handlers::articles::show)` maps a Blade name to a handler; `BladeEngine::route_handlers` uses it, and `use_in_compiled_templates` makes compiled templates use it too;
  - each name stores a closure calling `laravel::url::route(handler, …)`, so URIs aren't repeated and renaming a handler is a compile error;
  - a template map is a model: `id`, or the `{name:field}` field, as in Laravel Rust's MiniJinja `route()`;
  - `absolute = false` drops the scheme and host.
- **`route()` in compiled templates:**
  - the macro rewrites `route(…)` to `rustblade::__route!`, which accepts one to three arguments as Blade does;
  - parameters are written as Laravel Rust takes them, through `RouteArg`/`RouteArgs`: one value, a tuple, or `[("k", v)]`, with models via `compiled::model`;
  - routes come from `compiled::set_routes`, or from a resolver;
  - a failure is `fmt::Error`, with the message in `compiled::last_error`.
- **`rustblade::Gate`,** for `@can`/`@cannot`/`@canany`, `@auth`/`@guest` and their `@else…` forms, in both modes:
  - the application fills it in Rust before rendering, through `RenderRequest::gate`, `rustblade_laravel::share_gate` (`laravel::view::share`), or `__gate` in `view!`;
  - arguments are wrapped as `Arr::wrap` does and matched by value;
  - an unasked question, or a missing gate, is a render error.
- **`@component`/`@componentFirst` and `@slot`** (block, inline, and with attributes), following Laravel's `ManagesComponents`, in both modes. Compiled `@componentFirst` chooses its view at build time.
- **A fix found on the way:** compiled include and component data couldn't use a Rust keyword as a key, such as Blade's usual `type`. Such keys are now written raw.
- **Migration** converts all of these:
  - runtime and compiled templates for `@can`, `@auth` and `@component`;
  - compiled templates for `route()`: `['k' => v]` becomes pairs, `[a, b]` a tuple, and passing a model gives a warning.

**Checks:**
- **Laravel conformance:** 24 pages; 8 identical, 9 equal apart from whitespace, 3 equal as parsed HTML, and the same 4 known differences.
  - `gate` is **byte-identical**: Laravel's `Gate::define` and a signed-in `GenericUser` on one side, the same answers in a `Gate` on the other.
  - `directive-component` differs only by one blank line.
- **Real Laravel Rust app:** `route()` through handlers, in and outside a request.
  - Finding: Laravel Rust encodes a query-string space as `+` (Laravel: `%20`). It's documented, because these are Laravel Rust's routes.
  - A handler that shares a `Gate` renders `@auth`/`@can`.
- **Compiled equivalence:** `route()`, the gate directives and `@component` give the same HTML in both modes.
- **Full suite:**
  - 395 Rust tests pass, 0 fail;
  - fmt and clippy are clean;
  - MSRV 1.85 passes;
  - the fuzz targets type-check;
  - the public-API listings only grow.
- **laravel.io** (four directives registered): runtime `report` gives **597** manual items (647 before this step, 793 at 0.3.0); `--compiled` gives **337**, below the 0.4 target of 500.

---

## 0.4, step 4: the rest of the roadmap's 0.4 items

**Date:** 2026-12-04
**Status:** Done, unreleased, except what's noted. The owner asked to continue with the rest of 0.4, as close to Laravel Blade as possible.

**Checked first, from source:**
- **Laravel Rust 0.1.4 has no localisation:** no translator and no locale API. So `@lang`/`@choice`/`__()` weren't built; the roadmap made them conditional on it.
- **Laravel Rust's authorization is typed Rust,** with policies as functions on concrete types, and offers no template-level `can()`, not even to its MiniJinja views. So `@can`/`@auth` stay out, as the roadmap says.
- **laravel.io's manual items** are mostly method calls on models (D-6), `@can` (66), `@component`/`@slot` directives (52) and class components (111). `@each`, `@env` and the section endings don't appear there.

**Built:**
- **`@each`** (runtime and compiled), following Laravel's `Factory::renderEach`:
  - each item renders in a scope of its own: `key`, the item and shared data;
  - the empty view, or `raw|` text, which must be a literal because it isn't escaped.
- **`@env`/`@production`** (runtime and compiled):
  - Laravel's `app()->environment()` with `Str::is` wildcards; `@else`/`@elseif` work inside;
  - runtime: `Builder::environment`, else `APP_ENV`, else `production`; the adapter sets it from `app.env`;
  - compiled: `compiled::set_environment`.

  It's represented as an `@if` on an internal `@env` call, so `rustblade-core`'s exhaustive `Test` enum is unchanged and the API stays compatible.
- **`@stop`/`@append`/`@overwrite`,** following Laravel's `ManagesLayouts`: `@stop` is `@endsection`; `@append` concatenates; `@overwrite` replaces, even a child's section when it's in the layout. Compiled templates take `@stop` and reject the other two with a reason, since their sections are resolved at build time.
- **Compiled `@aware`:** each component binds its passed attributes, and nested components read the nearest one, as Blade's component stack does. Order: own attribute, then an enclosing component's (cloned), then the default.
- **Compiled slot attributes:** named slots are `compiled::Slot` (content plus `attributes`, dereferencing to `Html`). Before this, the macro dropped slot attributes silently.
- **Dynamic components in compiled templates:** rejected with a reason. A compiled component is type-checked at build time, so it must be known then.
- **Migration:**
  - all of the above convert in runtime migration;
  - under `--compiled`, `@env` patterns become Rust strings, and `@aware` and slot attributes convert;
  - `@append`/`@overwrite` stay TODOs in compiled.

**Checks:**
- **Laravel conformance:** 22 pages; 7 identical, 8 equal apart from whitespace, 3 equal as parsed HTML, and the same 4 known differences.
  - New pages: `each-env` (**identical**), `section-ends`, `aware-slots`.
  - Found on the way: Blade compiles `</x-slot>` to ` @endslot`, so text glued after it (`</x-slot>Body`) breaks the slot in Blade (`$title` stays a string). RustBlade doesn't copy this, and it's documented.
- **Compiled equivalence:** `@each`, `@env`/`@production`, `@stop`, `@aware` and slot attributes give byte-identical HTML with both engines. A `compile_fail` doctest checks `@each`'s isolation, and I confirmed the compiler error names the hidden variable.
- **Full suite:**
  - 380 Rust tests pass, 0 fail;
  - fmt and clippy (all features) are clean;
  - MSRV 1.85 passes;
  - the fuzz targets type-check;
  - the public-API listings only grow.

**0.4 acceptance, as measured:**
- the target of fewer than 500 manual items on laravel.io is **not met**: runtime `report` gives 692 (with its four directives registered), and `--compiled` gives 569;
- the owner's projects weren't checked (not in this environment).

---

## 0.4, step 3: custom directives (R-6)

**Date:** 2026-12-04
**Status:** Done, unreleased, for runtime templates.

**The decision.** laravel.io's own `Blade::directive`s set a variable for the layout rather than printing:
- `@title` (29 uses), `@canonical` (5) and `@shareImage` (1) compile to `<?php $title = … ?>`;
- package directives print (`@svg`, 11 uses).

The owner chose to support both kinds.

**Implemented:**
- **`rustblade-core`:**
  - `CustomDirectives` and `CustomKind` (`Output`, `Assign`);
  - `lexer::tokenize_with` and `parser::parse_with`;
  - `Node::Custom`.

  As in Blade, `@name` is a directive only when it's registered, and otherwise text; `@@name` escapes it. An assigning directive is structural, so its line is removed (D-8). Blade's own names can't be registered.
- **`rustblade`:**
  - `Builder::directive(name, fn)`: `@name(args)` prints the result as `{{ }}` does;
  - `Builder::assign_directive(name, variable)`: `@name(value)` binds the variable in the current scope.

  The renderer runs a child template before its layout, and includes see the caller's bindings, so the variable reaches both, as in Blade through `get_defined_vars()`.
- **`rustblade-cli`:**
  - `report`/`migrate --directive NAME` keep registered directives and translate their arguments;
  - `Options { target, directives }` replaces the `Target` parameter of the unreleased `*_with` functions.

**Checks:**
- **Unit and integration tests:** 5 new tests in `tests/custom_directives.rs` (escaping, trusted HTML, no-argument calls, errors, layout plus include visibility, unregistered names staying text, the built-in-name guard), and a migration test.
- **Laravel conformance:** a new `directives` page. Laravel registers `@title` (assigning) and `@shout` (printing) with `Blade::directive`, and the runner registers the same in Rust. It is equal apart from whitespace (D-8). The full run is 19 pages: 6 identical, 6 whitespace only, 3 equal as parsed HTML, and the same 4 known differences.
- **laravel.io** with `--directive title --directive canonical --directive shareImage --directive svg`:
  - 38 of their 46 uses convert, and warnings go from 52 to 6;
  - manual items go from 688 to 696, because 8 directive uses whose arguments call methods, concatenate or interpolate were warnings before and are now counted as manual work. Before, they would have printed as text.
- **Full suite:**
  - 371 Rust tests pass, 0 fail;
  - fmt and clippy are clean;
  - MSRV 1.85 passes;
  - the fuzz targets type-check;
  - the public-API listings were regenerated. Every change is an addition, except the reworked, unpublished `*_with` signatures.

**Not done:** custom directives in compiled templates (they call Rust functions instead), and `Blade::if`.

---

## 0.4, step 2: `route()` (R-7) and the conditional operator (R-2)

**Date:** 2026-12-04
**Status:** Done, unreleased. The owner asked to continue 0.4 and to keep everything as close to Laravel Blade as possible.

**`route()` (R-7):**
- `rustblade::Routes` holds named routes in Laravel's URI syntax.
  - `Builder::routes` registers the `route(name, parameters = [], absolute = true)` helper.
  - `BladeEngine::routes` does the same in the Laravel Rust adapter, with absolute URLs on the request's origin (`laravel::url::to`).
- **The URL generation is a port of Laravel 13.45's `RouteUrlGenerator`,** function by function: `formatParameters`, `replaceNamedParameters`, `replaceRouteParameters`, `getRouteQueryString` (`http_build_query`, RFC 3986), `rawurlencode` plus `$dontEncode`, and the error messages.
  - Porting it exactly kept one quirk. `getOptionalParameterNames()` returns null values, so `isset` is false and optional parameters count as required when positional values are matched. That's why `/archive/{year?}/{month?}` with `[2024]` gives `/archive/2024`.
- **Why a registered route map:** Laravel Rust names routes by handler (`posts::show`) and keeps its name lookup `pub(crate)`. Laravel Rust 0.1.4's source shows this: `RouteTable::destination_named` is crate-private.
- **Checked against Laravel:** `crates/rustblade/tests/routes` has 10 routes and 43 cases, covering named, positional, optional and `{name:field}` parameters, models, query strings, encoding, relative URLs and errors. `laravel.php` asks Laravel 13.45 for each, and all 43 match.
- **Adapter test:** a real Laravel Rust app renders `route()`, both outside a request (`APP_URL`) and in one.
- **Documented differences** (`docs/COMPATIBILITY.md` §4, item 11):
  - a model passed directly goes in a list (`[article]`), which `migrate` writes;
  - a map inside the parameters is read as a model, so a nested query array must be a list or flat keys;
  - domain routes, `URL::defaults` and signed URLs aren't supported.

**The conditional operator (R-2):**
- `a ? b : c` and `a ?: b` (also `? :`) in runtime templates, as a new `Expr::Conditional`. This is an addition: `Expr` is `non_exhaustive`.
- **PHP 8's rules:**
  - looser than `??`;
  - the middle operand may be any expression;
  - `?:` chains;
  - `a ? b : c ? d : e` is an error that asks for parentheses.
- Only the chosen branch is evaluated.
- **Checked against Laravel:** a new conformance page (`ternary`) with nested, short and `??`-mixed forms is **byte-identical** with Laravel 13.45. The full run is 18 pages: 6 identical, 5 equal apart from whitespace, 3 equal as parsed HTML, and 4 known differences, the same as before.

**Migration:**
- `route()` and PHP's conditional now convert in runtime migration.
  - `route('x', $model)` becomes `route('x', [model])`, following `Arr::wrap`.
  - `report` warns where the wrapped value is a variable, in case it holds an array of parameters.
- **laravel.io, runtime `report`:** 793 manual items at 0.3.0, 719 with `route()`, and **688** with the conditional. Most remaining `route()` calls pass a method result (`$article->slug()`), which runtime templates don't run (D-6).

**Checks:**
- 363 Rust tests pass, 0 fail;
- fmt and clippy (`-D warnings`, all features) are clean;
- the MSRV checks pass on 1.85;
- the public-API listings were regenerated, and every change is an addition.
- A test-only fix: in the full workspace, another crate enables serde_json's `arbitrary_precision`, so the route test reads JSON numbers in that form too.

**Open for R-6 (custom directives):** laravel.io's own `Blade::directive`s don't print anything. `@title` (29 uses), `@canonical` (5) and `@shareImage` (1) each set a PHP variable for the layout (`<?php $title = … ?>`), so "map `@name(args)` to a helper" wouldn't cover them. This needs the owner's decision.

---

## 0.4, step 1: migration to compiled templates (R-9)

**Date:** 2026-12-04
**Status:** Done, unreleased. The owner approved R-9 and asked to start 0.4.

**Implemented:**
- **`rustblade migrate --compiled` and `rustblade report --compiled`** write and report on templates for `view!`, whose expressions are Rust (`docs/MIGRATION.md`, "Migrating to compiled templates").
  - **What converts:**
    - method calls (snake_case names) and arithmetic;
    - concatenation (as `format!`) and the ternary (as `if … else …`);
    - `null` (as `None`), `isset`/`empty`;
    - `@isset` (as `if let Some`) and `@empty`;
    - include data (as `{ name: value }`), and `@class` and attribute-bag arrays (as tuples);
    - `@csrf` (as Laravel's hidden field reading `csrf_token`).
  - **Checked before writing:** every translation is parsed as a Rust expression with `syn`.
  - **Kept as TODOs, with reasons:** what compiled templates don't support, and what has no Rust translation (`??`, `?->`, PHP functions, Laravel helpers, keyed arrays elsewhere).
  - **Runtime output is unchanged**, as the existing snapshots show.
- **Fix in compiled templates (from 0.3.0):** in a template that uses `@extends`, code outside the sections, such as a `@push`, was dropped. The template now runs in source order before its layout, as in Blade and the runtime engine. The end-to-end test found it; a regression test compares the result with the runtime engine.

**Checks:**
- **End to end** (`crates/rustblade/tests/migrated`): Blade views with a layout, a partial, a component, method calls, a ternary, concatenation, arithmetic, `@isset`, `@switch`, `@csrf` and `@method`.
  - `migrate --compiled` converts them with no TODO.
  - `view!` renders them with Rust types that mirror the PHP classes.
  - The HTML equals Laravel 13.45.0's (PHP 8.5.13) apart from whitespace (D-8).
  - A CLI test keeps the committed `.blade.rs` files equal to the migrator's output.
- **laravel.io** (136 views, commit `8a95a7a`): `report` gives 1,133 converted and 793 manual; `report --compiled` gives 1,353 converted and **573 manual**. The largest remaining groups are `route()` (154) and probable class components (111).
- **Full suite:**
  - 354 Rust tests pass, 0 fail;
  - fmt and clippy (`-D warnings`, all features) are clean;
  - CI's MSRV checks pass on Rust 1.85, now including `rustblade-macros`;
  - the public-API listing for `rustblade-cli` was regenerated, and every change is an addition.
- **Fuzzing:** the `migrate` fuzz target now covers the compiled target too. It hasn't been run locally; the nightly scheduled run will.

---

## Release 0.3.0

**Date:** 2026-12-04
**Status:** Published. All seven crates are on crates.io at 0.3.0, including the new `rustblade-macros`. The tag `v0.3.0` points at the release commit `4712158`, and the `Release` workflow created the GitHub release.

**In the release:**
- compiled templates (R-8, `view!` and `#[derive(Template)]`);
- every README updated for 0.3, with compiled-template examples for the Axum, Actix Web and Laravel Rust adapters, compiled as doctests;
- the roadmap rewritten from where 0.3.0 stands. The plan is renumbered (0.4 migration gaps, 0.5 performance, 0.6 tooling, 0.7 security review and release candidate), and there's a new decision for the owner, R-9: migrate to compiled templates.

**Checks:**
- CI on the release commit: 16 of 16 jobs passed.
- The same TLS `unexpected eof` dropped four uploads (`rustblade-core` once, `rustblade-actix` twice, `rustblade-laravel` once), and each succeeded on a retry. `RELEASING.md`'s retry loop handled it.
- crates.io serves each crate's own README at 0.3.0.
- **From outside the repository,** a new project with `rustblade = { version = "=0.3.0", features = ["derive"] }` rendered a file-based `view!`:
  - a layout, and a `@push` from the child into a `<head>` stack;
  - a component with a merged class and a slot;
  - an iterator chain with a closure inside `{{ }}`.

  The output was as expected.
- **After the release,** the CI semver check no longer excludes `rustblade-macros`, which now has a published baseline.

---

## R-8 phase 2: `view!`, components, stacks, `@switch`, fragments

**Date:** 2026-12-04
**Status:** Done, unreleased.

**The owner's feedback** on phase 1: the per-template struct (`#[derive(Template)]`) isn't how Blade feels. The hope was for Rust expressions the way Blade handles PHP.

**The answer:** `rustblade::view!("users.index", users = &users, title)`, Blade's `view('…', compact(…))` at the call site.
- There is no struct; variable types are inferred.
- `{{ }}` takes any Rust expression.
- The only unavoidable difference from Blade is compilation: a template change needs a rebuild.
- The derive stays as the typed alternative, on the same code generation.

**Phase 2, for both forms:**
- **`@switch`:** a `match` with Rust patterns, where adjacent cases share a body.
- **Stacks:** `@push`, `@prepend`, `@pushOnce`, `@prependOnce`, `@pushIf`, `@stack` and `@once`. Positions are recorded in the output buffer and filled in after the render, so data can't forge them.
- **`@class`/`@style`** (Rust tuples), **`@json`/`@js`** (the runtime's serializer), and **fragments**.
- **Components:**
  - `@props` with Rust defaults, and an attribute bag with Blade's merge and print rules;
  - literal `&` attributes treated as markup, as at runtime;
  - named slots, with optional slots when guarded by `@isset`;
  - **isolation enforced at compile time**: reading a caller variable is an error that names it.

**Checks:**
- 339 Rust tests and the doctests pass.
- **Equivalence tests** render the same pages with `view!` and the runtime engine and require byte-identical HTML:
  - stacks, `@switch` for four roles, `@json` and a fragment;
  - components, written once in each syntax, with bag merging, literal markup, named and optional slots;
  - `view!` against the derive on the layout chain.
- Compile errors were checked by hand in a scratch crate: a caller variable in a component, `loop` outside a loop, and a missing component each give a located message.
- Clippy asked for `into_*` names to take `self`, so the public trait became `ToAttrValue::to_attr_value`.

---

## R-8: compiled templates, phase 1

**Date:** 2026-12-04
**Status:** Done, unreleased.

**The owner's question:** Blade allows any PHP in `{{ }}`; how does RustBlade do that? Answer: only by compiling. PHP runs because Blade compiles to PHP; Rust can't run code at render time, and an LSP helps write code but can't run it. The owner chose opt-in compiled templates beside the runtime engine (R-8; SYNTAX D-11; ARCHITECTURE A14).

**What was built:**
- **A new crate, `rustblade-macros`,** with `#[derive(Template)]`, re-exported by `rustblade` behind the `derive` feature.
- **The `rustblade::compiled` support module.**
- **Reuse of the runtime engine's front end:** the macro reads templates with `rustblade-core`'s lexer, so the syntax and the whitespace rule are the same as at runtime.
- **Code generation:**
  - bare field names become `self.field`, and `loop.x` becomes `r#loop.x`;
  - loops and `if let` borrow places and consume computed values;
  - includes and `@extends` chains are inlined, with section definitions resolved most-derived first and `@parent` expanded at build time.
- **Safety moved to compile time:** `{!! !!}` only compiles for `Html` (an `IsHtml` bound with a custom message), and `{{ }}` escapes any `Display` value while printing `Html` as is.

**Checks:**
- **Tests:** 334 Rust tests and the doctests pass.
- **`crates/rustblade/tests/compiled.rs`:** expressions, conditions, loops, layouts, and an **equivalence test** in which the same three-level layout chain, with an include and `@forelse`, is rendered by both engines with several users, one and none. The HTML is byte-identical.
- **`compile_fail` doctests:** `{!! &str !!}` fails with E0277 ("`str` isn't trusted HTML"), and an echo of a non-`Display` value with E0599.
- **Template errors** name the file, line and column; an unclosed `@if` and a component are both rejected.
- **Toolchain and dependencies:** Rust 1.85 builds with `derive`, and `cargo deny` passes with `syn`, `quote` and `proc-macro2`.

**Mistakes caught by the tests:**
- **Test templates:** some had directives glued to words (`guest@endunless`), which are text by Blade's rule, and several expected outputs were miscounted. The engine was right each time.
- **`@if(let Some(n) = field)` moved out of `self`.** It now borrows places, as Rust match ergonomics would.
- **`@empty(x)` ended a `@forelse`.** It's Blade's conditional, so it's now rejected, as at runtime.
- **A layout's `@show` default printed empty** when the child didn't define the section. It's now the lowest definition, and what `@parent` refers to.

**Phase 2 (not started):**
- components;
- stacks;
- `@class`, `@style`, `@json` and `@js`;
- `@switch`;
- fragments.

---

## Release 0.2.1

**Date:** 2026-12-03
**Status:** Published. A documentation-only release, so each crate's crates.io page shows its own README. All six crates are at 0.2.1. The tag `v0.2.1` points at `db65a73`, and the `Release` workflow created the GitHub release.

**Checks:**
- CI on the release commit: 16 of 16 jobs passed. That includes `cargo semver-checks`, which confirms no API change and so a correct patch version.
- `rustblade-laravel` needed one retry for the same TLS `unexpected eof` seen in 0.1.0; the other uploads went through first time.
- crates.io serves each crate's own README, checked through the crates.io API for all six.

**Also fixed in this release:** the repository README's status line and install snippet still said 0.1, which I had missed in the 0.2.0 release. It now says 0.2.1 and `rustblade = "0.2"`.

---

## Release 0.2.0

**Date:** 2026-12-03
**Status:** Published. All six crates are on crates.io at 0.2.0. The tag `v0.2.0` points at the release commit `aa71abd`, and the GitHub release was created by the `Release` workflow on its first run.

**Steps (`RELEASING.md`):**
1. CI on the release commit: 16 of 16 jobs passed.
2. Published in dependency order with a fresh target directory and `CARGO_HTTP_MULTIPLEXING=false`. No upload failed and nothing was rate-limited: these were updates, not new crates.
3. `--allow-dirty` was passed only because of an untracked, empty file in the repository root, `New Text Document.txt`. It is outside every crate, so it isn't in any package.
4. Checked from outside the repository: a new project with `rustblade = "=0.2.0"` from crates.io rendered Rust methods, `format("{:>8.2}")`, `join` and escaping as expected. It also built a `Map`, and calling the 0.1 helper `upper` failed with the replacement named.

**Corrected before publishing:** the first draft of the upgrade notes said `rustblade check` finds the old helper names. It can't, because `check` only parses and an unknown helper is a render-time error. The notes give a `grep` command instead, tested on sample views.

---

## 0.2 work (unreleased)

**Date:** 2026-12-03
**Status:** Done; not published. The version is 0.2.0 in the manifests. The owner chose to wait and release 0.2 as a whole.

**Work, as planned in `docs/ROADMAP.md` 0.2:**
- D-10 (above);
- `Map` as RustBlade's own type;
- `docs/API.md` with generated listings checked in CI;
- `cargo semver-checks` in CI;
- a publish dry run in CI;
- a `Release` workflow;
- scheduled conformance and fuzzing;
- `RELEASING.md`;
- decisions R-3, R-4 and R-5 (ARCHITECTURE A9–A13);
- issue templates.

**Checks:**
- **CI** [run 47075294532](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/47075294532): all 16 jobs passed, including the new semver, public-API and publish-dry-run jobs.
- **Scheduled workflow, started by hand** [run 47075761192](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/47075761192): the Laravel conformance run and all six fuzz targets (10 minutes each) passed on GitHub's runners.
- **`cargo semver-checks` against 0.1.0** reports no Rust API break for `rustblade`. A probe on a scratch copy, renaming a public method, was detected, so the tool works. The `Map` change is invisible to it, because it was a type alias before, so the changelog lists it by hand.
- **Not yet run:** the `Release` workflow. It runs when the `v0.2.0` tag is pushed.

---

## Decision D-10: Rust features instead of PHP functions

**Date:** 2026-12-03
**Status:** Done, unreleased (in `[Unreleased]` for 0.2, because it breaks 0.1 templates).

**Owner's decisions:**
- templates use Rust std methods (`name.to_uppercase()`, `items.len()`);
- `number_format` migrates to Rust's `format('{:.2}', x)` with a warning;
- PHP functions with no Rust std equivalent become TODOs.

**Evidence that drove the warning.** Before deciding, I compared Rust's `{:.N}` with PHP's `number_format` on the 4,440 PHP 8.5 results:
- 38 of 2,243 comparable float cases (1.7%) print different digits, among them `2.675` → `2.67` (PHP `2.68`) and `2.5` → `2` (PHP `3`);
- Rust std has no thousands separator.

**What changed:**
- `rustblade-core/src/std_methods.rs`: each method calls the std method it is named after.
  - Unit tests compare each method with the std call on the same input.
  - What Rust wouldn't compile, such as `round()` on an i64, is a render error.
- `rustblade/src/format.rs`: `format(spec, args…)`. `tests/format.rs` compares more than 400 spec and value pairs with the real `format!` macro.
  - The test found one wrong assumption of mine: std zero-pads NaN and infinity (`00000NaN`).
- Removed:
  - the 0.1 helpers `upper`, `lower`, `length` and `number_format`;
  - the `.length` pseudo-property;
  - the PHP `number_format` port and its fixture.

  Old names fail with an error that names the replacement.
- `rustblade migrate`: PHP functions map to Rust methods only where the meaning matches.
  - `strtoupper` maps to `to_ascii_uppercase()`, since it changes only ASCII letters since PHP 8.2; `mb_strtoupper` maps to `to_uppercase()`.
  - Warnings are reported at the construct for `number_format(x, d, '.', '')`, `trim`, `round`/`floor`/`ceil`, `min`/`max` and `implode`.

**Checks:**
- 317 Rust tests pass.
- The Laravel conformance run (17 pages):
  - the new `strings` page, with PHP string functions converted to Rust methods and Unicode input, is byte-identical with Laravel 13.45;
  - `numbers` is identical;
  - `rounding` shows the documented difference (`1.01 2.68 3` in Laravel, `1.00 2.67 2` in RustBlade).

**Effect on real views:**

| Views | Before | After |
|---|---|---|
| laravel.io | 1,132 convert, 794 manual | 1,133 convert, 793 manual |
| owner's project A | 61 convert, 31 manual | 49 convert, 43 manual |

Project A's `number_format($x, 2)` calls use thousands separators, so they are TODOs now, as decided.

---

## Release 0.1.0

**Date:** 2026-12-03
**Status:** Published. All six crates are on crates.io at 0.1.0: `rustblade-core`, `rustblade`, `rustblade-axum`, `rustblade-actix`, `rustblade-laravel` and `rustblade-cli`. The git tag `v0.1.0` points at the release commit `e046f69`.

**Checks:**
- Before uploading, `cargo package` built every crate from its packaged files.
- After publishing, a new project outside this repository depended on `rustblade = "0.1.0"` from crates.io and rendered a template with a loop, `@class`, escaping and `number_format` as expected.

**Problems on the way, for the next release** (`docs/ROADMAP.md` 0.2 turns these into `RELEASING.md`):

1. **Stale package build.** Verifying `rustblade` failed against an old build of `rustblade-core` 0.1.0 left in the cached target directory by the Milestone 8 packaging run. Cargo treats registry crates as immutable, so it never rebuilt it. Fix: package and publish with a fresh `CARGO_TARGET_DIR`.
2. **crates.io needs a verified email** on the publishing account. The owner verified one.
3. **TLS failures on upload** (`unexpected eof while reading`) from cargo inside Docker, while `curl` from the same container worked. Fix: `CARGO_HTTP_MULTIPLEXING=false` and retrying. `rustblade-laravel` still needed one retry.
4. **The rate limit on new crates.** The sixth new crate in a short period got `429`; `rustblade-cli` was published when the limit lifted, about ten minutes later.

The token was read inside the container from the owner's credentials file and never printed or written to the repository.

---

## Trial on real Laravel views

**Date:** 2026-12-03
**Status:** Done. The owner asked to try RustBlade on a real Laravel project before publishing. All 13 CI jobs passed on the fixes ([run 47061215282](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/47061215282)).

**What was run.**

- `rustblade report`, `migrate` and `check` on three view directories:
  - [laravel.io](https://github.com/laravelio/laravel.io) at commit `8a95a7a`, 136 views;
  - two of the owner's own projects, 7 views and 2 views. They were read from copies and nothing was written into them. Only counts are recorded here.
- A comparison with real Laravel (`laravel/framework` 13.45.0, PHP 8.5): the same views rendered by Laravel and, after `rustblade migrate`, by RustBlade. It is now `tests/laravel-conformance/run.sh`.

**Results.**

| Views | Before the fixes | After |
|---|---|---|
| laravel.io (136 files) | 1,086 constructs convert, 840 manual | 1,103 convert, 823 manual |
| owner's project A (7 files) | 46 convert, 46 manual | unchanged |
| owner's project B (2 files) | 9 convert, 9 manual | unchanged |

- No crash or hang on any file.
- Every laravel.io view that converted fully also parses. All of the owner's views keep at least one TODO, so `check` correctly fails them until they are finished.
- Comparison with Laravel, 14 pages: 3 byte-identical, 5 equal apart from whitespace (D-8), 3 equal as parsed HTML, and 3 with documented differences (`docs/COMPATIBILITY.md` §4, items 7–9).

**Bugs found and fixed**, each with a regression test:

1. **Literal text in component attributes was escaped twice.** `<x-a title="Tom &amp; Jerry">` printed `Tom &amp;amp; Jerry` through `{{ attributes }}`, and a trusted-HTML echo in an attribute was escaped. Laravel keeps literal text as written and escapes only echoes; RustBlade now does too, and trims printed values as Blade does.
2. **`migrate`: trailing commas.** `@props(['article', ])` (11 laravel.io files) was refused.
3. **`migrate`: chained bag methods.** `$attributes->class([...])->merge([...])` was refused as "PHP on application data".
4. **`check`: false warning.** `<p>{{ $key }}={{ $value }}</p>` was flagged as an unquoted attribute.

**Gaps closed:**

- `@extends('layout', [data])`, which Blade supports, now works in RustBlade too.
- `isset()`/`empty()` inside expressions now convert.
- `check` now explains a parse error on a line that still has a `RUSTBLADE-TODO`.

**What still blocks a full migration**, counted across the three codebases after the fixes:

| Blocker | Count | Remedy |
|---|---:|---|
| `route('name')` | 145 | Laravel Rust keeps route-name lookup internal, so the adapter can't offer it (SYNTAX §5.10). Pass URLs from Rust. |
| method calls on application data | 256 (253 on laravel.io) | By design (D-6). |
| class components | 111 on laravel.io | Need a Rust `Component` each. |
| `@can`/`@auth` | 85 | Use booleans from Rust. |
| `@component`/`@slot` directives, including mail markdown | 66 | Not supported; use `<x-…>` components. |
| `asset()`, `number_format()`, `config()` | 21, 18, 11 | Added as helpers afterwards (below). |

**Recommendation before publishing:** none of these is a correctness problem. The two decisions that most affect real projects are `route()`, which belongs upstream in Laravel Rust, and helpers for `asset`/`number_format`/`config`, which could ship in `rustblade-laravel`. Both are additions and can follow 0.1.

### Follow-up: `asset`, `number_format` and `config`

The owner asked for these three helpers. Laravel Rust's own template engine has none of them, so each is defined from its source:

- **`number_format`** is built into `rustblade`, because it needs no framework. It is ported from PHP 8.5's `ext/standard/math.c`: the integer path, `_php_math_round` with its correction for values such as `0.285`, and `printf`'s 318-digit precision cap.
  - `tests/fixtures/number_format/generate.php` ran real PHP 8.5.13 over 4,440 cases: edge cases, separators, numeric strings, and seeded random values.
  - The first run of the port differed on 19 cases, all negative zero, which PHP prints as `0`. After the fix, all 4,440 match.
  - Deliberate differences: `null` is an error rather than PHP's deprecated `0`, and more than 1,000 decimals is an error rather than a huge allocation.
- **`asset(path)`** is `laravel::url::to(path)`. Laravel Rust serves `public/` at the root and has no `ASSET_URL`, so this is PHP Laravel's `asset()` without `ASSET_URL`.
- **`config(key, default)`** reads only `app.name`, `app.url`, `app.env` and `app.debug`. Laravel Rust's configuration is a typed struct that also holds `APP_KEY`. Any other key returns the default, or an error listing the readable keys. The integration test checks that `config('app.key')` fails.

**Effect on the same views:**

| Views | Convert | Manual |
|---|---|---|
| laravel.io | 1,103 → 1,132 | 823 → 794 |
| owner's project A | 46 → 61 | 46 → 31 |
| owner's project B | unchanged | unchanged |

The Laravel conformance run gained a `numbers` page, which is byte-identical to Laravel's output.

---

## Milestone 8 — Quality and release preparation

**Date:** 2026-12-03
**Status:** Complete. All 13 jobs passed in GitHub Actions [run 46994024215](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46994024215), including dependency review, the benchmark build, the fuzz build and the tests on Ubuntu, Windows and macOS. **Not released.** Releasing needs owner actions (below), and the project is not labelled 1.0.

**Decisions taken without the owner.** The owner asked me to continue autonomously with the recommended approach. Each decision is reversible:

1. **Benchmarks compare equal work, and the tests prove it.**
   - Each scenario is written for each engine.
   - A test asserts that all engines render the same page (after normalising whitespace and entity spelling), and checks each page's content.
   - Data is converted in advance for every engine, so serde isn't measured.
   - rustlavel-view has no components, so it is left out of that scenario rather than approximated.
2. **MiniJinja 2.24.0 is pinned**, the version Laravel Rust 0.1.4 resolves to, because the spec's comparison is with what Laravel Rust ships.
3. **One benchmark-driven optimisation only:** the `loop` field names are allocated once (−16% on the loop benchmark). The rest of the gap to MiniJinja is reported as measured, not optimised, per "do not optimise prematurely".
4. **Fuzzing runs locally.** CI only builds the fuzz targets, because shared runners make fuzzing time-boxed and noisy. Runs are recorded below.
5. **cargo-deny over cargo-audit:** it covers advisories, licenses and sources in one tool. Every license in the tree was reviewed and listed explicitly; all are permissive.
6. **Patched dependencies pinned above the MSRV-aware resolver's choice.** `time` 0.3.47 and `ctutils` 0.4.4 are used only by crates whose minimum Rust is 1.89 or higher, and `rustblade-actix` was re-checked on 1.89.
7. **No security contact invented.** The root `SECURITY.md` marks the private channel as pending the owner.

### Implemented

- **`benchmarks/`** (`rustblade-benchmarks`, unpublished, Rust 1.88):
  - Criterion warm benchmarks for plain HTML, interpolation, conditionals, a 1,000-row loop, 1,000 includes, layout inheritance and 1,000 nested components;
  - cold-compilation benchmarks;
  - equivalence tests;
  - `benchmarks/README.md`, with the results and reproduction steps.
- **`fuzz/`:** six cargo-fuzz targets (`parse`, `expression`, `render`, `escape`, `view_name`, `migrate`) and `fuzz/README.md`.
- **CI:** dependency review (`cargo-deny-action`), benchmark compilation, and a nightly build of the fuzz targets.
- **Docs:**
  - the security review (`docs/SECURITY.md` §11–14), with corrected claims;
  - root `SECURITY.md`;
  - `deny.toml`;
  - `docs/RELEASE-NOTES.md` (draft 0.1.0);
  - CONTRIBUTING (fuzzing, benchmarks, dependency checks, MSRVs per crate).

### Measured benchmark results

One run, i9-11900H, Docker on WSL2, rustc 1.100.1; the full table is in `benchmarks/README.md`.

| Scenario | RustBlade | MiniJinja | rustlavel-view |
|---|---:|---:|---:|
| warm `loop` (1,000 rows) | 869 µs | 349 µs | 875 µs |
| warm `components` (1,000) | 4.33 ms | 2.07 ms | — |
| warm `interpolation` | 3.79 µs | 3.56 µs | 3.44 µs |

RustBlade is slower than MiniJinja in every warm scenario. Cold parsing is 6% to 38% slower than MiniJinja.

### Fuzzing

nightly 2026-12-01, `-O`, 120 s per target.

| Target | Executions | Result |
|---|---:|---|
| `parse` | 1,044,659 | no finding |
| `expression` | 909,341 | no finding |
| `render` | 693,048 | no finding |
| `escape` | 1,391,665 | no finding |
| `view_name` | 8,217,195 | no finding (run after fixing a malformed first version of the target) |
| `migrate` | — | **hang found** (below); after the fix, 480,787 executions with a 10 s per-input timeout and no finding |

### Bugs found and fixed (each with a regression test)

1. **`rustblade migrate` looped forever** on a component tag containing a vertical tab. Two separator checks disagreed (`is_ascii_whitespace` against `char::is_whitespace`). Found by the `migrate` fuzz target. Test: `tags_with_unusual_whitespace_terminate`.
2. **`rustblade migrate` wrote through symbolic links** at a target path: with `--force`, and for a dangling link always. Found in the security review. Test: `migrate_never_writes_through_a_symbolic_link` (Unix).
3. **Two advisories in the lockfile** (`time`, `ctutils`). Found by cargo-deny, fixed by updating.
4. **Benchmark data depended on serde_json features.** In a full-workspace build, Laravel Rust turns on `arbitrary_precision`, and MiniJinja then printed serde_json's private number wrapper. Caught by the equivalence test; the benchmark data is now typed structs.

   Not a RustBlade bug, but a pitfall for applications that pass `serde_json::Value` to MiniJinja alongside Laravel Rust. RustBlade's own `to_value` handles `arbitrary_precision` numbers, as since M1.
5. **Documentation claims corrected:**
   - `rustblade check` doesn't report `RawOutput::AllowStrings`;
   - the security test file paths were wrong;
   - "slower in every scenario" was checked against each run's confidence intervals and re-stated from the final numbers.

### Acceptance (spec M8)

| Required | Result |
|---|---|
| Security review | Done: `docs/SECURITY.md` §13, with 3 findings fixed. |
| Regression tests | Every bug above has one. |
| Performance benchmarks | Criterion, against MiniJinja and rustlavel-view; reproducible instructions; only measured claims. |
| Documentation, examples | Updated. Examples unchanged since M6 and still tested. |
| CI, clippy, formatting | All jobs, plus dependency review, benchmark build and fuzz build. |
| Dependency review | cargo-deny: advisories, bans, licenses and sources all ok. |
| Crates.io packaging | `cargo package` packages and verifies all six publishable crates together. |
| Release notes | Draft in `docs/RELEASE-NOTES.md`. |

### Tests

- 301 Rust tests in total, 0 failing; 5 are new:
  - 3 benchmark equivalence tests;
  - 2 regression tests.
- fmt, clippy (`-D warnings`) and the docs are clean.

### Owner actions before release

1. ~~Supply the private security contact~~ and ~~enable private vulnerability reporting~~: done 2026-12-03. Reporting is enabled on the repository, and `SECURITY.md` points to it.
2. Date the changelog.
3. Publish in dependency order (`docs/RELEASE-NOTES.md`).

---

## Milestone 7 — Migration CLI

**Date:** 2026-12-03
**Status:** Complete. All 10 jobs passed in GitHub Actions [run 46982983139](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46982983139).

**Decisions taken without the owner.** The owner asked me to continue autonomously with the recommended approach. Each decision is reversible:

1. **The binary is called `rustblade`**, in a crate called `rustblade-cli`, as the spec's command examples use it. Its docs are turned off (`doc = false`) because the name collides with the `rustblade` library's docs.
2. **TODO markers go inline**, directly before the kept construct (`{{-- RUSTBLADE-TODO: reason --}}@php …`), not on a line of their own. Line numbers therefore match the original file, so `report` locations still apply to the migrated file.
3. **Conversion is all or nothing per construct.** An echo or directive is translated only if its whole expression is in the supported subset; otherwise it is kept verbatim and marked. There are no partial or guessed translations, and every translation is re-parsed with RustBlade's expression parser.
4. **Custom-directive detection is a heuristic, and its limits are documented:**
   - an unknown `@name(` with no space before `(` and not a CSS at-rule is flagged;
   - `@name` without parentheses isn't flagged, because it can't be told apart from text such as Alpine's `@click`.
5. **Class components are inferred from missing templates.** An `<x-name>` with no anonymous template, in any of the three places Blade looks, is reported as a probable class component. Namespaced names (`pkg::name`) are reported as package views to register.
6. **`$attributes->class([...])` and `->style([...])`** take `@class`'s array rules (unkeyed entries are always on), as Blade's do.
7. **Deviation from SYNTAX §8.** The parser stops at its first error, so `check` reports one error per file, not a batch. Error recovery would need a parser change outside this milestone's scope. SYNTAX §8 now says this instead of promising batches.

### Implemented

- **`rustblade-cli`** (Rust 1.85+; clap 4, serde_json):
  - `report <dir>`: per file, the constructs converted and the items needing manual work or a look, each with line, column, the construct and a reason. Also lists raw output, possible custom directives, missing views, probable class components and package views.
  - `migrate <dir> [--dry-run] [--force]`: writes `.blade.rs` beside each `.blade.php`, never changes originals, and never overwrites without `--force`. Reports per file how many constructs were converted, how many TODOs were left, and whether the result parses.
  - `check <dir>`: parses each `.blade.rs` file and reports errors with locations. It also warns about:
    - echoes as unquoted attribute values;
    - unknown `@name(…)`;
    - output outside sections in extending templates.

    Exit code 1 on errors.
  - `--json` on all three; exit code 2 on I/O errors, with the path in the message.
- **Blade reader** (`src/blade.rs`): follows Laravel's scanning rules, not RustBlade's:
  - `\B@` directives, with case-insensitive built-in names taken from `BladeCompiler`;
  - `@name (args)` with spaces;
  - PHP-string-aware argument matching;
  - `@php … @endphp` and `<?php ?>`;
  - `@verbatim`, `@@` and `@{{`;
  - `<x-…>` tags.
- **PHP subset translator** (`src/php.rs`): converts the subset in `docs/MIGRATION.md` and refuses the rest with a reason:
  - concatenation, arithmetic and ternaries;
  - method calls on data, static access and constants;
  - interpolation, casts, closures and `$this`;
  - functions without a helper.
- **`docs/MIGRATION.md`:** the workflow; the conversion table; the manual-work table with reasons; the warnings; and what the tool can't detect (decisions D-3, D-4, D-5 and D-7 depend on run-time types).

### Acceptance (spec §19, M7)

| Required | Result |
|---|---|
| `check`, `report`, `migrate --dry-run`, `migrate` | Pass. All four were run end to end on the binary, as well as through the library tests. |
| Correct report on a representative `.blade.php` fixture project | Pass. `tests/fixtures/laravel-blade/views` has 7 views covering a layout, partials, anonymous components with `@props`, `$attributes` and slots, loops, forms and stacks, plus a dashboard full of unconvertible PHP. The report is a reviewed snapshot (`cli__report.snap`): 68 constructs convert; 14 items need manual work (12 marked TODOs, a missing view and a probable class component); 2 warnings (raw output and a possible custom directive). |
| Converted output renders | Pass. The 5 files without TODOs parse, and `users.index` renders through `RustBlade` with its layout, partial and two migrated components (`cli__rendered_users_index.snap`, reviewed: escaping and `@json` script-safety are intact). |
| Never overwrites without `--force` | Pass. A dry run writes nothing; a second run skips files and keeps an edited file; `--force` overwrites. |

### Tests

- 296 Rust tests in total, 0 failing; 18 of them are new, in `rustblade-cli`:
  - 15 unit tests: scanner, translator, migrator, check and paths;
  - 3 integration tests: report, migrate and render.
- fmt and clippy (`-D warnings`) are clean, and so are the docs.
- `rustblade-cli` checked on Rust 1.85.

### Remaining work

Milestone 8:
- security review and regression tests;
- benchmarks against MiniJinja and rustlavel-view;
- fuzz targets;
- dependency audit in CI;
- packaging checks and release notes.

---

## Milestone 6 — Axum and Actix Web

**Date:** 2026-12-03
**Status:** Complete. All 10 jobs passed in GitHub Actions [run 46980879151](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46980879151), including the tests on Ubuntu, Windows and macOS.
**Decisions taken without the owner** (the owner asked me to continue autonomously with the recommended approach; each is reversible):

1. **Actix Web: implemented, not only evaluated.** The spec says "evaluate Actix". The evaluation found nothing blocking: actix-web 4.20 is MIT OR Apache-2.0, and the glue needed is as small as Axum's. So it ships as `rustblade-actix`, with Rust 1.89 as its minimum (actix-web's own).
2. **No duplicated logic.** Both crates only convert `RustBlade` results into framework responses. Even the error page lives in `rustblade` (`Error::to_html_page`).
3. **Error details are off by default**, because they reveal paths and source. The examples turn them on with `cfg!(debug_assertions)`.
4. **actix-web without default features**, to avoid building zstd's C library, which the template glue doesn't need.

### Implemented

- **`rustblade-axum`** (Rust 1.85+, axum 0.8 without default features):
  - `Views` (cheap clone, works with `State` and `FromRef`);
  - `render`, `render_fragment` and `render_with` returning `axum::response::Html`;
  - `ViewError`, which responds `500 text/html` with or without details.
- **`rustblade-actix`** (Rust 1.89+, actix-web 4.20 without default features): the same API over `web::Data<Views>`, returning `HttpResponse`; `ViewError` implements `ResponseError`.
- **`rustblade`:** `Error::to_html_page(details)`.
- **Examples:** `examples/axum` (`cargo run -p rustblade-example-axum`, port 3000) and `examples/actix` (port 3001), both serving the `examples/basic` site from the same templates and data.

### Acceptance (spec §19, M6)

| Required | Result |
|---|---|
| Axum integration with a working example | Pass. `rustblade-axum/tests/axum.rs` (4 tests: HTML responses, fragments, error pages with and without details, `FromRef` state). `examples/axum/tests/pages.rs`: every page served, plus a 404. |
| Actix evaluated | Implemented (decision 1). `rustblade-actix/tests/actix.rs` (3 tests); `examples/actix/tests/pages.rs`. |
| Both use the same core renderer without duplicated rendering logic | Pass. Both example suites assert that each served page is **byte-identical** to `rustblade_example_basic::engine().render(..)`. The crates contain no rendering code. |

### Bug found and fixed

**Stack overflow in the nesting-limit test.** `parser::tests::nesting_at_the_limit_parses_on_a_small_stack` (32 blocks plus 31 parentheses on a 1 MiB stack) overflowed in the full-workspace debug build.

- **Cause:** Milestone 5 added `@fragment`, `@error`/`@session`, `@csrf` and `@vite` arms to `Parser::directive`, which is on the parser's recursion path. In debug builds a frame holds every arm's locals, so each nesting level grew.
- **Fix:** `directive` is now a thin dispatcher; each directive's work is in its own `#[inline(never)]` function.
- **Re-measured** with the Milestone 2 method: 751 KiB debug and 159 KiB release, against 735 and 143 before Milestone 5. Three repeated full-workspace runs: 0 failures.
- **Regression test:** the existing 1 MiB test, which caught it.

### Tests

- 278 Rust tests in total, 0 failing. New:
  - `rustblade-axum`: 4 tests and 1 doc test;
  - `rustblade-actix`: 3 tests and 1 doc test;
  - examples: Axum 2, Actix 1.
- **MSRV:** 1.85 for core, `rustblade` and `rustblade-axum`; 1.89 for `rustblade-actix` (checked in a `rust:1.89` container); 1.99 for `rustblade-laravel`.

### Remaining work

Milestone 7: `rustblade-cli` with `check`, `report` and `migrate` (dry run and real) for `.blade.php` → `.blade.rs`.

---

## Milestone 5 — Laravel Rust integration

**Date:** 2026-12-03
**Status:** Complete, with a failure in CI. In GitHub Actions [run 46979086106](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46979086106), 7 jobs passed, but `cargo test --workspace` **failed on Windows**, and the macOS test job was cancelled. The job logs need a signed-in GitHub account, so I could not read the failing test, and the cause is **not confirmed**. The likely cause is the parser stack overflow found and fixed in Milestone 6: Windows debug builds have the largest frames, and the overflowing test is the 1 MiB nesting-limit test. Evidence: the Milestone 6 run (46980879151), which contains that fix, passes on Windows and macOS.

### Implemented

- **`rustblade-laravel`** (new crate, Rust 1.99+, depends on `laravel-rust` 0.1.4 without default features):
  - `BladeEngine` implements the real `laravel::view::Engine`.
  - `RustBladeServiceProvider` registers it for the `blade.rs` extension through `ViewConfig::engine`. The multi-part extension is now proven to work end to end (risk R1, closed).
  - **Loading:** `FinderLoader` reads every template (root, includes, layouts, components) through Laravel Rust's `ViewFinder::find_with` and `ViewFile::contents`, never `std::fs`. That gives package namespaces, embedded views and `vendor/` overrides for free.
  - **Data layers:** shared, then request, form the shared layer (visible to components). The view's data plus `with_html` markup (as trusted HTML) form the data layer. Ordinary data never becomes trusted, including Laravel Rust's `Html` inside `data!`.
  - **Helpers per render:** `csrf_token`/`csrf_field` (`@csrf`), `session` (`@session`), `old`, `error` (`@error`, including named error bags), `vite` (`@vite`), `vite_react_refresh`, `url`, `vendor_asset`, `csp_nonce`, `head`, `app_name` and `app_url`. They are built from `Template::session()`, `old_input()`, the data layers and `config()`.
  - **Render modes:** `Template::is_plain_text()` turns off escaping; `Template::block()` renders an `@fragment`.
  - **Caching:** one RustBlade engine per application, keyed by `Weak<ViewFinder>`, extension and debug flag, with dead applications pruned. Debug mode turns the cache off, so edits show on the next render.
  - **Errors:** RustBlade errors become `TemplateError`s with the failing file (the include's, not just the root's), line and full source, so Laravel Rust's debug page shows the code.
- **`rustblade`:**
  - `RenderRequest` + `render_with` (per-render shared data, escaping, fragment and helpers), and `render_fragment`;
  - `@fragment`, `@csrf`, `@vite`, `@error … @enderror` and `@session … @endsession`;
  - `Error::source_text`, `LoadError::Other`.
- **`examples/laravel-rust`:** a separate Laravel Rust application (`cargo run -p rustblade-example-laravel -- serve`) with a layout, a component, a CSRF form, an htmx-style fragment route, and a MiniJinja `.html` page.
- **CI:** an MSRV job for `rustblade-laravel` on Rust 1.99.

### Acceptance (spec §19, M5)

| Required | Result |
|---|---|
| A separate Laravel Rust application renders `.blade.rs` templates through its normal view workflow | Pass. `examples/laravel-rust/tests/app.rs` (4 tests, over HTTP through Laravel Rust's router), and `rustblade-laravel/tests/laravel.rs::welcome_renders_through_laravel_rusts_normal_view_workflow`, the spec §10 first integration test, over HTTP with nothing mocked. |
| Existing MiniJinja templates continue to work | Pass. `minijinja_html_views_keep_working_beside_blade_rs`, and the example's `/legacy` page. |

The spec §14.7 Laravel integration list, all covered in `rustblade-laravel/tests/laravel.rs`:

- normal views; shared, request and view data with their precedence;
- embedded templates and vendor overrides;
- session and CSRF helpers, including the no-session error;
- trusted HTML; plain-text rendering, through a real `mail::render` text body;
- fragments; debug mode against production caching;
- two applications sharing one engine;
- MiniJinja coexistence;
- errors with file and line, on the debug page.

### Tests

- **Rust:** 266 in total, 0 failing. New in this milestone:
  - `rustblade-laravel`: 13 integration tests, 1 unit test and 2 doc tests;
  - `rustblade/tests/host_api.rs`: 8;
  - the `RenderRequest` doc test: 1;
  - the core parser: 1;
  - the example application: 4.
- **MSRV:** 1.85 for `rustblade-core` and `rustblade`; 1.99 for `rustblade-laravel` (checked in a `rust:1.99` container).

### Commands executed

```bash
# rust:1 (1.100.1)
cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings  # pass
cargo test --workspace                                                # 266 passed
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps            # pass
# rust:1.85: cargo check -p rustblade-core -p rustblade --lib         # pass
# rust:1.99 (1.99.1): cargo check -p rustblade-laravel --lib (-D warnings)  # pass
```

### Verified against the framework's source before use

Every Laravel Rust API the adapter calls was read in `rust-framework@a748eb4f` before use: `Engine`, `Template` and `DataLayers`, `ViewFinder::find_with`, `ViewFile::contents`, `ViewError`, `TemplateError`, `ViewConfig::engine`, `Registrar::views`, `ServiceProvider`, `Session::{token, get, old, flash}`, `url::{to, vendor_asset}`, `view::{vite, vite_react_refresh, csp_nonce}`, `head::render`, `mail::render`, and the `embed!` path rule.

### Deviations and limitations

- **`route('name')` is not available.** Laravel Rust's public `url::route` takes a handler function; looking routes up by name is crate-internal. Documented in SYNTAX §5.10, not worked around.
- **Mail text versions** (`Format::TextVersion`) can't be detected by an external engine, as Milestone 0 found. They render as HTML, which the framework converts.
- **Not offered yet:** `feature(..)` and the `date`/`for_humans` filters.
- **Test expectations corrected:** two adapter test expectations were wrong, not the adapter. An included view's final line break is kept, and I wrote another directive glued to a word.

### Remaining work

Milestone 6: the Axum integration (and an Actix evaluation), sharing the same renderer.

---

## Milestone 4 — Components

**Date:** 2026-12-03
**Status:** Complete. In GitHub Actions run 46956119200, 7 of 8 jobs passed. The macOS test job was cancelled before it started: GitHub annotated "The job was not acquired by Runner of type hosted even after multiple attempts" (macOS arm64 capacity). No code ran, and the next push re-runs it.

### Implemented

- **Tags:**
  - the lexer recognises `<x-…>`, `<x-… />` and `</x-…>`, skipping quoted values and `{{ }}` when looking for the tag's end;
  - `rustblade-core::parser::tags` reads literal attributes (with `{{ }}` interpolation), `:bound`, `::passthrough`, bare and `{{ forwarded }}` attributes;
  - open and close tags must match; slot tags only inside components;
  - `<x-slot>` lines are structural for D-8.
- **Components:**
  - anonymous components resolved as `components.name`, `….index`, then `….name`, with namespaces and `<x-dynamic-component>`;
  - attributes become camelCase variables (D-9);
  - the view renders in an **isolated scope**: its own data plus `Builder::share` data;
  - errors carry "in `<x-name>` at page:line".
- **`@props` and `@aware`:** `@props` takes required props and defaults; declared props leave `attributes`. `@aware` follows Blade's component stack: a parent's passed attributes, from the moment it starts.
- **Attribute bags** (`rustblade::AttributeBag`):
  - Blade's printing (`name="name"` for `true`; `false` and `null` omitted) and Blade's `merge` (defaults first, `class`/`style` appended and de-duplicated);
  - Blade's methods (D-6) and calling the bag directly.
- **Slots** (`rustblade::Slot`): default and named, trimmed as in Blade, with slot attributes and `isEmpty`, `isNotEmpty`, `hasActualContent` and `toHtml`. Slots may be conditional.
- **Rust-backed components:** the `rustblade::Component` trait (view, props, data) and `Builder::component`.
- **Acceptance fixture:** the example app's admin dashboard, rebuilt from `<x-card>` (named `title`/`actions` slots), `<x-stat>`, `<x-button>` and `<x-alert>` (`@aware`).
- **Browser suite:** two component attribute contexts added.

### Acceptance (spec §19, M4)

| Required | Result |
|---|---|
| Render a dashboard containing nested reusable components and named slots | Pass. `examples/basic/tests/pages.rs::the_dashboard_is_built_from_nested_components_and_named_slots`: two `<x-card>`s with named slots; a `<x-button>` inside a named slot; `<x-stat>`s in a loop; `@aware` tone; Blade merge order. The snapshot was reviewed line by line. |
| Anonymous components, props, defaults, default/named slots, nested components, attribute bags, merging, registration | Pass. `crates/rustblade/tests/components.rs` (21 tests), core component and parser tests. |

### Tests

- **Rust:** 236 in total, 0 failing. New in this milestone:
  - `components.rs`: 21;
  - `rustblade-core`: 10 (component values 5, parser components 3, lexer tags 2);
  - the example dashboard: 1;
  - the `Component` doc test: 1.
- **Browsers:** 366 of 366 passed (122 checks × Chromium, Firefox and WebKit).
- **Depth:** nested component chains past the budget end with the depth error on a 1 MiB stack, in debug and release builds.

### Commands executed

```bash
# rust:1 (1.100.1)
cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings  # pass
cargo test --workspace                                                # 236 passed
cargo test --release -p rustblade --test components deeply            # pass
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps            # pass
# rust:1.85 (1.85.1)
cargo check -p rustblade-core -p rustblade --lib                      # pass
# mcr.microsoft.com/playwright:v1.65.2-noble
npx playwright test                                                   # 366 passed
```

### Bugs found and fixed (each with a regression test)

1. **`@aware` couldn't see a parent whose slot content was rendering.** Ancestors were only tracked while a component's own view rendered, but Blade pushes a component onto its stack before its content renders. Fixed by pushing each component's passed attributes as soon as it starts. Tests: `aware_reads_the_nearest_parents_props`, `aware_ignores_a_parents_prop_defaults_as_blade_does`.
2. **`<x-slot name="footer">…</x-slot:footer>` was rejected.** The closer is now matched against the slot's resolved name. Test: `parses_components_and_slots` (and the mismatched case in `component_errors`).

Two test expectations were wrong and the engine right: Blade's `merge` puts the defaults' keys first (checked against Blade's `array_merge` semantics); and a test template had a directive glued to a word.

### Deviations and limitations

- **No `prepends`, `filter` or `setAttributes`** on attribute bags (closures, mutation, PHP appendable objects). Each is an error that says so.
- **`@stack`/`@parent` markers inside slot content are dropped.** Pushes from slot content still work.
- **Only the `x-` prefix** (not `x:`), and `<x-` plus a letter is a component tag everywhere, including inside `<script>`, as in Blade.
- **A component's view can't `@extends`.**
- **`Builder::share` is engine-wide.** Per-request shared data (Laravel Rust's request layer) arrives with the adapter in M5.

### Remaining work

Milestone 5: the `rustblade-laravel` adapter, the real `laravel::view::Engine`, registered for `blade.rs` through `ViewConfig`. It brings data layers, sessions/CSRF, Vite helpers, fragments and plain-text renders, and an integration test through a real Laravel Rust application. It needs Rust 1.99 and building `laravel-rust`'s dependency tree in the container.

---

## Milestone 3 — Includes and layouts

**Date:** 2026-12-03
**Status:** Complete. All checks pass locally and in GitHub Actions [run 46952667350](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46952667350): all 8 jobs passed.

### Implemented

- **Includes:**
  - `@include`, `@includeIf`, `@includeWhen`, `@includeUnless` and `@includeFirst`, with map data;
  - the included view sees the caller's variables (including loop variables), with the data on top, and nothing leaks back;
  - a missing view is an error at the `@include`;
  - errors inside an included view point into it and carry notes such as "included from page:2";
  - an included view can't `@extends`.
- **Layouts:**
  - `@extends` (top level only, at most once), `@section` (block and inline, closed by `@endsection` or `@show`), `@yield` with an escaped default, `@parent`, `@hasSection` and `@sectionMissing`;
  - multi-level inheritance;
  - Blade's "first definition wins, later definitions fill `@parent`" rule;
  - layout cycles are detected.
- **Stacks:** `@push`, `@prepend` (newest first), `@pushOnce` and `@prependOnce` (keyed by location or by an explicit key), `@pushIf`, `@stack` and `@once`. Stacks resolve after the whole render, so pushes from views rendered after a `@stack` still appear.
- **Unforgeable markers:** output is built from structured pieces (`Text | Parent | Stack`), so `@parent` and `@stack` can't be forged by data. Blade uses placeholder strings for these.
- **Recursion protection:** one nesting budget for blocks, includes and layouts together, default 64 (`Builder::max_depth`). The error lists the chain of views.
- **Cache:**
  - parsed templates in a thread-safe, bounded LRU (default 1,024; `Builder::cache_capacity`, `RustBlade::clear_cache`, `cached_templates`);
  - development reload (`Builder::reload`) through loader `Stamp`s: path, modification time and size for files, constant for memory loaders;
  - parse errors are never cached.
- **Errors:** `Error::notes()`, with notes in `Display`.
- **Example application:** `examples/basic`, a workspace package and runnable binary:
  - a site layout, and an admin layout that extends it;
  - shared nav, flash and member-card partials;
  - a recursive reply-thread partial;
  - `@push`/`@pushOnce` for styles and scripts.

### Acceptance (spec §19, M3)

| Required | Result |
|---|---|
| A multi-page example application shares layouts and partials correctly | Pass. `examples/basic/tests/pages.rs`: 3 pages share one layout and one nav, with exactly one active link per page; the admin layout extends the site layout (`@parent` in the footer); `@pushOnce` stylesheets appear once in `<head>`; recursive reply threads render. All 3 pages are snapshot-tested, and the snapshots were reviewed line by line. |
| Recursive include protection | Pass. `layouts.rs::recursive_includes_render_trees_and_stop_at_the_depth_limit` |

### Tests

- **Rust:** 203 in total, 0 failing. New in this milestone:
  - `layouts.rs`: 21;
  - `loading.rs`: 5 for the cache, reload, uncached parse errors, the bound and concurrency (16 in total);
  - core parser: 4;
  - the example application: 5.
- **Browsers:** 294 of 294 passed again, against the rewritten renderer.

### Commands executed

```bash
# rust:1 (1.100.1)
cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings  # pass
cargo test --workspace                                                # 203 passed
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps            # pass
# rust:1.85 (1.85.1)
cargo check -p rustblade-core -p rustblade --lib                      # pass
# mcr.microsoft.com/playwright:v1.65.2-noble
npx playwright test                                                   # 294 passed
```

### Measurements

Render stack cost: 399 KiB in a debug build and 95 KiB in a release build at nesting depth 64, found by binary search with one process per attempt (SECURITY.md §6). The default depth of 64 rests on this measurement.

### Bugs found

None in the engine. Several test templates were first written with directives glued to words (`[page]@endpush@section`), which the Blade-compatible lexer correctly treats as text. They were rewritten before the first run; no engine change was needed.

### Deviations and limitations

- **Included views can't `@extends`.** In Blade an include is a full view render that shares section state; RustBlade rejects it as confusing. Components (M4) cover the reusable-markup use case.
- **`@yield` inside its own section** needs no detection: sections render eagerly, so it can't recurse. SECURITY.md said "detected"; it is corrected.
- **Development reload** compares the modification time and size. A same-size edit within one timestamp tick on a coarse-timestamp filesystem can be missed; `clear_cache()` covers that.
- **Worst-case stack.** A deeply nested included template parsed at full render depth is estimated, by adding the two measurements, at about 1.1 MiB in a debug build. That is within the 2 MiB default thread stack, but not covered by the 1 MiB tests.
- **Not supported yet:** `@stop`, `@append`, `@overwrite` and `@each` (they fail with "not supported yet").

### Remaining work

Milestone 4: components. Anonymous components, `@props` (camelCase props, D-9), default and named slots, attribute bags with Blade's methods (D-6) and merging, forwarding, namespaces, dynamic components, `@aware`, and Rust-registered components.

---

## Milestone 2 — Lexer, parser and expressions

**Date:** 2026-12-03
**Status:** Complete. All checks pass locally and in GitHub Actions [run 46948398162](https://github.com/Arsalan-Khan17/RustBlade/actions/runs/46948398162). All 8 jobs passed: fmt, clippy, docs, MSRV 1.85, tests on Ubuntu, Windows and macOS, and the Playwright browser job.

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
