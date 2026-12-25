# Migrating Blade templates to RustBlade

`rustblade-cli` installs a `rustblade` command with three subcommands:

| Command | Reads | Writes | Exit code |
|---|---|---|---|
| `rustblade report <dir> [--compiled] [--json]` | `.blade.php` | nothing | 0, or 2 on an I/O error |
| `rustblade migrate <dir> [--dry-run] [--force] [--compiled] [--json]` | `.blade.php` | `.blade.rs` beside each original | 0, or 2 on an I/O error |
| `rustblade check <dir> [--directive NAME] [--if-directive NAME] [--json]` | `.blade.rs` | nothing | 1 if any template has an error, else 0; 2 on an I/O error |

`<dir>` is a view directory such as `resources/views`. Subdirectories are included; symbolic links aren't followed.

The tool never runs PHP and never changes a `.blade.php` file. `migrate` doesn't overwrite an existing `.blade.rs` file unless you pass `--force`.

By default `migrate` writes **runtime templates**, rendered by `RustBlade::new` and the framework adapters. With `--compiled` it writes **compiled templates**, rendered by `view!` and `#[derive(Template)]`, whose expressions are Rust; see [Migrating to compiled templates](#migrating-to-compiled-templates---compiled).

## Workflow

1. `rustblade report resources/views`: see what converts automatically and what needs manual work, with reasons, file, line and column.
2. `rustblade migrate resources/views --dry-run`: see which files would be written.
3. `rustblade migrate resources/views`: write the `.blade.rs` files.
4. Search for `RUSTBLADE-TODO`: each marks a construct kept exactly as written, with the reason in the comment.
5. `rustblade check resources/views`: parse every `.blade.rs` file. Repeat until it reports no errors.

`migrate` prints, per file, how many constructs it converted, how many TODOs it left, and whether the file is already valid RustBlade.

## The rule: convert only exact equivalents

A construct is converted only when RustBlade has an equivalent with the same meaning. Anything else is kept verbatim and marked:

```blade
{{-- RUSTBLADE-TODO: string concatenation (`.`) has no RustBlade equivalent (decision D-2) --}}{{ $user->first_name . ' ' . $user->last_name }}
```

Nothing is dropped silently. A marked construct usually stops the file from parsing, so `rustblade check` points at it until it is finished.

Every converted expression is re-parsed with RustBlade's own expression parser before it is written.

## What converts

| Blade (PHP) | RustBlade |
|---|---|
| `$user->name`, `$user?->profile` | `user.name`, `user?.profile` |
| `$items[0]['name']` | `items[0]['name']` |
| `$a ?? 'x'`, `&&`, `\|\|`, `!`, `and`, `or` | the same, with `and`/`or` as `&&`/`\|\|` |
| `===`, `!==`, `<>` | `==`, `!=`, `!=` (RustBlade's comparison is already strict) |
| `<`, `<=`, `>`, `>=`, parentheses | the same |
| `'single'` and `"double"` strings without `$` | `'single'` strings |
| integers, decimals, negative literals, `true`/`false`/`null` in any case | the same, lowercase |
| `['a', 'b']`, with or without a trailing comma | `['a', 'b']` |
| `['key' => $value]` | `{ 'key': value }` |
| `count($x)`, `strlen($s)` | `x.len()`, `s.len()` (both count bytes for a string, as PHP's `strlen` does) |
| `strtoupper`, `strtolower` | `to_ascii_uppercase()`, `to_ascii_lowercase()` (since PHP 8.2 they change only ASCII letters, as these do) |
| `mb_strtoupper`, `mb_strtolower` | `to_uppercase()`, `to_lowercase()` |
| `str_contains`, `str_starts_with`, `str_ends_with`, `str_replace('literal', $r, $s)` | `contains`, `starts_with`, `ends_with`, `s.replace('literal', r)` |
| `in_array($needle, $haystack)` | `haystack.contains(&needle)` (compiled templates only — the runtime expression language has no list `contains`; a third `$strict` argument stays manual) |
| `abs($x)` | `x.abs()` |
| `json_encode` | `json` |
| `asset()`, `config()` | the same helpers (`rustblade-laravel` registers them; `config` reads `app.name`, `app.url`, `app.env` and `app.debug`, or returns the default) |
| `url()`, `old()`, `csrf_token()`, `csrf_field()`, `session()`, `vite()`, `csp_nonce()` | the same helpers (the host registers them; Laravel Rust's adapter does) |
| `$attributes->merge([…])`, `->class([…])`, `->only(…)`, `$slot->isEmpty()` … | the same methods on `attributes` and `slot`, including chains such as `$attributes->class([…])->merge([…])` |
| `isset($a)`, `isset($a, $b)` inside an expression | `((a ?? null) != null)`, one test per argument |
| `empty($a)` inside an expression | `!(a ?? null)`, `@empty`'s test |
| `@extends('layout', ['key' => $value])` | `@extends('layout', { 'key': value })` |
| `$loop->first` and the other loop fields | `loop.first` |
| `@foreach ($users as $user)`, `($map as $k => $v)` | `@foreach(users as user)`, `(map as k => v)` |
| `@class(['p-4', 'active' => $on])`, `@style` | `@class({ 'p-4': true, 'active': on })` |
| `@props(['user', 'type' => 'info'])`, `@aware` | `@props(['user'], { 'type': 'info' })` |
| `@viteReactRefresh` | `{!! vite_react_refresh() !!}` |
| `<x-alert :type="$t" :$user class="m-{{ $n }}">` | `<x-alert :type="t" :user="user" class="m-{{ n }}">` |
| directives listed as Supported in `docs/COMPATIBILITY.md` | the same, arguments translated, names in RustBlade's spelling (`@endPushOnce`); Blade's case-insensitive names are normalised |

Text, comments, `@verbatim` blocks, `@@` and `@{{ }}` escapes, e-mail addresses, CSS at-rules and Alpine attributes (`@click`) are copied unchanged. The Blade reader follows Laravel's own rules for what is a directive: a directive glued to a word, as in `me@example.com`, is text.

### Arithmetic, `@php`, `@for` and `@while` (0.7)

| Blade (PHP) | RustBlade |
|---|---|
| `$a + 1`, `$a * $b`, `$a % 2`, `-$a` | the same; `/` warns, as Rust's integer division truncates (`7 / 2` is 3, PHP's 3.5) |
| `@php($total = 0)` | `@code(total = 0)` |
| `@php` `$n += $step * 2; $i++;` `@endphp` | `@code` `n += step * 2; i += 1;` `@endcode` |
| `@for($i = 0; $i < $n; $i++)` | `@for(i in 0..n)` |
| `@for($i = 1; $i <= $n; $i++)` | `@for(i in 1..=n)` |
| `@for($i = 0; $i < 10; $i += 2)` | `@for(i in (0..10).step_by(2))` |
| `@for($i = 10; $i > 0; $i--)` | `@for(i in (1..=10).rev())` |
| `@while($n > 0)` | `@while(n > 0)` |

A `@php` block that does more than assign (calls a function, uses `.=`) stays as a TODO. With `--compiled`, `@php` is a TODO: write the Rust statements in `@code`.

### Converted with a warning (D-10)

These PHP functions become their Rust std equivalent, which behaves differently on some inputs. The report shows a warning at each one.

| PHP | Rust | Where they differ |
|---|---|---|
| `trim`, `ltrim`, `rtrim` (one argument) | `trim()`, `trim_start()`, `trim_end()` | Rust removes all Unicode white space, including non-breaking spaces, but not NUL. |
| `floor`, `ceil` | `x.floor()`, `x.ceil()` | Rust has these on f64 only: an integer value is an error. |
| `max($a, $b)`, `min` | `a.max(b)`, … | Rust compares two values of the same type. |
| `implode($sep, $list)` | `list.join(sep)` | Rust's `join` needs a list of strings. |

`trim` with a character list and `str_replace` with arrays have no Rust std equivalent: they are marked for manual work.

**`number_format` and `round` (0.7)** convert as written, in every form (`number_format($x)`, `number_format($x, 2, ',', '.')`, `round($x, 2)`), without a warning: RustBlade's helpers of those names are PHP's, with PHP's rounding, checked against PHP 8.5 (`tests/php-numbers`). Compiled templates still get the Rust form, `format!("{:.2}", x)` and `x.round()`, with the warning.

### `@each`, `@env`, `@production`, `@stop`, `@append`, `@overwrite` (0.4)

They convert as written. In compiled templates `@env`'s patterns become Rust strings (`@env("local")`), and `@append`/`@overwrite` stay TODOs.

### Custom directives (0.4)

`rustblade report --directive title --directive svg resources/views` (and the same for `migrate`) treats those names as the application's custom directives (R-6): `@title('Articles')` is kept as written with its arguments translated, and arguments without a translation make it a TODO. Register each in Rust with what it does (`docs/SYNTAX.md` §5.10a). Compiled templates don't take custom directives, so with `--compiled` they are TODOs.

On laravel.io, registering its four (`title`, `canonical`, `shareImage`, `svg`) converts 38 of their 46 uses; the other 8 pass method calls (`@title($article->title())`), concatenation or interpolation.

### `@can`, `@auth`, `@component` and `route()` in compiled templates (0.4, later)

- `@can`, `@cannot`, `@canany`, `@auth`, `@guest` and their `@else…` forms convert as written; the application then passes a `rustblade::Gate` with the answers (`docs/SYNTAX.md` §5.10).
- `@component`/`@componentFirst` and `@slot` convert as written (compiled: data as `{ name: value }`, slot attributes as `[("class", "big")]`).
- With `--compiled`, `route('articles.show', $article->slug())` becomes `route("articles.show", article.slug())`, `['tag' => $tag]` becomes `[("tag", tag)]`, and `[$a, $b]` the tuple `(a, b)`. A model (`$article`) is passed as is, with a warning: pass its field or `rustblade::compiled::model(&article)`.

### `route()` and the conditional operator (0.4)

- `$a ? 'x' : 'y'` and `$a ?: 'x'` convert as written (R-2). PHP 8's error for an unparenthesised nested conditional (`a ? b : c ? d : e`) is RustBlade's too, so such an expression stays as a TODO.
- `route('name', …)` converts (R-7): `['tag' => $tag]` becomes `{ 'tag': tag }`, and a single value that isn't an array, such as `$article` or `5`, goes in a list, `[article]`, as Laravel's `Arr::wrap` does. Where that value is a variable, `report` warns: if it holds an array of parameters rather than a model or an id, remove the `[ ]`. Register the route names with `Routes` (`docs/SYNTAX.md` §5.10).

## What needs manual work, and why

| Construct | Why it isn't converted | What to do |
|---|---|---|
| `.` concatenation | PHP converts each side to a string, which RustBlade's `+` doesn't (decision D-2) | `a + b` for two strings, or write `{{ a }} {{ b }}` |
| method calls on application data, `->count()` | they run PHP code (decision D-6 keeps only Blade's own methods) | pass the value from Rust |
| `Class::method()`, constants, `new`, closures, `$this` | they reach PHP classes | pass the value from Rust; class components become Rust `Component`s |
| `"…$var…"` interpolation, casts, `@` suppression | not in the expression language | — |
| PHP functions without a helper (`__()`, `auth()`, `now()` …) | no RustBlade helper of the same meaning | register a helper, or pass the value |
| `@php` holding anything but assignments, `<?php ?>`, `@inject`, `@use`, `@unset` | they run PHP | move the logic to Rust |
| `@for` that isn't a counter (`$i = a; $i < b; $i++` and the like) | Rust's `for` takes a range | `@for(i in a..b)`, or `@foreach` over a list |
| `@lang`, `@choice`, `@dd`, `@dump` | not supported (see `docs/COMPATIBILITY.md`) | the replacement in the reason |
| `@json($x, flags)` | RustBlade takes no flags or depth | drop the flags |
| arrays that mix keyed and unkeyed entries (outside `@class`/`@style`) | no RustBlade value has that shape | split it |

## Warnings

`report` also lists things that convert but need a look:

- **Raw output** `{!! … !!}`: RustBlade prints only trusted HTML (`Html::trusted`) or scalars there, and a plain string is an error (decision D-1).
- **Possible custom directives**: an unknown `@name(…)` that isn't a CSS at-rule. RustBlade prints an unregistered `@name(…)` as text, as Blade does. Register the directive in Rust (`Builder::directive` or `Builder::assign_directive`, SYNTAX §5.10a) and pass `--directive name` to `report` and `migrate`: the directive is then kept, and its arguments translated. For a `Blade::if` condition, register it with `Builder::if_directive` and pass `--if-directive name`, which keeps `@name`, `@unlessname`, `@elsename` and `@endname`.
- **Missing views**: an `@include`, `@includeIf` or `@extends` with a literal name not found in the directory.
- **Probable class components**: an `<x-name>` without `components/name.blade.php`, `components/name/index.blade.php` or `components/name/name.blade.php`. In Laravel this is usually a class in `App\View\Components`.
- **Package views** (`pkg::name`): register their directory with `Builder::namespace`.

`check` warns about an echo used as an unquoted attribute value (`href={{ url }}`), about an unknown `@name(…)` that RustBlade will print as text (often a leftover custom directive), and about output outside sections in a template that uses `@extends`, which prints before the layout, as in Blade.

## What the tool does not detect

These need a human, because they depend on the data's types at run time:

- `==` doesn't juggle types: `'1' == 1` is false in RustBlade and true in PHP;
- a custom directive without parentheses (`@datetime`) isn't flagged: it is indistinguishable from text such as an Alpine attribute;
- dynamic view names (`@include($name)`) aren't checked for existence.

`check` reports every syntax error it can find in each file (0.6; before, only the first). Pass the same `--directive NAME` and `--if-directive NAME` as to `migrate`, so your custom directives are directives rather than text that looks like one.

## Migrating to compiled templates (`--compiled`)

**Decision R-9 (2026-12-04).** Compiled templates ([`docs/COMPILED.md`](COMPILED.md)) take any Rust expression, so much of what has to stay PHP in a runtime template has a Rust translation. `--compiled` writes that translation and leaves checking it to the compiler: `cargo build` reports a method your type doesn't have, or a type that doesn't fit, at the template line.

```sh
rustblade report resources/views --compiled    # what converts, for compiled templates
rustblade migrate resources/views --compiled   # writes compiled templates
```

Then render the views with `rustblade::view!("users.index", users = &users, …)` (feature `derive`), passing the values the templates read.

### What converts differently

| Blade (PHP) | Compiled template (Rust) |
|---|---|
| `$user->fullName()`, `$post->excerpt(100)` | `user.full_name()`, `post.excerpt(100)`: method names in snake_case; property names unchanged |
| `$post->type` | `post.r#type` (a Rust keyword after `.` is written raw) |
| `'text'`, `"text"` | `"text"`, a Rust string |
| `$a + $b * 2`, `-$x` | the same: Rust's operators |
| `'Hi ' . $name . '!'` | `format!("Hi {}!", name)` |
| `$n === 1 ? 'post' : 'posts'` | `if n == 1 { "post" } else { "posts" }` |
| `null`, `$x === null` | `None`, `x == None` |
| `isset($x)`, `empty($x)` | `x.is_some()`, `x.is_empty()` |
| `@isset($notice) … @endisset` | `@if(let Some(notice) = notice) … @endif`: inside, `notice` is the value |
| `@isset($user->nick)` | `@if(user.nick.is_some())` |
| `@isset($a, $b)` | `@if(let (Some(a), Some(b)) = (a, b))`; with a path, `@if(a.is_some() && user.nick.is_some())` |
| `@empty($items) … @endempty` | `@if(items.is_empty()) … @endif` |
| `[1, 2, 3]` | `[1, 2, 3]` |
| `@include('row', ['user' => $u])` | `@include('row', { user: u })` |
| `@class(['p-4', 'on' => $on])`, `$attributes->merge(['role' => 'alert'])` | `@class([("p-4", true), ("on", on)])`, `attributes.merge([("role", "alert")])` |
| `@props(['user', 'type' => 'info'])` | `@props(['user', 'type' => "info"])` |
| `@case('admin')` | `@case("admin")`, a Rust pattern |
| `@csrf` | Laravel's hidden field, reading a `csrf_token` variable you pass in |
| `:message="'Saved: ' . $name"` | `:message='format!("Saved: {}", name)'`: the attribute takes `'` quotes when the Rust holds `"` |

View, section and stack names keep Blade's quotes (`@include('rows.user')`). Each translation is parsed as a Rust expression before it's written.

### Warnings specific to compiled templates

- `.` became `format!`: values print with Rust's `Display`, so `true` prints `true` (PHP: `1`), and an `Option` doesn't compile there.
- `/` on two integers is integer division in Rust (`7 / 2` is 3; PHP gives 3.5).
- `empty()` became `.is_empty()`: PHP's `empty` is also true for `0`, `"0"`, `false` and `null`.
- `@csrf` needs a `csrf_token` variable.

### Still manual in compiled templates

| Construct | What to do |
|---|---|
| `??`, `?:` | for an `Option`, `value.unwrap_or(default)` (`.as_deref().unwrap_or("…")` for text); `if … { … } else { … }` |
| `?->` | `value.as_ref().map(\|v\| …)`, or unwrap it in Rust |
| PHP functions without a Rust std equivalent (`__()`, `now()` …), static calls, `$this` | compute the value in Rust and pass it in, or call your own Rust function |
| Laravel's helpers and directives (`url()`, `asset()`, `old()`, `@error`, `@session`, `@vite`) | they exist only in runtime templates, through the Laravel Rust adapter: pass the values in |
| PHP arrays with keys, outside include data, `@class`/`@style` and attribute-bag methods | build a struct or a map in Rust |
| `@case($variable)` | a name in a Rust pattern matches anything: use `@if` |
| `@extends` with data, `@includeIf`/`@includeWhen`/`@includeUnless`/`@includeFirst`, `<x-dynamic-component>`, namespaced components, `@append`/`@overwrite`, custom directives | not supported in compiled templates (`docs/COMPILED.md`, "Not supported") |
| everything listed as manual for runtime templates that isn't in the tables above (`@php`, class components …) | as for runtime templates |

### Measured

- **laravel.io** (136 views, commit `8a95a7a`), with its four custom directives registered: runtime `report` lists **597** items needing manual work (793 at 0.3.0), and `report --compiled` **337** (573 when `--compiled` first shipped). What's left in runtime templates is mostly method calls on models (D-6); in compiled templates, probable class components (111).
- **End to end:** `crates/rustblade/tests/migrated` holds Blade views (a layout, a partial, a component, a page with method calls, a ternary, concatenation, arithmetic, `@isset`, `@switch`, `@csrf` and `@method`). `rustblade migrate --compiled` converts them with no TODO, and `tests/migrated.rs` renders the result with `view!` and Rust types mirroring the PHP classes. The HTML equals what Laravel 13.45 renders from the originals, apart from whitespace (D-8, as in the Laravel conformance suite).
- **What the compiler then asks for** in that test: Rust types for the data, and `@switch` on a `&str` (a `String` field needs `@switch(team.plan.as_str())`).
