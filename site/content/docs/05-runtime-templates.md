---
title: Runtime templates
description: Echoes, conditionals, loops, includes and helpers in runtime (interpreted) templates.
group: Guides
---

Runtime templates are the default: an engine reads `.blade.rs` files and renders them, with optional hot reload. They use RustBlade's **expression language** inside `{{ }}`.

```rust
use rustblade::{RustBlade, context};
let engine = RustBlade::new("resources/views");
let html = engine.render("users.index", &context! { users })?;
```

## Echoes

```blade
{{ user.name }}            {{-- HTML-escaped --}}
{!! trusted_html !!}        {{-- raw; only trusted HTML --}}
{{-- a comment --}}
@{{ not_blade }}            {{-- prints literally: {{ not_blade }} --}}
```

## Conditionals

```blade
@if(count > 3) many @elseif(count == 0) none @else {{ count }} @endif
@unless(user.active) inactive @endunless
@isset(nickname) {{ nickname }} @endisset

@switch(role)
    @case("admin") <p>Administrator</p> @break
    @case("editor")
    @case("author") <p>Writer</p> @break
    @default <p>Reader</p>
@endswitch
```

Conditions are RustBlade expressions: `==` compares strictly, arithmetic is Rust's, and there's no `.` concatenation (use `format(..)`).

## Loops

```blade
@foreach(users as user)
    {{ loop.iteration }}/{{ loop.count }}: {{ user.name }}
@endforeach

@foreach(scores as name => score) {{ name }}={{ score }} @endforeach
@forelse(items as item) {{ item }} @empty nothing @endforelse
```

`loop` carries Blade's metadata (`index`, `iteration`, `first`, `last`, `count`, `depth`, `parent`). Loops have an iteration budget, so a runaway loop fails loudly.

## Includes

```blade
@include('partials.nav')
@include('partials.card', { title: 'Hello' })
@includeIf('maybe')   @includeWhen(cond, 'view')
```

## Attributes & data

```blade
<div @class({ 'card': true, 'active': user.active })></div>
<input type="checkbox" @checked(user.subscribed)>
<script>const u = @json(user);</script>
<div x-data="{ s: @js(settings) }"></div>
```

`@json` is safe in `<script>` and single-quoted attributes; `@js` is safe in `<script>` and double-quoted attributes.

## Your own helpers

The engine ships `format`, `json` and `route(..)`. Register more on the builder; everything else is a Rust std method on the value, or computed in Rust.

```rust
let engine = rustblade::RustBlade::builder()
    .helper("shout", |args: &[rustblade::Value]| {
        let text = args.first().and_then(rustblade::Value::as_str).unwrap_or("");
        Ok(rustblade::Value::from(format!("{}!", text.to_uppercase())))
    })
    .build();
```

See the [Syntax reference](/docs/syntax) and [Components & layouts](/docs/components-and-layouts).
