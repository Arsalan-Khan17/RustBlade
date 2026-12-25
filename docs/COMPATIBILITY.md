# RustBlade Compatibility

**Status:** RustBlade 1.0.0-rc.1 (2026-12-25; template output unchanged since 0.7.0, 2026-12-16; the language is frozen for 1.0). A row moves to "Supported" only when a test covers it; the test file is recorded in the last column.

RustBlade is compatible with **Blade syntax**, not with PHP. "Compatible" means a Laravel developer recognises the construct and it behaves as Blade documents, except for the documented differences below.

## 1. File extensions

| Extension | RustBlade runtime | CLI |
|---|---|---|
| `.blade.rs` | **canonical**; the only extension the engine loads | output of `migrate`; input to `check` |
| `.blade` | not registered (possible future shorthand) | — |
| `.blade.php` | **never loaded** | input to `report` / `migrate` (never modified) |
| `.html` | not touched; stays with Laravel Rust's MiniJinja | — |

## 2. Directive matrix

Status values: **Planned (Mn)**, **Differs** (supported with a documented difference), **Not supported** (with a reason), **Supported** (tested; none yet).

| Blade | RustBlade | Status | Difference / reason | Test |
|---|---|---|---|---|
| `{{ $x }}` | `{{ x }}` | **Supported** (M1, full expressions M2) | no `$`; Rust-native expressions (SYNTAX §3); values print as PHP prints them: `true` as `1`, `false` and `null` as nothing, floats with 14 digits (0.7) | `crates/rustblade/tests/rendering.rs`, `security.rs` |
| `{!! $x !!}` | `{!! x !!}` | **Supported** (M1) — Differs | trusted HTML, scalars and strings written in the template (0.7); a string from data is an error (D-1); `RawOutput::AllowStrings` opt-out | `rendering.rs` (`raw_output_*`), `security.rs` |
| `{{-- --}}` | same | **Supported** (M1) | — | `rendering.rs`, `rustblade-core` lexer tests |
| `@{{ }}`, `@@` | same | **Supported** (M2) | also `@{!! !!}` | `crates/rustblade/tests/directives.rs`, core lexer tests |
| `@verbatim` | same | **Supported** (M2) | — | `crates/rustblade/tests/directives.rs` |
| `@if/@elseif/@else/@endif` | same | **Supported** (M2) | a directive glued to a word (`yes@endif`) is text, as in Blade | `crates/rustblade/tests/directives.rs`, snapshot `user_listing` |
| `@unless`, `@isset`, `@empty` | same | **Supported** (M2) | `@isset(a, b)` takes several values, as PHP's `isset` (0.7); all accept `@else` | `crates/rustblade/tests/directives.rs`, `compiled.rs`; conformance cases `conditionals--isset-*` |
| `@switch/@case/@break/@default` | same | **Supported** (M2) | falls through as PHP does (0.7; D-7 revised); the first label must be a `@case`, as Blade's compiled PHP requires | `crates/rustblade/tests/directives.rs`, core parser tests; conformance cases `conditionals--switch-*` |
| `@foreach`, `@forelse/@empty` | `@foreach(items as item)` | **Supported** (M2) | `key => value` form supported; maps iterate in insertion order; the loop variables keep their last values after the loop, as in PHP (0.7; runtime templates) | `crates/rustblade/tests/directives.rs`, snapshots |
| `@for`, `@while` | `@for(i in 0..10)`, `@while(cond)` | **Supported** (0.7) — Differs | `@for` has Rust's syntax (ranges, `.rev()`, `.step_by(n)`, lists), by the owner's decision; `rustblade migrate` rewrites Blade's C-style `@for`. Both count toward the iteration budget | `crates/rustblade/tests/directives.rs`, `compiled.rs`; conformance cases `code--for-*`, `code--while-*` |
| `@break`, `@continue` (+ conditional forms) | same | **Supported** (M2) — Differs | `@continue` inside `@switch` continues the loop (PHP: acts like `break`) | `crates/rustblade/tests/directives.rs` |
| `$loop->…` | `loop.…` | **Supported** (M2) | identical fields and index bases, including `parent` and `depth` | `crates/rustblade/tests/directives.rs` (`loop_metadata_matches_blade`) |
| `@class`, `@style` | `@class({ 'a': cond })` | **Supported** (M2) — Differs | map literal instead of a PHP array (keys that are always on use `true`); the names are escaped, where Blade prints them as they are; a name listed twice prints once | `crates/rustblade/tests/directives.rs` |
| `@checked/@selected/@disabled/@readonly/@required` | same | **Supported** (M2) | — | `crates/rustblade/tests/directives.rs` |
| `@json`, `@js` | same | **Supported** (M2) | byte-identical to Laravel's output (0.7); no flags or depth arguments; `@json` is not for double-quoted attributes (use `@js`) | `crates/rustblade/tests/directives.rs`, `tests/browser`, `tests/laravel-conformance` |
| `@include`, `@includeIf`, `@includeWhen`, `@includeUnless`, `@includeFirst` | same, data as a map literal | **Supported** (M3) — Differs | an included view can't `@extends` | `crates/rustblade/tests/layouts.rs` |
| `@each` | same | **Supported** (0.4) | the view sees only `key`, the item and shared data, as in Laravel; `raw|` text must be written in the template | `crates/rustblade/tests/each_env.rs`; conformance page `each-env` |
| `@extends`, `@section`, `@yield`, `@show`, `@parent`, `@hasSection`, `@sectionMissing` | same | **Supported** (M3) | `@extends` must be at top level, and takes Blade's optional data argument; `@parent` can't be forged by data; output outside sections prints before the layout, and an empty section counts as missing, as in Blade (0.7) | `layouts.rs`, `examples/basic/tests/pages.rs`, `tests/laravel-conformance` |
| `@stop`, `@append`, `@overwrite` | same | **Supported** (0.4) | compiled templates take `@stop` only | `crates/rustblade/tests/layouts.rs`; conformance page `section-ends` |
| `@push`, `@prepend`, `@stack`, `@pushOnce`, `@prependOnce`, `@pushIf`, `@once` | same | **Supported** (M3) | `@stack` prints what was pushed before it, as in Blade (0.7); the inline form `@push('name', content)` (0.7) | `layouts.rs`, `examples/basic/tests/pages.rs`; conformance cases `stacks--*` |
| `<x-name>` anonymous components | same | **Supported** (M4) | resolved as `components.name`, then `….index`, then `….name`; the `x-` or `x:` prefix, as Blade (`<x:alert>`, `<x:slot:title>`; `x:` since 0.7); quoted and bound attributes are escaped as Blade escapes them, so `{{ prop }}` of a quoted attribute shows `&amp;` as on a Laravel page (0.7) | `crates/rustblade/tests/components.rs`, `examples/basic`, `tests/laravel-conformance` |
| `@props`, `@aware` | `@props(['user'], { type: 'info' })` | **Supported** (M4) — Differs | map/list literals instead of PHP arrays; kebab → camelCase as in Blade (D-9); `@aware` sees only passed attributes, as in Blade | `components.rs` |
| `$attributes->merge/class/style/only/except/get/has/hasAny/missing/whereStartsWith/…`, `$slot->isEmpty()/isNotEmpty()/hasActualContent()` | `attributes.merge(…)`, `slot.isEmpty()` | **Supported** (M4) — Differs | same names and merge rules as Blade (D-6); `prepends` as a default in `merge` (runtime 0.7, compiled 0.8); `filter` (needs a closure) and `setAttributes` (changes the bag) unavailable | `components.rs`, `rustblade-core` component tests; conformance cases `components--prepends-*` |
| `<x-slot:name>`, `<x-slot name="">`, `$slot` | same / `slot` | **Supported** (M4) | trimmed as in Blade; slot attributes; conditional slots. Blade compiles `</x-slot>` to ` @endslot`, so text glued after it (`</x-slot>Body`) breaks the slot in Blade; RustBlade reads the tag, so it doesn't | `components.rs`; conformance page `aware-slots` |
| `<x-dynamic-component>` | same | **Supported** (M4) | `:component="name"`, or `component="name"` written in the tag (0.7) | `components.rs` |
| Class-based components (PHP) | `rustblade::Component` | **Supported** (M4) — Differs | Rust computes the view's data; no PHP classes or public-method exposure | `components.rs`, doc test |
| `@fragment` | same | **Supported** (M5) | first matching fragment; `RustBlade::render_fragment`, Laravel Rust `View::fragment` | `crates/rustblade/tests/host_api.rs`, `crates/rustblade-laravel/tests/laravel.rs` |
| `@method` | same | **Supported** (M2) | — | `crates/rustblade/tests/directives.rs` |
| `@csrf`, `@error`, `@session`, `@vite`, `old()`, `csrf_token()`, `route()` | same | **Supported** (M5; `route()` 0.4) | through helpers the Laravel Rust adapter registers per render; `route()` maps Blade names to Laravel Rust handlers (SYNTAX §5.10) | `rustblade-laravel/tests/laravel.rs`, `host_api.rs`; conformance `routes--*`, `forms--*` cross-check `route()`, `@csrf`, `old()`, `@error` and `@session` against Laravel (`@vite` excepted: needs a build manifest) |
| `@env`, `@production` | same | **Supported** (0.4) | the environment is `Builder::environment`, `APP_ENV`, or `production`; the adapter uses `app.env` | `each_env.rs`; conformance page `each-env` |
| `@auth`, `@guest`, `@can`, `@cannot`, `@canany` (+ `@else…`) | same | **Supported** (0.4) — Differs | answered by a `Gate` the application fills before rendering (Rust policies are typed and async); an unasked question is an error | `crates/rustblade/tests/gate.rs`; conformance page `gate` |
| `@component`/`@componentFirst`, `@slot` | same | **Supported** (0.4) | as Laravel's `ManagesComponents` | conformance page `directive-component` |
| `@lang`, `@choice`, `__()` | `{{ __('key') }}` with a helper you register | **Not supported in 1.0** (decided 2026-12-15) | they need a translator, which RustBlade doesn't have. Register a `__` helper (`Builder::helper("__", …)`) backed by your translations; in compiled templates, `__` is any Rust function in scope. `@lang` and `@choice` are errors whose message says this. They may come after 1.0. | `directives.rs::translations_point_at_a_helper` |
| `@php` … `@endphp`, `@php(…)` | `@code` … `@endcode`, `@code(…)` | **Supported** (0.7) — Differs | assignments in RustBlade's expressions (`total += item.price`), not PHP; Rust statements in compiled templates. `rustblade migrate` converts assignments, `++` and `--` | `directives.rs`, `compiled.rs`; conformance cases `code--php-*` |
| `<?php`, `@inject`, `@use` | — | **Not supported** | no PHP execution, by design; parse error with a hint | — |
| `Blade::directive()` custom directives | `Builder::directive`, `Builder::assign_directive` | **Supported** (0.4, R-6) — Differs | the application registers in Rust what the directive does: print a value, or set a variable (SYNTAX §5.10a); `Blade::if` is `Builder::if_directive` (0.5), with the four directives it makes | `crates/rustblade/tests/custom_directives.rs`; conformance pages `directives` and `conditions` (identical) |

