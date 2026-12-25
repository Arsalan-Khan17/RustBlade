# RustBlade 1.0.0-rc.1 — release notes

**Released 2026-12-25.** The **release candidate for 1.0**. The template language is now **frozen**: from here on, only bug fixes until 1.0.0, and new syntax waits for 1.1. `rustblade`, `rustblade-core`, `rustblade-macros` and `rustblade-cli` are 1.0.0-rc.1; the adapters stay 0.x (`rustblade-axum`, `rustblade-actix`, `rustblade-laravel` 0.9.0, depending on `rustblade` 1.0.0-rc.1). Template output is unchanged from 0.8.0.

```toml
rustblade = "1.0.0-rc.1"
# an adapter, if you use one:
rustblade-axum = "0.9"
```

- **What to test:** this candidate is for trying RustBlade on a real application before 1.0.0. The API and the template language are what 1.0.0 will ship unless a bug forces a change. Please report anything that would need a breaking change.
- **No behaviour change from 0.8.0**: the only code change since 0.8.0 is `rustblade migrate --compiled` converting `in_array` to `contains` (`CHANGELOG.md`). The licenses and crate metadata now name the copyright holder.
- **Versioning:** `rustblade`/`rustblade-cli` reach 1.0 at the final release; `rustblade-core` is internal and versioned in lock-step with `rustblade` (R-3); the adapters stay 0.x and follow their framework (R-4).

The full list is in `CHANGELOG.md`.

# RustBlade 0.8.0 — release notes

**Released 2026-12-25.** Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`). Template output is unchanged from 0.7.1.

```toml
rustblade = "0.8"
```

- **`attributes.prepends(value)` now works in compiled templates** (`view!`, `#[derive(Template)]`), matching the runtime engine and Blade. Chain `merge` to combine a prepended default with plain ones: `attributes.merge([("id", "x")]).merge([("data-controller", attributes.prepends("profile"))])`.
- **`@json`/`@js` with extra arguments give a clear error** (no flags or depth; the script-safe escaping is always on), and `rustblade migrate`'s `@lang` message points at the `__` helper. A view that `@extends` can't be `@included`, by decision — both documented in `docs/COMPATIBILITY.md` §4.
- **Under the hood:** the Laravel comparison now cross-checks `route()`, `@csrf`, `old()`, `@error`, `@session` and `@fragment` (523 cases); every compiled construct has a compiled-vs-runtime equivalence test; the benchmark baseline was refreshed for 0.7's code. No template renders differently.

The full list is in `CHANGELOG.md`.

# RustBlade 0.7.1 — release notes

**Released 2026-12-23.** A security release for 0.7.0; template output is unchanged.

```toml
rustblade = "0.7.1"
```

- **`@js` isn't safe in a single-quoted attribute** (GHSA-6cqp-w22f-j853, medium, 0.7.0 only). `@js` writes a string as `'…'`, as Laravel's `Js::from` does, so in `onclick='go(@js(x))'` data can end the value and add attributes. 0.7.0's docs wrongly said either quote style was safe. **Run `rustblade check`** (it now warns) and double-quote any attribute that holds `@js`.
- **`view!` templates see only what they're given** (GHSA-j48m-gcx9-f35p, low). A template, component or `@each` view could read locals of the calling function that weren't passed. A template that did now fails to compile with "cannot find value": pass the value, `view!(…, name)`. `#[derive(Template)]` is unaffected.

The full list is in `CHANGELOG.md`.

# RustBlade 0.7.0 — release notes

**Released 2026-12-16.** Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`). **0.7 breaks templates' output and `rustblade-core`'s API**; read "Upgrading from 0.6" below.

```toml
rustblade = "0.7"
```

## What's new

- **Templates print what Laravel prints.** Laravel 13.46 and RustBlade render the same views to the same bytes in 486 of 504 cases (`tests/laravel-conformance`). Of the rest, 12 are refused by both engines (missing data, unclosed blocks), and 6 are documented differences that protect against injection: a string from data in `{!! !!}`, and `@class`/`@style` escaping (`docs/COMPATIBILITY.md` §4). To get there, 0.7 changed:
  - booleans and floats print as PHP prints them (`{{ true }}` is `1`), and `"0"` is falsy;
  - `@switch` falls through, `@foreach` variables keep their last values, and `@stack` prints what was pushed before it;
  - whitespace is Blade's, byte for byte;
  - component attributes, `@json`, `@js` and `'` (`&#039;`) are escaped as Laravel escapes them.
