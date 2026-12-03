# RustBlade 0.1.0 — release notes

**Released 2026-12-03** to crates.io. This is a 0.x release: the public API may still change, and it is **not** 1.0 (see "Stability").

## What RustBlade is

A Blade-inspired template engine for Rust. Templates use the `.blade.rs` extension, and Blade's directives and components with Rust-native expressions (`{{ user.name }}`, not `{{ $user->name }}`). It runs standalone, inside the official Laravel Rust framework, and with Axum or Actix Web. It never executes PHP.

## Highlights

- **Blade syntax:** echoes, conditionals, loops with Blade's `loop` metadata, `@class`, `@style`, `@json`, `@js`, includes, layouts, sections, stacks, `@once`, fragments, `@csrf`, `@error`, `@session` and `@vite`. `docs/COMPATIBILITY.md` lists every directive with its status and the test that covers it.
- **Components:** anonymous `<x-…>` components with `@props`, `@aware`, named slots and attribute bags, following Blade's merge rules, plus Rust-backed components.
- **Safe output:**
  - `{{ }}` escapes;
  - `{!! !!}` prints only trusted HTML;
  - missing data is a located error;
  - escaping is verified in Chromium, Firefox and WebKit.
- **Limits that fail loudly:** nesting, loop iterations, output size and template size.
- **Integrations:**
  - `rustblade-laravel`: Laravel Rust's `ViewFinder`, data layers, session, CSRF, Vite and debug page;
  - `rustblade-axum` and `rustblade-actix`.
- **Migration tool:** `rustblade report`, `migrate` and `check` for moving `.blade.php` views to `.blade.rs` (`docs/MIGRATION.md`).
- **Checked against Laravel:** the same views rendered by Laravel 13.45 and by RustBlade give the same page, apart from three documented differences (`docs/COMPATIBILITY.md` §4a). `number_format` matches PHP 8.5 on 4,440 cases.

## Crates

| Crate | Purpose | Rust |
|---|---|---|
| `rustblade-core` | lexer, parser, AST, expressions, diagnostics | 1.85 |
| `rustblade` | the engine | 1.85 |
| `rustblade-laravel` | Laravel Rust view engine | 1.99 |
| `rustblade-axum` | Axum integration | 1.85 |
| `rustblade-actix` | Actix Web integration | 1.89 |
| `rustblade-cli` | the `rustblade` command | 1.85 |

## Known limitations

- **No arithmetic or string concatenation** in expressions (decision D-2), and no method calls on application data (D-6). Compute values in Rust.
- **Not supported:**
  - `@for` and `@while`;
  - `@each`, `@stop`, `@append` and `@overwrite`;
  - the authorization, environment and translation directives;
  - `@component`/`@slot` directive-style components;
  - custom `Blade::directive`s;
  - class-based components, which become Rust `Component`s.
- **Escaping is HTML escaping.** It doesn't make these safe:
  - unquoted attributes;
  - `<script>` and `<style>` bodies;
  - `javascript:` URLs.

  See `docs/SECURITY.md` §3.
- **Templates from end users** (such as a CMS) are not a supported use case in 0.x.
- **`rustblade check`** reports one syntax error per file.
- **Performance:** in the measured warm-rendering scenarios on one machine, RustBlade is slower than MiniJinja in every scenario: by 7% to 29% for small pages, and 2.1 to 2.7 times its time for loops, includes and components (`benchmarks/README.md`). No performance claims are made beyond those measurements.

## Stability

0.x: breaking changes are possible between minor versions and are listed in `CHANGELOG.md`. A 1.0 needs, at least:
- the compatibility matrix settled;
- the AST and helper APIs reviewed for stability;
- feedback from real use.

## Installing

```toml
[dependencies]
rustblade = "0.1"
# or, for a framework: rustblade-laravel, rustblade-axum or rustblade-actix
```

```sh
cargo install rustblade-cli    # the `rustblade` command
```

## How it was published

- Published in dependency order: `rustblade-core`, then `rustblade`, then `rustblade-axum`, `rustblade-actix`, `rustblade-laravel` and `rustblade-cli`.
- Before uploading, `cargo package` built each crate from its packaged files.
- GitHub private vulnerability reporting is enabled, and `SECURITY.md` points to it.
