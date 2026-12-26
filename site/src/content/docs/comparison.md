---
title: RustBlade vs Laravel Blade
description: Exactly how RustBlade differs from Laravel Blade — syntax, the expression language, output fidelity, and deliberate differences.
---

RustBlade aims to be Blade's syntax and output, in Rust. This page is the precise account of what's the same, what's different, and by how much. The numbers come from a conformance suite that renders the same views with Laravel 13.46 and with RustBlade on every change — see [Results & evidence](/results/).

## The one-line summary

- **As a rendering engine:** on the constructs it supports, RustBlade's output is **~99% byte-identical** to Laravel Blade's. The ~1% that differs is deliberate (security).
- **As a language:** the syntax is Blade's, but the expressions are **Rust, not PHP**. That's the real difference, and it's why migrating a PHP template takes some manual work.

## Same syntax

These work as a Laravel developer expects:

- Echoes: `{{ }}`, `{!! !!}`, `{{-- --}}`, `@{{ }}`, `@@`, `@verbatim`
- Control flow: `@if` / `@elseif` / `@else`, `@unless`, `@isset`, `@empty`, `@switch`/`@case`/`@default`, `@foreach`, `@forelse`, `@for`, `@while`, `@break`, `@continue`, `loop`
- Components: `<x-alert>`, `@props`, named slots, `<x-slot:title>`, `@aware`, `@component`/`@slot`, class-free (anonymous) and Rust-backed components
- Layouts: `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing`, `@push`/`@prepend`/`@stack`/`@once`
- Attributes & data: `@class`, `@style`, `@checked`/`@selected`/`@disabled`/`@readonly`/`@required`, `@json`, `@js`, attribute bags with `merge`, `prepends`, `class`, `only`, `except`
- Framework: `@csrf`, `@method`, `@error`, `@session`, `@vite`, `old()`, `route()`, `@can`/`@auth`, `@fragment`

## The core difference: Rust expressions, not PHP

Inside `{{ }}` and directive arguments, RustBlade uses Rust, not PHP:

| Laravel Blade (PHP) | RustBlade |
|---|---|
| `{{ $user->name }}` | `{{ user.name }}` |
| `{{ strtoupper($user->name) }}` | `{{ user.name.to_uppercase() }}` |
| `{{ $a . ' ' . $b }}` | `{{ format('{} {}', a, b) }}` (no `.` concatenation) |
| `{{ $price ?? 0 }}` (runtime) | `{{ price ?? 0 }}` (runtime) / `price.unwrap_or(0)` (compiled) |
| `7 / 2` → `3.5` | `7 / 2` → `3` (Rust integer division) |
| `'1' == 1` → `true` | `'1' == 1` → `false` (no type juggling) |
| `@foreach($users as $user)` | `@foreach(users as user)` |

There is **no PHP runtime**: method calls in templates run on your Rust data, static class access (`Foo::bar()`) and PHP functions (`date()`, `now()`, `__()`) don't exist. In **compiled** templates, `{{ }}` is literally Rust, so arbitrary method calls and expressions work; in **runtime** templates, method calls on data are disabled by design (a security decision — see below).

## Deliberate differences (the ~1%)

RustBlade differs from Blade on purpose in a few places, each for a stated reason:

1. **`{!! !!}` won't print a string from data.** Blade prints any string raw. RustBlade prints only trusted HTML — a plain `&str`/`String` from data is a compile error (compiled) or render error (runtime). This closes an XSS footgun.
2. **`@class` / `@style` escape what they print.** Blade prints class/style text as-is; RustBlade escapes it, so untrusted class names can't break out of the attribute.
3. **Missing data is an error, not silent.** An undefined variable, property or key is a loud error (so is it in Laravel 13, which throws). RustBlade's error names the template and line.
4. **`@json` / `@js` take no flags or depth.** The script-safe escaping is always on; `JSON_PRETTY_PRINT` and a depth argument aren't supported.
5. **A view that `@extends` a layout can't be `@included`.** Blade allows it but behaves inconsistently with sections; RustBlade refuses with a clear error.
6. **Whitespace and number formatting match PHP byte-for-byte** (booleans print `1`/empty, `"0"` is falsy, `@switch` falls through, `number_format` rounds as PHP does) — these *match* Blade, after being aligned in 0.7.

Full detail and tests: [Compatibility](/reference/compatibility/).

## Runtime vs compiled, compared to Blade

| | Laravel Blade | RustBlade runtime | RustBlade compiled |
|---|---|---|---|
| Expressions | PHP | RustBlade expression language | **Full Rust** |
| Method calls on data | yes (PHP) | no (D-6, security) | yes (Rust) |
| Hot reload | yes | yes | no (built in) |
| Type checking | none | none | **the Rust compiler** |

## Migrating a real template

Because the expression language differs, moving an existing PHP Blade file isn't automatic. On [laravel.io](https://github.com/laravelio/laravel.io)'s 136 real views, `rustblade migrate` auto-converts **~70%** of constructs for runtime templates and **~81%** for compiled templates; the rest need a human because they run PHP (class components, static access, PHP functions). A typical app that leans on anonymous components migrates at a higher rate. See [Migrating from Blade](/guides/migrating-from-blade/) and the [measured breakdown](/results/#migration).

## When to choose RustBlade

- You're building in Rust and want Blade's authoring experience.
- You want templates whose output matches a Laravel reference exactly (e.g. porting a Laravel app).
- You want the option of **compile-time-checked** templates (`#[derive(Template)]`).

RustBlade does **not** run your existing PHP — it's a different runtime. It gives you Blade's *syntax and output*, not Blade's *PHP semantics*.
