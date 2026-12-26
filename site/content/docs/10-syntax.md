---
title: Syntax reference
description: The directives RustBlade supports, grouped, with the expression-language rules.
group: Reference
---

RustBlade supports Blade's directives with **Rust expressions** inside `{{ }}` and arguments. The exhaustive reference is [`docs/SYNTAX.md`](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/SYNTAX.md) in the repository.

## Echoes

| Syntax | Meaning |
|---|---|
| `{{ expr }}` | HTML-escaped output |
| `{!! expr !!}` | raw output — trusted HTML only |
| `{{-- … --}}` | comment |
| `@{{ … }}`, `@@name` | print `{{ … }}` / `@name` literally |
| `@verbatim … @endverbatim` | print the block literally |

## Control flow

`@if` / `@elseif` / `@else`, `@unless`, `@isset(a, b)`, `@empty`, `@switch`/`@case`/`@default`, `@foreach(items as item)`, `@foreach(map as k => v)`, `@forelse`/`@empty`, `@for`, `@while`, `@break`, `@break(cond)`, `@continue`, `@continue(cond)`. The `loop` variable carries `index`, `iteration`, `first`, `last`, `count`, `remaining`, `depth`, `parent`.

## Components, slots, layouts, stacks

`<x-name>` / `<x:name>`, `@props`, `<x-slot:name>`, `@aware`, `@component`/`@slot`; `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing`; `@push`, `@prepend`, `@pushOnce`, `@prependOnce`, `@pushIf`, `@stack`, `@once`. Attribute bags: `merge`, `prepends`, `class`, `style`, `only`, `except`, `get`, `has`.

## Attributes & data for JavaScript

`@class`, `@style`, `@checked`, `@selected`, `@disabled`, `@readonly`, `@required`, `@json`, `@js`, `@method`.

## Framework (host-provided)

`@csrf`, `@error`/`@enderror`, `@session`/`@endsession`, `@vite`, `old(..)`, `route(..)`, `@can`/`@auth`/`@guest`, `@fragment` — registered by the [framework adapters](/docs/frameworks).

## Expression language

Inside `{{ }}` and arguments, **runtime** templates use RustBlade's expression language and **compiled** templates use real Rust.

- **No PHP.** No `strtoupper`, no `->`, no `.` concatenation (use `format('{} {}', a, b)`), no static class access.
- **Rust arithmetic:** `7 / 2` is `3`; integers and floats don't mix implicitly.
- **Strict equality:** `'1' == 1` is `false`.
- **Methods:** runtime templates call a fixed set of std-like methods (and host helpers); compiled templates allow any Rust method.
- **`??`** works in runtime templates; in compiled templates use `Option` methods.
- **`@code(…)`** runs assignments (runtime) or Rust statements (compiled); it replaces `@php`.

Not supported (with reasons): `@php`/`<?php`, `@inject`, `@use`, translations (`@lang`/`@choice` — use a `__` helper). See [Compatibility](/docs/compatibility).
