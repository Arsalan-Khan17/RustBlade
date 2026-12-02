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

**Pre-development: Milestone 0 (research and architecture) is complete and awaiting review.** There is no code yet, and no feature is supported until it has tests.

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
