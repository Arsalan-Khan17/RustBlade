# rustblade-actix

[RustBlade](https://crates.io/crates/rustblade) templates for [Actix Web](https://crates.io/crates/actix-web) handlers. Rendering is RustBlade's own; this crate turns the result into an Actix response.

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
rustblade-actix = "0.9"
```

## Example

```rust,no_run
use actix_web::{App, HttpResponse, HttpServer, web};
use rustblade::{RustBlade, context};
use rustblade_actix::{ViewError, Views};

async fn index(views: web::Data<Views>) -> Result<HttpResponse, ViewError> {
    // resources/views/users/index.blade.rs
    views.render("users.index", &context! { users => vec!["Ada", "Grace"] })
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let views = web::Data::new(
        Views::new(RustBlade::new("resources/views"))
            // Error details on the 500 page: for development only.
            .show_error_details(cfg!(debug_assertions)),
    );
    HttpServer::new(move || App::new().app_data(views.clone()).route("/", web::get().to(index)))
        .bind(("127.0.0.1", 8080))?
        .run()
        .await
}
```

- `render`, `render_fragment` (for htmx-style partial updates) and `render_with` return an HTML `HttpResponse`.
- A failed render is a `ViewError`, which Actix turns into a `500` page. The page shows details only when `show_error_details(true)` is set.

The repository's `examples/actix` serves a small site, and its tests check that every page is byte-identical to a direct render.

## Compiled templates

`Views` renders runtime templates. A compiled template (`rustblade::view!`, feature `derive`) is already a `String` of HTML, so send it as the body:

```rust,no_run
use actix_web::HttpResponse;

async fn receipt() -> HttpResponse {
    let total = 1650;
    // Usually a file: rustblade::view!("orders.receipt", total)
    let html = rustblade::view!(source = "<p>{{ total / 100 }}.{{ format!(\"{:02}\", total % 100) }}</p>", total);
    HttpResponse::Ok().content_type("text/html; charset=utf-8").body(html)
}
```

## Versions

| rustblade-actix | actix-web | Rust |
|---|---|---|
| 0.7 | 4.20+ | 1.89+ (actix-web's own minimum) |
| 0.9 | 4.20+ | 1.89+ (actix-web's own minimum) |
| 0.8 | 4.20+ | 1.89+ (actix-web's own minimum) |
| 0.6 | 4.20+ | 1.89+ (actix-web's own minimum) |
| 0.5 | 4.20+ | 1.89+ (actix-web's own minimum) |
| 0.4 | 4.20+ | 1.89+ (actix-web's own minimum) |
| 0.3 | 4.20+ | 1.89+ |
| 0.2 | 4.20+ | 1.89+ |

This crate follows Actix Web's breaking releases, so its version can move independently of `rustblade` after 1.0.

## License

MIT or Apache-2.0, at your option.
