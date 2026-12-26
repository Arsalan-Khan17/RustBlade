---
title: Echoes & escaping
description: Printing values safely — {{ }}, {!! !!}, comments, and escaping Blade syntax.
group: Templates
---

## Escaped output

`{{ expr }}` prints a value, **always HTML-escaped**:

```blade
<h1>{{ post.title }}</h1>
<p>{{ user.name }} joined {{ format('{}', user.year) }}</p>
```

`<`, `>`, `&`, `"` and `'` in the value become entities, so data can never inject markup. This is the default and the one you'll use almost everywhere.

## Raw output (trusted HTML only)

`{!! expr !!}` prints without escaping — but **only trusted HTML**:

```blade
{!! rendered_markdown !!}
```

A plain `&str` or `String` from data is a **compile error** (compiled templates) or a **render error** (runtime). To print raw HTML, the value must be trusted HTML: `rustblade::Html` produced in Rust, an attribute bag, or a string literal written in the template.

> This is a deliberate difference from Laravel Blade, which prints any string raw. RustBlade refuses strings from data to close an XSS footgun. See [the security model](/docs/security).

## Comments

```blade
{{-- This never reaches the output. --}}
```

## Printing Blade syntax literally

```blade
@{{ notBlade }}     {{-- prints: {{ notBlade }} --}}
@@if                {{-- prints: @if --}}
@verbatim
  {{ this }} and @if are printed as-is
@endverbatim
```

Useful when a page contains client-side template syntax (Vue, Alpine, Handlebars) that would otherwise look like Blade.

## What you can print

- Strings, numbers, booleans (printed as PHP prints them: `true` → `1`, `false` → nothing).
- Anything with a `Display` (compiled) / a value the engine knows (runtime).
- Trusted `Html`, attribute bags and slots print as-is.
- A list or map in `{{ }}` is an error — use `@foreach`, or `@json` for JavaScript.

## Data for JavaScript

```blade
<script>const user = @json(user);</script>
<div x-data="{ open: @js(is_open) }"></div>
```

`@json` is safe in `<script>` and single-quoted attributes; `@js` is safe in `<script>` and double-quoted attributes. See [Expression language](/docs/expressions) for the escaping rules.
