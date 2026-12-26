---
title: Slots
description: The default slot, named slots, and slot attributes.
group: Templates
---

## The default slot

`{{ slot }}` is the content between a component's tags:

```blade
<x-card>
    <p>Body goes here.</p>
</x-card>

{{-- components/card.blade.rs --}}
<section class="card">{{ slot }}</section>
```

`slot` is trusted HTML (already rendered), trimmed as in Blade. Test it with `slot.isEmpty()`.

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
    @isset(footer)
        <footer>{{ footer }}</footer>
    @endisset
</section>
```

- `<x-slot:title>` gives the component a `title` variable.
- A named slot the component tests with `@isset(footer)` is optional.
- `<x-slot>` tags may sit inside `@if` and loops in the component's content.

## Slot attributes

A slot tag's own attributes are available as `title.attributes`:

```blade
<x-slot:title class="font-bold" id="t">Heading</x-slot>
{{-- in the component --}}
<h2 {{ title.attributes }}>{{ title.html() }}</h2>
```

`title` dereferences to the slot's HTML, so `{{ title }}` prints its content and `title.attributes` prints its attribute bag.
