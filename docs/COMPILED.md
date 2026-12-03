# Compiled templates

**Decision R-8 (2026-12-04).** Compiled templates are an opt-in second mode. A `.blade.rs` template is turned into Rust code when your crate builds, so **`{{ }}` and directive arguments hold any Rust expression**: method calls on your own types, closures, `format!`, iterator chains. The runtime engine (`RustBlade::new`) stays the default.

| | Runtime templates | Compiled templates |
|---|---|---|
| How | read and interpreted at render time | turned into Rust at build time |
| Expressions | RustBlade's expression language, Rust std methods (D-10) | **any Rust expression** |
| Your types' methods | no (D-6) | **yes** |
| Errors | located render errors | **compile errors**, located in the template |
| Changing a template | hot reload in development | rebuild |
| Data | anything `Serialize` | the fields of a struct |
| Laravel Rust, Axum, Actix adapters | yes | render to a `String`, return it as HTML |

Use compiled templates where rebuild-on-change is acceptable and type checking or full Rust matters. Keep runtime templates for hot reload, views loaded by a framework, or templates edited without a Rust toolchain.

## Setup

```toml
[dependencies]
rustblade = { version = "0.2", features = ["derive"] }
```

```rust
use rustblade::Template;

#[derive(Template)]
#[template(path = "users/index.blade.rs")] // under CARGO_MANIFEST_DIR/resources/views
struct UsersIndex<'a> {
    title: &'a str,
    users: &'a [User],
}

let html: String = UsersIndex { title: "Team", users: &users }.render()?;
```

- **`path`** is a file under `resources/views`, or under `root = "…"` (relative to the crate) if given.
- **`source = "…"`** gives the template inline.
- **Fields.** The struct's fields are the template's variables: `title` in the template is `self.title`.
- **Rebuilds.** Every template file used, including includes and layouts, is registered with cargo, so changing one rebuilds the crate.

## What each construct compiles to

| Template | Rust |
|---|---|
| `{{ expr }}` | `expr` printed with `Display`, HTML-escaped. `rustblade::Html` (and `&Html`) is trusted and printed as is, as in runtime templates. |
| `{!! expr !!}` | only compiles if `expr` is `Html` or a reference to it (D-1). A `&str` or `String` is a compile error: "`str` isn't trusted HTML". |
| `{{-- … --}}`, `@verbatim`, `@@`, `@{{ }}` | as in runtime templates |
| `@if(cond)` / `@elseif` / `@else` | `if cond { … }`: `cond` is any Rust `bool` expression, or `let PATTERN = value` |
| `@unless(cond)` | `if !(cond)` |
| `@isset(opt)` | `if opt.is_some()` |
| `@foreach(items as item)` | `for item in &items`. See "Loops" below. |
| `@foreach(map as key => value)` | `for (key, value) in &map` |
| `@forelse … @empty … @endforelse` | a loop with an empty branch |
| `@break`, `@continue`, `@break(cond)` | `break`, `continue`, `if cond { break }` |
| `loop.index` … `loop.parent` | a [`Loop`](https://docs.rs/rustblade/latest/rustblade/compiled/struct.Loop.html) with Blade's fields; `loop.parent` is an `Option` |
| `@include('view', { name: expr })` | the view's code inlined, with `let name = expr;`; it sees the caller's variables, as in Blade |
| `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing` | resolved at build time; sections render first, in the child's scope, as in Blade |
| `@checked(cond)` … `@required(cond)` | the attribute name when `cond` is true |
| `@method(verb)` | the hidden `_method` input, with `verb` escaped |

**Template syntax is the same as at runtime.** The template is read by RustBlade's own lexer, so a directive glued to a word (`yes@endif`) is text, as in Blade, and lines holding only directives leave no blank line (D-8). The equivalence test in `crates/rustblade/tests/compiled.rs` renders the same layout chain with both engines, with several users, one and none: the HTML is byte-identical.

## How Rust is written in templates

- **Bare field names** become `self.field`. A name bound by `@foreach`, `if let` or include data shadows a field of the same name.
- **Loops:**
  - a place (`users`, `user.posts`, `rows[0]`) is borrowed, as `for x in &items` is;
  - a computed value (`0..10`, `items.iter().rev()`) is consumed.
- **`if let` borrows a place:** `@if(let Some(nick) = nickname)` binds `nick: &String`.
- **`loop` is a Rust keyword.** The macro writes `loop.x` as `r#loop.x`.
- **Strings in expressions are Rust strings:** `"text"`. `'x'` is a `char`. View and section names keep Blade's quotes: `@include('partials.nav')`.
- **Conditions are `bool`.** There is no truthiness: write `@if(!items.is_empty())`, not `@if(items)`.

## Not supported yet

These are compile errors that say so. Each is planned:
- components (`<x-…>`, `@props`, slots);
- stacks (`@push`, `@stack`, `@once`);
- `@class`, `@style`, `@json` and `@js`;
- `@switch`;
- fragments;
- `@empty(x)`;
- `@extends` with data;
- sections in included views;
- recursive includes.

Other limits:

- **`'` starts a string for the template lexer**, so a lifetime (`'a`) can't appear inside `{{ }}`.
- **Closure parameters** with the same name as a field are rewritten to `self.field`. Name them differently.
- **Type errors** in a template expression are reported by rustc at the `#[derive(Template)]` line, with the expression shown. Template syntax errors name the template file, line and column.
- **Framework adapters** render runtime templates. To return a compiled one, render it to a `String` and send it as HTML: `axum::response::Html(page.render()?)`.

## Safety

The runtime guarantees carry over:
- `{{ }}` escapes, and `{!! !!}` accepts only `Html`, now checked by the compiler.
- View names are checked and stay under the template root.

The runtime's nesting, loop and output limits don't apply, because a compiled template is ordinary Rust code written by the application's own developers. The trust model in `docs/SECURITY.md` ("template authors are trusted") is unchanged.

**D-6 now applies to runtime templates only.** Compiled templates call your methods because that is the point of the mode. The template author is the application's developer, and the compiler checks every call.
