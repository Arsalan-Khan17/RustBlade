---
title: Introduction
description: What RustBlade is, how it relates to Laravel Blade, and the two template modes.
group: Start here
---

RustBlade is a [Blade](https://laravel.com/docs/blade)-inspired template engine for Rust. Templates use the `.blade.rs` extension, Blade's directives and components, and **Rust-native expressions**. It never runs PHP.

```rust
// Blade:      {{ strtoupper($user->name) }}
// RustBlade:  {{ user.name.to_uppercase() }}
```

> **An independent, unofficial project.** RustBlade is **inspired by [Laravel Blade](https://laravel.com/docs/blade)** and aims to match its syntax and output. It is **not** an official Laravel project and is **not affiliated with, endorsed by, or sponsored by** Laravel or its creator, [Taylor Otwell](https://github.com/taylorotwell). Blade is part of the [Laravel framework](https://laravel.com), created by Taylor Otwell and the Laravel community. "Laravel" and "Blade" are used here only to describe compatibility; any trademarks belong to their respective owners. See [Acknowledgements](#acknowledgements).

## The idea

Laravel developers know Blade's syntax. RustBlade keeps that syntax — echoes, `@if`/`@foreach`/`@switch`, `<x-component>`, `@props`, named slots, `@extends`/`@section`/`@yield`, `@stack`, `@class`/`@style`, `@json`/`@js` — so a Blade template looks familiar. What changes is the language *inside* `{{ }}` and directive arguments: it's Rust, not PHP. There is no `strtoupper`, no `->`, no `.` string concatenation; you call Rust methods on your own typed data.

Because RustBlade targets Blade's **output**, not PHP, it is checked against a real Laravel app on every change. On the constructs it supports, it produces the same bytes as Laravel 13.46 — see [Results & evidence](/docs/results).

## The usual setup: Laravel Rust

RustBlade is built first as a drop-in Blade for [Laravel Rust](https://github.com/laravel/rust-framework). You **register one service provider**, in your app's `ApplicationBuilder` setup — the `configure()` function, commonly `src/lib.rs` — and from then on `view(..)` renders `.blade.rs` views exactly like Blade:

```rust
// e.g. src/lib.rs
Application::configure()
    .with_providers(|p| p.add(rustblade_laravel::RustBladeServiceProvider));

// then, in any route or controller:
view("users.index", data! { users })
```

See [Framework integration](/docs/frameworks). The engine also runs standalone and ships thin adapters for Axum and Actix Web.

## Two modes

| | Runtime templates | Compiled templates |
|---|---|---|
| How | Parsed and interpreted at runtime | Turned into Rust at **build time** |
| `{{ }}` holds | RustBlade's expression language | **Any Rust expression** |
| Hot reload | Yes | No — compiled in |
| Best for | Framework views, reloadable pages | Hot paths, type-checked templates |

See [Runtime templates](/docs/runtime-templates) and [Compiled templates](/docs/compiled-templates).

## Safety

Every `{{ }}` is HTML-escaped. `{!! !!}` prints only trusted HTML — a plain string there is a compile error (compiled mode) or a render error (runtime). Templates can't touch the filesystem, process, network or clock, and there is no reflection. Escaping is verified in Chromium, Firefox and WebKit. See the [Security model](/docs/security).

## Acknowledgements

RustBlade exists because of **[Laravel Blade](https://laravel.com/docs/blade)**. Blade's syntax, directives and component model are the work of **[Taylor Otwell](https://github.com/taylorotwell)** and the **[Laravel](https://laravel.com) community**. RustBlade reimplements that design in Rust and measures itself against Laravel's output; all credit for the original idea and API belongs to them. RustBlade is an independent, community project, not affiliated with or endorsed by Laravel.
