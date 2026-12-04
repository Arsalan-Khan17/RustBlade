# rustblade-laravel

[RustBlade](https://crates.io/crates/rustblade) templates for the [Laravel Rust](https://github.com/laravel/rust-framework) framework. `.blade.rs` views render through Laravel Rust's normal `view(..)` workflow, beside its MiniJinja `.html` views.

```toml
[dependencies]
rustblade-laravel = "0.3"
```

## Setup

Register the service provider:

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
- `route('name', parameters, absolute)` builds Laravel's URLs for the route names you register (0.4, unreleased; below). Laravel Rust names routes by their handlers and keeps that lookup internal, so Blade's names are registered here.

## Named routes

```rust,no_run
use rustblade::Routes;

let engine = rustblade_laravel::BladeEngine::new().routes(
    Routes::new()
        .add("articles", "/articles")
        .add("articles.show", "/articles/{article:slug}"),
);
// {{ route('articles', { 'tag': tag }) }}   → https://your.host/articles?tag=rust
// {{ route('articles.show', [article]) }}   → https://your.host/articles/hello-world
```

Register the engine in your own provider, as in the next section. URLs follow Laravel's rules, checked against Laravel 13.45.

## Custom directives

A directive registered with `Blade::directive` is registered in Rust with what it does: `builder.directive("svg", |args| …)` prints a value, and `builder.assign_directive("title", "title")` makes `@title('Articles')` set a variable that the layout reads, as laravel.io's `@title` does. Use `BladeEngine::new().configure(..)`, as in the next section.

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

`view("…")` renders runtime `.blade.rs` views, with hot reload and Laravel Rust's view finder. For a view whose `{{ }}` should hold any Rust expression, compile it with `rustblade::view!` (add `rustblade = { version = "0.3", features = ["derive"] }`) and return it as Laravel Rust's `Html`:

```rust,no_run
use laravel::view::Html;

fn receipt(total: u32) -> Html {
    // Usually a file: rustblade::view!("orders.receipt", total)
    Html::raw(rustblade::view!(source = "<p>{{ total / 100 }}.{{ format!(\"{:02}\", total % 100) }}</p>", total))
}
```

Laravel's helpers (`@csrf`, `url(..)`, `old(..)` …) come from the runtime adapter, so compiled templates don't have them; pass the values in as variables.

## Moving from PHP Laravel

The [`rustblade-cli`](https://crates.io/crates/rustblade-cli) command reports on your `.blade.php` views and converts what has an exact equivalent.

## Versions

| rustblade-laravel | laravel-rust | Rust |
|---|---|---|
| 0.3 | 0.1.4+ | 1.99+ (Laravel Rust's own minimum) |
| 0.2 | 0.1.4+ | 1.99+ |

This crate follows Laravel Rust's breaking releases, so its version can move independently of `rustblade` after 1.0.

## License

MIT or Apache-2.0, at your option.
