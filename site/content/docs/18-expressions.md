---
title: Expression language
description: What goes inside {{ }} and directive arguments — Rust, not PHP.
group: Reference
---

RustBlade keeps Blade's **directives**, but the code inside `{{ }}` and directive arguments is **Rust**, not PHP. In **runtime** templates it's RustBlade's expression language (a safe subset); in **compiled** templates it's literal Rust.

## PHP → RustBlade

| Laravel Blade (PHP) | RustBlade |
|---|---|
| `{{ $user->name }}` | `{{ user.name }}` |
| `{{ $user->fullName() }}` | `{{ user.full_name() }}` (compiled; compute in Rust for runtime) |
| `{{ strtoupper($name) }}` | `{{ name.to_uppercase() }}` |
| `{{ count($items) }}` | `{{ items.len() }}` |
| `{{ $a . ' ' . $b }}` | `{{ format('{} {}', a, b) }}` |
| `{{ $price ?? 0 }}` | `{{ price ?? 0 }}` (runtime) / `price.unwrap_or(0)` (compiled) |
| `{{ $n === 1 ? 'one' : 'many' }}` | `{{ n == 1 ? 'one' : 'many' }}` |

## Semantics are Rust's

- **Arithmetic is Rust's:** `7 / 2` is `3` (integer division); integers and floats don't mix implicitly.
- **Equality is strict:** `'1' == 1` is `false`. No PHP type juggling.
- **No `.` concatenation:** use `format('{} {}', a, b)`.
- **No static access or PHP functions:** `Foo::bar()`, `date()`, `now()`, `__()` don't exist — compute in Rust and pass the result in (or register a helper).

## Methods

- **Runtime templates** allow a fixed, safe set of std-like methods on values (`to_uppercase`, `len`, `contains`, …) plus host-registered [helpers](/docs/helpers). Arbitrary method calls on data are **not** allowed (a security decision).
- **Compiled templates** allow **any** Rust method or expression — it's real Rust, checked by the compiler.

## Null-coalescing and Option

- Runtime: `x ?? default` works.
- Compiled: a maybe-absent value is an `Option`; use `x.unwrap_or(default)`, `if let Some(..)`, etc.

## @code

`@code` replaces Blade's `@php`:

```blade
@code(total = items.len())
@code { let names: Vec<_> = users.iter().map(|u| u.name).collect(); }
```

Runtime: assignments to template variables. Compiled: Rust statements.

## @json and @js escaping

- `@json(value)` — PHP's `json_encode` output (with `JSON_HEX_*`): safe in `<script>` and **single-quoted** attributes; **not** double-quoted ones.
- `@js(value)` — Laravel's `Js::from` output: safe in `<script>` and **double-quoted** attributes; **not** single-quoted ones.

Both take **no flags or depth** — the script-safe escaping is always on. See the [security model](/docs/security).

## Not supported

`@php`, `<?php`, `@inject`, `@use` are errors (RustBlade runs no PHP). Translations (`@lang`, `@choice`) aren't built in — register a `__` helper and write `{{ __('messages.welcome') }}`.
