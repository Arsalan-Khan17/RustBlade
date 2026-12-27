# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [Semantic Versioning](https://semver.org/); 0.x releases may change the public API.

## [Unreleased]

### Changed

- **`rustblade report`'s summary line shows the auto-conversion rate** — `34 construct(s) convert automatically (87%), 5 need manual work` — so the percentage you can quote is the one measured on your own templates, not just ours. Counts are unchanged; the per-file lines and `--json` output are unchanged.

## [1.0.0-rc.1] - 2026-12-25

**Release candidate: the template language is frozen for 1.0.** From here on, only bug fixes until 1.0.0; new syntax waits for 1.1. `rustblade`, `rustblade-core`, `rustblade-macros` and `rustblade-cli` go to 1.0.0-rc.1; the adapters stay 0.x (`rustblade-axum`, `rustblade-actix`, `rustblade-laravel` 0.9.0). Template output is unchanged.

### Changed

- **`rustblade migrate --compiled` converts `in_array($needle, $haystack)`** to `haystack.contains(&needle)`. (Runtime templates still flag it: the expression language has no list `contains`. A third `$strict` argument stays manual.)
- **Licenses and crate metadata name the copyright holder** (Arsalan Khan), replacing the `The RustBlade Contributors` placeholder.

## [0.8.0] - 2026-12-25

The 0.8 cycle: the last Blade differences decided, the Laravel comparison and compiled-equivalence coverage widened, the benchmark baseline refreshed. Template output is unchanged from 0.7.1.

### Added

- **`attributes.prepends(value)` in compiled templates** (`view!` and `#[derive(Template)]`), matching the runtime engine and Blade: a `merge` default marked with `prepends` is appended to by the caller's value (`value given`, a repeated value kept once) instead of being replaced, as `class` is. Write `attributes.merge([("data-controller", attributes.prepends("profile"))])`; chain `merge` to combine it with plain defaults, since a Rust array is one type.

### Changed

- **`rustblade migrate`'s message for `@lang`, `@choice` and `@endlang`** now points at the `__` helper (`register a __ helper and write {{ __('messages.welcome') }}`), matching the engine's parse error, instead of saying translations "aren't supported yet".
- **`@json` and `@js` with extra arguments give a clear error** ("`@json` takes one value, not 2 (RustBlade's `@json` has no flags or depth)") instead of the generic "unexpected `,`". RustBlade's `@json`/`@js` always use Laravel's script-safe `JSON_HEX_*` escaping and support no flags or depth, by decision (`docs/COMPATIBILITY.md` §4). A view that `@extends` a layout still can't be `@included`, by decision — Blade allows it but behaves inconsistently; both are documented there.

## [0.7.1] - 2026-12-23

Security fixes from the first round of the 0.8 review (`docs/SECURITY.md` §16). Template output is unchanged.

### Security

- **`@js` isn't safe in a single-quoted attribute, and the docs said it was** (GHSA-6cqp-w22f-j853, medium, 0.7.0 only). Since 0.7.0 `@js` writes a string as `'…'` and a list or map as `JSON.parse('…')`, as Laravel's `Js::from` does, so in `onclick='go(@js(x))'` or `x-data='{ v: @js(x) }'` the first `'` ends the attribute, and data with spaces and `=` can add attributes such as `onfocus`. The output stays Laravel's, byte for byte. The docs now say double-quoted attributes only, `rustblade check` warns about `@js` in a single-quoted attribute value, and a browser test page shows the injection. **Check your templates:** run `rustblade check`, and double-quote any attribute that holds `@js`.
- **`view!` templates can no longer read the calling function's locals that weren't passed** (GHSA-j48m-gcx9-f35p, low). The template, a component or an `@each` view could print any local in scope where `view!` was called, though `docs/COMPILED.md` said that was a compile error. Everything the macro writes now has mixed-site hygiene, except the arguments' expressions. A template that relied on reading an unpassed local now fails to compile with "cannot find value": pass it, `view!(…, name)`. `#[derive(Template)]` wasn't affected.
- `docs/SECURITY.md` §3 documents two more limitations, both as in Blade: attribute names from a data map are checked for syntax, not safety (`onmouseover` is printed), and `route()` leaves `../` in path parameters.