- **`@code`, `@for` and `@while`.** `@code` is RustBlade's `@php`: assignments in runtime templates, Rust statements in compiled ones. `@for` has Rust's syntax (`@for(i in 0..n)`), and `rustblade migrate` rewrites Blade's C-style form. Runtime templates gain arithmetic (`+ - * / %`, as Rust computes it).
- **More of Blade:** `number_format` and `round` with PHP's rounding, inline `@push('name', content)`, `@isset(a, b)`, the `<x:name>` tag prefix, `attributes.prepends(…)`, and `{!! '<br>' !!}` for strings written in the template.
- **Security** (`docs/SECURITY.md` §15): a self-review of everything added since 0.1 found 14 issues. 8 are fixed with regression tests and 6 are documented. Among the fixes: the gate can no longer be forged through data, and attribute names from data can no longer inject markup. A seventh fuzz target covers the compiled-template translation; its first run found a panic, now fixed. **An independent review hasn't happened yet**; it is planned for 0.8.
- **Laravel Rust 0.3** is supported alongside 0.2.

## Upgrading from 0.6

1. Change `rustblade = "0.6"` to `"0.7"`, and the adapter crates likewise.
2. **Check your pages' output.** These print differently:
   - `{{ flag }}` for a bool prints `1` or nothing, not `true`/`false`. Print text with `{{ flag ? 'yes' : 'no' }}`.
   - `@if(value)` with the string `"0"` is false.
   - A `@case` without `@break` falls through into the next case.
   - A `@push` below a `@stack` in the same view, or from a partial rendered after it, no longer reaches that stack.
   - Whitespace follows Blade's rule: only the line break right after a directive goes, so lines holding only directives keep their indentation.
   - `'` is `&#039;`, and `@json`/`@js` write Laravel's exact form.
3. **Pass the gate as documented** (`RenderRequest::gate`, `Builder::share`, `rustblade_laravel::share_gate`, or `__gate` in `view!`). A `__gate` key in a template's data is now ignored.
4. **If you use `rustblade-core` directly:** `BinaryOp` and `UnaryOp` are `#[non_exhaustive]` and `BinaryOp` has the arithmetic operators, and `ast::Test::Isset` holds a `Vec<Expr>`.
5. **`@php` is still an error**; its message points at `@code`. Run `rustblade migrate` on `.blade.php` views to convert `@php` assignments and C-style `@for`.

---

# RustBlade 0.6.0 — release notes

**Released 2026-12-09.** Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`). Nothing from 0.5 breaks.

```toml
rustblade = "0.6"
```

## What's new

- **`rustblade check` reports every syntax error in a file**, not only the first.
  - A bad expression or argument list is reported without the knock-on errors of the block it opens. A file with five independent errors gives five errors.
  - `check` takes `--directive NAME` and `--if-directive NAME`, as `migrate` does, so your custom directives aren't warned about as text.
- **A VS Code extension**, in `editors/vscode`, highlights `.blade.rs` templates.
  - It covers echoes, directives, expressions, components and escapes, on top of VS Code's HTML grammar.
  - CI tests it against every RustBlade example in the README and builds the `.vsix`. It isn't on the Marketplace yet.
  - The README gives the `.gitattributes` lines that make GitHub show `.blade.rs` files as Blade.
- **A clearer compile error in compiled templates.** Echoing a value that is neither `Display` nor `rustblade::Html` now fails with "`{{ … }}` can't print `T`" and says what to do, instead of "no method named `__rustblade_echo`" and RustBlade's internal traits.
  - `docs/COMPILED.md`, "Compile errors", explains where rustc reports type errors in templates (the `view!` or `#[derive]` line) and why it can't point into the template on stable Rust.
- **Documentation.**
  - `docs/GUIDE.md` goes from a first template to a framework application: both modes, Laravel Rust, Axum and migration.
  - Every public item of `rustblade` has a tested example: 198 of 198, from 13. CI keeps it that way.

## Upgrading from 0.5

1. Change `rustblade = "0.5"` to `"0.6"`, and the adapter crates likewise. No code changes are needed. `rustblade-laravel` still targets `laravel-rust` 0.2.
2. **If a test expects a compile error code:** echoing an unprintable value in a compiled template is now E0277, not E0599.

