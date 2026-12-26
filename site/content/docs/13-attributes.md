---
title: Attributes & bags
description: @class, @style, boolean attributes, and the component attribute bag.
group: Templates
---

## @class and @style

Build a `class` or `style` attribute from conditions:

```blade
<div @class({ 'card': true, 'active': user.active, 'disabled': !user.enabled })></div>
<p @style({ 'color: red': has_error, 'font-weight: bold': true })></p>
```

Only the truthy entries are included. In **compiled** templates, pass a list of tuples: `@class([("card", true), ("active", is_active)])`.

> `@class` and `@style` **escape** the names and styles they print — a deliberate difference from Blade, so untrusted text can't break out of the attribute.

## Boolean attributes

```blade
<input type="checkbox" @checked(user.subscribed)>
<option @selected(value == current)>…</option>
<button @disabled(!form.valid)>Save</button>
<input @readonly(locked) @required(mandatory)>
```

Each prints the attribute name when its condition is true, and nothing when false.

## The component attribute bag

Attributes on a `<x-…>` tag that aren't `@props` collect into `attributes`:

```blade
{{-- <x-alert class="mb-4" data-id="7" /> --}}
@props({ type: 'info' })
<div {{ attributes }}>…</div>          {{-- class="mb-4" data-id="7" --}}
```

`{{ attributes }}` prints them as `name="value"`, each value escaped.

### merge, class, prepends

```blade
<div {{ attributes.merge({ role: 'alert', class: 'alert' }) }}>
```

- `merge({...})` sets **defaults**; the caller's attributes win.
- `class` and `style` **merge** with the caller's (defaults first, duplicates dropped).
- A default written `attributes.merge({ 'data-controller': attributes.prepends('profile') })` is **appended** to by the caller's value (`profile extra`), as `class` is — in both runtime and compiled templates.
- `attributes.class({...})` is `@class` applied to the bag; chain it: `attributes.class({...}).merge({...})`.

### only / except / get / has

```blade
{{ attributes.only(['class', 'id']) }}
{{ attributes.except(['data-internal']) }}
@if(attributes.has('href')) … @endif
{{ attributes.get('title') }}
```

> Attribute **names** from a data map are checked for *syntax*, not safety: a key such as `onmouseover` is printed, as in Blade. Build such maps from an allow-list in Rust.
