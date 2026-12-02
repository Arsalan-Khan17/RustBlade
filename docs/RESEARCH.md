# RustBlade — Research Report (Milestone 0)

**Date:** 2026-12-02
**Status:** Draft for project-owner review
**Method:** Source code and tests were read directly. README claims were treated as unverified until found in code. No project was built or had its tests executed during this research (Rust was not installed on the research machine, and building would have pulled dependencies). Every behavioural statement below comes from reading the source, and line references point at the revisions listed in §0.

---

## 0. What was inspected

| Project | Source inspected | Revision / version | Licence (verified in) |
|---|---|---|---|
| Laravel Rust framework | `github.com/laravel/rust-framework` (monorepo, incl. `crates/http/src/view/*`, `tests/view_engines.rs`, `docs/views.md`, `docs/templates.md`) and the published crate `laravel-rust` 0.1.4 | commit `a748eb4f` (2026-12-02); crate 0.1.4 | MIT (`Cargo.toml` workspace `license = "MIT"`, `LICENSE.md`) |
| Laravel Rust skeleton | `github.com/laravel/rust` | commit `af5a71e6` (2026-12-01) | MIT (`LICENSE.md`) |
| Laravel (PHP) Blade | `github.com/laravel/framework`, `src/Illuminate/View/**` (sparse checkout) | commit `1b57d01a` (2026-12-02) | MIT (`LICENSE.md`) |
| rustlavel-view | crate tarball 0.9.1 + monorepo `github.com/advancedynamic/rustlavel` | 0.9.1 (monorepo is one squashed commit, 2026-11-01) | MIT (`Cargo.toml:26`; monorepo `LICENSE`; the crate tarball ships no LICENSE file) |
| zeno-rs | `github.com/nextcore/zeno-rs` | commit `28d4fbc8` (2026-08-11) | Apache-2.0 (`LICENSE`, each `Cargo.toml`) |
| blade-parser.rs | `github.com/ryangjchandler/blade-parser.rs` | commit `80475c50` (2026-04-04) | **None.** No LICENSE file, no `license` field, nothing in README |

Notes on identity:

- The specification links `docs.rs/laravel-rust/latest/laravel/`. That is the crate `laravel-rust` (library name `laravel`). Its real implementation of views is in the workspace crate `laravel-rust-http` (`crates/http/src/view/`), re-exported by `src/view.rs`. `github.com/laravel/rust` is only the application skeleton.
- The specification links `docs.rs/zeno/latest/zeno/` for Zeno-RS. **That docs.rs crate is an unrelated project.** The zeno-rs repository publishes `zenocore`, `zeno-std`, `zeno-blade`, `zeno-apidoc` and the facade `zenoengine`.

---

## 1. Existing project comparison

### 1.1 Laravel Rust (official) — the integration target

Laravel Rust is a full-stack framework. Its view layer is engine-pluggable, and RustBlade plugs into it rather than competing with it.

**The Engine trait** (`crates/http/src/view/engine.rs:55-64`) matches the specification:

```rust
pub trait Engine: Send + Sync + 'static {
    fn render(&self, template: &Template<'_>) -> Result<Html>;
}
```

`Result` is `laravel::Result` (`crate::error::Result`). Errors that should show file and line on the debug page must be `TemplateError` (`engine.rs:239-300`): `TemplateError::new(msg, path).line(n).contents(src).caused_by(e)`, converted with `.into()`.

**`Template<'_>` accessors** (`engine.rs:102-212`), every one verified:

| Accessor | Behaviour verified in source | RustBlade handling |
|---|---|---|
| `name()` | the view name as given, e.g. `users.index` | cache key component, error messages |
| `path()` | file path *or the path it was embedded from*, for messages only | diagnostics only; never read from it |
| `source()` | `Result<Cow<'static, str>>`, from disk or the binary (`ViewFile::contents`) | the only way to read the root template |
| `extension()` | the extension that selected the engine, without dot | becomes `"blade.rs"`; pass to `finder.find_with` |
| `data()` | one merged map: shared < request < view, then markup inserted **as plain strings** | **do not use**: it loses the trusted-markup distinction |
| `data_layers()` | `DataLayers { shared, request, view, markup: &[(String, Html)] }`, non-exhaustive | **use this**; mark `markup` entries as trusted HTML |
| `block()` | `Option<&str>`, set by `View::fragment(..)` | map to `@fragment`; error until supported |
| `is_plain_text()` | `true` only for `Format::PlainText` | disable HTML escaping |
| `finder()` | `&Arc<ViewFinder>` | resolve `@extends`/`@include`/components; cache key |
| `session()` | `Option<&Session>`; `None` on routes outside `web` group | `@csrf`, `session(..)`, `old(..)` |
| `old_input()` | `Option<&Map<String, Value>>` attached with `View::with_input` | `old(..)`, before falling back to `Session::old` |
| `debug()` | `config.app.debug` | disable template cache (reload every render) |
| `config()` | `&Config` | `app_name`, `app_url` |

