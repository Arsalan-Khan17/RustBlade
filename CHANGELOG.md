# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [Semantic Versioning](https://semver.org/); 0.x releases may change the public API.

## [Unreleased]

### Added

- **`rustblade migrate --compiled` and `rustblade report --compiled` (decision R-9).** Converts Blade views to compiled templates, whose expressions are Rust. Method calls on application data (`$user->fullName()` → `user.full_name()`), arithmetic, concatenation (as `format!`), the ternary operator (as `if … else …`), `@isset` (as `if let Some`) and `@csrf` convert; each translation is parsed as a Rust expression before it's written, and `cargo build` checks the rest. On laravel.io, manual items drop from 793 to 573.
  - An end-to-end test converts Blade views, renders them with `view!`, and compares the HTML with Laravel 13.45's.
  - Library: `migrate_with`, `migrate_dir_with`, `report_dir_with` and `Target` in `rustblade-cli`.

- **`route()` (decision R-7).** `Builder::routes(Routes::new().add("articles.show", "/articles/{article:slug}"))` registers Laravel's `route(name, parameters, absolute)` helper; `BladeEngine::routes` does it in the Laravel Rust adapter, with absolute URLs on the request's origin. The URL generation is a port of Laravel's `RouteUrlGenerator`, and 43 cases are checked against Laravel 13.45's output. `rustblade migrate` converts `route()` calls.
- **The conditional operator in runtime templates (decision R-2):** `a ? b : c` and `a ?: b`, with PHP 8's precedence and associativity; a new `Expr::Conditional`. `rustblade migrate` converts PHP's. The Laravel conformance page for it is byte-identical with Laravel's output.
- **Custom directives (decision R-6).** `Builder::directive(name, fn)` makes `@name(args)` print what the function returns, as `{{ }}` does, and `Builder::assign_directive(name, variable)` makes `@name(value)` set a variable that the layout and later includes see, the two ways applications use `Blade::directive`. As in Blade, an unregistered `@name` stays text. New in `rustblade-core`: `CustomDirectives`, `CustomKind`, `tokenize_with`, `parse_with` and `Node::Custom`. `rustblade report`/`migrate --directive NAME` keep registered directives and translate their arguments. The Laravel conformance page for them matches Laravel apart from whitespace.
- **`@each`, `@env`/`@production`, and `@stop`/`@append`/`@overwrite`,** with Laravel's semantics: `@each`'s view sees only `key`, the item and shared data; `@env` uses `Str::is` wildcards on `Builder::environment` (default `APP_ENV`, else `production`; the Laravel Rust adapter uses `app.env`). Laravel conformance pages: `each-env` is byte-identical, `section-ends` equal apart from whitespace. New in `rustblade-core`: `Node::Each`, `Node::SectionClosedBy`, `SectionClose`.
- **Compiled templates:** `@each`, `@env`/`@production` (`compiled::set_environment`), `@stop`, `@aware`, and slot attributes (named slots are now `compiled::Slot`, which dereferences to `Html`). Each is checked against the runtime engine. `<x-dynamic-component>` stays unsupported, with the reason in `docs/COMPILED.md`.
- **`route()` for Laravel Rust's handlers:** `RouteHandlers::new().add("articles.show", handlers::articles::show)` and `BladeEngine::route_handlers`: the URL comes from Laravel Rust's route table through `laravel::url::route`. **Compiled templates** take `route(…)` too (`compiled::set_routes`, `RouteHandlers::use_in_compiled_templates`), and `migrate --compiled` converts it.
- **`@can`, `@cannot`, `@canany`, `@auth`, `@guest`** with their `@else…` forms, answered by a `rustblade::Gate` the application fills before rendering (`RenderRequest::gate`, `rustblade_laravel::share_gate`, `__gate` in `view!`). An unasked question is an error. The `gate` conformance page is byte-identical with Laravel's (`Gate::define` and a signed-in user).
- **`@component`/`@componentFirst` with `@slot`,** Blade's directive form of components, in both modes, as Laravel's `ManagesComponents`.
- On laravel.io (its four directives registered), runtime `report` lists 597 manual items and `report --compiled` 337.
- On laravel.io, runtime `report` now lists 688 items needing manual work (793 at 0.3.0).

