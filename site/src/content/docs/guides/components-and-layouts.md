---
title: Components & layouts
description: Components, props, slots, attribute bags, @extends/@section/@yield and stacks.
---

## Components

```blade
{{-- a page --}}
<x-alert type="success" class="mb-4" data-id="7">
    Profile saved for {{ name }}.
</x-alert>

{{-- resources/views/components/alert.blade.rs --}}
@props({ type: 'info' })
<div {{ attributes.class({ 'alert': true, 'alert-success': type == 'success' }).merge({ role: 'alert' }) }}>
    {{ slot }}
</div>
```

- Attributes that aren't `@props` go into `attributes`, with Blade's merge rules: `class`/`style` merge with defaults, `merge({...})` sets defaults, and a default written `attributes.merge({ 'data-controller': attributes.prepends('x') })` is appended to (runtime and compiled).
- `:name="expr"` passes any value instead of a string.
- Slot content renders in the caller's scope, so `{{ name }}` works inside `<x-alert>`.
- A component's view sees **only** its own attributes, props and slots.

## Named slots

```blade
<x-card>
    <x-slot:title class="text-lg">Settings</x-slot>
    <p>Card body</p>
    <x-slot:footer>Updated today</x-slot>
</x-card>

{{-- components/card.blade.rs --}}
<section class="card">
    <h2 {{ title.attributes }}>{{ title }}</h2>
    {{ slot }}
    @isset(footer) <footer>{{ footer }}</footer> @endisset
</section>
```

`@aware` lets a nested component read an ancestor's attributes, as in Blade.

## Layouts

```blade
{{-- layouts/app.blade.rs --}}
<html><body>
    @yield('content')
    @stack('scripts')
</body></html>

{{-- a page --}}
@extends('layouts.app')
@section('content')
    <h1>{{ title }}</h1>
@endsection
@push('scripts')
    <script src="/app.js"></script>
@endpush
```

- `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing` work as in Blade. A child's output outside its sections prints before the layout, and every view's output starts without leading whitespace — byte-for-byte Blade.
- Layouts can extend layouts.
- `@push` / `@prepend` / `@pushOnce` / `@prependOnce` / `@pushIf` feed `@stack`; `@once` renders a block once per render. `@stack` prints what was pushed before it (as in Blade, since 0.7).

## Rust-backed components

A component can be implemented in Rust (computing data, then rendering a small view), registered on the builder with `.component("avatar", Avatar)`. See the repository README for the full example.
