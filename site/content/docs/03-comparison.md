---
title: RustBlade vs Laravel Blade
description: Exactly how RustBlade differs from Laravel Blade — syntax, expressions, output fidelity, and deliberate differences.
group: Start here
---

RustBlade aims to be Blade's syntax and output, in Rust. This is the precise account of what's the same, what's different, and by how much. The numbers come from a conformance suite that renders the same views with Laravel 13.46 and with RustBlade on every change — see [Results & evidence](/docs/results).

## The one-line summary

- **As a rendering engine:** on the constructs it supports, RustBlade's output is **~99% byte-identical** to Laravel Blade's. The ~1% that differs is deliberate (security).
- **As a language:** the syntax is Blade's, but the expressions are **Rust, not PHP**. That's the real difference, and why migrating a PHP template takes some manual work.

## Same syntax

These work as a Laravel developer expects:

- Echoes: `{{ }}`, `{!! !!}`, `{{-- --}}`, `@{{ }}`, `@@`, `@verbatim`
- Control flow: `@if` / `@elseif` / `@else`, `@unless`, `@isset`, `@empty`, `@switch`/`@case`/`@default`, `@foreach`, `@forelse`, `@for`, `@while`, `@break`, `@continue`, `loop`
- Components: `<x-alert>`, `@props`, named slots, `<x-slot:title>`, `@aware`, `@component`/`@slot`
- Layouts: `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing`, `@push`/`@prepend`/`@stack`/`@once`
- Attributes & data: `@class`, `@style`, the boolean attributes, `@json`, `@js`, attribute bags with `merge`, `prepends`, `class`, `only`, `except`
- Framework: `@csrf`, `@method`, `@error`, `@session`, `@vite`, `old()`, `route()`, `@can`/`@auth`, `@fragment`

## The core difference: Rust expressions, not PHP

| Laravel Blade (PHP) | RustBlade |
|---|---|
| `{{ $user->name }}` | `{{ user.name }}` |
| `{{ strtoupper($user->name) }}` | `{{ user.name.to_uppercase() }}` |
| `{{ $a . ' ' . $b }}` | `{{ format('{} {}', a, b) }}` |
| `{{ $price ?? 0 }}` | `{{ price ?? 0 }}` (runtime) / `price.unwrap_or(0)` (compiled) |
| `7 / 2` → `3.5` | `7 / 2` → `3` (Rust integer division) |
| `'1' == 1` → `true` | `'1' == 1` → `false` (no type juggling) |

There is **no PHP runtime**: static class access and PHP functions (`date()`, `now()`, `__()`) don't exist. In **compiled** templates `{{ }}` is literally Rust, so method calls and arbitrary expressions work; in **runtime** templates, method calls on data are disabled by design (security).

## Deliberate differences (the ~1%)

1. **`{!! !!}` won't print a string from data** — only trusted HTML. Closes an XSS footgun.
2. **`@class` / `@style` escape** the class names and styles they print.
3. **Missing data is a loud error** (as Laravel 13 throws).
4. **`@json` / `@js` take no flags or depth** — the script-safe escaping is always on.
5. **A view that `@extends` can't be `@included`** — Blade allows it but behaves inconsistently.
6. **Expressions are Rust's, not PHP's** (arithmetic, `==`, no `.` concatenation).

Full detail and tests: [Compatibility](/docs/compatibility).

## Migrating a real template

On [laravel.io](https://github.com/laravelio/laravel.io)'s 136 real views, `rustblade migrate` auto-converts **~70%** of constructs for runtime templates and **~81%** for compiled; the rest need a human because they run PHP (class components, static access, PHP functions). A typical app that leans on anonymous components migrates higher. See [Migrating from Blade](/docs/migrating-from-blade).

## When to choose RustBlade

- You're building in Rust and want Blade's authoring experience.
- You want output that matches a Laravel reference exactly.
- You want the option of **compile-time-checked** templates.

RustBlade gives you Blade's *syntax and output*, not Blade's *PHP semantics*.
