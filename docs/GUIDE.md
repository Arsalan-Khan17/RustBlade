# RustBlade guide

This guide goes from a first template to a framework application, in order. Each section links to the reference for the details:
- [SYNTAX.md](SYNTAX.md) for runtime templates;
- [COMPILED.md](COMPILED.md) for compiled templates;
- [MIGRATION.md](MIGRATION.md) for the `rustblade` command.

The Rust examples that use only `rustblade` are compiled and run as doctests of the `rustblade` crate. The framework examples are copies of the doctested examples in each adapter's README, so they aren't compiled twice here; each says which README.

## 1. Install

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
```

Templates are `.blade.rs` files, usually under `resources/views`. Keep them out of `src/`: they aren't Rust source, and tools that format every `**/*.rs` file would try to.

## 2. Two modes

RustBlade renders the same Blade syntax in two ways:

| | Runtime templates | Compiled templates |
|---|---|---|
| Rendered by | `RustBlade`, at run time | `view!` or `#[derive(Template)]`, built into your binary |
| Inside `{{ }}` | RustBlade's expression language: properties, `??`, `?:`, comparisons, a set of std methods | any Rust expression |
| Errors | render errors, with template, line and column | compile errors |
| Template changes | hot reload in development | rebuild |
| Framework adapters | render views by name | render to a `String` |

Start with runtime templates. Use compiled templates where full Rust in templates, or compile-time checking, is worth a rebuild on every template change. Both modes can be used in one application.

## 3. A first runtime template

An engine knows where templates live and how to render them. A view name such as `users.index` is the file `users/index.blade.rs`, as in Laravel, where `users/index` names it too:

```rust,no_run
use rustblade::{RustBlade, context};

let engine = RustBlade::new("resources/views");
let html = engine.render("users.index", &context! { users => vec!["Ada", "Grace"] })?;
# Ok::<(), rustblade::Error>(())
```

The same, with the template in memory, as tests do:

```rust
use rustblade::{MemoryLoader, RustBlade, context};

let engine = RustBlade::builder()
    .loader(MemoryLoader::new().with(
        "users.index",
        "<ul>@foreach(users as user)<li>{{ user }}</li>@endforeach</ul>",
    ))
    .build();
let html = engine.render("users.index", &context! { users => vec!["Ada", "<Grace>"] })?;
assert_eq!(html, "<ul><li>Ada</li><li>&lt;Grace&gt;</li></ul>");
# Ok::<(), rustblade::Error>(())
```

Data is a `context! { … }`, or any `Serialize` struct or map:

```rust
use rustblade::{MemoryLoader, RustBlade};

#[derive(serde::Serialize)]
struct Profile {
    name: String,
    nickname: Option<String>,
}

let engine = RustBlade::builder()
    .loader(MemoryLoader::new().with("profile", "Hi {{ nickname ?? name }}"))
    .build();
let html = engine.render("profile", &Profile { name: "Ada".into(), nickname: None })?;
assert_eq!(html, "Hi Ada");
# Ok::<(), rustblade::Error>(())
```

`{{ }}` escapes; `{!! !!}` prints only trusted HTML (`rustblade::Html`), so a plain string there is an error rather than unescaped output.

## 4. Layouts, includes and components

These work as in Blade:

```rust
use rustblade::{MemoryLoader, RustBlade, context};

let engine = RustBlade::builder()
    .loader(
        MemoryLoader::new()
            .with("layouts.app", "<title>@yield('title')</title><main>@yield('content')</main>")
            .with("components.alert", "<div {{ attributes.merge({ class: 'alert' }) }}>{{ slot }}</div>")
            .with(
                "home",
                "@extends('layouts.app')\n@section('title', 'Home')\n@section('content')\n<x-alert class=\"ok\">Saved</x-alert>\n@endsection",
            ),
    )
    .build();
let html = engine.render("home", &context! {})?;
assert_eq!(html, "<title>Home</title><main><div class=\"alert ok\">Saved</div></main>");
# Ok::<(), rustblade::Error>(())
```

- A component `<x-alert>` is the file `components/alert.blade.rs`. A component that needs Rust to prepare its data implements `rustblade::Component`.
- `@include`, `@each`, stacks (`@push`/`@stack`) and `@fragment` are in [SYNTAX.md](SYNTAX.md).

## 5. Errors and development

A render error names the template, line and column, and shows the line:

```rust
use rustblade::{MemoryLoader, RustBlade, context};

let engine = RustBlade::builder()
    .loader(MemoryLoader::new().with("welcome", "<h1>Hello, {{ usr.name }}</h1>"))
    .build();
let error = engine.render("welcome", &context! {}).unwrap_err();
assert_eq!(error.message(), "undefined variable `usr`");
assert_eq!((error.line(), error.column()), (Some(1), Some(15)));
```

In development, turn reload on, so edited templates are reparsed on the next render:

```rust,no_run
let engine = rustblade::RustBlade::builder()
    .root("resources/views")
    .reload(cfg!(debug_assertions))
    .build();
```

Before deploying, `rustblade check resources/views` parses every template and reports every syntax error ([section 9](#9-migrating-blade-views)).

## 6. Your own helpers, directives and shared data

```rust
use rustblade::{RustBlade, Value, context};

let engine = RustBlade::builder()
    .share("app_name", "Shop")
    .helper("money", |args: &[Value]| match args {
        [Value::Int(cents)] => Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100))),
        _ => Err("money(cents) takes an integer".to_owned()),
    })
    .if_directive("admin", |args: &[Value]| Ok(matches!(args, [Value::Str(role)] if &**role == "admin")))
    .build();
let html = engine.render_source(
    "{{ app_name }}: {{ money(total) }} @admin(role) (admin) @endadmin",
    &context! { total => 1650, role => "admin" },
)?;
assert_eq!(html, "Shop: $16.50  (admin) ");
# Ok::<(), rustblade::Error>(())
```

`Builder::directive` and `Builder::assign_directive` cover the two other ways applications use Laravel's `Blade::directive`.

## 7. Compiled templates

Turn on the `derive` feature:

```toml
[dependencies]
rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

`view!` renders a template from `resources/views` with the variables you name, like Blade's `view('users.index', compact('users'))`. Inside `{{ }}` is Rust:

```rust
let users = vec!["Ada", "Grace"];
// Usually a file: rustblade::view!("users.index", users)
let html = rustblade::view!(
    source = "<p>{{ users.iter().map(|u| u.to_uppercase()).collect::<Vec<_>>().join(\", \") }}</p>",
    users,
);
assert_eq!(html, "<p>ADA, GRACE</p>");
```

`#[derive(Template)]` is the typed alternative: the struct's fields are the template's variables.

```rust
use rustblade::Template;

#[derive(Template)]
#[template(source = "@if(count == 0)<p>No orders</p>@else<p>{{ count }} orders</p>@endif")]
struct Orders {
    count: usize,
}

assert_eq!(Orders { count: 2 }.render()?, "<p>2 orders</p>");
# Ok::<(), std::fmt::Error>(())
```

- A template syntax error is a compile error naming the template file, line and column.
- A type error is reported by rustc at the `view!` or `#[derive]` line; [COMPILED.md, "Compile errors"](COMPILED.md#compile-errors) explains why and how to find it.
- Strings in compiled templates are Rust strings: `@env("local")`, not `@env('local')`.

## 8. Frameworks

### Laravel Rust

Register the service provider **once**. After that, every `view(..)` call renders `.blade.rs` views — exactly as Blade does in PHP Laravel — with Laravel Rust's view finder, shared data, sessions and debug reloading. From `crates/rustblade-laravel/README.md`:

```rust,ignore
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

// Once, at application setup:
fn configure() -> ApplicationBuilder {
    Application::configure().with_providers(|providers| {
        providers.add(rustblade_laravel::RustBladeServiceProvider);
    })
}
```

```rust,ignore
// Then anywhere — in a controller, for example — with nothing more to register:
view("users.index", data! { users })   // resources/views/users/index.blade.rs
```

Templates can use Laravel's helpers and directives: `@csrf`, `@method`, `@error`, `@session`, `@vite`, `old()`, `url()`, `asset()`, `config()`, and `route()` for named routes. The README lists them, with how `@can` and `@auth` get their answers from Laravel Rust's policies.

### Axum and Actix Web

`rustblade-axum` and `rustblade-actix` turn a render into a response, and a failed render into a `500` page that shows details only when you turn them on. From `crates/rustblade-axum/README.md`:

```rust,ignore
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

A compiled template is already a `String`, so return it as `axum::response::Html(rustblade::view!(…))`. `rustblade-actix` works the same way for Actix Web; see its README.

## 9. Migrating Blade views

The `rustblade` command converts `.blade.php` views. It never runs PHP and never changes a `.blade.php` file:

```sh
cargo install rustblade-cli
rustblade report resources/views             # what converts, what needs work, and why
rustblade migrate resources/views --dry-run  # what would be written
rustblade migrate resources/views            # writes .blade.rs beside each .blade.php
rustblade check resources/views              # parses every .blade.rs; exit code 1 on errors
```

- `migrate` converts only constructs with an exact RustBlade equivalent. Anything else is kept as written behind a `RUSTBLADE-TODO` comment that gives the reason, and `check` fails until it is finished.
- `--compiled` writes compiled templates instead, whose expressions are Rust.
- Pass your custom directives to `report`, `migrate` and `check` with `--directive NAME` and `--if-directive NAME`.

[MIGRATION.md](MIGRATION.md) lists what converts and how.

## 10. Editor support

- **VS Code:** `editors/vscode` highlights `.blade.rs` files; its README says how to build and install it.
- **GitHub:** add these lines to your application's `.gitattributes`, so GitHub treats `.blade.rs` files as Blade rather than Rust:

```gitattributes
*.blade.rs linguist-language=Blade
*.blade.rs linguist-detectable=true
```
