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

**Early development: Milestone 2 complete.** RustBlade renders `.blade.rs` templates with:

- escaped and raw echoes, and comments;
- conditionals: `@if`, `@unless`, `@isset`, `@empty`, `@switch`;
- loops: `@foreach` and `@forelse`, with Blade's `loop` metadata;
- the attribute directives: `@class`, `@style`, `@checked` and the rest;
- `@json` and `@js`;
- a small Rust-native expression language with `??`, `?.` and registered helpers.

Includes, layouts, stacks and components come in later milestones; `docs/COMPATIBILITY.md` shows exactly what is supported and tested. Escaping is verified in Chromium, Firefox and WebKit (`tests/browser`).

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
| [docs/PROGRESS.md](docs/PROGRESS.md) | Milestone log |

## Planned crates

- `rustblade-core`: lexer, parser, AST, expressions, diagnostics. No framework dependencies.
- `rustblade`: the engine. Standalone rendering, loading, caching, components, layouts.
- `rustblade-laravel`: a `laravel::view::Engine` for the official Laravel Rust framework (`.blade.rs` beside MiniJinja's `.html`).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
