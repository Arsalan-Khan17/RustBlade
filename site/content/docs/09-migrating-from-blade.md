---
title: Migrating from Blade
description: Convert .blade.php to .blade.rs with rustblade migrate, and understand what needs manual work.
group: Guides
---

RustBlade ships a CLI that converts PHP Blade templates to `.blade.rs` and reports what's left:

```bash
rustblade migrate resources/views      # writes .blade.rs beside each .blade.php
rustblade report  resources/views      # what auto-converts vs needs manual work
rustblade report --compiled resources/views
rustblade check   resources/views      # lints the converted templates
```

`migrate` never touches your `.blade.php` files — it writes `<name>.blade.rs` beside each one. Anything it can't convert is left as a `{{-- RUSTBLADE-TODO --}}` comment with the reason.

## What converts automatically

- Directives and structure: `@if`/`@foreach`/`@switch`, components, slots, `@extends`/`@section`/`@yield`, stacks, `@class`/`@style`, `@json`/`@js`.
- Property access: `$user->name` → `user.name`.
- Many PHP functions → Rust methods: `strtoupper` → `to_ascii_uppercase()`, `str_contains` → `contains`, `implode` → `join`, `in_array($x, $list)` → `list.contains(&x)` (compiled).
- Ternaries, `@class` arrays, `@props`, custom directives (named with `--directive`).

## What needs manual work

Because RustBlade doesn't run PHP:

- **Method calls on data** (`$user->fullName()`) — in **runtime** templates disabled by design (compute in Rust); in **compiled** templates they convert, since `{{ }}` is Rust.
- **Class components** that are PHP classes (no `.blade` template) — port them to Rust.
- **Static access** (`Foo::bar()`), **PHP functions** with no Rust equivalent, `@php` blocks.
- **`??`** in compiled mode — RustBlade suggests the Rust form (`x.unwrap_or(default)`); you choose it.

## How much converts

| Target | Auto-converts |
|---|---|
| Runtime templates | **~70%** |
| Compiled templates | **~81%** |

laravel.io is PHP-heavy (many class components and static calls), a worst case. An app that uses anonymous components and keeps logic out of templates converts higher. See [Results & evidence](/docs/results).

## A typical workflow

1. `rustblade migrate --compiled resources/views`
2. `rustblade report --compiled resources/views` — see what's left and why.
3. Fix each `RUSTBLADE-TODO`: move PHP logic into Rust, or rewrite the expression in Rust.
4. `rustblade check resources/views` to lint.
5. Render and compare against your Laravel output.
