# rustblade

**A Blade-inspired template engine for Rust.** Templates use the `.blade.rs` extension, Blade's directives and components, and Rust-native expressions: `{{ user.name.to_uppercase() }}`, not `{{ strtoupper($user->name) }}`. It never runs PHP.

[![crates.io](https://img.shields.io/crates/v/rustblade.svg)](https://crates.io/crates/rustblade)
[![docs.rs](https://docs.rs/rustblade/badge.svg)](https://docs.rs/rustblade)

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
```

## Example

```rust
use rustblade::{MemoryLoader, RustBlade, context};

fn main() -> Result<(), rustblade::Error> {
    // Usually `RustBlade::new("resources/views")`, reading `users/index.blade.rs` and so on.
    let engine = RustBlade::builder()
        .loader(
            MemoryLoader::new()
                .with("layouts.app", "<main>@yield('content')</main>")
                .with(
                    "users.index",
                    "@extends('layouts.app')\n@section('content')\n@foreach(users as user)<p>{{ user.name.to_uppercase() }}: {{ format('{:.2}', user.balance) }}</p>@endforeach\n@endsection",
                ),
        )
        .build();

    let users = vec![context! { name => "Ada <3", balance => 12.5 }];
    let html = engine.render("users.index", &context! { users })?;
    // The section keeps its line break before @endsection, as in Blade.
    assert_eq!(html, "<main><p>ADA &lt;3: 12.50</p></main>");
    Ok(())
}
```

Data comes from anything that implements `serde::Serialize`, or the `context!` macro. Every `{{ }}` is HTML-escaped.

Items marked **(0.4)** are new in 0.4.

## What templates can do

- **Output:** `{{ }}` escapes, and `{!! !!}` prints only HTML marked trusted in Rust (`Html::trusted`).
- **Control flow:** `@if`, `@unless`, `@isset`, `@empty` and `@switch`; `@foreach` and `@forelse` with Blade's `loop` variable.
- **Attributes and data for JavaScript:** `@class`, `@style`, `@checked` and the other boolean attributes; `@json` and `@js`.
- **Composition:** includes, `@each` **(0.4)**, layouts (`@extends`, `@section`, `@yield`, `@parent`, and `@stop`/`@append`/`@overwrite` **(0.4)**), stacks (`@push`, `@stack`, `@once`) and fragments.
- **Components:** `<x-alert type="success">`, with `@props`, named slots, attribute bags with Blade's `merge`, `prepends` and `class` rules, `@aware`, and components backed by Rust; `@component`/`@slot` **(0.4)**.
- **Application** **(0.4)**: `route()` for named routes (`Builder::routes`), `@env`/`@production`, `@can`/`@cannot`/`@canany` and `@auth`/`@guest` answered by a `Gate` your code fills in, and your own directives (`Builder::directive`, `Builder::assign_directive`, and `Builder::if_directive` for `Blade::if` conditions, 0.5).
- **Expressions:** `??`, `?.`, indexing, and `a ? b : c` **(0.4)**.
  - **Rust's std methods** on values: `trim()`, `len()`, `contains(..)`, `round()`, `join(..)` and more.
  - **`format(..)`**, which is Rust's `format!`.

Runtime templates have no arithmetic, no method calls on your own types, and no `@php`: compute in Rust and pass the result in, or use compiled templates (below).

## Your own functions and components

```rust
use rustblade::{Component, Context, Map, MemoryLoader, RustBlade, Value, context};

struct Avatar;

impl Component for Avatar {
    fn view(&self) -> &str {
        "components.avatar"
    }

    fn data(&self, attributes: &Map) -> Result<Context, String> {
        let Some(Value::Str(name)) = attributes.get("name") else {
            return Err("`name` must be a string".to_owned());
        };
        let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).collect();
        Ok(context! { initials })
    }
}

fn main() -> Result<(), rustblade::Error> {
    let engine = RustBlade::builder()
        .loader(
            MemoryLoader::new()
                .with("components.avatar", "<span>{{ initials }}</span>")
                .with("page", "<x-avatar :name=\"user\" /> {{ money(cents) }}"),
        )
        .component("avatar", Avatar)
        .helper("money", |args: &[Value]| match args {
            [Value::Int(cents)] => Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100))),
            _ => Err("money(cents) expects an integer".to_owned()),
        })
        .build();

    let html = engine.render("page", &context! { user => "Ada Lovelace", cents => 1999 })?;
    assert_eq!(html, "<span>AL</span> $19.99");
    Ok(())
}
```

## Safety

- **Limits.** Nesting, loop iterations, output size and template size are all limited. Each limit is configurable on the `Builder` and fails with a located error.
- **View names.** Names can't leave the views directory.
- **Escaping.** Escaping is verified in Chromium, Firefox and WebKit.
- **Not covered by escaping:** unquoted attributes, `<script>` bodies and `javascript:` URLs. See [SECURITY.md](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/SECURITY.md).

## Compiled templates: any Rust in `{{ }}`

Blade allows any PHP in `{{ }}` because PHP runs the compiled template. With the `derive` feature, RustBlade does the same at build time: `view!` turns a template into Rust code, so `{{ }}` takes **any Rust expression**, including your own types' methods, and the compiler checks it. Variables are passed like Blade's `view('…', compact(…))`, with their types inferred:

```toml
rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