## 3. Expression differences (Blade → RustBlade)

| Blade / PHP | RustBlade |
|---|---|
| `$user->name`, `$user['name']` | `user.name`, `user['name']` |
| `$a ?? 'x'` | `a ?? 'x'` |
| `$user?->name` | `user?.name` |
| `$a and $b`, `not $a` | `a && b`, `!a` |
| `'a' . $b` | `'a' + b` when `b` is a string, or markup interpolation (D-2). Compiled templates: `format!` |
| `$a + 1`, `$a * $b`, `$a % 2` | the same, as Rust computes them (0.7, D-2 revised): `7 / 2` is 3, and an integer and a float don't mix |
| `$a ? 'x' : 'y'`, `$a ?: 'x'` | the same (R-2, 0.4), with PHP 8's precedence and associativity |
| `route('name', $params, $absolute)` | the same (R-7, 0.4): in Laravel Rust, Blade names mapped to handlers, so the URL is Laravel Rust's; elsewhere, names registered with URIs; a model passed directly goes in a list: `route('x', [article])` |
| `count($items)`, `strlen($s)` | `items.len()`, `s.len()` (D-10) |
| `strtoupper`, `mb_strtoupper`, `trim`, `str_contains`, `implode`, `round` … | `s.to_ascii_uppercase()`, `s.to_uppercase()`, `s.trim()`, `s.contains(x)`, `list.join(sep)`, `x.round()` … (Rust std methods, D-10) |
| `number_format($x, 2)`, `round($x, 2)` | the same: helpers with PHP's rounding (0.7) |
| `number_format($x, 2, ',', '.')` | the same: all four arguments, as PHP's |
| `$attributes->merge([...])`, `$slot->isEmpty()` | `attributes.merge({...})`, `slot.isEmpty()` |
| `$obj->method()` on application data | not supported; compute in Rust |
| undefined variable: warning or exception | error, located (D-3) |
| `isset($a)`, `empty($a)` | `(a ?? null) != null`, `!(a ?? null)` (`rustblade migrate` converts them) |

