---
title: Conditionals
description: @if, @unless, @isset, @empty, @switch, and the environment and auth conditionals.
group: Templates
---

## @if / @elseif / @else

```blade
@if(count > 3)
    <p>Many ({{ count }})</p>
@elseif(count == 0)
    <p>None</p>
@else
    <p>{{ count }}</p>
@endif
```

The condition is an expression: in **runtime** templates it's RustBlade's expression language; in **compiled** templates it's a Rust `bool` expression. Note the Rust semantics: `==` compares strictly (`'1' == 1` is `false`), and there is no PHP type juggling. See [Expression language](/docs/expressions).

## @unless

```blade
@unless(user.verified)
    <a href="/verify">Verify your email</a>
@endunless
```

`@unless(x)` is `@if(!x)`.

## @isset and @empty

```blade
@isset(nickname)
    Hi, {{ nickname }}
@endisset

@isset(first, last)   {{-- all must be set --}}
    {{ first }} {{ last }}
@endisset

@empty(items)
    <p>Nothing here yet.</p>
@endempty
```

`@isset(a, b)` is true when every name is set (an `Option` that is `Some`, in compiled mode). `@empty(x)` is true when `x` is empty (an empty string or collection).

## @switch (with fall-through)

```blade
@switch(role)
    @case("admin")
        <p>Administrator</p>
        @break
    @case("editor")
    @case("author")
        <p>Writer</p>
        @break
    @default
        <p>Reader</p>
@endswitch
```

A case without `@break` **falls through** into the next case's body, as in PHP (and as Laravel's compiled Blade does). In **compiled** templates, cases are **Rust patterns** — `"admin"`, `Role::Admin`, `1..=9` — and the compiler checks them.

## Pattern matching (compiled)

In compiled templates, `@if` also takes `if let`:

```blade
@if(let Some(address) = user.address)
    {{ address.city }}
@endif
```

## Environment

```blade
@production <script src="/analytics.js"></script> @endproduction
@env('staging') <p>Staging banner</p> @endenv
```

Set the environment with `Builder::environment(..)` (or the framework's `app.env`).

## Authorization

```blade
@auth <a href="/logout">Log out</a> @endauth
@guest <a href="/login">Log in</a> @endguest

@can('update', post) <a href="/edit">Edit</a> @endcan
@cannot('delete', post) <span>Can't delete</span> @endcannot
```

`@can`/`@auth` read their answers from the render's gate — data can't forge them. `@canany`, `@elsecan` and the `@else…` forms work too. The [framework adapters](/docs/frameworks) wire the gate to the application's policies.