```rust
struct Order {
    items: Vec<(String, u32)>,
}

impl Order {
    fn total(&self) -> u32 {
        self.items.iter().map(|(_, cents)| cents).sum()
    }
}

fn main() {
    let order = Order { items: vec![("Tea <green>".into(), 450), ("Cup".into(), 1200)] };
    // Usually a file: rustblade::view!("orders.show", order = &order)
    let html = rustblade::view!(
        source = "@foreach(order.items as (name, cents))<li>{{ name }}: {{ format!(\"{:.2}\", *cents as f64 / 100.0) }}</li>@endforeach<p>{{ order.total() }} cents</p>",
        order = &order,
    );
    assert_eq!(html, "<li>Tea &lt;green&gt;: 4.50</li><li>Cup: 12.00</li><p>1650 cents</p>");
}
```

Compiled templates support layouts, includes, components, stacks, `@switch` (with Rust patterns) and fragments; and **(0.4)** `@each`, `@env`, `@aware`, slot attributes, `route()`, `@can`/`@auth` and `@component`. Equivalence tests show they render the same HTML as runtime templates. Two things differ: a template change needs a rebuild, and `{!! !!}` only compiles for `Html`. See [COMPILED.md](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/COMPILED.md).

## Frameworks and tools

| Crate | For |
|---|---|
| [`rustblade-laravel`](https://crates.io/crates/rustblade-laravel) | the [Laravel Rust](https://github.com/laravel/rust-framework) framework: `.blade.rs` views beside its MiniJinja `.html` views |
| [`rustblade-axum`](https://crates.io/crates/rustblade-axum) | Axum handlers |
| [`rustblade-actix`](https://crates.io/crates/rustblade-actix) | Actix Web handlers |
| [`rustblade-cli`](https://crates.io/crates/rustblade-cli) | the `rustblade` command: check templates, and migrate Laravel `.blade.php` views |
| [`rustblade-macros`](https://crates.io/crates/rustblade-macros) | `view!` and `#[derive(Template)]`; use them through this crate's `derive` feature |

## Documentation

- [Examples of every feature](https://github.com/Arsalan-Khan17/RustBlade#examples), each tested against the real output.
- [Syntax](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/SYNTAX.md).
- [Blade compatibility](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/COMPATIBILITY.md), including what differs from Laravel and why, checked against Laravel 13.
- [API reference](https://docs.rs/rustblade).
- [Changelog](https://github.com/Arsalan-Khan17/RustBlade/blob/main/CHANGELOG.md) and [roadmap to 1.0](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/ROADMAP.md).

Rust 1.85 or newer. 0.x: the API may change between minor versions until 1.0.

## License

MIT or Apache-2.0, at your option.