### Changed

- **Compiled templates:** `slot` and named slots are `rustblade::compiled::Slot` instead of `Html`, so they can carry slot attributes. `Slot` prints the same, and dereferences to `Html` (`slot.is_empty()`, `slot.as_str()`); code that passes a slot to a function taking `Html` needs `slot.html()`.

### Fixed

- **Compiled templates:** a `@push`, `@prepend` or other code outside the sections of a template that uses `@extends` was dropped. The template now runs in source order before its layout, as in Blade and the runtime engine.

## [0.3.0] - 2026-12-04

Compiled templates: any Rust expression in `{{ }}` (decision R-8). No breaking changes from 0.2.

### Added

- **Compiled templates (R-8, opt-in, feature `derive`, new crate `rustblade-macros`).** A `.blade.rs` template is turned into Rust at build time, so `{{ }}` and directive arguments take any Rust expression, including methods on your own types.
  - **Two ways in:**
    - `rustblade::view!("users.index", users = &users)`, like Blade's `view()`, with variable types inferred;
    - `#[derive(Template)]` on a struct.
  - **Coverage:** expressions, conditions (`if let` too), `@switch` with Rust patterns, loops with `loop`, includes, layouts, stacks and `@once`, `@class`/`@style`, `@json`/`@js`, fragments, and components with props, attribute bags, named and optional slots.
  - **Checked at compile time:** `{!! !!}` only compiles for trusted HTML, and components can't read the caller's variables.
  - **Tests:** equivalence tests render the same pages with both engines and require identical HTML.
  - **Documentation:** `docs/COMPILED.md`.

## [0.2.1] - 2026-12-03

Documentation only: no change to the API or to templates.

### Added

- Each crate has its own README for its crates.io page, with full GitHub links. The Rust examples in them are compiled as doctests, and the `rustblade` ones run, so the pages can't drift from the API.

### Fixed

- The `rustblade` crate documentation (docs.rs) still described Milestone 2; it now summarises the current features.

## [0.2.0] - 2026-12-03

Templates use Rust's own features, and the API is reviewed and checked in CI. See `docs/RELEASE-NOTES.md` for upgrading from 0.1.

### Changed (breaking)

Functions on values are now Rust's (decision D-10):

- Strings, numbers, lists and maps have Rust std methods: `name.to_uppercase()`, `items.len()`, `title.trim()`, `price.round()`, `tags.join(', ')` and more (`docs/SYNTAX.md` §3.8). Each calls the std method it is named after.
- The helper `format(spec, args…)` is Rust's `format!` at render time, checked against the macro for every supported form.
- Removed:
  - the helpers `upper`, `lower`, `length` and `number_format` (0.1);
  - the `.length` pseudo-property.

  Each now fails with an error naming its replacement.
- **`Map` is RustBlade's own type**, no longer an alias of `indexmap::IndexMap`.
  - It has `new`, `with_capacity`, `len`, `is_empty`, `get`, `get_mut`, `contains_key`, `insert`, `remove` (keeps the order), `iter`, `iter_mut`, `keys`, `values`, `map["key"]`, `Extend`, `FromIterator` and `IntoIterator`.
  - `IndexMap`-only methods such as `entry`, `shift_remove` and `get_index` are gone.
  - `insert` takes any `Into<Arc<str>>` key: write `map.insert("name", value)`; `"name".into()` is now ambiguous.
- `rustblade-core` and the `rustblade-cli` library are documented as internal (`docs/API.md`).

### Added (0.2)

- `docs/API.md` and generated listings of every crate's public items (`docs/api/`), checked in CI.
- CI:
  - `cargo semver-checks` against the latest release;
  - a publish dry run of all crates;
  - a `Release` workflow that creates the GitHub release from this changelog;
  - scheduled runs of the Laravel conformance suite (weekly) and fuzzing (nightly, opening an issue on a crash).
