# rustblade-axum

[RustBlade](https://crates.io/crates/rustblade) templates for [Axum](https://crates.io/crates/axum) handlers. Rendering is RustBlade's own; this crate turns the result into an Axum response.

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
rustblade-axum = "0.9"
```

## Example

```rust,no_run
use axum::{Router, extract::State, response::Html, routing::get};
use rustblade::{RustBlade, context};
use rustblade_axum::{ViewError, Views};

async fn index(State(views): State<Views>) -> Result<Html<String>, ViewError> {
    // resources/views/users/index.blade.rs
    views.render("users.index", &context! { users => vec!["Ada", "Grace"] })
}

#[tokio::main]
async fn main() {
    let views = Views::new(RustBlade::new("resources/views"))
        // Error details on the 500 page: for development only.
        .show_error_details(cfg!(debug_assertions));
    let app = Router::new().route("/", get(index)).with_state(views);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

- `Views` is cheap to clone. With a larger state, implement `FromRef` so handlers can still take `State<Views>`.
- `render`, `render_fragment` (for htmx-style partial updates) and `render_with` return `Html<String>`.
- A failed render becomes a `500` page. It shows the error (template, line and message) only when `show_error_details(true)` is set.

The repository's `examples/axum` serves a small site, and its tests check that every page is byte-identical to a direct render.

## Compiled templates

`Views` renders runtime templates. A compiled template (`rustblade::view!`, feature `derive`) is already a `String` of HTML, so return it in Axum's `Html`:

```rust,no_run
use axum::response::Html;

async fn receipt() -> Html<String> {
    let total = 1650;
    // Usually a file: rustblade::view!("orders.receipt", total)
    Html(rustblade::view!(source = "<p>{{ total / 100 }}.{{ format!(\"{:02}\", total % 100) }}</p>", total))
}
```

## Versions

| rustblade-axum | axum | Rust |
|---|---|---|
| 0.7 | 0.8 | 1.85+ |
| 0.9 | 0.8 | 1.85+ |
| 0.8 | 0.8 | 1.85+ |
| 0.6 | 0.8 | 1.85+ |
| 0.5 | 0.8 | 1.85+ |
| 0.4 | 0.8 | 1.85+ |
| 0.3 | 0.8 | 1.85+ |
| 0.2 | 0.8 | 1.85+ |

This crate follows Axum's breaking releases (its API uses `axum::response::Html`), so its version can move independently of `rustblade` after 1.0.

## License

MIT or Apache-2.0, at your option.
