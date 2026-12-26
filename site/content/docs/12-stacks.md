---
title: Stacks & @once
description: Push to named stacks from anywhere in the render, and run a block once.
group: Templates
---

## Stacks

A **stack** collects content pushed from anywhere in a render and prints it at one place — typically scripts or styles a component needs:

```blade
{{-- layouts/app.blade.rs --}}
<head>
    @stack('styles')
</head>
<body>
    @yield('content')
    @stack('scripts')
</body>
```

```blade
{{-- a component or page --}}
@push('scripts')
    <script src="/chart.js"></script>
@endpush

@prepend('scripts')
    <script src="/vendor.js"></script>
@endprepend
```

- `@push` appends to a stack; `@prepend` adds to the front.
- `@stack('name')` prints **what was pushed before it** (as in Blade, since 0.7): a page's pushes reach its layout's stacks.
- Order within a stack: prepends (newest first), then pushes in order.
- Inline form: `@push('scripts', content)` pushes without a closing directive.

## Push once

```blade
@pushOnce('scripts')
    <script src="/needed-once.js"></script>
@endPushOnce

@prependOnce('scripts')
    …
@endPrependOnce
```

`@pushOnce`/`@prependOnce` add their content only once per render, even if the component appears many times. Keyed by source location, or give an explicit key: `@pushOnce('scripts', 'chart')`.

## @once

Run any block once per render:

```blade
@once
    <style>.chart { … }</style>
@endonce
```

## @pushIf

```blade
@pushIf(needs_map, 'scripts')
    <script src="/map.js"></script>
@endPushIf
```