- `RELEASING.md`, and issue templates for bugs and Blade compatibility gaps.
- `rustblade migrate` converts PHP functions to their Rust form, such as `strtoupper` → `to_ascii_uppercase()` and `count` → `len()`. It warns where Rust differs, as with `number_format(x, 2, '.', '')` → `format('{:.2}', x)`, which rounds halves to even. It marks `number_format` with thousands separators for manual work.

## [0.1.0] - 2026-12-03

The first release.

### Added

- `@extends('layout', { … })`: Blade's data argument for the layout.
- The built-in helper `number_format`, ported from PHP 8.5 and checked against 4,440 results from PHP.
- `rustblade-laravel` helpers `asset(path)` and `config(key, default)`; `config` reads `app.name`, `app.url`, `app.env` and `app.debug` only. `rustblade migrate` converts all three.
- `rustblade migrate` converts `isset(…)` and `empty(…)` inside expressions, chained attribute-bag methods (`$attributes->class([…])->merge([…])`) and `@extends` with data.
- `tests/laravel-conformance`: renders the same views with Laravel 13 and RustBlade and compares the HTML.
- A tested example for each feature in `README.md`.

### Fixed

Found by running RustBlade on laravel.io's views and comparing the output with Laravel:

- A component attribute's literal text was escaped when the bag printed, so `title="Tom &amp; Jerry"` showed `&amp;`, and a trusted-HTML echo in an attribute was escaped. Literal text is now markup, as in Blade, and printed values are trimmed, as in Blade.
- `rustblade migrate` rejected trailing commas in PHP arrays and argument lists, such as `@props(['article', ])`.
- `rustblade check` warned about `{{ a }}={{ b }}` in text as if it were an unquoted attribute, and now says when a parse error is on a line `migrate` marked as TODO.

- Milestone 8, quality:
  - Criterion benchmarks against MiniJinja 2.24.0 and rustlavel-view 0.9.1, with tests proving the engines render equivalent pages (`benchmarks/`);
  - six cargo-fuzz targets (`fuzz/`);
  - dependency review with cargo-deny in CI;
  - a security review (`docs/SECURITY.md` §13) and a root `SECURITY.md`;
  - draft release notes (`docs/RELEASE-NOTES.md`).
- Milestone 7, the migration tool: the `rustblade-cli` crate and its `rustblade` command.
  - `report`: what in a `.blade.php` directory converts automatically, and what needs manual work, with reasons and locations; possible custom directives, raw output, missing views and probable class components.
  - `migrate` (`--dry-run`, `--force`): writes `.blade.rs` beside each original, translating a documented PHP subset and keeping everything else verbatim behind `RUSTBLADE-TODO` comments.
  - `check`: parses `.blade.rs` files and reports errors with locations, plus warnings for unquoted echo attributes, unknown `@name(…)` and discarded output in extending templates.
  - Text and JSON output.
  - `docs/MIGRATION.md`.
- Milestone 6, web frameworks:
  - `rustblade-axum` and `rustblade-actix`: a `Views` handle, `render`, `render_fragment` and `render_with` to framework responses, and `ViewError` as `500` responses with optional details;
  - `Error::to_html_page`, shared by both;
  - `examples/axum` and `examples/actix`, serving the basic site.

- Milestone 5, the Laravel Rust integration:
  - the new crate `rustblade-laravel` (`BladeEngine`, `RustBladeServiceProvider`, `from_json`), registering `.blade.rs` with Laravel Rust's `ViewConfig::engine`;
  - loading through Laravel Rust's `ViewFinder`, including embedded package views and `vendor/` overrides;
  - Laravel's data layers and `with_html` markup;
  - session, CSRF, old input, validation errors, Vite, URL, `csp_nonce`, `head` and app helpers;
  - fragments, plain-text email bodies, and debug-mode reload;
  - per-application caches;
  - `TemplateError`s for Laravel Rust's debug page.
