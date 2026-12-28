# RustBlade Security Model

**Status:**
- **Reviewed at 0.1** (Milestone 8, 2026-12-03), recorded in §13.
- **Reviewed again for 0.7** (2026-12-14), recorded in §15. That review covers what was added since 0.1, including compiled templates. It wasn't independent: the same AI that wrote the code reviewed it. An independent review is planned for 0.8 (`docs/ROADMAP.md`, 0.8 step 1); its brief is `docs/SECURITY-REVIEW.md`.
 Each control below names the milestone that implemented it and the tests that prove it. A control counts as in place only when its tests pass.

## 1. Threat model

| Actor | Trusted? | Notes |
|---|---|---|
| Template authors (`.blade.rs` files) | **Trusted**, but templates must not be able to escalate beyond rendering | Same trust level as application code. RustBlade still guarantees a template cannot read files, the environment, or code it was not given. |
| Data passed to templates | **Untrusted by default** | Any string may contain attacker input. |
| View names from requests (e.g. dynamic `@include(name)`) | **Untrusted** | Must not escape the template roots. |
| Template source from end users (e.g. a CMS) | **Not a supported use case in 0.x** | The limits in §6 reduce the risk, but no isolation guarantee is made. Documented explicitly. |

## 2. Output escaping (M1)

- `{{ }}` escapes `& < > " '` → `&amp; &lt; &gt; &quot; &#039;`, the same entities as Laravel's `e()` (since 0.7; `'` was `&#39;` before).
- Trusted HTML (`Value::Html`) is never escaped twice.
- Plain-text renders (Laravel Rust `is_plain_text()`) disable escaping. The flag is per render, never global or cached.

**Tests (M1, `crates/rustblade/tests/security.rs`).** Each payload is checked in element content and in a double-quoted and a single-quoted attribute. The output must contain no executable markup: no `<script`, no `onerror=` outside a quoted value, and no breakout from the quote.

```text
<script>alert(1)</script>
<img src=x onerror=alert(1)>
"><script>alert(1)</script>
'><script>alert(1)</script>
</textarea><script>alert(1)</script>
```

## 3. Context limitations (documented, not claimed)

HTML escaping is **not** sufficient in these contexts, and RustBlade does not claim it is:

| Context | Risk | Guidance |
|---|---|---|
| Unquoted attribute `<a title={{ x }}>` | spaces, `=` and backticks start new attributes (**demonstrated** by a browser test) | always quote attributes; `rustblade check` warns on `={{` (M7) |
| `<script>` bodies | escaped quotes may still break JS | use `@json(x)` / `@js(x)` |
| `@js` in a single-quoted attribute `onclick='go(@js(x))'` | `@js` writes a string as `'…'` and a list as `JSON.parse('…')`, as Laravel's `Js::from` does. Those wrapping quotes **always** end a single-quoted attribute — for any value, harmless or not — so a template written this way is visibly broken markup and never ships in a working app; where it is written anyway, data with spaces and `=` can inject (**demonstrated** by a browser test). A misuse that fails loudly, not a live vector in correct templates. Until 0.7.1 the docs wrongly called it safe (GHSA-6cqp-w22f-j853). | double-quote attributes that hold `@js`, or keep it in `<script>`; `rustblade check` warns (0.7.1) |
| `href`/`src` values | `javascript:` URLs pass HTML escaping | validate URLs in Rust; a `safe_url` helper is planned |
| `route()` parameters | `/` isn't encoded, as in Laravel, so `../` stays a path segment: `route('u', ['../admin/delete'])` gives `/users/../admin/delete`, which the browser resolves to `/admin/delete`. The host, scheme, query and fragment can't change. | validate path parameters from users in Rust, especially for links to routes that change state on GET |
| Attribute names from a data map (`attributes.merge(map)`) | names are checked for **syntax**, not safety: a key such as `onmouseover` or `srcdoc` is printed, as in Blade | build such maps in Rust from an allow-list of keys |
| `<style>` / `style=` | CSS injection | `@style({...})` with fixed keys; never interpolate user CSS |