**Registration** (`crates/http/src/view/config.rs:39-44`): `ViewConfig::engine(&mut self, extension: &str, engine: impl Engine)`. It strips a leading `.`, replaces any engine already registered for that extension, and **inserts at the front**, so the most recently registered extension is tried first. A package registers in `ServiceProvider::register` via `app.views().engine(..)` (`src/container/registrar.rs:341`); an application uses `Application::configure().with_views(|views, config| ..)` (`src/foundation/mod.rs:652`). The framework's own `ViewServiceProvider` registers `"html" → MiniJinja` first (`src/foundation/providers.rs:74-87`).

**ViewFinder resolution** (`crates/http/src/view/finder.rs:218-301`):

- Candidate file = `format!("{relative}.{extension}")` (line 234), with `relative` = the dotted name split on `.` and joined with `/`. So **`.blade.rs` works as a multi-part extension**: name `users.index` + extension `blade.rs` → `users/index.blade.rs`.
- A name may carry its extension explicitly: `strip_suffix(extension)` then `strip_suffix('.')` (lines 222-225). `users/index.blade.rs` therefore also resolves.
- Name validation (`relative_path`, lines 295-301): no empty part, no part starting with `.`, no `/`, `\` or `:` inside a part. This rejects `..`, absolute paths and alternative spellings. Tests at lines 372-393 cover `../secret.html`, `/etc/passwd.html`, `pages\\about.html` and others.
- Namespaces: `ns::name`. The finder looks in `resources/views/vendor/<ns>` first, then the namespace source (a directory or `embed!`ed files; in debug mode an embedded namespace is read from its source directory when it exists, lines 278-285).
- Outside debug mode `find` caches results per name (lines 172, 182-197). `find_with(name, &[ext])` never caches; engines use it for templates that a template refers to.
- **Verified by reading only:** no framework test registers an extension containing a dot. The M5 integration test must prove it end-to-end (risk R1 in ARCHITECTURE.md).

**Data precedence** (`docs/views.md`, `engine.rs:138-159`, test `shared_data_is_replaced_by_the_requests_and_then_the_views`): view data > request-shared data (`laravel::view::share`) > globally shared (`ViewConfig::share`); markup from `View::with_html` replaces all of them.

**Trusted markup:** `Html` (`crates/http/src/http/html.rs`) is a newtype over `String` with `Html::raw`. It serialises *transparently as a string*, so an `Html` placed in ordinary view data arrives as an untrusted string. Only `with_html` markup reaches engines as trusted (`DataLayers::markup`).

**Helpers an engine should offer** (doc comment `engine.rs:45-54`, and the MiniJinja implementation `jinja.rs:129-194`): `vite`, `vite_react_refresh`, `js`, `url::to`, `url::vendor_asset`, `route`, `session::csrf_token`, `csrf_field`, session values, `old`, `error`, `csp_nonce`, `head`, `Attributes`, and globals `app_name`, `app_url`. Public Rust entry points verified: `laravel::view::{vite, vite_react_refresh, js, csp_nonce, Attributes}`, `laravel::url::{to, route, vendor_asset}`, `laravel::session::{csrf_token, csrf_field}`, `Session::{get, old, all, token}`.

**How the built-in engine caches** (`jinja.rs:41-109`): one prepared environment per `(Weak<ViewFinder>, extension, format)`, compared by pointer. Entries whose application has gone (`strong_count() == 0`) are pruned on insert. In debug mode nothing is cached. RustBlade copies this design, since an engine instance can serve several applications (the trait docs require it, `engine.rs:40-43`).

**Traps found:**

1. **`serde_json` `arbitrary_precision`.** `jinja.rs:420-423` notes the feature is on in Laravel Rust, so numbers serialise as a magic map. With Cargo feature unification this also changes `serde_json` behaviour inside RustBlade when both are in one build. RustBlade must convert `serde_json::Value` through `Number::as_i64/as_u64/as_f64`, never by re-serialising.
2. **Text-version emails.** `Format::TextVersion` is `#[doc(hidden)] pub`, but `Template::format()` is `pub(crate)` and only exists with the `minijinja` feature. An external engine cannot tell an HTML email body from its generated text version (MiniJinja exposes `mail_text`). This is a documented limitation, not something to work around.
3. **Undefined variables.** Laravel Rust treats printing a variable the view was not given as an error (`UndefinedBehavior::SemiStrict`, `jinja.rs:127`; `docs/views.md`). RustBlade's semantics should be consistent with this (see SYNTAX.md §3.6).
4. **MSRV.** `laravel-rust` requires **Rust 1.99**, edition 2024 (workspace `Cargo.toml:214-215`). The adapter crate inherits that. The core crates should not.
5. **Today's components are Jinja macros.** `docs/templates.md` ("Components with macros") uses `{% macro %}`/`{% call %}` plus an `attributes(..)` helper. There is no tag-style `<x-...>` component, named slot, or `@props` mechanism in Laravel Rust.

