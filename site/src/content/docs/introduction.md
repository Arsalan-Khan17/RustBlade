---
title: Introduction
description: What RustBlade is, how it relates to Laravel Blade, and the two template modes.
---

RustBlade is a [Blade](https://laravel.com/docs/blade)-inspired template engine for Rust. Templates use the `.blade.rs` extension, Blade's directives and components, and **Rust-native expressions**. It never runs PHP.

```rust
// Blade:      {{ strtoupper($user->name) }}
// RustBlade:  {{ user.name.to_uppercase() }}
```

> **An independent, unofficial project.** RustBlade is **inspired by [Laravel Blade](https://laravel.com/docs/blade)** and aims to match its syntax and output. It is **not** an official Laravel project and is **not affiliated with, endorsed by, or sponsored by** Laravel or its creator, [Taylor Otwell](https://github.com/taylorotwell). Blade is part of the [Laravel framework](https://laravel.com), created by Taylor Otwell and the Laravel community. "Laravel" and "Blade" are used here only to describe compatibility; any trademarks belong to their respective owners. See [Acknowledgements](#acknowledgements).

## The idea

Laravel developers know Blade's syntax. RustBlade keeps that syntax — echoes, `@if`/`@foreach`/`@switch`, `<x-component>`, `@props`, named slots, `@extends`/`@section`/`@yield`, `@stack`, `@class`/`@style`, `@json`/`@js` — so a Blade template looks familiar. What changes is the language *inside* `{{ }}` and directive arguments: it's Rust, not PHP. There is no `strtoupper`, no `->`, no `.` string concatenation; you call Rust methods on your own typed data.

Because RustBlade targets Blade's **output**, not PHP, it is checked against a real Laravel app on every change. On the constructs it supports, it produces the same bytes as Laravel 13.46 — see [Results & evidence](/results/).

## The usual setup: Laravel Rust

RustBlade is built first as a drop-in Blade for [Laravel Rust](https://github.com/laravel/rust-framework). You **register one service provider**, and from then on `view(..)` renders `.blade.rs` views exactly like Blade in PHP Laravel — nothing to wire up per view:

```rust
// In your app's ApplicationBuilder setup — the configure() function
// (e.g. src/lib.rs), where you add providers:
Application::configure()
    .with_providers(|p| p.add(rustblade_laravel::RustBladeServiceProvider));

// Then in any route or controller:
view("users.index", data! { users })   // resources/views/users/index.blade.rs
```

That one registration gives every view the framework's view finder, data precedence, sessions, fragments, hot reload and the `@csrf` / `@error` / `old()` / `route()` / `@vite` helpers. See [Framework integration](/guides/frameworks/). The engine also runs standalone and ships thin adapters for Axum and Actix Web.

## Two modes

| | Runtime templates | Compiled templates |
|---|---|---|
| How | Parsed and interpreted at runtime | Turned into Rust at **build time** (`view!`, `#[derive(Template)]`) |
| `{{ }}` holds | RustBlade's expression language | **Any Rust expression** |
| Hot reload | Yes (development) | No — it's compiled in |
| Loaded by | `RustBlade::new("resources/views")` | the `view!` macro / a derived struct |
| Best for | Framework views, reloadable pages | Hot paths, type-checked templates |

Both modes render the same Blade syntax to the same output. Compiled templates are the faster of the two and let you use the full Rust type system in your templates; runtime templates give you Blade's usual edit-and-reload workflow. See [Runtime templates](/guides/runtime-templates/) and [Compiled templates](/guides/compiled-templates/).

## What it is not

- **Not PHP.** RustBlade doesn't execute PHP. Method calls in templates run on your Rust data, not on PHP objects.
- **Not a Laravel port.** It's a template engine. For a full framework, use it through [Laravel Rust](/guides/frameworks/), Axum or Actix Web.

## Safety

Every `{{ }}` is HTML-escaped. `{!! !!}` prints only trusted HTML — a plain string there is a compile error (compiled mode) or a render error (runtime). Templates can't touch the filesystem, the process, the network or the clock, and there is no reflection. Escaping is verified in Chromium, Firefox and WebKit. See the [Security model](/reference/security/).

## Where to go next

- [Getting started](/getting-started/) — install and render your first template.
- [vs Laravel Blade](/comparison/) — exactly how it differs, and by how much.
- [Results & evidence](/results/) — the measured conformance, performance and migration numbers.

## Acknowledgements

RustBlade exists because of **[Laravel Blade](https://laravel.com/docs/blade)**. Blade's syntax, directives and component model — and the developer experience that makes it a pleasure to use — are the work of **[Taylor Otwell](https://github.com/taylorotwell)** and the **[Laravel](https://laravel.com) community**. RustBlade reimplements that design in Rust and measures itself against Laravel's output; all credit for the original idea and API belongs to them.

RustBlade is an **independent, community project** and is **not affiliated with, endorsed by, or sponsored by** Laravel or Taylor Otwell. "Laravel" and "Blade" are referenced only to describe compatibility; any trademarks are the property of their respective owners.
