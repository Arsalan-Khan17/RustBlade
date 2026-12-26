---
title: Migrating from Blade
description: Convert .blade.php to .blade.rs with rustblade migrate, and understand what needs manual work.
---

RustBlade ships a CLI that converts PHP Blade templates to `.blade.rs` and reports what's left:

```bash
rustblade migrate resources/views      # writes .blade.rs beside each .blade.php
rustblade report  resources/views      # shows what auto-converts vs needs manual work
rustblade report --compiled resources/views
rustblade check   resources/views      # lints the converted templates
```

`migrate` never touches your `.blade.php` files — it writes `<name>.blade.rs` beside each one. Anything it can't convert is left as a `{{-- RUSTBLADE-TODO --}}` comment with the reason.

## What converts automatically

- Directives and structure: `@if`/`@foreach`/`@switch`, components, slots, `@extends`/`@section`/`@yield`, stacks, `@class`/`@style`, `@json`/`@js`.
- Property access: `$user->name` → `user.name`; snake-casing where Blade uses it.
- Many PHP string functions → Rust methods: `strtoupper` → `to_ascii_uppercase()`, `str_contains` → `contains`, `implode` → `join`, `in_array($x, $list)` → `list.contains(&x)` (compiled), and more.
- Ternaries, `@class` arrays, `@props`, custom directives (named with `--directive`).

## What needs manual work

Because RustBlade doesn't run PHP, these can't be converted and are flagged:

- **Method calls on data** (`$user->fullName()`) — in **runtime** templates these are disabled by design (compute in Rust); in **compiled** templates they convert, since `{{ }}` is Rust.
- **Class components** that are PHP classes (no `.blade` template) — port them to Rust.
- **Static access** (`Foo::bar()`), **PHP functions** with no Rust equivalent (`date()`, `now()`, `__()`), `@php` blocks.
- **`??` null-coalescing** in compiled mode — RustBlade suggests the Rust form (`x.unwrap_or(default)`); you choose it, because it depends on whether the value is an `Option`.

## How much converts

On [laravel.io](https://github.com/laravelio/laravel.io)'s 136 real views, measured with `rustblade report`:

| Target | Auto-converts |
|---|---:|
| Runtime templates | **~70%** |
| Compiled templates | **~81%** |

laravel.io is PHP-heavy (many class components and static calls), so it's a worst case. An app that uses anonymous (template-based) components and keeps logic out of templates converts higher. See the full breakdown in [Results & evidence](/results/#migration).

## A typical workflow

1. `rustblade migrate --compiled resources/views` (or without `--compiled` for runtime).
2. `rustblade report --compiled resources/views` to see what's left and why.
3. Fix each `RUSTBLADE-TODO`: move PHP logic into Rust and pass the result in, or rewrite the expression in Rust.
4. `rustblade check resources/views` to lint.
5. Render and compare against your Laravel output.
