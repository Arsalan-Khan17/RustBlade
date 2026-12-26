---
title: Components
description: <x-component> tags, @props, bound attributes, and Rust-backed components.
group: Templates
---

## Using a component

```blade
<x-alert type="success" class="mb-4" data-id="7">
    Profile saved for {{ name }}.
</x-alert>
```

A `<x-alert>` tag renders `resources/views/components/alert.blade.rs`. The `<x:alert>` spelling works too. Dotted names nest: `<x-forms.input>` is `components/forms/input.blade.rs`.

## @props

```blade
{{-- components/alert.blade.rs --}}
@props({ type: 'info' })
<div {{ attributes.class({ 'alert': true, 'alert-success': type == 'success' }) }}>
    {{ slot }}
</div>
```

- Each `@props` name becomes a variable, with the default used when the attribute is absent.
- Attributes **not** in `@props` go into the `attributes` bag (see [Attributes & bags](/docs/attributes)).
- `{{ slot }}` is the content between the tags.

## Passing data

- `type="success"` — a literal string (interpolation allowed: `class="m-{{ size }}"`).
- `:message="expr"` — a **bound** attribute: passes any value, not just a string.
- `data-id="7"` — anything not in `@props` lands in `attributes`.

```blade
<x-avatar :user="user" size="lg" />
```

## Scope

A component's view sees **only** its own props, attributes, slots, and engine-wide shared data — never the caller's other variables (as with Laravel's anonymous components). Slot content, however, renders in the **caller's** scope, so `{{ name }}` inside `<x-alert>…</x-alert>` resolves against the page.

## @aware

A nested component can read an ancestor component's attributes:

```blade
{{-- components/menu.blade.rs --}}
@aware({ color: 'gray' })
```

## Rust-backed components

A component can be implemented in Rust — compute data, then render a small view — and registered on the builder:

```rust
let engine = RustBlade::builder()
    .component("avatar", Avatar)   // Avatar: impl Component
    .build();
```

See the repository README for a full `Component` example.