### 1.2 Laravel (PHP) Blade — the design reference

- Blade is a **regex-driven compiler to PHP**: `BladeCompiler::compileString` and helpers use `preg_replace_callback` (e.g. `@verbatim` at `BladeCompiler.php:421`, `@php` at `:434`). `ComponentTagCompiler.php` (821 lines) also works by regex. RustBlade copies Blade's *observable behaviour*, not this design.
- **Loop metadata** (`Concerns/ManagesLoops.php`, `addLoop`/`incrementLoopIndices`): `index` 0-based, `iteration` 1-based, `remaining`, `count`, `first`, `last`, `even`, `odd`, `depth` (1 for the outermost loop) and `parent`. For data with no length, `count`/`remaining`/`last` are `null`.
- **Attribute merging** (`ComponentAttributeBag::merge`, lines 237-277): `class` and `style` are appended, defaults first and then given values, de-duplicated, with `style` values given a trailing `;`. Other given attributes replace the defaults. `AppendableAttributeValue` (`prepends`) generalises appending. Laravel Rust's `Attributes::merge` (`crates/http/src/view/attributes.rs`) implements the same rule natively, so RustBlade can reuse it in the adapter for interoperability.

### 1.3 rustlavel-view 0.9.1 — the closest philosophical neighbour

A hand-written lexer, recursive-descent parser and AST interpreter with no regexes (`lexer.rs`, `parser.rs`, `expr.rs`, `render.rs`). It depends only on `rustlavel-core`, which has its own `Json` enum with `Number(f64)`. Edition 2024, MSRV 1.88.

- **Expressions:** dotted paths (indexing only as `items.0`), single- and double-quoted strings, f64 numbers, `true/false/null|nil`, `!`, comparisons, `== !=`, `&& ||`, parentheses. No `[]`, no `??`, no helper calls, no arithmetic. A missing variable is `null` and renders `""`; it is never an error.
- **Directives:** `@if/@elseif/@else`, `@foreach(x as y)`, `@section` (block and inline forms), `@extends`, `@yield`, `@include` (literal name only, no data), `@lang`, `@route`. Escapes `{{-- --}}`, `@@`, `@{{`. `@php` is rejected with an error. A directive alone on its line removes the line.
- **Missing:** `@parent`, `@show`, stacks, `@once`, components, slots, attribute bags, `@forelse`, `@unless`, `@isset`, `@switch`, `@verbatim`, `@csrf`, `@json`. Loop metadata lacks `remaining`, `depth`, `parent`, `even`, `odd`. `@foreach` over an object silently renders nothing.
- **Security:** `{{ }}` escapes `& < > " '`. The comment at `escape.rs:11-13` claims unquoted attribute values are safe, but spaces, `=` and backticks are not escaped. View names reject `..`, empty segments and `\`. Windows drive-letter names (`C:...`) are not rejected (inferred). `@extends` is capped at 16 levels with cycle detection, and `@include` at 64 levels. `@yield` of a section that yields itself has no guard (inferred).
- **Diagnostics:** lexer and parser errors carry file, line and column (columns counted in bytes). Expressions carry no spans.
- **Caching:** an unbounded `RwLock<HashMap>`. Reload mode re-parses every file on every render, with no modification-time check.
- **Tests:** 72 `#[test]` functions (engine 12, render 17, parser 13, expr 9, lexer 9, three each in context, escape, source and value), plus 2 framework integration tests. No fuzzing, no benchmarks of the engine itself.
- **Framework:** integrates only with its own "rustlavel" framework. No reference to `laravel-rust`.
- **Bugs seen by reading:** `@section`/`@extends` inside `@if` are hoisted unconditionally (`parser.rs:72-73,158`). The `@route` error text is copied from `@lang` (`parser.rs:248-251`). A known directive name with no `(` is a hard error, so `x@section.com` fails to parse (`lexer.rs:121-128`). Path lookups clone the value they resolve, including whole loop arrays (`expr.rs:48`).

