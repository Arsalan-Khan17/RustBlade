---
title: Compiled templates
description: view! and #[derive(Template)] — templates that compile to Rust, with any Rust expression in {{ }}.
---

Compiled templates turn a `.blade.rs` file (or an inline source) into Rust **at build time**. Inside `{{ }}` you can write **any Rust expression**, and the Rust compiler type-checks the whole template. Enable the `derive` feature:

```toml
rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

## `view!`

```rust
// resources/views/users/index.blade.rs:
//   @foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach
let html: String = rustblade::view!("users.index", users = &users, title);
```

`view!("name", var = expr, var2)` renders the view with the variables you name — like Blade's `view('users.index', compact('users'))`. You can also give the template inline with `source = "…"`.

## `#[derive(Template)]`

```rust
#[derive(rustblade::Template)]
#[template(path = "users/index.blade.rs")]
struct UsersIndex<'a> {
    users: &'a [User],
}
let html = UsersIndex { users: &users }.render()?;
```

The struct's fields are the template's variables. This suits a view rendered from several places, or passed around as a value.

## Any Rust in `{{ }}`

Because it compiles to Rust, the full language is available:

```blade
{{ user.name.to_uppercase() }}
{{ format!("{:.2}", order.total()) }}
@if(let Some(addr) = user.address)
    {{ addr.city }}
@endif
@foreach(items.iter().filter(|i| i.active) as item)
    {{ item.label }}
@endforeach
```

- `@foreach`, `@for`, `@while` are Rust's loops; `@switch`/`@case` take **Rust patterns** (`"admin"`, `Role::Admin`, `1..=9`).
- `@code(…)` runs Rust statements; a `let` it binds is in scope for the rest of its block.
- `{!! !!}` compiles only for trusted HTML (`Html`, attribute bags, a quoted attribute's escaped text) — a `&str` is a compile error.

## Safety & isolation

- A component or `@each` view can only use what it was passed. Reading an unpassed local of the calling function is a **compile error** (`cannot find value`) — mixed-site hygiene, since 0.7.1.
- `@json`, `@js`, attribute bags (`merge`, `prepends`, `class`) and the rest of Blade work as in runtime mode.
- There are no runtime nesting/loop limits — a compiled template is ordinary Rust written by the application's developers.

## When to use which

- **Compiled**: hot paths (3–5× faster than MiniJinja on the [benchmarks](/results/#performance--benchmarks)), and when you want the Rust compiler to check your templates.
- **Runtime**: framework views and anything you want to edit and reload without rebuilding.

Both render the same Blade syntax to the same output; a compiled-vs-runtime equivalence suite checks that every construct matches.
