---
title: Compatibility
description: What RustBlade supports, how it differs from Blade, and how that's verified.
---

RustBlade is compatible with **Blade syntax**, not with PHP. "Compatible" means a Laravel developer recognises the construct and it behaves as Blade documents, except for a few documented differences. The full matrix — every directive with its status and the test that covers it — is [`docs/COMPATIBILITY.md`](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/COMPATIBILITY.md).

## Status

RustBlade 1.0.0-rc.1. The template language is **frozen for 1.0**: only bug fixes until 1.0.0, new syntax waits for 1.1. Template output has been unchanged since 0.7.0 and is byte-for-byte aligned with Laravel 13.46.

## Supported

Echoes, all the control-flow directives, components (with props, slots, `@aware`), layouts and sections, stacks, `@class`/`@style`, boolean attributes, `@json`/`@js`, attribute bags, `@code`/`@for`/`@while`, and the request-bound helpers (`@csrf`, `@error`, `@session`, `old()`, `route()`, `@fragment`, `@can`/`@auth`) through the framework adapters. Both runtime and compiled modes.

## Deliberate differences

These differ from Blade on purpose, each for a stated reason (see [vs Laravel Blade](/comparison/#deliberate-differences-the-1)):

1. `{!! !!}` won't print a string from data (only trusted HTML).
2. `@class` / `@style` escape the names/styles they print.
3. Missing data is a loud error (as Laravel 13 throws).
4. `@json` / `@js` take no flags or depth.
5. A view that `@extends` can't be `@included`.
6. Expressions are Rust's, not PHP's (arithmetic, `==`, no `.` concatenation).

## Not supported (with reasons)

- `@php`, `<?php`, `@inject`, `@use` — RustBlade runs no PHP; move logic to Rust and pass it in (or use `@code` for assignments).
- Translations (`@lang`, `@choice`) — register a `__` helper and write `{{ __('messages.welcome') }}`.
- `@vite` isn't in the conformance comparison (its output depends on a build manifest); it's supported through the Laravel Rust adapter.

## How it's verified

Every change is checked against a real Laravel app (`laravel/framework` 13.46): the latest run is **523 cases, 505 byte-identical, 12 refused by both engines, 6 documented differences, 0 unexpected**. A compiled-vs-runtime equivalence suite checks that both modes match. See [Results & evidence](/results/).
