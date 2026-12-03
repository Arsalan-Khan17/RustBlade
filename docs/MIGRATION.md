# Migrating Blade templates to RustBlade

`rustblade-cli` installs a `rustblade` command with three subcommands:

| Command | Reads | Writes | Exit code |
|---|---|---|---|
| `rustblade report <dir> [--json]` | `.blade.php` | nothing | 0, or 2 on an I/O error |
| `rustblade migrate <dir> [--dry-run] [--force] [--json]` | `.blade.php` | `.blade.rs` beside each original | 0, or 2 on an I/O error |
| `rustblade check <dir> [--json]` | `.blade.rs` | nothing | 1 if any template has an error, else 0; 2 on an I/O error |

`<dir>` is a view directory such as `resources/views`. Subdirectories are included; symbolic links aren't followed.

The tool never runs PHP and never changes a `.blade.php` file. `migrate` doesn't overwrite an existing `.blade.rs` file unless you pass `--force`.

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

### Converted with a warning (D-10)

These PHP functions become their Rust std equivalent, which behaves differently on some inputs. The report shows a warning at each one.

| PHP | Rust | Where they differ |
|---|---|---|
| `number_format($x, 2, '.', '')` | `format('{:.2}', x)` | Rust rounds the exact binary value with halves to even: `2.675` → `2.67` (PHP `2.68`), `2.5` with `{:.0}` → `2` (PHP `3`). Checked against PHP in `tests/laravel-conformance` (`rounding`). |
| `trim`, `ltrim`, `rtrim` (one argument) | `trim()`, `trim_start()`, `trim_end()` | Rust removes all Unicode white space, including non-breaking spaces, but not NUL. |
| `round($x)`, `floor`, `ceil` | `x.round()`, … | Rust has these on f64 only: an integer value is an error. |
| `max($a, $b)`, `min` | `a.max(b)`, … | Rust compares two values of the same type. |
| `implode($sep, $list)` | `list.join(sep)` | Rust's `join` needs a list of strings. |

`number_format` with thousands separators (the default, `number_format($x, 2)`), `round` to a number of places, `trim` with a character list and `str_replace` with arrays have no Rust std equivalent: they are marked for manual work.

## What needs manual work, and why

| Construct | Why it isn't converted | What to do |
|---|---|---|
| `.` concatenation, arithmetic | no operators for them (decision D-2) | compute in Rust, or write `{{ a }} {{ b }}` |
| `?:` ternaries | not in the expression language | `@if`, or `??` for defaults |
| method calls on application data, `->count()` | they run PHP code (decision D-6 keeps only Blade's own methods) | pass the value from Rust |
| `Class::method()`, constants, `new`, closures, `$this` | they reach PHP classes | pass the value from Rust; class components become Rust `Component`s |
| `"…$var…"` interpolation, casts, `@` suppression | not in the expression language | — |
| PHP functions without a helper (`__()`, `route()`, `auth()`, `now()` …) | no RustBlade helper of the same meaning | register a helper, or pass the value |
| `@php`, `<?php ?>`, `@inject`, `@use`, `@unset` | they run PHP | move the logic to Rust |
| `@for`, `@while` | templates can't loop without bound | `@foreach` over a list from Rust |
| `@auth`, `@guest`, `@can` … | authorisation isn't a template concern here | compute a boolean in Rust, use `@if` |
| `@env`, `@production`, `@lang`, `@choice`, `@each`, `@stop`, `@append`, `@overwrite`, `@component`/`@slot` directives, `@dd`, `@dump` | not supported (see `docs/COMPATIBILITY.md`) | the replacement in the reason |
| `@isset($a, $b)`, `@json($x, flags)` | RustBlade takes one argument | nest, or drop the flags |
| arrays that mix keyed and unkeyed entries (outside `@class`/`@style`) | no RustBlade value has that shape | split it |

## Warnings

`report` also lists things that convert but need a look:

- **Raw output** `{!! … !!}`: RustBlade prints only trusted HTML (`Html::trusted`) or scalars there, and a plain string is an error (decision D-1).
- **Possible custom directives**: an unknown `@name(…)` that isn't a CSS at-rule. Custom directives registered with `Blade::directive` don't exist in RustBlade, and RustBlade prints an unknown `@name(…)` as text. Replace it with a helper or a component.
- **Missing views**: an `@include`, `@includeIf` or `@extends` with a literal name not found in the directory.
- **Probable class components**: an `<x-name>` without `components/name.blade.php`, `components/name/index.blade.php` or `components/name/name.blade.php`. In Laravel this is usually a class in `App\View\Components`.
- **Package views** (`pkg::name`): register their directory with `Builder::namespace`.

`check` warns about an echo used as an unquoted attribute value (`href={{ url }}`), about an unknown `@name(…)` that RustBlade will print as text (often a leftover custom directive), and about output outside sections in a template that uses `@extends`, which is discarded.

## What the tool does not detect

These need a human, because they depend on the data's types at run time:

- booleans print `true`/`false` in RustBlade, `1`/empty in Blade (decision D-4);
- `"0"` is truthy in RustBlade and falsy in PHP (decision D-5);
- a missing variable or key is an error in RustBlade unless guarded with `??`, `?.`, `@isset` or `@empty` (decision D-3);
- `@switch` doesn't fall through (decision D-7);
- a custom directive without parentheses (`@datetime`) isn't flagged: it is indistinguishable from text such as an Alpine attribute;
- dynamic view names (`@include($name)`) aren't checked for existence.

`check` reports the first syntax error in each file; fix it and run `check` again for the next.