### 1.4 zeno-rs — a Blade transpiler onto a scripting DSL

Workspace crates `zenocore`, `zeno-std`, `zeno-blade`, `zeno-apidoc`, `zenoengine` (0.2.x) and a cdylib plugin example. Edition 2024, no declared MSRV.

- **Blade handling** (`zeno-blade/src/transpiler.rs:239-947`) has no real lexer or parser. It runs a `starts_with` chain with paren/depth counters and lowers Blade to ZenoLang nodes. Directives are matched by prefix, so `@includeIf` is read as `@include`.
- **`@elseif` is not supported**, despite being listed in the README (README:308). The `@if` end-finder at `transpiler.rs:143` treats `@elseif` as `@else`. Also missing: `@unless`, `@verbatim`, `@props`, `@switch`, `@@`.
- **ZenoLang** is a general scripting DSL: assignment, `for`/`while`/`loop`, `switch`, `try/catch`, `fn`/`call`, and about 100 built-in "slots". Expressions are evaluated by string heuristics, not an AST (`executor.rs:100-247`). Templates reach it through `{{ }}` and through `@zeno ... @endzeno` blocks.
- **No sandbox:**
  - `plugin.load` dlopens any native library through `unsafe`.
  - `include` reads any filesystem path.
  - `util.env` reads any environment variable.
  - Loops stop silently at 10,000 iterations.
  - `call` has no recursion limit.
  - Unknown slot names are silently ignored.
- **Security:**
  - `{!! !!}` does not evaluate its expression (`transpiler.rs:424-435`).
  - Template text beginning with `$` is substituted *unescaped* (`slots.rs:138-140`).
  - There is no safe-HTML type, so slots are double-escaped.
  - `@method` output is not escaped.
  - Component, include and layout names go straight into `Path::join`. There is no traversal protection (`slots.rs:444-447` verified).
- **Diagnostics:** every node from the Blade path has the hard-coded position `line: 1, col: 1`.
- **Caching:** a process-global `OnceLock<Mutex<HashMap>>` with one modification-time `stat` per render.
- **Tests:** 31 `#[test]` functions. Blade coverage is 5 happy-path tests. The README's "100% Blade Compatible" claim and its benchmark figures have no backing code in the repo. The component file extension is `.blade.zl`.
- **Framework:** no reference to `laravel-rust`.

### 1.5 blade-parser.rs — a parser for PHP Blade files

Crate `blade-parser-rs` 0.1.0, edition 2024. Dependencies: `serde`, with `serde_json` and `wasm-bindgen` optional. About 3,000 lines. Last commit 2026-04-04.

