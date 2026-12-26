---
title: Framework integration
description: Use RustBlade in Laravel Rust (register once), Axum and Actix Web.
group: Compiled & frameworks
---

## Laravel Rust — register once, then view(..) just works

With `rustblade-laravel` you register a service provider **once**, and from then on every `.blade.rs` view renders through the framework's normal `view(..)` — exactly like Blade in PHP Laravel, beside your `.html` MiniJinja views.

This goes in your app's `ApplicationBuilder` setup — the `configure()` function where you build the application, commonly **`src/lib.rs`** (see `examples/laravel-rust/src/lib.rs` in the repository):

```rust
use laravel::Application;

// e.g. src/lib.rs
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
view("users.index", data! { users })
```

That one registration gives every view:

- the framework's **view finder** (package namespaces, embedded views, `vendor/` overrides);
- **shared / request / view data** in Laravel's order of precedence;
- **sessions, fragments** (`view(..).fragment("results")`) and **hot reload**;
- the helpers and directives `@csrf`, `@method`, `@error`, `@session`, `@vite`, `old(..)`, `url(..)`, `asset(..)`, `config(..)`, `route(..)`;
- `@can` / `@auth`, whose answers come from Laravel Rust's typed policies.

When a view exists as both `.blade.rs` and `.html`, the `.blade.rs` one wins.

```toml
rustblade-laravel = "0.9"
```

The adapter stays `0.x` and follows the framework (needs Rust 1.99, targets Laravel Rust 0.2 or 0.3).

## Axum

```rust
use axum::{extract::State, response::Html};
use rustblade::context;
use rustblade_axum::{ViewError, Views};

async fn index(State(views): State<Views>) -> Result<Html<String>, ViewError> {
    views.render("users.index", &context! { users => vec!["Ada", "Grace"] })
}
```

```toml
rustblade-axum = "0.9"
```

A compiled template is already a `String`, so you can return `axum::response::Html(rustblade::view!(…))` directly.

## Actix Web

`rustblade-actix` works the same way — a `Views` extractor turns a render into a response, and a failed render into a `500` page with details only when you enable them.

```toml
rustblade-actix = "0.9"
```
