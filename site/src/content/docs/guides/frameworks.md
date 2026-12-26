---
title: Framework integration
description: Use RustBlade in Laravel Rust (register once), Axum and Actix Web.
---

## Laravel Rust — register once, then `view(..)` just works

With the `rustblade-laravel` adapter you register a service provider **once**, and from then on every `.blade.rs` view renders through the framework's normal `view(..)` — exactly like Blade in PHP Laravel, beside your existing `.html` MiniJinja views. There is nothing to wire up per view.

This goes in your app's `ApplicationBuilder` setup — the `configure()` function where you build the application, commonly `src/lib.rs` (see `examples/laravel-rust/src/lib.rs` in the repository):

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

```rust
// Then anywhere — a controller, say — exactly as you'd call Blade:
view("users.index", data! { users })   // renders resources/views/users/index.blade.rs
```

That one registration gives every view:

- the framework's **view finder** (package namespaces, embedded views, `vendor/` overrides);
- **shared / request / view data** in Laravel's order of precedence;
- **sessions, fragments** (`view(..).fragment("results")`) and **hot reload**;
- the framework **helpers and directives**: `@csrf`, `@method`, `@error`, `@session`, `@vite`, `old(..)`, `url(..)`, `asset(..)`, `config(..)`, and `route(..)` for named routes (mapped to your handlers);
- `@can` / `@auth`, whose answers come from Laravel Rust's typed policies.

When a view exists as both `.blade.rs` and `.html`, the `.blade.rs` one wins.

```toml
rustblade-laravel = "0.9"
```

The adapter stays `0.x` and follows the framework (it needs Rust 1.99, as Laravel Rust does, and targets Laravel Rust 0.2 or 0.3). See `examples/laravel-rust` in the repository.

## Axum

```rust
use axum::{Router, extract::State, response::Html, routing::get};
use rustblade::{RustBlade, context};
use rustblade_axum::{ViewError, Views};

async fn index(State(views): State<Views>) -> Result<Html<String>, ViewError> {
    views.render("users.index", &context! { users => vec!["Ada", "Grace"] })
}

#[tokio::main]
async fn main() {
    let views = Views::new(RustBlade::new("resources/views"))
        .show_error_details(cfg!(debug_assertions));
    let app = Router::new().route("/", get(index)).with_state(views);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

```toml
rustblade-axum = "0.9"
```

A compiled template is already a `String`, so you can return `axum::response::Html(rustblade::view!(…))` directly.

## Actix Web

`rustblade-actix` works the same way — a `Views` extractor turns a render into a response, and a failed render into a `500` page that shows details only when you enable them. See `examples/actix` and the adapter README.

```toml
rustblade-actix = "0.9"
```

Both adapters are thin wrappers over the same engine, so a page renders identically whether you go through a framework or call the engine directly.