- **No licence.** Absent from `Cargo.toml`, the repo root and the README (verified). Legally the code is all rights reserved: **it cannot be vendored, forked or depended on.**
- **Lexer:** zero-copy `&str` tokens. Handles components (`<x-…>`, `x-dynamic-component`, `<x-slot:name>`, `<x-slot name=…>`, `:bound` and `:$short` attributes), echoes (cut at the first closing delimiter, with no string awareness), comments, `<?php ?>`, and directives (paren-depth counting with PHP-style string skipping).
- **`@@` is effectively broken:** the check at `lexer.rs:326` is unreachable. `@verbatim` and `@php` have no raw mode.
- **Probable infinite loop:** a component attribute starting outside `[A-Za-z0-9-_:.]` (`lexer.rs:734-736`, verified), such as `@click` or `{{ $attributes }}`, does not advance the cursor.
- **AST:** components and slots are nested, but directives stay flat. `@if` is not paired with `@endif`, and `@else`/`@elseif` are not handled. The directive registry is hard-coded.
- **Spans:** byte offset plus 1-based line and character column. Component spans cover only the opening tag. Four lexer diagnostic kinds; the parser reports nothing.
- **WASM:** two `wasm-bindgen` functions that return the AST as JSON.
- **Tests:** 40 unit tests, no corpus, no fuzzing.

---

## 2. Feature comparison

Legend: ✅ implemented (seen in source), ◐ partial, ❌ absent, — not applicable. "Blade" is Laravel PHP (the reference). "RustBlade target" is the plan in SYNTAX.md, **not** an implementation claim.

| Feature | Blade (PHP) | Laravel Rust (MiniJinja) | rustlavel-view | zeno-rs | blade-parser.rs | RustBlade target |
|---|---|---|---|---|---|---|
| Escaped echo `{{ }}` | ✅ | ✅ (Jinja) | ✅ | ✅ | parse only | M1 |
| Raw echo `{!! !!}` | ✅ | `|safe` | ✅ | ◐ no expressions | parse only | M1, trusted-only |
| Comments, `@@`, `@verbatim` | ✅ | ✅ (Jinja forms) | ◐ no verbatim | ◐ comments only | ◐ `@@` broken | M2 |
| `@if/@elseif/@else/@unless` | ✅ | ✅ (Jinja) | ◐ no unless | ◐ no elseif/unless | flat | M2 |
| `@isset/@empty/@switch` | ✅ | — | ❌ | ◐ isset/empty | flat | M2 |
| `@foreach/@forelse/@break/@continue` | ✅ | ✅ (Jinja) | ◐ foreach only | ◐ no break/continue in Blade path | flat | M2 |
| Full `loop` metadata incl. `parent`, `depth` | ✅ | ◐ Jinja `loop` | ◐ 5 fields | ◐ | — | M2 |
| Expression language | PHP | Jinja | small, no `[]`/`??` | string heuristics | none (raw) | M2, see SYNTAX §3 |
| `@include` with data | ✅ | ✅ | ◐ no data | ✅ | parse only | M3 |
| `@extends/@section/@yield` | ✅ | ✅ (blocks) | ✅ | ✅ | flat | M3 |
| `@parent`, `@show` | ✅ | `super()` | ❌ | ❌ | flat | M3 |
| Stacks `@push/@prepend/@stack/@once` | ✅ | ❌ | ❌ | ◐ push/stack | flat | M3 |
| Anonymous `<x-...>` components | ✅ | ❌ (macros) | ❌ | ◐ no `@props`/bag | parse only | M4 |
| Named slots `<x-slot:name>` | ✅ | ❌ (`caller()`) | ❌ | ◐ | parse only | M4 |
| Attribute bag + merge | ✅ | ✅ `Attributes` | ❌ | ❌ | — | M4 |
| `@class` / `@style` | ✅ | ❌ | ❌ | ◐ class | flat | M2 |
| Fragments (`@fragment`) | ✅ | ✅ blocks | ❌ | ❌ | — | M5 |
| Path traversal protection | ✅ (FileViewFinder) | ✅ tested | ✅ (Windows drive gap, inferred) | ❌ | — | M1 |
| Source spans in errors | ◐ compiled PHP lines | ✅ via MiniJinja | ✅ templates, ❌ expressions | ❌ always 1:1 | ✅ | M1 |
| Laravel Rust `Engine` integration | — | built-in | ❌ | ❌ | ❌ | M5 |
| Migration tooling | — | — | ❌ | ❌ | reference | M7 |

---

## 3. Architecture comparison

