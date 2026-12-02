# RustBlade

**Familiar Blade Experience. Native Rust Underneath.**

RustBlade is a planned Rust-native, Blade-inspired template engine. Templates use the `.blade.rs` extension, familiar Blade directives and components, and a small, safe, Rust-native expression language. It is not a PHP interpreter.

```blade
@extends('layouts.app')

@section('content')
    @forelse(users as user)
        <x-user-card :user="user" class="mb-4" />
    @empty
        <p>No users yet.</p>
    @endforelse
@endsection
```

## Status

**Early development: Milestone 8 complete; not yet released** (see [docs/RELEASE-NOTES.md](docs/RELEASE-NOTES.md)). RustBlade renders `.blade.rs` templates with:

- escaped and raw echoes, and comments;
- conditionals, loops with Blade's `loop` metadata, `@class`, `@style`, `@json` and `@js`;
- includes, layout inheritance (`@extends`, `@section`, `@yield`, `@parent`) and stacks (`@push`, `@stack`, `@once`);
- Blade-style components: `<x-alert type="success">`, `@props`, named slots, attribute bags with `merge`/`class`, `@aware`, and Rust-backed components;
- a small Rust-native expression language with `??`, `?.` and registered helpers.

Parsed templates are cached, with optional development reload. `.blade.rs` views work in [Laravel Rust](https://github.com/laravel/rust-framework) through `rustblade-laravel` (below); `docs/COMPATIBILITY.md` shows exactly what is supported and tested. Escaping is verified in Chromium, Firefox and WebKit (`tests/browser`). See `examples/basic` for a small multi-page site (`cargo run -p rustblade-example-basic -- users.index`).

```rust
use rustblade::{RustBlade, context};

// resources/views/welcome.blade.rs:  <h1>Hello, {{ user.name }}</h1>
let engine = RustBlade::new("resources/views");
let user = context! { name => "Taylor" };
let html = engine.render("welcome", &context! { user })?;
assert_eq!(html, "<h1>Hello, Taylor</h1>\n");
```

| Document | Contents |
|---|---|
| [docs/RESEARCH.md](docs/RESEARCH.md) | Source-level review of Laravel Rust, Blade, rustlavel-view, zeno-rs, blade-parser.rs |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crates, pipeline, Laravel Rust adapter, risks, milestones |
| [docs/SYNTAX.md](docs/SYNTAX.md) | Proposed template and expression syntax |
| [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) | Blade compatibility matrix |
| [docs/SECURITY.md](docs/SECURITY.md) | Threat model and controls |
| [docs/MIGRATION.md](docs/MIGRATION.md) | Migrating `.blade.php` views with the `rustblade` command |
| [benchmarks/README.md](benchmarks/README.md) | Measured comparison with MiniJinja and rustlavel-view |
| [docs/RELEASE-NOTES.md](docs/RELEASE-NOTES.md) | Draft 0.1.0 release notes |
| [docs/PROGRESS.md](docs/PROGRESS.md) | Milestone log |

## Laravel Rust

Add `rustblade-laravel` and register its provider; `.blade.rs` views then render through `view(..)` beside your existing `.html` MiniJinja views:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(rustblade_laravel::RustBladeServiceProvider);
    })
```

See `examples/laravel-rust` (`cargo run -p rustblade-example-laravel -- serve`). The adapter needs Rust 1.99, as Laravel Rust does.

## Axum and Actix Web

```rust
// Axum: `rustblade-axum`
async fn index(State(views): State<rustblade_axum::Views>) -> Result<Html<String>, rustblade_axum::ViewError> {
    views.render("users.index", &context! { users })
}

// Actix Web: `rustblade-actix`
async fn index(views: web::Data<rustblade_actix::Views>) -> Result<HttpResponse, rustblade_actix::ViewError> {
    views.render("users.index", &context! { users })
}
```

Both are thin wrappers over the same engine: a failed render becomes a `500` page, with details only when you turn them on for development. `examples/axum` and `examples/actix` serve the `examples/basic` site; their tests check that every page is byte-identical to a direct render.

## Migrating Blade views

```sh
cargo install --path crates/rustblade-cli    # installs the `rustblade` command
rustblade report resources/views             # what converts, what needs work, and why
rustblade migrate resources/views --dry-run  # what would be written
rustblade migrate resources/views            # writes .blade.rs beside each .blade.php
rustblade check resources/views              # parses every .blade.rs; exit code 1 on errors
```

The tool never runs PHP and never changes `.blade.php` files. It converts only constructs with an exact RustBlade equivalent; everything else is kept as written behind a `{{-- RUSTBLADE-TODO: reason --}}` comment. See [docs/MIGRATION.md](docs/MIGRATION.md).

## Crates

- `rustblade-core`: lexer, parser, AST, expressions, diagnostics. No framework dependencies.
- `rustblade`: the engine. Standalone rendering, loading, caching, components, layouts.
- `rustblade-laravel`: the `laravel::view::Engine` for the official Laravel Rust framework (`.blade.rs` beside MiniJinja's `.html`).
- `rustblade-axum`, `rustblade-actix`: web framework integrations.
- `rustblade-cli`: the `rustblade` command (`check`, `report`, `migrate`).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
