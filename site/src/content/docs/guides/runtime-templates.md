---
title: Runtime templates
description: Echoes, conditionals, loops, includes and helpers in runtime (interpreted) templates.
---

Runtime templates are the default: an engine reads `.blade.rs` files and renders them, with optional hot reload in development. They use RustBlade's **expression language** inside `{{ }}` and directive arguments.

```rust
use rustblade::{RustBlade, context};

let engine = RustBlade::new("resources/views");
let html = engine.render("users.index", &context! { users })?;
# Ok::<(), rustblade::Error>(())
```

## Echoes

```blade
{{ user.name }}            {{-- HTML-escaped --}}
{!! trusted_html !!}        {{-- raw; only trusted HTML, never a plain string from data --}}
{{-- a comment --}}
@{{ not_blade }}            {{-- prints literally: {{ not_blade }} --}}
```

Every `{{ }}` is escaped. `{!! !!}` prints only values the host marked as trusted HTML; a plain string there is a render error.

## Conditionals

```blade
@if(count > 3)
    many
@elseif(count == 0)
    none
@else
    {{ count }}
@endif

@unless(user.active) inactive @endunless
@isset(nickname) {{ nickname }} @endisset

@switch(role)
    @case("admin") <p>Administrator</p> @break
    @case("editor")
    @case("author") <p>Writer</p> @break
    @default <p>Reader</p>
@endswitch
```

Conditions are RustBlade expressions: `==` compares strictly (no PHP type juggling), arithmetic is Rust's (`7 / 2` is `3`), and there's no `.` concatenation (use `format(..)`).

## Loops

```blade
@foreach(users as user)
    {{ loop.iteration }}/{{ loop.count }}: {{ user.name }}
@endforeach

@foreach(scores as name => score) {{ name }}={{ score }} @endforeach

@forelse(items as item) {{ item }} @empty nothing @endforelse
```

`loop` carries Blade's metadata (`index`, `iteration`, `first`, `last`, `count`, `depth`, `parent`). `@break`, `@continue` and `@break(cond)` work. Loops have an iteration budget, so a runaway loop fails loudly.

## Includes

```blade
@include('partials.nav')
@include('partials.card', { title: 'Hello' })
@includeIf('maybe')      @includeWhen(cond, 'view')
```

An included view sees the caller's variables plus any data passed to it.

## Attributes & data

```blade
<div @class({ 'card': true, 'active': user.active })></div>
<input type="checkbox" @checked(user.subscribed)>
<button @disabled(!user.enabled)>Save</button>
<script>const u = @json(user);</script>
<div x-data="{ s: @js(settings) }"></div>
```

`@json` is safe in `<script>` and single-quoted attributes; `@js` is safe in `<script>` and **double-quoted** attributes.

## Your own helpers

The engine ships `format` and `json`, plus `route(..)`. Register more on the builder; everything else is a Rust std method on the value, or computed in Rust and passed in.

```rust
use rustblade::{RustBlade, Value, context};

let engine = RustBlade::builder()
    .helper("shout", |args: &[Value]| {
        let text = args.first().and_then(Value::as_str).unwrap_or("");
        Ok(Value::from(format!("{}!", text.to_uppercase())))
    })
    .build();
# let _ = engine;
```

## Full reference

See the [Syntax reference](/reference/syntax/) for every directive, and [Components & layouts](/guides/components-and-layouts/) for components, slots, `@extends` and stacks.