## [0.7.0] - 2026-12-16

Templates print what Laravel 13.46 prints, byte for byte, apart from 6 documented differences that protect against injection. Checked on 504 cases (486 byte-identical); `docs/RELEASE-NOTES.md` has the upgrade steps.

### Changed (breaking): API

- **`rustblade_core::expression::BinaryOp` has the arithmetic operators**, and it and `UnaryOp` are `#[non_exhaustive]`, so later operators don't break code that matches them. `Html` gained a private field (`Html::escaped_text`). 0.7 is a breaking release for `rustblade-core`'s API as well as for template output.
- **`rustblade_core::ast::Test::Isset` holds a `Vec<Expr>`**, for `@isset(a, b)`.

### Changed (breaking): template output, closer to Blade

These change what existing templates print. Each now matches Laravel 13.46's output, checked by the Laravel comparison (`tests/laravel-conformance`):
- **`{{ true }}` prints `1`, and `{{ false }}` nothing**, as PHP prints booleans (D-4 revised). Floats print as PHP's `echo` does: 14 significant digits, `1.0E+25`, `0.3` for `0.1 + 0.2`. Runtime and compiled templates.
- **`"0"` is falsy**, as in PHP (D-5 revised). `NaN`, trusted HTML, slots and attribute bags are truthy (objects in Blade), so an empty slot is truthy: test it with `slot.isEmpty()`.
- **`@switch` falls through**, as in PHP (D-7 revised): a case without `@break` goes on into the next case's body. A `@switch` must start with a `@case`, as Blade's compiled PHP requires. Runtime and compiled templates.
- **`@stack` prints what was pushed before it**, as in Blade: a page's pushes reach its layout's stacks, but a push below a `@stack` in the same view, or from a partial rendered after it, doesn't. Until now stacks were filled after the whole render. Runtime and compiled templates.
- **`@foreach` variables keep their last values after the loop**, as in PHP (runtime templates).
- **Whitespace is Blade's, byte for byte** (D-8 revised). The line break right after a directive or a component tag goes, as PHP drops it after Blade's compiled `?>`, and the indentation before it stays; until now, a line holding only directives was removed whole. Every view's output (page, layout, include, component) starts without white space, as Laravel's PHP engine `ltrim`s it, and a template that extends a layout prints a line break before it unless it ends with a directive, as Blade does. Runtime and compiled templates.
- **Component attributes are escaped as Blade escapes them.** A quoted attribute (`title="{{ $name }} & co"`) is the text as written with each echo escaped, a string that is already escaped (`Html::escaped_text`; `compiled::EscapedText` in compiled templates): the attribute bag and `{!! title !!}` print it as it is, and `{{ title }}` escapes it again, so `&` shows as `&amp;` as on a Laravel page. A bound string (`:title="$t"`) is the raw value as a prop and is escaped once in the bag. Rust components get quoted attributes as `Value::Str` of the escaped text, as a class component's constructor does in Laravel.
- **`@json` and `@js` write exactly what Laravel writes**: `\/`, `\u00e9`-style escapes and PHP's floats in `@json`; `@js` gives `'…'` for a string, `JSON.parse('…')` for a list or map, and numbers, booleans and `null` as they are (it used Laravel Rust's `` JSON.parse(`…`) `` form for everything). The `json()` helper writes PHP's `json_encode` output too.

### Changed (breaking): other

