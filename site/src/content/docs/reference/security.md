---
title: Security model
description: Escaping, trusted HTML, no ambient access, resource limits, and how they're tested.
---

RustBlade's threat model treats **template authors as trusted** and **template data as untrusted**. Data must never be able to inject markup or reach anything it wasn't given. The full model, with a test for each control, is [`docs/SECURITY.md`](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/SECURITY.md).

## Output escaping

- `{{ expr }}` is **always HTML-escaped**.
- `{!! expr !!}` prints **only trusted HTML** — a plain `&str`/`String` from data is a compile error (compiled mode) or a render error (runtime). This is a deliberate difference from Blade, which prints any string raw.
- `@class` / `@style` escape the class names and styles they print.
- `@json` is safe in `<script>` and single-quoted attributes; `@js` is safe in `<script>` and **double-quoted** attributes. These match Laravel's output.

:::caution[Documented limitations]
As in Blade, HTML escaping does **not** make every context safe: an **unquoted** attribute (`<a title={{ x }}>`) and `@js` inside a **single-quoted** attribute can still be broken out of by data. `rustblade check` warns about both. Quote your attributes, and use double quotes around `@js`.
:::

## No code execution or ambient access

- No method calls on data in runtime templates (compiled templates call your own Rust, checked by the compiler).
- No filesystem, process, network or clock access from templates; `config()` is limited to a few safe keys.
- `@php`, `<?php`, `@inject` and `@use` are errors. No reflection.
- Component and `@each` view isolation: a component sees only what it's given; reading an unpassed caller variable is a compile error in compiled mode.

## Resource limits

Loop iterations, output size and nesting depth are capped and **fail loudly** (never silently truncated). Compiled templates, being ordinary Rust written by the application's developers, don't apply the runtime limits.

## Verification

- **Real browsers:** escaping is checked in Chromium, Firefox and WebKit (Playwright) — 729 checks, including the documented limitations, which are asserted to *stay* injectable so the warnings remain honest.
- **Fuzzing:** seven targets run nightly (parse, expression, escape, render, migrate, view_name, and the compiled macro translation).
- **Review:** two AI review rounds found and fixed issues; two were disclosed as advisories and fixed in 0.7.1. An independent human review is still outstanding before 1.0.0.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting on the repository. See the root `SECURITY.md`.
