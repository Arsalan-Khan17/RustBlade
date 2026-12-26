---
title: Compiled templates
description: view! and #[derive(Template)] — templates that compile to Rust, with any Rust expression in {{ }}.
group: Compiled & frameworks
---

Compiled templates turn a `.blade.rs` file into Rust **at build time**. Inside `{{ }}` you can write **any Rust expression**, and the compiler type-checks the whole template. Enable the `derive` feature:

```toml
rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

## view!

```rust
// resources/views/users/index.blade.rs:
//   @foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach
let html: String = rustblade::view!("users.index", users = &users, title);
```

`view!("name", var = expr, var2)` renders the view with the variables you name — like Blade's `view('users.index', compact('users'))`. Give the template inline with `source = "…"`.

## #[derive(Template)]

```rust
#[derive(rustblade::Template)]
#[template(path = "users/index.blade.rs")]
struct UsersIndex<'a> {
    users: &'a [User],
}
let html = UsersIndex { users: &users }.render()?;
```

The struct's fields are the template's variables. Good for a view rendered from several places, or passed around as a value.

## Any Rust in {{ }}

```blade
{{ user.name.to_uppercase() }}
{{ format!("{:.2}", order.total()) }}
@if(let Some(addr) = user.address) {{ addr.city }} @endif
@foreach(items.iter().filter(|i| i.active) as item) {{ item.label }} @endforeach
```

- `@foreach`, `@for`, `@while` are Rust's loops; `@switch`/`@case` take **Rust patterns**.
- `@code(…)` runs Rust statements.
- `{!! !!}` compiles only for trusted HTML — a `&str` is a compile error.

## Safety & isolation

A component or `@each` view can only use what it was passed. Reading an unpassed local of the calling function is a **compile error** — mixed-site hygiene, since 0.7.1. There are no runtime nesting/loop limits — a compiled template is ordinary Rust written by the application's developers.

## When to use which

- **Compiled**: hot paths (3–5× faster than MiniJinja — see [Results](/docs/results)), and when you want the compiler to check your templates.
- **Runtime**: framework views, and anything you edit and reload without rebuilding.

Both render the same Blade syntax to the same output; a compiled-vs-runtime equivalence suite checks that every construct matches.