---

# RustBlade 0.5.0 — release notes

**Released 2026-12-06.** Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`). Nothing from 0.4 breaks.

```toml
rustblade = "0.5"
```

## What's new

- **Faster runtime templates.** Profiled with `perf`, then optimised where the time actually went.
  - **What changed:**
    - `loop` is built only when a loop body may read it;
    - included and component views are looked up once per render;
    - error notes are built only on errors.
  - **Against 0.4.0 on one machine:** a 1,000-row loop takes 52% less time, 1,000 includes 50% less, and 1,000 components 45% less.
  - **On GitHub's runners** (median of eight), against MiniJinja: loops take 1.05× its time, includes 1.17× and components 1.33×.
  - **Compiled templates** (`view!`) remain the fastest of the engines measured: 17–60% of MiniJinja's time on the runners.
- **`Blade::if`:** `Builder::if_directive("disk", |args| Ok(…))` gives `@disk(…)`, `@unlessdisk(…)`, `@elsedisk(…)` and `@enddisk`, as Laravel's `Blade::if` does. `rustblade migrate --if-directive disk` keeps them. Checked byte-identical against Laravel 13.45.
- **Clearer errors** from `@can`, `@auth`, `@env` and custom conditions: the directive's message, without an internal prefix.

`benchmarks/README.md` has the measurements and how they were taken, including the noise between CI runners.

## Upgrading from 0.4

1. Change `rustblade = "0.4"` to `"0.5"`, and the adapter crates likewise. No code changes are needed. `rustblade-laravel` still targets `laravel-rust` 0.2.
2. **If your tests compare error messages:** errors from `@can`/`@auth`/`@env` no longer start with `` `@gate(…)` failed: `` or `` `@env(…)` failed: ``.
3. **With `reload` on:** an edit to an included or component view during a render shows from the next render.

---

# RustBlade 0.4.0 — release notes

**Released 2026-12-05.** Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`).

```toml
rustblade = "0.4"
```

## What's new

0.4 closes the gaps found when migrating real Laravel views. On laravel.io's 136 views, the items left for manual work go from 793 to 597 with `rustblade report`, and to 337 with `rustblade report --compiled`.

