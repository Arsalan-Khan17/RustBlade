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

## In a Laravel Rust app (the usual way)

If you're using [Laravel Rust](https://github.com/laravel/rust-framework), add the adapter and **register the service provider once** — then `view(..)` renders `.blade.rs` views exactly like Blade, with nothing to wire up per view.

```toml
rustblade-laravel = "0.9"
```

The registration goes in your application's `ApplicationBuilder` setup — the `configure()` function where you build the app, commonly **`src/lib.rs`** (see `examples/laravel-rust/src/lib.rs` in the repository):

```rust
use laravel::Application;

// src/lib.rs
pub fn configure() -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        // ...your config and routing...
        .with_providers(|providers| {
            providers.add(rustblade_laravel::RustBladeServiceProvider);
        })
}
```

That's it. From then on, in any route or controller:

```rust
view("users.index", data! { users })   // renders resources/views/users/index.blade.rs
```

Every view then gets the framework's view finder, data precedence, sessions, fragments, hot reload and the `@csrf` / `@error` / `old()` / `route()` / `@vite` helpers. Full detail: [Framework integration](/guides/frameworks/). (Axum and Actix Web have their own thin adapters — same page.)

## Standalone: a first runtime template

Not using a framework? The engine runs on its own. It knows where templates live; a view named `users.index` is the file `resources/views/users/index.blade.rs`.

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