## 4. Behavioural differences summary

1. Raw output prints trusted HTML, scalars and strings written in the template; a string from data is an error (D-1). Blade prints any string.
2. Missing data is an error unless guarded (D-3). So is it in Laravel, which throws for an undefined variable, property or array key (checked: `echo--missing-*`); RustBlade's error names the template line.
3. Whitespace is Blade's, byte for byte (D-8, revised 0.7; until then, lines holding only directives were removed).
4. Functions on values are Rust's (D-10), except `number_format` and `round`, which are PHP's (0.7). Where a migrated PHP function behaves differently from its Rust equivalent (`trim`, `max`, `implode`), the difference is Rust's, and `rustblade migrate` warns at the construct.
5. `route()`: a map passed as the parameters is PHP's array, and a map inside them is a model (its `id`, or the `{name:field}` field). A PHP array nested in the query string (`['filter' => ['type' => 'post']]`) can't be told apart from a model, so it's read as one; use a list or flat keys.
6. `@class` and `@style` escape the class names and styles they print; Blade prints them as they are, so `@class([$name])` with untrusted text can break out of the attribute there. A name listed both with and without a key (`['a', 'a' => $on]`) prints once, where Blade prints it twice.
7. Expressions are RustBlade's, not PHP's (§3): arithmetic is Rust's (`7 / 2` is 3, no mixing of integers and floats), there is no `.` (use `+` on strings), and `==` compares without PHP's type juggling (`'1' == 1` is false).
8. Compiled templates (`view!`, `#[derive(Template)]`) run Rust: `@foreach` variables end with the loop, and `{{ }}` takes Rust expressions (`docs/COMPILED.md`).
9. `@json` and `@js` take one value and no flags or depth: their script-safe escaping (Laravel's `JSON_HEX_*` flags) is always on, so there is nothing to pass, and `JSON_PRETTY_PRINT` and a depth aren't supported. Extra arguments are a clear error; `rustblade migrate` drops the flags.
10. A view that `@extends` a layout can't be `@included`; RustBlade refuses it with a clear error. Blade allows it, but its behaviour is fragile — the included page's sections share the render's state, so with sections on both sides Blade produces inconsistent output. RustBlade refuses rather than replicate that. (A component view can't `@extends` either.)

