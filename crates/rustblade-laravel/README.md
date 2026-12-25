# rustblade-laravel

[RustBlade](https://crates.io/crates/rustblade) templates for the [Laravel Rust](https://github.com/laravel/rust-framework) framework. `.blade.rs` views render through Laravel Rust's normal `view(..)` workflow, beside its MiniJinja `.html` views.

```toml
[dependencies]
rustblade-laravel = "0.9"
```

## Setup

Register the service provider **once** — then every `view(..)` call renders `.blade.rs` views, just like Blade in PHP Laravel, with nothing more to wire up:

```rust,no_run
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

fn configure() -> ApplicationBuilder {
    Application::configure().with_providers(|providers| {
        providers.add(rustblade_laravel::RustBladeServiceProvider);
    })
}
```

Then `view("users.index", data! { users })` renders `resources/views/users/index.blade.rs`. RustBlade uses Laravel Rust's:
- view finder, including package namespaces, embedded views and `vendor/` overrides;
- shared, request and view data, in Laravel's order of precedence;
- `with_html` markup, which becomes trusted HTML;
- sessions, fragments (`view(..).fragment("results")`) and debug reloading.

When a view exists as both `.blade.rs` and `.html`, the `.blade.rs` one is used.

Items marked **(0.4)** are new in 0.4.

## Laravel helpers in templates

```blade
<form method="POST" action="{{ url('/profile') }}">
    @csrf
    @method('PUT')
    <input name="email" value="{{ old('email', user.email) }}">
    @error('email') <p class="error">{{ message }}</p> @enderror
</form>
@vite(['resources/js/app.ts'])
<img src="{{ asset('images/logo.svg') }}" alt="{{ config('app.name') }}">
```

The helpers are:
- `csrf_token()`, `csrf_field()`, `old(name, default)` and `session(key)`;
- `url(path)`, `asset(path)` and `vendor_asset(namespace, path)`;
- `vite_react_refresh()`, `csp_nonce()` and `head()`;
- `app_name()` and `app_url()`;
- `config(key, default)`.

The directives are `@csrf`, `@method`, `@error … @enderror`, `@session … @endsession` and `@vite`.

- `config` reads only `app.name`, `app.url`, `app.env` and `app.debug`. Laravel Rust's configuration also holds secrets such as `APP_KEY`, which templates can't reach.
- `route('name', parameters, absolute)` builds the URL of a named route (0.4; below). Laravel Rust names a route by its handler, so you say which handler each Blade name means, and the URL comes from Laravel Rust's own route table.

## Named routes (0.4)

Map Blade's route names to your handlers:

```rust,no_run
# mod handlers { pub mod articles { pub async fn index() {} pub async fn show() {} } }
use rustblade_laravel::{BladeEngine, RouteHandlers};

let engine = BladeEngine::new().route_handlers(
    RouteHandlers::new()
        .add("articles", handlers::articles::index)
        .add("articles.show", handlers::articles::show),
);
// {{ route('articles', { 'tag': tag }) }}   → https://your.host/articles?tag=rust
// {{ route('articles.show', [article]) }}   → https://your.host/articles/hello-world
```

The mapping is needed because Laravel Rust names routes by their handlers and doesn't offer a public lookup by name. The URL is the one `laravel::url::route(handlers::articles::show, …)` gives: Laravel Rust's URI, parameters and encoding (a space in the query string is `+`), on the request's scheme and host. Renaming a handler is a compile error, and changing a route's URI changes every link. A map in the parameters is a model: its `id`, or the field `{article:slug}` names.

For compiled templates (`view!`), call `RouteHandlers::use_in_compiled_templates` once at startup. Register the engine in your own provider, as in [Your own helpers and components](#your-own-helpers-and-components). Without a handler, `BladeEngine::routes(rustblade::Routes)` takes URIs instead, with Laravel's own URL rules.

## Authorization: `@can` and `@auth` (0.4)

Laravel Rust's policies are asynchronous (`request.can(PostPolicy::update, &post).await`), and templates render synchronously, so a handler or middleware asks first and shares the answers:

```rust,no_run
# async fn show(request: laravel::http::Request) -> laravel::Result<()> {
let gate = rustblade::Gate::new().authenticated(request.authenticated().await?);
// .check("update", &post, request.can(PostPolicy::update, &post).await?)
rustblade_laravel::share_gate(&gate);
# Ok(()) }
```

Then `@auth`, `@guest`, `@can('update', post) … @elsecan(…) … @endcan`, `@cannot` and `@canany` work as in Blade. A question the gate wasn't asked is a render error, never a silent answer.

## Custom directives (0.4)

A directive registered with `Blade::directive` is registered in Rust with what it does: `builder.directive("svg", |args| …)` prints a value, and `builder.assign_directive("title", "title")` makes `@title('Articles')` set a variable that the layout reads, as laravel.io's `@title` does. A `Blade::if` condition is `builder.if_directive("disk", |args| Ok(…))`. Use `BladeEngine::new().configure(..)`, as in the next section.

## Your own helpers and components

Register a configured engine in your own provider instead of `RustBladeServiceProvider`:

```rust,no_run
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use rustblade::Value;
use rustblade_laravel::BladeEngine;

struct Views;

impl ServiceProvider for Views {
    fn register(&self, app: &mut Registrar) {
        let engine = BladeEngine::new().configure(|builder| {
            builder.helper("money", |args: &[Value]| match args {
                [Value::Int(cents)] => Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100))),
                _ => Err("money(cents) expects an integer".to_owned()),
            })
        });
        app.views().engine("blade.rs", engine);
    }
}
```

## Compiled templates

`view("…")` renders runtime `.blade.rs` views, with hot reload and Laravel Rust's view finder. For a view whose `{{ }}` should hold any Rust expression, compile it with `rustblade::view!` (add `rustblade = { version = "1.0.0-rc.1", features = ["derive"] }`) and return it as Laravel Rust's `Html`:

```rust,no_run
use laravel::view::Html;

fn receipt(total: u32) -> Html {
    // Usually a file: rustblade::view!("orders.receipt", total)
    Html::raw(rustblade::view!(source = "<p>{{ total / 100 }}.{{ format!(\"{:02}\", total % 100) }}</p>", total))
}
```

Laravel's helpers (`@csrf`, `url(..)`, `old(..)` …) come from the runtime adapter, so compiled templates don't have them; pass the values in as variables. Two work there too **(0.4)**: `route(…)` after `RouteHandlers::use_in_compiled_templates`, and `@can`/`@auth` with the gate passed as `__gate`.

## Moving from PHP Laravel

The [`rustblade-cli`](https://crates.io/crates/rustblade-cli) command reports on your `.blade.php` views and converts what has an exact equivalent.

## Versions

| rustblade-laravel | laravel-rust | Rust |
|---|---|---|
| 0.7 | 0.2 or 0.3 | 1.99+ (Laravel Rust's own minimum) |
| 0.9 | 0.2 or 0.3 | 1.99+ (Laravel Rust's own minimum) |
| 0.8 | 0.2 or 0.3 | 1.99+ (Laravel Rust's own minimum) |
| 0.6 | 0.2 | 1.99+ (Laravel Rust's own minimum) |
| 0.5 | 0.2 | 1.99+ (Laravel Rust's own minimum) |
| 0.4 | 0.2 | 1.99+ (Laravel Rust's own minimum) |
| 0.3 | 0.1.4+ | 1.99+ |
| 0.2 | 0.1.4+ | 1.99+ |

This crate follows Laravel Rust's breaking releases, so its version can move independently of `rustblade` after 1.0.

## License

MIT or Apache-2.0, at your option.