- **Migration to compiled templates:** `rustblade migrate --compiled` writes templates for `view!`, where method calls on your models, arithmetic, concatenation and the ternary operator are Rust, checked by `cargo build`.
- **`route()`:** Laravel's URLs for named routes. In Laravel Rust, map Blade's names to your handlers (`RouteHandlers`), so the URL comes from Laravel Rust's own routes.
- **`@can`, `@auth` and friends:** answered by a `Gate` your handler fills by running its (async, typed) policies before rendering.
- **More of Blade:** `a ? b : c`, custom directives (`Blade::directive`'s two uses: print, or set a variable), `@each`, `@env`/`@production`, `@stop`/`@append`/`@overwrite`, and `@component`/`@slot`.
- **Compiled templates** also gain `@aware`, slot attributes and all of the above that compiles.

Every new construct is checked against Laravel 13.45 (the conformance suite has 24 pages) and, where both modes have it, compiled against runtime.

## Upgrading from 0.3

1. Change `rustblade = "0.3"` to `"0.4"` (and the adapter crates likewise).
2. **Laravel Rust:** `rustblade-laravel` 0.4 needs `laravel-rust` 0.2. Laravel Rust's upgrade guide has one breaking change, the `migrations!` macro.
3. **Compiled templates:** slots are `rustblade::compiled::Slot` now. Printing them is unchanged; where Rust code needs the `Html`, call `slot.html()`.
4. **Template text:** `@component(`, `@componentFirst(` and `@slot(` are directives now. If a template printed them as text, escape them as `@@component`.
5. **Dependencies:** `time` 0.3.45 and `ctutils` 0.4.2 have security advisories (RUSTSEC-2026-0009, RUSTSEC-2026-0385); `cargo update -p time -p ctutils` in your application.

---

# RustBlade 0.3.0 — release notes

**Released 2026-12-04.** Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`). Nothing from 0.2 changes or breaks; everything new is opt-in.

## What's new: compiled templates

Blade allows any PHP inside `{{ }}`, because Blade compiles the template to PHP. RustBlade 0.3 does the same at build time. With the `derive` feature, a template is turned into Rust when your crate builds, so `{{ }}` and directive arguments take **any Rust expression**, including your own types' methods, and the compiler checks them.

```toml
rustblade = { version = "0.3", features = ["derive"] }
```

```rust
// resources/views/users/index.blade.rs:
//   @foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach
let html = rustblade::view!("users.index", users = &users);
```

- **Two ways in.** `view!` works like Blade's `view('users.index', compact('users'))`: variable types are inferred and no struct is needed. `#[derive(Template)]` is the typed alternative.
- **What compiles:**
  - expressions and conditions, including `if let`;
  - `@switch`, where cases are Rust patterns;
  - loops with `loop`, includes and layouts;
  - stacks and `@once`, `@class`/`@style`, `@json`/`@js`, and fragments;
  - components with props, attribute bags, and named and optional slots.
- **Checked by the compiler:**
  - `{!! !!}` only compiles for trusted HTML;
  - a component can't read the caller's variables;
  - template errors name the file, line and column.
- **Tested against the runtime engine:** equivalence tests render the same pages both ways and require byte-identical HTML.
- **Runtime templates stay the default,** for hot reload and Laravel Rust's view loading. A compiled template needs a rebuild when it changes.

The full guide is `docs/COMPILED.md`. The framework READMEs show how to return a compiled view from Axum, Actix Web and Laravel Rust handlers.

## Upgrading from 0.2

No changes are needed. To use compiled templates, enable the `derive` feature. The new crate `rustblade-macros` comes with it; don't depend on it directly.

---

# RustBlade 0.2.1 — release notes

**Released 2026-12-03.** Documentation only: each crate has its own README on crates.io, with examples that are compiled and tested, and the `rustblade` crate docs are current. Nothing changed in the API or in templates, so no upgrade steps are needed from 0.2.0.

---

# RustBlade 0.2.0 — release notes

**Released 2026-12-03** to crates.io. Still 0.x: the API may change before 1.0 (`docs/ROADMAP.md`).

## What's new

- **Rust features in templates (D-10).**
  - Values have Rust's std methods: `name.to_uppercase()`, `items.len()`, `title.trim()`, `price.round()`, `tags.join(', ')` and more (`docs/SYNTAX.md` §3.8).
  - `format(spec, …)` is Rust's `format!` at render time.
  - Each method calls the std method it is named after, and `format` is checked against the `format!` macro on 478 cases.
- **Migration to the Rust form.** `rustblade migrate` turns PHP functions into their Rust equivalents (`strtoupper` → `to_ascii_uppercase()`, `count` → `len()`, …).
  - It warns where Rust behaves differently, such as `number_format(x, 2, '.', '')` → `format('{:.2}', x)`, which rounds halves to even.
  - It marks a TODO where Rust std has no equivalent, such as thousands separators.
- **A reviewed public API.**
  - `docs/API.md` says what each crate promises, and `docs/api/` lists every public item; CI keeps the lists current.
  - `cargo semver-checks` runs in CI.
  - `Map` is RustBlade's own type.
- **Release and scheduled checks.**
  - The comparison with real Laravel runs weekly.
  - Fuzzing runs nightly and opens an issue on a crash.
  - Publishing follows `RELEASING.md`.

## Upgrading from 0.1

**Templates.** Each old form fails with an error naming its replacement.

| 0.1 | 0.2 |
|---|---|
| `upper(x)`, `lower(x)` | `x.to_uppercase()`, `x.to_lowercase()` |
| `length(x)`, `x.length` | `x.len()`. **For a string this counts bytes**, as Rust does; 0.1 counted characters. |
| `number_format(x, 2)` | `format('{:.2}', x)`, with no thousands separator; halves round to even (`2.675` → `2.67`). For separators, format the number in Rust. |
| `{{ attributes … }}`, `@props`, components | unchanged |

`rustblade check` can't find them, because it only parses, and an unknown helper is a render-time error. Search your views instead: `grep -rnE "(upper|lower|length|number_format)\(|\.length" resources/views`.

**Rust code.** `Map` is no longer `indexmap::IndexMap`.
- Use `map.insert("key", value)`, not `"key".into()`, which is now ambiguous.
- Methods such as `entry` and `get_index` are gone. Use `get`, `get_mut`, `insert` and `remove`, which keeps the order.

Nothing else in `rustblade`'s Rust API changed (`cargo semver-checks` against 0.1.0).

**Laravel Rust.** `asset(path)` and `config(key, default)` are unchanged. `number_format` is replaced as above.

---

# RustBlade 0.1.0 — release notes

**Released 2026-12-03** to crates.io. This is a 0.x release: the public API may still change, and it is **not** 1.0 (see "Stability").

## What RustBlade is

A Blade-inspired template engine for Rust. Templates use the `.blade.rs` extension, and Blade's directives and components with Rust-native expressions (`{{ user.name }}`, not `{{ $user->name }}`). It runs standalone, inside the official Laravel Rust framework, and with Axum or Actix Web. It never executes PHP.

## Highlights

- **Blade syntax:** echoes, conditionals, loops with Blade's `loop` metadata, `@class`, `@style`, `@json`, `@js`, includes, layouts, sections, stacks, `@once`, fragments, `@csrf`, `@error`, `@session` and `@vite`. `docs/COMPATIBILITY.md` lists every directive with its status and the test that covers it.
- **Components:** anonymous `<x-…>` components with `@props`, `@aware`, named slots and attribute bags, following Blade's merge rules, plus Rust-backed components.
- **Safe output:**
  - `{{ }}` escapes;
  - `{!! !!}` prints only trusted HTML;
  - missing data is a located error;
  - escaping is verified in Chromium, Firefox and WebKit.
- **Limits that fail loudly:** nesting, loop iterations, output size and template size.
- **Integrations:**
  - `rustblade-laravel`: Laravel Rust's `ViewFinder`, data layers, session, CSRF, Vite and debug page;
  - `rustblade-axum` and `rustblade-actix`.
- **Migration tool:** `rustblade report`, `migrate` and `check` for moving `.blade.php` views to `.blade.rs` (`docs/MIGRATION.md`).
- **Checked against Laravel:** the same views rendered by Laravel 13.45 and by RustBlade give the same page, apart from three documented differences (`docs/COMPATIBILITY.md` §4a). `number_format` matches PHP 8.5 on 4,440 cases.

## Crates

| Crate | Purpose | Rust |
|---|---|---|
| `rustblade-core` | lexer, parser, AST, expressions, diagnostics | 1.85 |
| `rustblade` | the engine | 1.85 |
| `rustblade-laravel` | Laravel Rust view engine | 1.99 |
| `rustblade-axum` | Axum integration | 1.85 |
| `rustblade-actix` | Actix Web integration | 1.89 |
| `rustblade-cli` | the `rustblade` command | 1.85 |

## Known limitations

- **No arithmetic or string concatenation** in expressions (decision D-2), and no method calls on application data (D-6). Compute values in Rust.
- **Not supported:**
  - `@for` and `@while`;
  - `@each`, `@stop`, `@append` and `@overwrite`;
  - the authorization, environment and translation directives;
  - `@component`/`@slot` directive-style components;
  - custom `Blade::directive`s;
  - class-based components, which become Rust `Component`s.
- **Escaping is HTML escaping.** It doesn't make these safe:
  - unquoted attributes;
  - `<script>` and `<style>` bodies;
  - `javascript:` URLs.

  See `docs/SECURITY.md` §3.
- **Templates from end users** (such as a CMS) are not a supported use case in 0.x.
- **`rustblade check`** reports one syntax error per file.
- **Performance:** in the measured warm-rendering scenarios on one machine, RustBlade is slower than MiniJinja in every scenario: by 7% to 29% for small pages, and 2.1 to 2.7 times its time for loops, includes and components (`benchmarks/README.md`). No performance claims are made beyond those measurements.

## Stability

0.x: breaking changes are possible between minor versions and are listed in `CHANGELOG.md`. A 1.0 needs, at least:
- the compatibility matrix settled;
- the AST and helper APIs reviewed for stability;
- feedback from real use.

## Installing

```toml
[dependencies]
rustblade = "0.1"
# or, for a framework: rustblade-laravel, rustblade-axum or rustblade-actix
```

```sh
cargo install rustblade-cli    # the `rustblade` command
```

## How it was published

- Published in dependency order: `rustblade-core`, then `rustblade`, then `rustblade-axum`, `rustblade-actix`, `rustblade-laravel` and `rustblade-cli`.
- Before uploading, `cargo package` built each crate from its packaged files.
- GitHub private vulnerability reporting is enabled, and `SECURITY.md` points to it.