(rustlavel-view's source claims unquoted attributes are safe, `escape.rs:11-13`; that claim is incorrect, and RustBlade does not repeat it.)

## 4. Raw output (M1)

- `{!! x !!}` renders only `Value::Html` (D-1). A plain string is a located render error.
- `Value::Html` can only be created by `Html::trusted(..)` in Rust, by Laravel Rust `with_html` markup, by slots and attribute bags, or by helpers whose signature returns HTML.
- **Ordinary strings are never treated as trusted.** Laravel Rust's `Html` placed inside ordinary view data serialises as a string and is escaped. This matches the framework's documented behaviour.
- The opt-out (`RawOutput::AllowStrings`) is per engine and named as dangerous. It is set in Rust code, so `rustblade check`, which reads templates, can't see it; review `Builder::raw_output` calls in code review. (Corrected in M8: this line used to say `check` reports it.)

## 5. No code execution, reflection, or ambient access (M2)

- The expression language has no method calls on data. `@code` (0.7) assigns template variables only: not data's fields, and not `loop`, `attributes`, `slot` or the gate's variable. Helpers are the only callables, and they live in their own namespace, so data values are never callable.
- Built-in objects (`loop`, attribute bags, slots) implement a **sealed** trait with a fixed method list. Applications cannot inject method-bearing objects.
- No access to the filesystem, environment, process, network or time from templates, except through helpers the host registers explicitly.
- `@php`, `<?php`, `@inject` and `@use` are parse errors. `@for` and `@while` (0.7) count toward the iteration budget, so an endless loop ends with an error, and a `@for` range is counted, not built.

## 6. Resource limits (M2–M3)

| Limit | Default (kept after the M8 review) | Failure |
|---|---|---|
| Parser block nesting | **32** (measured, see below) | parse error |
| Expression nesting | **32** (measured, see below) | parse error |
| Nesting per render: blocks + includes + layouts **together** | **64** (measured, see below) | render error listing the views |
| Loop iterations per render | 1,000,000 | render error |
| Output size | 32 MiB | render error |
| Template file size | 8 MiB | load error |

Limits fail **loudly**. Nothing is truncated silently (unlike zeno-rs's silent 10,000-iteration loop cap).

The output limit counts the final output, including what `@stack` adds when the render ends (since 0.7; before, stacked content wasn't counted, §15).

**Not limited:**
- **Data nesting depth.** Data nested tens of thousands of levels deep overflows the stack when it is dropped, before any template runs. serde_json's default 128-level parse limit keeps parsed input far below that.
- **Work inside a std method a template calls**, such as `a.replace("", b)`, which builds a string `a.len() × b.len()` long before the output limit can see it. The template's author writes the call; the data sets the size.

Compiled templates have no render limits; see `docs/COMPILED.md`, "Safety".

**Nesting limits are measured, not assumed.** Milestone 0 proposed 256 blocks and 128 expression levels. Milestone 2 tests found that those values **overflow the stack**. Stack needed to parse, found by binary search with one process per attempt (`rust:1` 1.100.1, x86_64 Linux, 2026-12-02):

| Case | Debug build | Release build |
|---|---|---|
| 32 nested blocks | 351 KiB | 95 KiB |
| 64 nested blocks | 687 KiB | 175 KiB |
| 63 nested parentheses | 783 KiB | 111 KiB |
| 32 blocks + 31 parentheses | 735 KiB | 143 KiB |
| 64 blocks + 63 parentheses | 1438 KiB | 255 KiB |

Rendering, measured the same way with a deliberately mixed nesting of `@forelse`, `@switch`, `@push`, `@once`, `@unless`, `@section` and includes:

| Render nesting depth | Debug build | Release build |
|---|---|---|
| 16 | 159 KiB | 47 KiB |
| 32 | 239 KiB | 63 KiB |
| 64 | 399 KiB | 95 KiB |

An included template is parsed during the render, so in the absolute worst case the parser's peak sits on top of the render's. Estimated **by addition, not measured together**, that is about 1.1 MiB in a debug build and 0.24 MiB in a release build. It is within the 2 MiB default thread stack, but above the 1 MiB margin the separate tests prove.

The parser limits are 32 and 32, so the worst parse fits in a 1 MiB stack in a debug build. That is half the 2 MiB that Rust test threads and Tokio workers get by default. Tests on 1 MiB threads enforce this: `parser::tests::nesting_at_the_limit_parses_on_a_small_stack` (parsing) and `directives.rs::deeply_nested_templates_render_on_a_small_stack` (parsing and rendering). Smaller stack frames could raise the limits later (M8).

## 7. Path resolution (M1)

- View names follow Laravel Rust's rules: dot-separated parts; each part non-empty, not starting with `.`, and free of `/`, `\` and `:`; an optional `ns::` prefix; an optional `.blade.rs` suffix.
- Resolved paths are canonicalised and must remain inside their root (rejects symlink escapes; stricter than Laravel Rust).
- Only `.blade.rs` files load.

**Tests (M1, `crates/rustblade/tests/security.rs`):** `../secret`, `..\\secret`, `/etc/passwd`, `C:\\Windows\\win.ini`, `C:secret`, `users..index`, `.hidden`, `users.`, `users//index.blade.rs`, `users/./index.blade.rs`, an unknown namespace, a symlink pointing outside the root (Unix CI only), and NUL bytes.

## 8. Recursion (M3)

- Recursive includes are permitted up to the nesting budget (tree rendering is legitimate). The error lists the chain of views. Tested: `layouts.rs::recursive_includes_render_trees_and_stop_at_the_depth_limit`.
- `@extends` cycles are detected immediately ("layout cycle: a → b → a").
- A `@yield` inside the section it names can't recurse, because sections render eagerly (rustlavel-view renders lazily and can recurse without bound).
- `@parent` and `@stack` markers are not strings, so data can't inject them (tested: `parent_markers_cannot_be_forged_by_data`, `stack_markers_cannot_be_forged_by_data`).

## 9. Caches and isolation (M3, M5)

- No global mutable state. Caches belong to an engine instance (`RwLock`, bounded LRU, default 1,024 templates). Parse errors are never cached.
- In Laravel Rust, caches are keyed by `Weak<ViewFinder>`, so two applications in one process (as in tests) never share compiled templates or shared data.
- Debug mode bypasses the cache.

## 10. Browser, property and fuzz testing

- **Browser tests (in place since M2, run in CI):** `tests/browser` renders 12 XSS payloads into 10 output contexts and loads the pages in Chromium, Firefox and WebKit with Playwright. Since 0.7, every context is rendered twice, by the runtime engine and by a compiled template (`#[derive(Template)]`): 241 pages, 726 checks. Each page must run no payload, open no dialog and throw no error, and the browser must read back exactly the original string.
  - The contexts are: element text, double- and single-quoted attributes, `<textarea>`, `@json` and `@js` in `<script>`, `@js` in an event attribute, `@json` in a single-quoted attribute, and (since M4) component attribute bags fed by a bound prop and by an interpolated literal attribute.
  - A negative control (unescaped payloads, run once and not committed) showed the same checks catch execution in every browser, including asynchronous `<img onerror>`.
  - The unquoted-attribute limitation (§3) has its own page, which asserts that the injection **does** work, so the documented warning stays true. So does `@js` in a single-quoted attribute (0.7.1).
  - Result on 2026-12-03, after Milestone 4: 366 of 366 passed (122 checks × 3 browsers).
- **Property tests (in place since M1):** the lexer and parser never panic on arbitrary input or on random sequences of delimiters, and escaped output of arbitrary strings contains no `<`, `>`, `"` or `'`. They found one real bug, a panic on multi-byte characters, now fixed with a regression test.
- **Fuzzing (M8):** seven `cargo-fuzz` targets in `fuzz/` (`parse`, `expression`, `render`, `escape`, `view_name`, `migrate`, and since 0.7 `compiled`, the compiled-template translation); see `fuzz/README.md`. The runs and their results are recorded in the Milestone 8 entry of `docs/PROGRESS.md`.

## 11. Migration tool (M7, M8)

- `rustblade-cli` never executes PHP: it scans Blade text and translates a fixed expression subset.
- It never modifies `.blade.php` files. It writes only `<name>.blade.rs` beside each one, and only inside the directory it was given. It doesn't follow symbolic links to directories, and skips symbolically linked source files.
- It never writes through a symbolic link, or anything else that isn't a regular file, at a target path, even with `--force` (fixed in M8; regression test `migrate_never_writes_through_a_symbolic_link`). New files are created with `create_new`. Overwriting with `--force` checks the path and then writes it, so a link swapped in between could still be followed. The tool is meant for a developer's own checkout, not for directories that other users can write to.

## 12. Dependency review (M8)

`cargo deny check` runs in CI with `deny.toml`. It checks RustSec advisories and yanked crates, and allows only the reviewed licenses and crates.io as a source. Duplicate versions are reported, not denied.

## 13. Milestone 8 review

Each area of this document was checked against the code, not against the earlier text.

| Area | Result |
|---|---|
| Escaping (§2) | `escape_html` escapes the five characters as documented. Covered by the browser tests, the property tests and the new `escape` fuzz target. |
| Raw output (§4) | As documented. One doc claim was wrong (that `check` reports `AllowStrings`), and is corrected. |
| No code execution (§5) | No change since M5; the expression language and helper namespace were re-read. |
| Limits (§6) | Unchanged and still enforced by the 1 MiB-stack tests. The `render` fuzz target runs with lowered output and loop limits. |
| Paths (§7) | As documented. The test file references were wrong and are corrected. The new `view_name` fuzz target checks the invariant. |
| Error pages | `Error::to_html_page` escapes the message and the source excerpt, and shows details only when the caller asks. |
| Migration tool (§11) | **Finding:** with `--force`, a symbolic link at the target path was written through, and so was a dangling link even without `--force`. **Fixed**, with a regression test. |
| Dependencies (§12) | `cargo deny` was added. Its first run found two advisories in the lockfile, both in crates that come in through actix-web and Laravel Rust: `time` 0.3.45 (RUSTSEC-2026-0009, stack exhaustion when parsing RFC 2822) and `ctutils` 0.4.2 (RUSTSEC-2026-0385, non-constant-time comparisons). **Fixed** by updating to `time` 0.3.47 and `ctutils` 0.4.4. `rustblade-actix` still builds on Rust 1.89. |
| Fuzzing (§10) | 120 s per target. The `migrate` target found a **hang**: a vertical tab in an `<x-…>` tag was a separator to one check and not to the other, so the tag-rewriting loop never advanced. This is a denial of service only for someone running `rustblade migrate` on a hostile file. **Fixed**, with the input as a regression test (`tags_with_unusual_whitespace_terminate`). The other five targets found nothing. |

## 14. Reporting vulnerabilities

See the root `SECURITY.md`. Reports go through GitHub's private vulnerability reporting, enabled on the repository on 2026-12-03.

## 15. Review for 0.7 (2026-12-14)

**What it is:**
- the controls for everything added since 0.1, listed below with their tests;
- two adversarial code reviews, one of compiled templates and one of the runtime features of 0.4 and 0.5. The reviewers were given the code and this document's threat model, not this list;
- each finding reproduced, then fixed with a regression test, or documented.

**What it isn't:** independent. The reviewers were instances of the AI that wrote the code. 0.7 step 2 is a review by someone who didn't write it.

### Controls added since 0.1

| Feature | Threat | Control | Test |
|---|---|---|---|
| Compiled `{{ }}` (0.3) | data printed unescaped | the generated code escapes every echo | `compiled.rs::echoes_take_any_rust_expression_and_escape_it`; the browser tests' compiled pages |
| Compiled `{!! !!}` (0.3) | a plain string printed raw | only `IsHtml` types compile | `compile_fail` doctest in `compiled.rs` (E0277) |
| Compiled attribute bags | data loses escaping | values escaped; merged text escaped when joined with markup | `compiled.rs::merged_classes_keep_untrusted_text_escaped`; browser pages |
| Compiled component and `@each` isolation | a component reads the caller's variables | name check, and the caller's variables shadowed with `HiddenCallerVariable`; `self` refused; since 0.7.1, mixed-site hygiene hides the calling function's locals that weren't passed | five `compile_fail` doctests on `compiled::HiddenCallerVariable`; four (E0425) in `compiled.rs`'s module docs |
| Compiled view names | names leave the template root | `valid_name`: letters, digits, `_` and `-` between dots | two `compile_fail` doctests in `compiled.rs`'s module docs; `path =`/`root =` documented as unconfined |
| Attribute bags at runtime (since M4) | names from data close the tag | invalid names are a render error | `components.rs::attribute_names_from_data_cannot_inject_markup` |
| `@can`, `@auth` and the gate (0.4) | data forges the answers | the gate is read only from the render's shared data; a missing answer is an error | `gate.rs::data_cannot_forge_the_gate`, `what_the_gate_was_not_told_is_an_error` |
| `route()` (0.4) | parameters break out of the URL or attribute | Laravel's percent-encoding; output escaped; linear time | `routes.rs::hostile_parameters_stay_inside_the_url`, `many_query_parameters_take_linear_time` |
| Custom directives (0.4, 0.5) | a directive overrides a reserved variable | `assign_directive` refuses `loop`, `attributes`, `slot`, the gate's variable and non-names | `custom_directives.rs::assign_directives_cannot_set_reserved_variables` |
| Dynamic view names (`@include(name)`, `@each`, `<x-dynamic-component>`) | data names leave the roots | `ViewName::parse`, as for `render` | `security.rs::view_names_from_data_are_checked_too` |
| `@stack` (since M3) | output past the limit | stacked output counted | `layouts.rs::stacks_count_against_the_output_limit` |
| `compiled::last_error` (0.4) | one request's error shown to another | cleared at the start of every render | `compiled.rs::last_error_belongs_to_the_last_render` |
| `rustblade check`'s recovering parser (0.6) | a panic on hostile input | none needed beyond the parser's | the `parse` fuzz target compares it with `parse` |

### Findings

| # | Area | Severity | Result |
|---|---|---|---|
| 1 | `@can`/`@auth`: a `__gate` key in data, or in a map given to `@include`, overrode the application's gate | medium | **Fixed.** A `__gate` in template data is now ignored. |
| 2 | Attribute names from a data map (`attributes.merge(map)`) printed as they are, so data could close the tag. Blade does the same. | medium | **Fixed**, unlike Blade: an invalid name is a render error. |
| 3 | Compiled bags: untrusted text joined with a trusted class or style lost its escaping | low (a `"` was still escaped) | **Fixed** |
| 4 | Compiled component and `@each` isolation was a name check; indexing, calls, `format!` captures and `self` got past it | low (template authors are trusted), but it broke a documented guarantee | **Fixed** |
| 5 | `@stack` output wasn't counted against `max_output_bytes`; four nested stacks gave 87.5 MB under a 1 MB limit | low | **Fixed** |
| 6 | `route()` took quadratic time in its parameters: 32,000 query keys took 2.74 s | low | **Fixed** |
| 7 | `compiled::last_error` kept an earlier render's error | low | **Fixed** |
| 8 | `assign_directive` accepted reserved variable names | low (application code) | **Fixed** |
| 9 | A route parameter containing `{x}` fails the render ("Missing required parameter"); in `view!`, that is a panic | low | **Accepted:** Laravel 13.45 throws the same error (checked by running its `route()`), and `view!` documents that render failures panic. Use `#[derive(Template)]` and `render()` where parameters come from users. |
| 10 | `path =` and `root =` reach outside the template root | informational | **Documented** in `docs/COMPILED.md`: they are Rust code, like `include_str!`. |
| 11 | Generated variables (`__out`, …) can be named by template code | informational | **Documented**: needs a template author, who can already print trusted HTML. |
| 12 | Data nesting depth, and std methods such as `replace("", b)`, aren't limited | informational | **Documented** in §6. |
| 13 | Error messages include view names from data as they are (newlines too), and `NotFound` lists absolute paths | informational | **Accepted:** `to_html_page(false)`, for production, shows neither. Log lines should escape them. |
| 14 | On Windows, a view-name part ending in `.` or a space names the same file as one without | informational | **Accepted:** it stays inside the root. |

## 16. Review for 0.8, first round (2026-12-23)

**What it is:** a review of 0.7.0 (`9c8af65`) against the brief in `docs/SECURITY-REVIEW.md`. An AI model (Claude) did it, run by a person. Every finding was reproduced by rendering it, and reproduced again against the crates published on crates.io.

**What it isn't:** independent. As for §15, the reviewer is the same kind of AI that wrote the code, and no person has yet checked promises 1, 2 and 5 by hand. 0.8 step 1 stays open until someone who didn't write RustBlade does.

| # | Area | Severity | Result |
|---|---|---|---|
| 1 | `@js` in a single-quoted attribute: its `'` ends the value, so data adds attributes such as `onfocus` with `autofocus`, and script runs without user action. The docs said either quote style was safe. 0.7.0 only: until then `@js` used backticks. Laravel's `Js::from` writes the same output (checked on Laravel 13.46). GHSA-6cqp-w22f-j853. | medium | **Fixed in 0.7.1** by documenting it (§3), a browser page that shows the injection, and a `rustblade check` warning. The output stays Laravel's, byte for byte. Laravel's security team reviewed the same `Js::from` behaviour on our private report and reached the same conclusion — a documentation matter, not a framework vulnerability, since the always-present wrapping quotes break the attribute for any value, so no working template uses that placement (2026-12-28). |
| 2 | `view!`: the template, components and `@each` views could read locals of the calling function that weren't passed; `docs/COMPILED.md` said that was a compile error. `#[derive(Template)]` wasn't affected. GHSA-j48m-gcx9-f35p. | low (template authors are trusted), but it broke a documented guarantee | **Fixed in 0.7.1:** mixed-site hygiene for everything the macro writes except the arguments' expressions. |
| 3 | Attribute names from a data map are checked for syntax only, so `onmouseover` gets through, as in Blade | informational | **Documented** in §3. |
| 4 | `route()` leaves `../` in parameters, as Laravel does, so a link can resolve to another path on the same host | informational | **Documented** in §3. |

**Browsers:** with the fixes, the browser suite passed 729 of 729 in Chromium, Firefox and WebKit. That includes the new page for finding 1, where the injected handler **does** run in all three.

**Not covered in this round:** fuzzing, compiled `Buffer` offsets, the parser's nesting caps, the CLI and the adapters.
