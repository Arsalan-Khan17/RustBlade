# rustblade-cli

The `rustblade` command:
- it checks `.blade.rs` templates;
- it reports on Laravel `.blade.php` views and converts them to [RustBlade](https://crates.io/crates/rustblade).

It never runs PHP and never changes your `.blade.php` files. Items marked **(0.4)** are new in 0.4.

```sh
cargo install rustblade-cli
```

## Commands

```sh
rustblade report resources/views             # what converts automatically, what needs work, and why
rustblade migrate resources/views --dry-run  # what would be written
rustblade migrate resources/views            # writes a .blade.rs beside each .blade.php
rustblade check resources/views              # parses every .blade.rs and reports every problem

rustblade report resources/views --directive title  # treat @title(…) as your custom directive (0.4)
rustblade report resources/views --compiled  # the same, for compiled templates (view!) (0.4)
rustblade migrate resources/views --compiled
```

Every command takes `--json` for machine-readable output. `migrate` never overwrites an existing `.blade.rs` unless given `--force`.

| Exit code | Meaning |
|---|---|
| 0 | success (for `check`: no errors) |
| 1 | `check` found errors |
| 2 | the command couldn't run, such as a path that isn't a directory |

## What migration does

It converts only constructs with an exact RustBlade equivalent:
- echoes and directives;
- `$user->name` → `user.name`;
- `<x-…>` components and `@props`;
- PHP functions → Rust std methods, such as `count($items)` → `items.len()` and `strtoupper` → `to_ascii_uppercase()`;
- **(0.4)** `$a ? $b : $c`, `route(…)`, `@each`, `@env`, `@can`/`@auth`, `@component`/`@slot`, section endings, and the custom directives you name with `--directive`;
- **(0.7)** arithmetic, `@php` as `@code`, Blade's `@for($i = 0; $i < $n; $i++)` as Rust's `@for(i in 0..n)`, and `@while`.

It handles the rest in one of two ways:
- **Where Rust behaves differently on some inputs,** it converts and warns. For example, `trim($s)` → `s.trim()`, which also removes non-breaking spaces. (`number_format` and `round` convert as written: RustBlade's helpers are PHP's.)
- **Where there's no equivalent,** it keeps the original behind a TODO:

```blade
<p>{{-- RUSTBLADE-TODO: the method call `user->fullName()` runs PHP on application data; compute the value in Rust (decision D-6) --}}{{ $user->fullName() }}</p>
```

`check` fails until those lines are rewritten.

Run on [laravel.io](https://github.com/laravelio/laravel.io)'s 136 views, 793 items needed manual work at 0.3.0; with 0.4, naming its four custom directives, 597 do. Most of the rest are method calls on models, which runtime templates don't run; compiled templates do (below).

## Migrating to compiled templates

With `--compiled`, `migrate` writes templates for `rustblade::view!` (feature `derive`), whose expressions are Rust. Method calls on your data, arithmetic, concatenation and the ternary operator then convert, and `cargo build` checks them:

```blade
{{-- Blade --}}
<li>{{ $user->fullName() }}: {{ $user->posts_count === 1 ? 'post' : 'posts' }}</li>
{{-- rustblade migrate --compiled --}}
<li>{{ user.full_name() }}: {{ if user.posts_count == 1 { "post" } else { "posts" } }}</li>
```

On laravel.io, `report --compiled` leaves 337 items for manual work **(0.4)**; the largest group left is class components. A test in the repository renders migrated views with `view!` and compares them with Laravel 13.45's HTML for the original views. The [migration guide](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/MIGRATION.md) lists every rule and reason.

## Stability

The interface is the command: its subcommands, flags, exit codes and `--json` output. The crate's library exists for the command and its tests, and may change in any release.

Rust 1.85 or newer to build.

## License

MIT or Apache-2.0, at your option.
