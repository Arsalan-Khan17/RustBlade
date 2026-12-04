# rustblade-cli

The `rustblade` command:
- it checks `.blade.rs` templates;
- it reports on Laravel `.blade.php` views and converts them to [RustBlade](https://crates.io/crates/rustblade).

It never runs PHP and never changes your `.blade.php` files.

```sh
cargo install rustblade-cli
```

## Commands

```sh
rustblade report resources/views             # what converts automatically, what needs work, and why
rustblade migrate resources/views --dry-run  # what would be written
rustblade migrate resources/views            # writes a .blade.rs beside each .blade.php
rustblade check resources/views              # parses every .blade.rs and reports problems

rustblade report resources/views --directive title  # treat @title(…) as your custom directive
rustblade report resources/views --compiled  # the same, for compiled templates (view!)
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
- PHP functions → Rust std methods, such as `count($items)` → `items.len()` and `strtoupper` → `to_ascii_uppercase()`.

It handles the rest in one of two ways:
- **Where Rust behaves differently on some inputs,** it converts and warns. For example, `number_format($x, 2, '.', '')` → `format('{:.2}', x)`, which rounds halves to even.
- **Where there's no equivalent,** it keeps the original behind a TODO:

```blade
<p>{{-- RUSTBLADE-TODO: arithmetic (`+`) has no RustBlade equivalent (decision D-2) --}}{{ $total + 1 }}</p>
```

`check` fails until those lines are rewritten.

Run on [laravel.io](https://github.com/laravelio/laravel.io)'s 136 views, 1,133 constructs converted automatically and 793 needed manual work. The main blockers were method calls on models, `route()`, class components and `@can`.

## Migrating to compiled templates

With `--compiled`, `migrate` writes templates for `rustblade::view!` (feature `derive`), whose expressions are Rust. Method calls on your data, arithmetic, concatenation and the ternary operator then convert, and `cargo build` checks them:

```blade
{{-- Blade --}}
<li>{{ $user->fullName() }}: {{ $user->posts_count === 1 ? 'post' : 'posts' }}</li>
{{-- rustblade migrate --compiled --}}
<li>{{ user.full_name() }}: {{ if user.posts_count == 1 { "post" } else { "posts" } }}</li>
```

On laravel.io, `report --compiled` leaves 573 items for manual work instead of 793. A test in the repository renders migrated views with `view!` and compares them with Laravel 13.45's HTML for the original views. The [migration guide](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/MIGRATION.md) lists every rule and reason.

## Stability

The interface is the command: its subcommands, flags, exit codes and `--json` output. The crate's library exists for the command and its tests, and may change in any release.

Rust 1.85 or newer to build.

## License

MIT or Apache-2.0, at your option.
