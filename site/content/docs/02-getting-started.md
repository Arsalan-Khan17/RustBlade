---
title: Getting started
description: Install RustBlade and render your first templates.
group: Start here
---

## Install

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
# for compiled templates (view! / #[derive(Template)]):
# rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

> `1.0.0-rc.1` is the **release candidate** — the template language is frozen for 1.0. It's a pre-release, so you opt in by naming it. A bare `cargo add rustblade` installs the current stable **0.8**. When 1.0.0 ships, `rustblade = "1"` will pick it up.

RustBlade needs Rust 1.85+ (the adapters need more — see [Framework integration](/docs/frameworks)).

## In a Laravel Rust app (the usual way)

If you're using [Laravel Rust](https://github.com/laravel/rust-framework), add the adapter and **register the service provider once** — then `view(..)` renders `.blade.rs` views like Blade, with nothing to wire up per view.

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

Then, in any route or controller:

```rust
view("users.index", data! { users })   // renders resources/views/users/index.blade.rs
```

Every view then gets the framework's view finder, data precedence, sessions, fragments, hot reload and the `@csrf` / `@error` / `old()` / `route()` / `@vite` helpers. Full detail: [Framework integration](/docs/frameworks).

## Standalone: a first runtime template

Not using a framework? The engine runs on its own. A view named `users.index` is the file `resources/views/users/index.blade.rs`.

```rust
use rustblade::{RustBlade, context};

// resources/views/welcome.blade.rs:  <h1>Hello, {{ user.name }}</h1>
let engine = RustBlade::new("resources/views");
let html = engine.render("welcome", &context! { user })?;
assert_eq!(html, "<h1>Hello, Taylor</h1>\n");
```

Data comes from anything that implements `serde::Serialize`, or the `context!` macro. Every `{{ }}` is HTML-escaped.

## A first compiled template

Compiled templates turn into Rust at build time, so `{{ }}` holds any Rust expression. Enable the `derive` feature.

```rust
let count = 3;
let html: String = rustblade::view!(source = "@if(count == 0)<p>None</p>@else<p>{{ count }} orders</p>@endif", count);
assert_eq!(html, "<p>3 orders</p>");
```

See [Compiled templates](/docs/compiled-templates).

## Next steps

- [vs Laravel Blade](/docs/comparison) — exactly how it differs.
- [Results & evidence](/docs/results) — the measured numbers.
- [Syntax reference](/docs/expressions) — every directive.
