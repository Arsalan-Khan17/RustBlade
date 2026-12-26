---
title: Helpers & directives
description: Built-in helpers, registering your own, and custom directives.
group: Templates
---

## Built-in helpers

- `format('{:.2}', value)` — Rust's `format!`, for numbers and strings (Blade's `number_format` has no direct equivalent in runtime templates).
- `json(value)` — PHP's `json_encode` output, as trusted HTML.
- `route('name', params, absolute)` — a named route's URL (see below).

Everything else is either a **Rust std method** on the value (`name.to_uppercase()`, `items.len()`) or a value you compute in Rust and pass in.

## Registering a helper

```rust
use rustblade::{RustBlade, Value};

let engine = RustBlade::builder()
    .helper("initials", |args: &[Value]| {
        let name = args.first().and_then(Value::as_str).unwrap_or("");
        let out: String = name.split_whitespace().filter_map(|w| w.chars().next()).collect();
        Ok(Value::from(out))
    })
    .build();
```

```blade
<span class="avatar">{{ initials(user.name) }}</span>
```

A helper may return trusted HTML (`Value::Html(..)`) when it produces markup.

## route()

```blade
<a href="{{ route('articles') }}">All</a>
<a href="{{ route('articles.show', { 'article': id }) }}">Show</a>
<a href="{{ route('articles.show', id, false) }}">Relative</a>
```

`route()` builds the URL Laravel's does: placeholders by position or name, the rest in the query string, `{name:field}` for a model's field, and `false` for a relative URL. In Laravel Rust, map the names to your handlers (`RouteHandlers`) so the URL comes from the framework's routes.

## Custom directives

RustBlade mirrors Laravel's `Blade::directive` in two forms:

```rust
let engine = RustBlade::builder()
    // Output directive: prints a value.
    .directive("shout", |args: &[Value]| {
        let text = args.first().and_then(Value::as_str).unwrap_or("");
        Ok(Value::from(format!("{}!", text.to_uppercase())))
    })
    // Assign directive: sets a variable the layout and includes can read.
    .assign_directive("title", "title")
    // Custom condition (Blade::if):
    .if_directive("disk", |args: &[Value]| Ok(/* … */ true))
    .build();
```

```blade
@title('Dashboard')     {{-- sets $title for the layout --}}
@shout('ready')          {{-- prints READY! --}}
@disk('local') … @enddisk
```

An unregistered `@name` stays as text, as in Blade.

> **Compiled templates** can't call runtime-registered directives (there's no runtime). Call a Rust function in `{{ }}` instead, or use `@code`.

## @code

`@code` replaces Blade's `@php`:

```blade
@code(total = items.len())
<p>{{ total }} items</p>
```

In runtime templates it assigns template variables; in compiled templates it runs Rust statements.
