---
title: Includes & fragments
description: @include and its variants, @each, and @fragment for partial updates.
group: Templates
---

## @include

```blade
@include('partials.nav')
@include('partials.card', { title: 'Hello', wide: true })
```

An included view renders in place and sees the caller's variables, plus any data passed as a map. The view name uses dots: `partials.card` is `resources/views/partials/card.blade.rs`.

## Conditional includes

```blade
@includeIf('partials.maybe')              {{-- nothing if it doesn't exist --}}
@includeWhen(user.admin, 'partials.admin')
@includeUnless(user.guest, 'partials.account')
@includeFirst(['custom.header', 'header'])
```

> A view that `@extends` a layout can't be `@included` — RustBlade refuses it with a clear error. (Laravel allows it but behaves inconsistently with sections.)

## @each

Render a view once per item, with a fallback when empty:

```blade
@each('partials.row', rows, 'row')
@each('partials.row', rows, 'row', 'partials.no-rows')
```

The row view sees only `key`, the item under the given name (`row`), and shared data — not the caller's other variables, as in Blade. The fourth argument is the empty view, or `'raw|<p>None</p>'` to print literal text when empty.

## @fragment

Mark a region so it can be rendered on its own — useful for htmx-style partial updates:

```blade
@fragment('results')
    <ul>@foreach(users as user)<li>{{ user.name }}</li>@endforeach</ul>
@endfragment
```

Rendering the whole view includes the fragment inline. To return just the fragment:

```rust
// runtime
engine.render_with(RenderRequest::view("users.index").data(data).fragment("results"))?;
// framework
view("users.index", data! { users }).fragment("results")
// compiled
rustblade::view!("users.index", fragment = "results", users = &users);
```