| Aspect | Blade (PHP) | MiniJinja (in Laravel Rust) | rustlavel-view | zeno-rs | blade-parser.rs |
|---|---|---|---|---|---|
| Front end | regex compiler | hand-written lexer/parser | hand-written lexer + recursive descent | `starts_with` scanner | hand-written lexer, partial parser |
| Back end | generates PHP, cached as files | bytecode VM | AST interpreter | ZenoLang tree executor | — |
| Values | PHP values | `minijinja::Value` with safe-string flag | own `Json`, f64 numbers | stringly scope values | — |
| Trusted HTML type | `HtmlString` / `Htmlable` | `Value::from_safe_string` | none (raw echo only) | none | — |
| Cache | compiled-file mtime | per-(finder, ext, format) environment | unbounded map | global map + mtime | — |
| Hot reload | mtime check | debug ⇒ no cache | reparse every render | mtime per render | — |

RustBlade sits in the rustlavel-view/MiniJinja column: a hand-written front end, an AST interpreter, a value type that carries a trusted-HTML flag, and an application-aware cache. Details are in ARCHITECTURE.md.

---

## 4. Strengths of existing implementations (worth learning from)

- **Laravel Rust:** a strict finder with names that cannot escape their directory and one canonical spelling per file; tested traversal cases; layered data with markup kept separate; source-aware `TemplateError`; per-application caches held through `Weak`; debug-mode reload.
- **MiniJinja (as used by Laravel Rust):** safe-string values; a formatter that prints `None` as empty; helper-shadowing diagnostics (`hidden_helpers`, `jinja.rs:569-594`); strict undefined handling.
- **Blade:** well-defined loop and attribute-merge semantics that Laravel developers already know.
- **rustlavel-view:** a small, clean pipeline; spans on template errors; `@php` rejected explicitly; layout cycle and depth guards; correct scope-stack shadowing in nested loops.
- **zeno-rs:** components get an isolated scope while includes get a child scope; a `loop.parent` link; quote-aware scanning to find the end of a tag.
- **blade-parser.rs:** zero-copy tokens; spans with offset, line and column; a Default vs Tolerant parse mode (useful for the migration scanner); a registry of paired and standalone directives; a component/slot/attribute token model.

## 5. Weaknesses of existing implementations (to avoid)

- Escaping that ignores context, plus false claims about attribute safety (rustlavel-view).
- Unguarded recursion through `@yield` (rustlavel-view) or `call` (zeno-rs).
- Silent failure modes: unknown directives or slots ignored (zeno-rs), objects silently not iterated (rustlavel-view), loops silently capped (zeno-rs).
- Templates able to reach the filesystem, environment or native code (zeno-rs).
- Errors with no position (zeno-rs Blade path; rustlavel-view expressions).
- Unbounded caches, or reload that re-parses every file on every render.
- Directives matched by prefix, and echo delimiters cut without string awareness (zeno-rs, blade-parser.rs).
- README claims not backed by code or tests (zeno-rs "100% Blade Compatible", benchmark numbers).

## 6. Licensing considerations

| Source | Licence | Can RustBlade copy code? | Can RustBlade depend on it? |
|---|---|---|---|
| laravel-rust | MIT | yes, with notice | yes; the adapter must depend on it |
| Laravel (PHP) | MIT | yes, with notice; we copy behaviour, not code | — |
| rustlavel-view | MIT | yes, with notice; no plan to | not useful |
| zeno-rs | Apache-2.0 | yes, with NOTICE handling; no plan to | not suitable (security) |
| blade-parser.rs | **none** | **no** | **no** |
| MiniJinja (benchmarks only) | Apache-2.0 | — | dev-dependency only |

RustBlade's licence, MIT OR Apache-2.0, is compatible with depending on MIT and Apache-2.0 crates. **Decision: RustBlade is written from scratch.** No code is copied from any inspected project, so no attribution obligations arise beyond normal dependency licences. If code is ever adapted, its notice must be added to the file and to `THIRD_PARTY.md`.

Candidate dependencies (crates.io, checked 2026-12-02):

