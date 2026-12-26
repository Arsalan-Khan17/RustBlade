---
title: Layouts & sections
description: @extends, @section, @yield, @parent, and section helpers.
group: Templates
---

## A layout and a page

```blade
{{-- layouts/app.blade.rs --}}
<html>
<body>
    <main>@yield('content')</main>
    @stack('scripts')
</body>
</html>
```

```blade
{{-- a page --}}
@extends('layouts.app')

@section('content')
    <h1>{{ title }}</h1>
    <p>{{ body }}</p>
@endsection
```

`@extends('layouts.app')` must be at the top level of the page. The page's sections fill the layout's `@yield`s.

## Sections

```blade
@section('title', 'Dashboard')         {{-- inline form --}}

@section('sidebar')
    <nav>…</nav>
@endsection

@section('content')
    @parent                            {{-- include the layout's section content --}}
    <p>Page-specific content</p>
@endsection
```

- `@yield('name')` prints a section, with an optional default: `@yield('title', 'RustBlade')`.
- `@parent` pulls in the parent layout's version of the section.
- `@stop` ends a section like `@endsection`; `@append` and `@overwrite` add to or replace a section.

## Section helpers

```blade
@hasSection('sidebar')
    <div class="with-sidebar">@yield('sidebar')</div>
@endif

@sectionMissing('sidebar')
    <div class="full-width">@yield('content')</div>
@endif
```

Both treat a section that is empty or only whitespace as missing, as Blade does.

## Nesting and whitespace

- Layouts can extend layouts.
- A child's output outside its sections prints **before** the layout, as in Blade (which compiles `@extends` to a render of the layout at the end of the child).
- Every view's output starts without leading whitespace, byte-for-byte as Laravel's PHP engine trims it.