Until 0.7, RustBlade also differed in component attributes (escaped once where Blade escapes twice), `{{ true }}` (printed `true`), `"0"` (truthy), `@switch` (no fall-through), loop variables (dropped after the loop), stacks (filled after the whole render), `@json`/`@js` spelling and `number_format`'s rounding. Each now matches Laravel, checked by the comparison below.

## 4a. Checked against Laravel

`tests/laravel-conformance/run.sh` renders the same views with Laravel (`laravel/framework` 13.46.0, PHP 8.5; 13.45.0 until 2026-12-15, when Composer stopped installing it because of security advisories) and with RustBlade, after converting them with `rustblade migrate`, and compares the HTML. The views are 17 components from [laravel.io](https://github.com/laravelio/laravel.io) at a fixed commit and pages covering the constructs above. It fails if a difference appears that isn't listed in `compare.py`'s `KNOWN`, each one of the decisions above.

Latest run (2026-12-25): **523 cases**, 505 byte-identical, 12 refused by both engines and the same 6 documented differences, none unexpected. The comparison now covers the request-bound helpers `route()`, `@csrf`, `old()`, `@error` and `@session`, and `@fragment` (19 cases, all byte-identical); both sides register the same named routes and the same session fixture (`tests/laravel-conformance/README.md`). `@vite` stays Rust-only: its output needs a build manifest and depends on it. The comparison runs weekly in `.github/workflows/scheduled.yml`.

Run of 2026-12-15, after the 0.7 alignment: **492 cases** — the 25 pages and 467 small cases, one construct each, in `tests/laravel-conformance/cases/` (echo, expressions, conditionals, loops, attributes, escapes, JSON, numbers, includes, layouts, stacks, components, and `code`: `@php`, `@for`, `@while` and arithmetic, converted by `rustblade migrate`). **474 byte-identical**, 12 refused by both engines (missing variables, properties, keys, views and components, unclosed blocks), and 6 documented differences: strings from data in `{!! !!}` and inline `@push` (item 1, three cases), and `@class`/`@style` escaping and a repeated class name (item 6, three cases). No case differs in whitespace or entity spelling, and none unexpectedly.

Earlier that day: 418 cases, with 21 documented differences. Those cases then led to the 0.7 alignment: `{{ true }}`, `"0"`, `@switch` fall-through, loop variables after the loop, stack timing, `@json`/`@js` spelling, `number_format` and `round`, `{!! '…' !!}` and inline `@push` now match Laravel. The same cases found six places where RustBlade differed from Laravel, fixed too: `.@name` and `é@name` start a directive (only an ASCII letter, digit or `_` before `@` makes it text); `@hasSection`/`@sectionMissing` treat an empty section as missing; output outside sections in an extending template prints before the layout instead of being discarded; `<x-dynamic-component component="name">` without a colon; view names with `/` (`@include('inc/hello')`); and `rustblade migrate` reading `['a', 'a' => $on]` in `@class` (the unkeyed `a` is always on) and `$header->attributes->class(…)` on a named slot.

Earlier, 2026-12-06: 25 pages; 9 byte-identical, 9 equal apart from whitespace, 3 equal as parsed HTML, and the 4 documented differences. New: `conditions` (identical), a `Blade::if` condition with `@elsedisk`, `@elseif`, `@else`, `@unlessdisk` and inline use. Earlier, 2026-12-05: 24 pages; 8 byte-identical, 9 equal apart from whitespace, 3 equal as parsed HTML, and the 4 documented differences. New: `gate` (identical) and `directive-component`. Earlier, 2026-12-04: 22 pages; 7 byte-identical, 8 equal apart from whitespace, 3 equal as parsed HTML, and the 4 documented differences. New pages: `each-env` (identical), `section-ends`, `aware-slots`. An earlier run that day: 19 pages; 6 byte-identical, including the new `ternary` page (the conditional operator, R-2), and 6 equal apart from whitespace, including the new `directives` page (custom directives, R-6: a `@title` assignment read by the layout and an include, and an output directive). An earlier run the same day had 18 pages. The previous run (2026-12-03): 17 pages; 5 byte-identical (including the `strings` page, where PHP's string functions became Rust methods), 5 equal apart from whitespace (D-8), 3 equal as parsed HTML (the same attribute values, with entities spelled differently), and 4 with the documented differences 7–10. The run isn't in CI: it needs PHP, Composer and network access.

## 5. Framework compatibility

| Framework | Version targeted | Status |
|---|---|---|
| Standalone | — | **Supported** (M1): `RustBlade::render`, `render_source`, directory and in-memory loaders |
| Laravel Rust (`laravel-rust`) | 0.2 or 0.3 from RustBlade 0.7 (tested against 0.2.0 and 0.3.0); 0.2 from 0.4; 0.1.x for 0.3 | **Supported** (M5): `rustblade-laravel`, Rust 1.99+ |
| Axum | 0.8 (built and tested against 0.8.9) | **Supported** (M6): `rustblade-axum`, Rust 1.85+ |
| Actix Web | 4.x (built and tested against 4.20.0) | **Supported** (M6): `rustblade-actix`, Rust 1.89+ (actix-web's own minimum) |

## 5a. Migration tool

`rustblade-cli` (M7) converts `.blade.php` views; `docs/MIGRATION.md` lists exactly what it converts, what it marks for manual work, and what it can't detect. Tested on `tests/fixtures/laravel-blade/views` (`crates/rustblade-cli/tests/cli.rs`): the report and the migrated files are snapshots, and the migrated `users/index` page renders through RustBlade.

## 6. Minimum Rust versions

`rustblade-core`, `rustblade`, `rustblade-axum`, `rustblade-cli`: 1.85. `rustblade-actix`: 1.89 (from actix-web 4.20). `rustblade-laravel`: 1.99 (from `laravel-rust`). Each is checked in CI on its minimum.