| Crate | Latest stable | Licence | Declared MSRV | Planned use |
|---|---|---|---|---|
| serde | 1.0.229 | MIT OR Apache-2.0 | not checked (the request failed; recheck in M1) | `Serialize` for context data |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | 1.71 | `Value` conversion only |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | 1.77 | error types |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | 1.85 | ordered maps for attributes and contexts (decide in M1; may not be needed) |
| clap | 4.6.10 | MIT OR Apache-2.0 | 1.85 | CLI (M7) |
| proptest | 1.12.0 | MIT OR Apache-2.0 | 1.88 | dev-dependency |
| insta | 1.49.0 | Apache-2.0 | 1.66.0 | snapshot tests, dev-dependency |
| criterion | 0.8.2 | Apache-2.0 OR MIT | 1.86 | benchmarks, dev-dependency |
| notify | 9.0.0 | CC0-1.0 | 1.91 | **not planned**: mtime checks suffice; see ARCHITECTURE §6 |
| minijinja | 3.1.0 | Apache-2.0 | 1.70 | benchmark comparison only. Laravel Rust pins `minijinja = "2"` |
| axum | 0.8.9 | MIT | 1.80 | `rustblade-axum` (M6) |
| laravel-rust | 0.1.4 | MIT | **1.99** | `rustblade-laravel` (M5) |

## 7. Reusable concepts

1. Laravel Rust's name grammar and finder rules, re-implemented in RustBlade's standalone loader so that standalone and framework resolution behave identically.
2. Laravel Rust's `Attributes::merge` semantics, which equal Blade's `class`/`style` append rule.
3. Blade's loop metadata, with the exact semantics of §1.2.
4. MiniJinja-in-Laravel's cache keyed on `Weak<ViewFinder>` plus debug-mode bypass.
5. A directive registry that marks directives as paired or standalone (blade-parser.rs idea, independent implementation).
6. A Tolerant parse mode that collects diagnostics instead of stopping (for `rustblade check` and the migration scanner).

## 8. Integration opportunities

1. **Laravel Rust:** register `views.engine("blade.rs", RustBlade::...)` from a `ServiceProvider`. `.html` MiniJinja views keep working, because each engine owns its own extension.
2. **Block rendering:** Laravel Rust's `View::fragment("name")` maps naturally to Blade's own `@fragment('name') … @endfragment`. This gives Laravel developers htmx-style partials with familiar syntax.
3. **Packages:** namespaced, embedded package views (`billing::invoice`) work for free when RustBlade resolves through `Template::finder()`.
4. **Components across engines:** RustBlade attribute bags can convert to and from `laravel::view::Attributes`.
5. **Axum (M6):** a thin crate holding an `Arc<RustBlade>` in state, plus an `IntoResponse` wrapper.

## 9. Identified gaps

1. No Rust engine offers **tag-style Blade components** with `@props`, an attribute bag, merging, and named slots. Laravel Rust offers macros; rustlavel-view offers none; zeno-rs offers a partial version with no bag.
2. No Blade-style engine integrates with **Laravel Rust's `Engine` trait**.
3. No engine keeps a **trusted-HTML type** end-to-end, from `with_html` through slots and helpers to `{!! !!}`.
4. **Stacks** (`@push`/`@prepend`/`@once`/`@pushOnce`) and **`@parent`** are missing from both Rust Blade-likes.
5. **No migration tooling** exists for `.blade.php` to a Rust engine.
6. **Spans on expressions**, and therefore precise runtime errors, are missing elsewhere.
7. **Resource limits** (depth, output size, iteration budget) that fail loudly rather than silently.

## 10. RustBlade's proposed differentiators

1. **A complete Blade component model:** anonymous components, `@props` defaults, attribute bags with Blade merge rules, named and default slots, `@aware`, namespaces, dynamic components, and Rust-registered components.
2. **Native Laravel Rust engine:** `.blade.rs` views beside `.html`, with shared data and request data layers, `with_html` markup, sessions, CSRF, `old`/`error`, Vite and fragments.
3. **Trusted-HTML discipline:** `{!! !!}` renders only values the engine knows are trusted. Plain strings are refused unless the application opts into Blade-compatible raw output (SYNTAX §2.2, a decision for the owner).
4. **A small, specified, Rust-native expression language** with spans, defined precedence, and strict, documented missing-value rules.
5. **Diagnostics:** file, line and column for every error, including expressions and runtime errors, wired into Laravel Rust's debug page through `TemplateError`.
6. **Migration CLI:** `check`, `report` and `migrate --dry-run` for `.blade.php` to `.blade.rs`. It never drops unsupported syntax silently.
7. **Honest verification:** every documented feature has a test; benchmarks are reproducible; limitations are listed in COMPATIBILITY.md.