- In `rustblade`: `RenderRequest` and `RustBlade::render_with`, `render_fragment`, `@fragment`, `@csrf`, `@vite`, `@error`, `@session`, `Error::source_text`, and `LoadError::Other`.
- The `examples/laravel-rust` application.
- Milestone 4, components:
  - anonymous `<x-…>` components (self-closing, nested, dot and `namespace::` names, `<x-dynamic-component>`), with literal, interpolated, bound, passthrough and forwarded attributes;
  - `@props` and `@aware`, with camelCase prop names;
  - default and named slots with attributes and Blade's slot methods;
  - attribute bags (`AttributeBag`) with Blade's methods and merge rules;
  - isolated component scopes, with `Builder::share` for engine-wide data;
  - Rust-backed components (`Component`, `Builder::component`);
  - the example dashboard built from components.
- Milestone 3, includes and layouts:
  - `@include`, `@includeIf`, `@includeWhen`, `@includeUnless` and `@includeFirst`;
  - `@extends`, `@section`, `@yield`, `@show`, `@parent`, `@hasSection` and `@sectionMissing`;
  - `@push`, `@prepend`, `@pushOnce`, `@prependOnce`, `@pushIf`, `@stack` and `@once`;
  - one nesting budget for blocks, includes and layouts (`Builder::max_depth`);
  - a bounded parsed-template cache with development reload (`Builder::reload`, `Builder::cache_capacity`, `RustBlade::clear_cache`, `Loader::stamp`, `Stamp`);
  - `Error::notes()`;
  - the `examples/basic` multi-page example application.
- Milestone 2, lexer, parser and expressions:
  - directives `@if/@elseif/@else`, `@unless`, `@isset`, `@empty`, `@switch/@case/@default` (no fall-through), `@foreach`, `@forelse/@empty`, `@break`/`@continue` (with optional conditions), `@class`, `@style`, `@checked`, `@selected`, `@disabled`, `@readonly`, `@required`, `@json`, `@js` and `@method`; escapes `@@`, `@{{ }}` and `@verbatim`;
  - Blade's full `loop` metadata, including `parent` and `depth`;
  - the full expression language: `??`, `?.`, `&&`, `||`, `!`, comparisons, unary minus, list and map literals, and helper calls;
  - `Builder::helper` and the built-in helpers `json`, `length`, `lower` and `upper`;
  - the whitespace rule (lines holding only structural directives disappear);
  - nesting limits (32 blocks, 32 expression levels) and a loop-iteration budget;
  - snapshot tests, and browser security tests in Chromium, Firefox and WebKit.
- Milestone 1, the minimal rendering engine:
  - `rustblade-core`: template lexer (text, `{{ }}`, `{!! !!}`, `{{-- --}}`); expression parser (variables, `.`, `[ ]`, literals, parentheses); evaluator with strict missing-value errors; `Value`, `Html`, HTML escaping, spans and diagnostics.
  - `rustblade`: the `RustBlade` engine and `Builder`, `render` and `render_source`; `Context` and `context!`; serde ingestion (`to_value`), which keeps `Html` trusted and reads serde_json `arbitrary_precision` numbers; `ViewName` validation matching Laravel Rust's finder; `FileSystemLoader` (multiple roots, namespaces with `vendor/` overrides, root containment, size limit) and `MemoryLoader`; located errors with source excerpts.
- Milestone 0 research, architecture, syntax, compatibility and security documents.

### Fixed

- `rustblade migrate` wrote through a symbolic link at a target path (with `--force`, or always for a dangling link), which could overwrite a file outside the view directory. It now skips anything that isn't a regular file.
- `rustblade migrate` could loop forever on a component tag containing a vertical tab (found by fuzzing).
- Updated `time` to 0.3.47 (RUSTSEC-2026-0009) and `ctutils` to 0.4.4 (RUSTSEC-2026-0385) in the lockfile; both come in through actix-web and Laravel Rust.

### Changed

- Rendering `@foreach` no longer allocates the `loop` variable's field names on every iteration: 16% faster on the 1,000-row loop benchmark.

### Fixed (earlier milestones)

- The parser's directive dispatch grew in Milestone 5 enough that nesting at the limit overflowed a 1 MiB stack in some builds. It is now a thin dispatcher, measured at 751 KiB (debug) at the limit.

[Unreleased]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Arsalan-Khan17/RustBlade/releases/tag/v0.1.0
