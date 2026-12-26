---
title: Getting started
description: Install RustBlade and render your first runtime and compiled templates.
---

## Install

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
# for compiled templates (view! / #[derive(Template)]):
# rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

:::note
`1.0.0-rc.1` is the **release candidate** — the template language is frozen for 1.0. It's a pre-release, so you opt in by naming it. A bare `cargo add rustblade` installs the current stable **0.8**. When 1.0.0 ships, `rustblade = "1"` will pick it up.
:::

RustBlade needs Rust 1.85+ (the adapters need more — see [Framework integration](/guides/frameworks/)).

## A first runtime template

An engine knows where templates live. A view named `users.index` is the file `resources/views/users/index.blade.rs`.

```rust
use rustblade::{RustBlade, context};

// resources/views/welcome.blade.rs:  <h1>Hello, {{ user.name }}</h1>
let engine = RustBlade::new("resources/views");
let user = context! { name => "Taylor" };
let html = engine.render("welcome", &context! { user })?;
assert_eq!(html, "<h1>Hello, Taylor</h1>\n");
# Ok::<(), rustblade::Error>(())
```

Data comes from anything that implements `serde::Serialize`, or the `context!` macro. Every `{{ }}` is HTML-escaped.

Templates are the familiar Blade:

```blade
@extends('layouts.app')
@section('content')
    @foreach(users as user)
        <p>{{ user.name }}: {{ format('{:.2}', user.balance) }}</p>
    @endforeach
@endsection
```

The difference from Blade is the expression language: `format('{:.2}', user.balance)` is Rust's formatting, not PHP's `number_format`. See [Runtime templates](/guides/runtime-templates/).

## A first compiled template

Compiled templates turn into Rust at build time, so `{{ }}` holds any Rust expression. Enable the `derive` feature.

```rust
let count = 3;
// {{ }} is Rust here:
let html: String = rustblade::view!(source = "@if(count == 0)<p>None</p>@else<p>{{ count }} orders</p>@endif", count);
assert_eq!(html, "<p>3 orders</p>");
```

Or from a file, with a struct:

```rust
#[derive(rustblade::Template)]
#[template(path = "users/index.blade.rs")]
struct UsersIndex<'a> {
    users: &'a [User],
}
let html = UsersIndex { users: &users }.render()?;
```

See [Compiled templates](/guides/compiled-templates/).

## Next steps

- Use it in a web app → [Framework integration](/guides/frameworks/) (Laravel Rust, Axum, Actix).
- Coming from PHP Blade → [Migrating from Blade](/guides/migrating-from-blade/).
- The full directive list → [Syntax reference](/reference/syntax/).
