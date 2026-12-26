---
title: Loops
description: @foreach, @for, @while, @forelse, the loop variable, and break/continue.
group: Templates
---

## @foreach

```blade
@foreach(users as user)
    <li>{{ user.name }}</li>
@endforeach
```

Over a map, bind the key and value:

```blade
@foreach(settings as key => value)
    <tr><th>{{ key }}</th><td>{{ value }}</td></tr>
@endforeach
```

In **compiled** templates `@foreach(items as item)` is Rust's `for item in &items`, so you can iterate any Rust iterator:

```blade
@foreach(items.iter().filter(|i| i.active) as item)
    {{ item.label }}
@endforeach
@foreach(0..3 as i) {{ i }} @endforeach
```

## The `loop` variable

Inside a loop, `loop` carries Blade's metadata:

| Field | Meaning |
|---|---|
| `loop.index` | 0-based position |
| `loop.iteration` | 1-based position |
| `loop.first` / `loop.last` | first / last iteration |
| `loop.count` | total items |
| `loop.remaining` | items after this one |
| `loop.depth` | nesting depth (1 at the top) |
| `loop.parent` | the enclosing loop's `loop` (an `Option`) |

```blade
@foreach(rows as row)
    @foreach(row as cell)
        {{ loop.parent.iteration }}.{{ loop.iteration }}: {{ cell }}
        @if(loop.first) (first) @endif
    @endforeach
@endforeach
```

## @forelse

A loop with an empty branch:

```blade
@forelse(orders as order)
    <p>{{ order.id }}</p>
@empty
    <p>No orders yet.</p>
@endforelse
```

## @for and @while

```blade
@for(i in 0..pages)
    <a href="?page={{ i }}">{{ i }}</a>
@endfor

@while(queue.has_next())
    {{ queue.next() }}
@endwhile
```

`@for` uses Rust's range/iterator syntax; `@while` takes a `bool` condition.

## @break and @continue

```blade
@foreach(items as item)
    @continue(item.hidden)
    {{ item.name }}
    @break(loop.iteration >= 10)
@endforeach
```

`@break` and `@continue` take an optional condition: `@break(cond)` is `if cond { break }`.

> **Runtime safety:** runtime loops count against an iteration budget (1,000,000), so a runaway or infinite loop ends with a loud error instead of hanging. Compiled templates run native Rust loops with no such cap.
