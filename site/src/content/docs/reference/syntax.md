---
title: Syntax reference
description: The directives RustBlade supports, grouped, with the expression-language rules.
---

RustBlade supports Blade's directives with **Rust expressions** inside `{{ }}` and arguments. This is a grouped overview; the exhaustive reference (with every edge case and test) is [`docs/SYNTAX.md`](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/SYNTAX.md) in the repository.

## Echoes

| Syntax | Meaning |
|---|---|
| `{{ expr }}` | HTML-escaped output |
| `{!! expr !!}` | raw output — trusted HTML only |
| `{{-- … --}}` | comment (not rendered) |
| `@{{ … }}`, `@@name` | print `{{ … }}` / `@name` literally |
| `@verbatim … @endverbatim` | print the block literally |

## Control flow

`@if` / `@elseif` / `@else` / `@endif`, `@unless`, `@isset(a, b)`, `@empty`, `@switch`/`@case`/`@default`, `@foreach(items as item)`, `@foreach(map as k => v)`, `@forelse`/`@empty`, `@for`, `@while`, `@break`, `@break(cond)`, `@continue`, `@continue(cond)`. The `loop` variable carries `index`, `iteration`, `first`, `last`, `count`, `remaining`, `depth`, `parent`.

## Components, slots, layouts, stacks

`<x-name>` / `<x:name>`, `@props`, `<x-slot:name>`, `@aware`, `@component`/`@slot`; `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing`; `@push`, `@prepend`, `@pushOnce`, `@prependOnce`, `@pushIf`, `@stack`, `@once`. Attribute bags: `merge`, `prepends`, `class`, `style`, `only`, `except`, `get`, `has`.

## Attributes & data for JavaScript

`@class`, `@style`, `@checked`, `@selected`, `@disabled`, `@readonly`, `@required`, `@json`, `@js`, `@method`.

## Framework (host-provided)

`@csrf`, `@error`/`@enderror`, `@session`/`@endsession`, `@vite`, `old(..)`, `route(..)`, `@can`/`@auth`/`@guest` and the `@else…` forms, `@fragment`. These come from the host — the [framework adapters](/guides/frameworks/) register them.

## Expression language

Inside `{{ }}` and arguments, **runtime** templates use RustBlade's expression language and **compiled** templates use real Rust. Key rules (both modes, unless noted):

- **No PHP.** No `strtoupper`, no `->`, no `.` string concatenation (use `format('{} {}', a, b)`), no static class access.
- **Rust arithmetic:** `7 / 2` is `3`; integers and floats don't mix implicitly.
- **Strict equality:** `'1' == 1` is `false`.
- **Methods:** runtime templates call a fixed set of std-like methods on values (and host helpers); **compiled** templates allow any Rust method/expression.
- **Null-coalescing** `??` works in runtime templates; in compiled templates use `Option` methods (`x.unwrap_or(default)`).
- **`@code(…)`** runs assignments (runtime) or Rust statements (compiled); it replaces Blade's `@php`.

Not supported (with reasons): `@php`/`<?php`, `@inject`, `@use`, translations (`@lang`/`@choice` — use a `__` helper). See [Compatibility](/reference/compatibility/).
