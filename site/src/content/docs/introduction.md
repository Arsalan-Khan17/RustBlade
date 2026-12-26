---
title: Introduction
description: What RustBlade is, how it relates to Laravel Blade, and the two template modes.
---

RustBlade is a [Blade](https://laravel.com/docs/blade)-inspired template engine for Rust. Templates use the `.blade.rs` extension, Blade's directives and components, and **Rust-native expressions**. It never runs PHP.

```rust
// Blade:      {{ strtoupper($user->name) }}
// RustBlade:  {{ user.name.to_uppercase() }}
```

## The idea

Laravel developers know Blade's syntax. RustBlade keeps that syntax — echoes, `@if`/`@foreach`/`@switch`, `<x-component>`, `@props`, named slots, `@extends`/`@section`/`@yield`, `@stack`, `@class`/`@style`, `@json`/`@js` — so a Blade template looks familiar. What changes is the language *inside* `{{ }}` and directive arguments: it's Rust, not PHP. There is no `strtoupper`, no `->`, no `.` string concatenation; you call Rust methods on your own typed data.

Because RustBlade targets Blade's **output**, not PHP, it is checked against a real Laravel app on every change. On the constructs it supports, it produces the same bytes as Laravel 13.46 — see [Results & evidence](/results/).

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