- **`'` is escaped as `&#039;`, as Laravel does**, instead of `&#39;`. Browsers read both as the same character, but now pages with apostrophes are byte-identical to Laravel's. Checked against Laravel 13.45's `e()` and `Blade::render`. Found by comparing RustBlade with another Blade engine for Rust.
- **A `__gate` in a template's data is ignored.** Pass the gate with `RenderRequest::gate`, `Builder::share`, `rustblade_laravel::share_gate`, or `__gate` in `view!`, as documented.
- `Builder::assign_directive` panics for the variables RustBlade reserves (`loop`, `attributes`, `slot`, the gate's) and for a variable that isn't a name.

### Added

- **`@code`, RustBlade's `@php`:** `@code(total = 0)` and `@code … @endcode` assign template variables (`=`, `let`, `+=`, `-=`, `*=`, `/=`, `%=`), as `@php` does in Blade; an included view gets a copy. In compiled templates, `@code` holds Rust statements. `@php` is still an error, whose help points at `@code`.
- **`@for` with Rust's syntax, and `@while`:** `@for(i in 0..n)`, `@for(i in (1..=n).rev())`, `@for(i in (0..n).step_by(2))`, `@for(item in items)`; `@while(condition)`. Both take `@break` and `@continue`, and count toward the iteration budget, so an endless loop ends with an error. Compiled templates: Rust's `for` and `while`.
- **Arithmetic in runtime templates** (D-2 revised): `+ - * / %`, as Rust computes them (`7 / 2` is 3; overflow and division by zero are errors; an integer and a float don't mix), and `+` joins two strings.
- **`rustblade migrate`** converts arithmetic, `@php` assignments (`$x = …`, `$x += …`, `$x++`) to `@code`, Blade's counting `@for($i = 0; $i < $n; $i++)` to `@for(i in 0..n)` (with `<=`, `+= N` and counting down), and `@while`. Checked against Laravel: 20 new cases, all byte-identical.
- **`number_format(…)` and `round(…)`**, as PHP's, with PHP 8.4's rounding (`round(1.005, 2)` is `1.01`), checked against PHP 8.5 on 17,620 values (`tests/php-numbers`). `rustblade migrate` converts every form of both as written, instead of `format('{:.2}', x)` with a warning or a TODO.
- **`@push('name', content)` and `@prepend('name', content)`**, Blade's inline form.
- **`@isset(a, b, …)`**: true when every value is set, as PHP's `isset`. Runtime and compiled templates; `rustblade migrate` keeps the form, or writes `@if(let (Some(a), Some(b)) = (a, b))` with `--compiled`.
- **`<x:name>`**, Blade's other component prefix, for components and slots (`<x:slot:title>`). Runtime and compiled templates.
- **`attributes.prepends(value)`**, Blade's appendable default: `attributes.merge({ 'data-controller': attributes.prepends('profile') })` appends a given value to the default, as `class` is appended. Runtime templates.
- **`{!! '<br>' !!}`**: a string written in the template, or a conditional between such strings, prints as it is, as in Blade. A string from data still needs `Html::trusted` (D-1).

### Security

Found by the 0.7 review (`docs/SECURITY.md` §15), each with a regression test:
- **The gate can't be forged by data.** `@can`, `@auth` and the other authorization directives read `__gate` like any variable, so a `__gate` key in the template's data, or in a map passed to `@include`, overrode the application's gate. The gate is now read only from the render's shared data, which `RenderRequest::gate` and `rustblade_laravel::share_gate` use.
- **Attribute names from data can't inject markup.** A map given to `attributes.merge(map)` makes its keys attribute names, and they were printed as they are. An invalid name is now a render error.
- **Compiled templates:**
  - untrusted text merged with a trusted class or style is escaped; before, it lost its escaping;
  - a component or `@each` view can't reach the caller's variables by indexing, calling or `format!` capture, nor read `self`. Before, only reading a variable by name was refused;
  - `compiled::last_error` is cleared at the start of each render.
- **Limits:** `@stack` output counts against `max_output_bytes`, and `route()` takes linear time in its parameters (32,000 query keys took 2.74 s).

- **Compiled templates:** a template name that isn't a Rust identifier is a located compile error, instead of a panic in the macro. One example is an `@slot`, prop or `@each` variable named `t\0tle`. Found by the new `compiled` fuzz target, which also found that a pattern in `@foreach(items as …)`, `@if(let …)` or `@case(…)` that isn't a Rust pattern was emitted as it was: it is now a located error too.

### Fixed

Found by the new small cases in the Laravel comparison (`tests/laravel-conformance/cases/`), each checked against Laravel 13.46.0:
- **Output outside sections in a template that `@extends` a layout prints before the layout**, as in Blade, in runtime and compiled templates. It was discarded. Blank lines between sections now print too, as they do in Laravel. `rustblade check` still warns about such output.
- **`@hasSection` and `@sectionMissing` count an empty section as missing**, as Blade's `! empty(trim(…))` does: empty, white space or `0`.
- **`@` after `.` or a non-ASCII letter starts a directive**, as in Blade: `x.@method('PUT')` prints the hidden field. Only an ASCII letter, digit or `_` before `@` makes it text, as in an e-mail address.
- **`<x-dynamic-component component="alert">`**, with the name written in the tag, works as in Blade; it needed `:component`.
- **View names may use `/`**: `@include('partials/row')` is `partials.row`, as Laravel's view finder reads it.
- **`rustblade migrate`:** in `@class(['a', 'a' => $on])` the unkeyed `a` stays always on (a later `'a' => $on` replaced it, so `a` disappeared when `$on` was false); and `$header->attributes->class(…)` on a named slot converts.

### Changed

- **The Laravel comparison has 504 cases**: the 25 pages and 479 small cases, one construct each. 486 are byte-identical; the rest are refused by both engines, or one of 6 documented differences (D-1 for strings from data, `@class`/`@style` escaping); `docs/COMPATIBILITY.md` §4 and §4a.
- **`rustblade-laravel` works with Laravel Rust 0.3**: the requirement is now `>=0.2.0, <0.4`, and the adapter's tests pass against 0.2.0 and 0.3.0. The lock file uses 0.3.0.
- **The Laravel comparison runs against Laravel 13.46.0.** Composer no longer installs 13.45.0, which has security advisories. It passes the gate as an application does, in shared data, and its `gate` page is now byte-identical.
- **Translations aren't in 1.0** (`docs/COMPATIBILITY.md`). The `@lang`/`@choice` error now says to register a `__` helper and write `{{ __('key') }}`, instead of pointing at the roadmap.
- **The browser tests cover compiled templates:** 241 pages, 726 checks in Chromium, Firefox and WebKit.

## [0.6.0] - 2026-12-09

Tooling and diagnostics. Nothing in the public API or the template language breaks.

### Added

- **`rustblade check` reports every syntax error in a file**, not only the first.
  - A bad expression or argument list is reported without knock-on errors from the block it opens.
  - New `--directive NAME` and `--if-directive NAME` options, as for `migrate`, so registered custom directives aren't warned about as text.
- In `rustblade-core`, `parser::parse_recovering`, which returns every error it finds. In `rustblade-cli`, `check_source_with` and `check_dir_with`.
- **Editor support:** a VS Code extension in `editors/vscode` that highlights `.blade.rs` templates. CI runs its grammar tests and builds the `.vsix`. It isn't on the Marketplace yet.
- The README shows the `.gitattributes` lines that make GitHub treat an application's `.blade.rs` files as Blade.

### Changed

- **Compiled templates:** echoing a value that is neither `Display` nor `rustblade::Html` fails with "`{{ … }}` can't print `T`", and notes on what to do.
  - Before, it failed with "no method named `__rustblade_echo`" and a list of RustBlade's internal traits.
  - The error code is now E0277 instead of E0599.
- `docs/COMPILED.md` has a new section, "Compile errors", on where rustc reports type errors in templates and why.

### Documentation

- **`docs/GUIDE.md`:** a guide from a first template to a framework application, covering both modes, Laravel Rust, Axum and migration. Its examples that use only `rustblade` run as doctests.
- **Every public item of `rustblade` has an example**, 198 of 198 (13 before). That includes what it re-exports from `rustblade-core`.
  - All are doctests.
  - CI fails if an item loses its example (`scripts/count-examples.py`).
- Writing the examples corrected three statements:
  - `Error`'s documented help text;
  - `Builder::max_depth` now says the template itself is the first level;
  - an example on `compiled::Attributes::merge` shows that `merge`'s defaults come first, as in Blade.

## [0.5.0] - 2026-12-06

Performance, and `Blade::if`. Runtime templates now take 1.05–1.33× MiniJinja's time on loops, includes and components on GitHub's runners (from 2.16–2.51× on one machine for 0.4.0), and CI checks every change against a stored baseline. Nothing in the public API breaks.

### Changed

- **Faster runtime templates.** Measured on one machine (`benchmarks/README.md`), against 0.4.0: a 1,000-row loop takes 52% less time, 1,000 includes 50% less, and 1,000 components 45% less.
  - `loop` is built only for loop bodies that may read it, and from a prepared map when it is.
  - An `@include` with a literal view name looks its view up once per render, not once per iteration. With `reload` on, an edit to that view during a render shows from the next render, as it already did for every other view.
  - A component's view is looked up once per render, not on every use.
  - Error notes such as "included from page:2" are built only when there is an error.
- **Error messages from `@can`, `@auth`, `@env` and custom conditions** are the directive's own message, no longer prefixed with an internal function's name (`` `@gate(…)` failed: ``).

### Added

- **Custom conditions, Laravel's `Blade::if` (decision R-6).**
  - `Builder::if_directive("disk", |args| Ok(…))` makes `@disk(args)`, `@unlessdisk(args)`, `@elsedisk(args)` and `@enddisk`, as `Blade::if('disk', …)` does.
  - `@elseif` and `@else` work inside them.
  - `rustblade report`/`migrate --if-directive NAME` keeps all four.
  - Runtime templates only.
- In `rustblade-core`, `CustomKind::Condition` and `ConditionForm`, and `CustomDirectives::condition_form` and `recognises`.
- `Map::reserve` and `Map::values_mut`.

## [0.4.0] - 2026-12-05

Closing the migration gaps: more of Blade, `route()`, authorization, and migration to compiled templates. On laravel.io's 136 views, the items left for manual work go from 793 (0.3.0) to 597 with `rustblade report`, and 337 with `report --compiled`.

### Changed (breaking)

- **`rustblade-laravel` targets Laravel Rust 0.2** (`laravel-rust = "0.2.0"`). Applications on Laravel Rust 0.1 stay on `rustblade-laravel` 0.3. Laravel Rust 0.2.0's only breaking change, the `migrations!` macro, isn't used by the adapter.
- **Compiled templates:** `slot` and named slots are `rustblade::compiled::Slot` instead of `Html`, so they can carry slot attributes. `Slot` prints the same and dereferences to `Html` (`slot.is_empty()`, `slot.as_str()`); code that passes a slot to a function taking `Html` needs `slot.html()`.
- **Template language:** `@component`, `@componentFirst`, `@slot` and their end directives are now directives; before, they were printed as text. The other new directives (`@each`, `@env`, `@production`, `@can`, `@auth`, …) were errors before, and `a ? b : c` was a syntax error.

### Added

- **`rustblade migrate --compiled` and `report --compiled` (decision R-9).** Converts Blade views to compiled templates, whose expressions are Rust. Method calls on application data (`$user->fullName()` → `user.full_name()`), arithmetic, concatenation (as `format!`), the ternary operator (as `if … else …`), `@isset` (as `if let Some`), `@csrf` and `route()` convert; each translation is parsed as a Rust expression before it's written, and `cargo build` checks the rest. An end-to-end test converts Blade views, renders them with `view!`, and compares the HTML with Laravel 13.45's.
- **The conditional operator (decision R-2):** `a ? b : c` and `a ?: b` in runtime templates, with PHP 8's precedence and associativity (`Expr::Conditional`). Its Laravel conformance page is byte-identical.
- **`route()` (decision R-7).**
  - `Builder::routes(Routes::new().add("articles.show", "/articles/{article:slug}"))`: a port of Laravel's `RouteUrlGenerator`, checked against Laravel 13.45 on 43 cases.
  - In Laravel Rust, `RouteHandlers::new().add("articles.show", handlers::articles::show)` and `BladeEngine::route_handlers`: the URL comes from Laravel Rust's route table through `laravel::url::route`.
  - Compiled templates take `route(…)` too (`compiled::set_routes`, `RouteHandlers::use_in_compiled_templates`).
- **Custom directives (decision R-6).** `Builder::directive(name, fn)` prints a value, and `Builder::assign_directive(name, variable)` sets a variable that the layout and later includes see: the two ways applications use `Blade::directive`. As in Blade, an unregistered `@name` stays text. `rustblade report`/`migrate --directive NAME` keep registered directives.
- **`@can`, `@cannot`, `@canany`, `@auth`, `@guest`** and their `@else…` forms, answered by a `rustblade::Gate` the application fills before rendering (`RenderRequest::gate`, `rustblade_laravel::share_gate`, `__gate` in `view!`). An unasked question is an error. The `gate` conformance page is byte-identical with Laravel's.
- **`@each`, `@env`/`@production`, `@stop`/`@append`/`@overwrite`**, with Laravel's semantics (`Builder::environment`; the Laravel Rust adapter uses `app.env`).
- **`@component`/`@componentFirst` with `@slot`,** Blade's directive form of components, as Laravel's `ManagesComponents`.
- **Compiled templates** gain `@each`, `@env`/`@production` (`compiled::set_environment`), `@stop`, `@aware`, slot attributes, `route()`, the authorization directives and `@component`, each checked against the runtime engine. `<x-dynamic-component>` stays unsupported, with the reason in `docs/COMPILED.md`.
- New in `rustblade-core`: `CustomDirectives`, `CustomKind`, `tokenize_with`, `parse_with`, `Node::Custom`, `Node::Each`, `Node::SectionClosedBy`, `SectionClose`, `Node::DirectiveComponent` and `Node::DirectiveSlot` (`Node` and `Expr` are non-exhaustive). In `rustblade-cli`'s library: `migrate_with`, `migrate_dir_with`, `report_dir_with`, `Options` and `Target`.
- The Laravel conformance suite has 24 pages (17 at 0.3.0).

### Fixed

- **Compiled templates:** a `@push`, `@prepend` or other code outside the sections of a template that uses `@extends` was dropped. The template now runs in source order before its layout, as in Blade and the runtime engine.
- **Compiled templates:** include and component data couldn't use a Rust keyword, such as Blade's usual `type`, as a key.

### Security

- `Cargo.lock` updates `time` to 0.3.47 (RUSTSEC-2026-0009) and `ctutils` to 0.4.4 (RUSTSEC-2026-0385), dependencies of actix-web and Laravel Rust. Applications resolve their own versions; update them too.

### Dependencies

- Compatible updates in `Cargo.lock`, including actix-web 4.21.0. Laravel Rust 0.2.0 pulls in `multer` 4.0.0-rc.1, a pre-release, through its own requirement.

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

[Unreleased]: https://github.com/Arsalan-Khan17/RustBlade/compare/v1.0.0-rc.1...HEAD
[1.0.0-rc.1]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.8.0...v1.0.0-rc.1
[0.8.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/Arsalan-Khan17/RustBlade/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Arsalan-Khan17/RustBlade/releases/tag/v0.1.0
