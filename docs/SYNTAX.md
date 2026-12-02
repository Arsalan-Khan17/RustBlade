# RustBlade Syntax Specification

**Version:** 0.1-draft (Milestone 0 proposal)
**Status:** Approved by the project owner on 2026-12-02. Decisions **[D-n]** are recorded in §9.
**Canonical extension:** `.blade.rs`

The milestone named against each feature is the milestone that implements it. Nothing in this document is implemented yet. A feature counts as supported only once it has tests (COMPATIBILITY.md tracks this).

---

## 1. Lexical structure of a template

A template is UTF-8 text made of these constructs:

| Construct | Form | Notes |
|---|---|---|
| Text | anything else | Copied to the output unchanged. |
| Escaped echo | `{{ expr }}` | HTML-escaped unless the value is trusted HTML (§4). |
| Raw echo | `{!! expr !!}` | Trusted output only (§2.2). |
| Comment | `{{-- anything --}}` | Removed from the output. Does not nest. |
| Directive | `@name` or `@name(args)` | §5. Whitespace is allowed between the name and `(`. |
| Escaped `@` | `@@name` | Outputs `@name` literally. |
| Escaped echo | `@{{ … }}` | Outputs `{{ … }}` literally (for JavaScript frameworks). |
| Verbatim | `@verbatim … @endverbatim` | Contents are output unparsed. |
| Component tag | `<x-name …>`, `</x-name>`, `<x-name … />` | §7. |
| Slot tag | `<x-slot:name …>` or `<x-slot name="…">`, closed by `</x-slot>` or `</x-slot:name>` | §7.3. |

**Directive recognition.** `@` starts a directive only when all three hold:

1. the character before it is not alphanumeric, `_` or `.`, so `user@example.com` stays text. As in Blade, whose compiler matches `\B@`, this also means a directive glued to a word is text: `yes@endif` doesn't close anything, while `yes @endif`, `)@endif` and `}}@endif` do;
2. it is followed by an identifier `[A-Za-z_][A-Za-z0-9_]*`;
3. that identifier is a known directive (built in or registered).

An unknown `@word` is **text**. This keeps CSS `@media`, `@font-face`, Alpine `@click` and decorators intact. (`rustblade check` reports unknown `@word`s that look like Blade directives, §8.)

**Delimiters inside strings.** The lexer is string-aware inside echoes, directive arguments and bound attributes. `{{ '}}' }}` and `@if(name == ')')` lex correctly.

---

## 2. Output

### 2.1 Escaped output

```blade
<h1>{{ user.name }}</h1>
<p>{{ users[0].email }}</p>
```

Escaped output is the default. Strings are escaped as `&` → `&amp;`, `<` → `&lt;`, `>` → `&gt;`, `"` → `&quot;`, `'` → `&#39;`. This is safe in element content and in **quoted** attribute values. It is not safe in unquoted attributes, `<script>`, `<style>` or URL contexts (see SECURITY.md §3).

How each value type prints:

| Value | Output |
|---|---|
| null | nothing (empty string) |
| bool | `true` / `false` **[D-4]** |
| integer | decimal, e.g. `42`, `-7` |
| float | Rust `Display` (shortest round-trip), e.g. `1.5`, `1`, `0.1`. NaN and infinities print `NaN`, `inf`, `-inf`. |
| string | escaped text |
| trusted HTML | as is |
| list / map | **error**: "cannot print a list; use `@json(...)`" |

### 2.2 Raw output

```blade
{!! body !!}
```

**[D-1] Proposed (strict):** `{!! expr !!}` renders values that are **trusted HTML**. For any other value it is a render error:

> `{!! comment.body !!}` would print an untrusted string without escaping (users/show.blade.rs:12:5). Mark the value as trusted in Rust with `Html::trusted(..)`, or use `{{ }}`.

These values are trusted HTML:

- values the application wraps in `rustblade::Html` (standalone);
- markup passed with Laravel Rust's `View::with_html`;
- slots (`slot`, named slots);
- attribute bags;
- the output of `@json`, `@js` and helpers registered as returning HTML (`csrf_field()`, `vite(..)`).

Escape hatch: `Engine::builder().raw_output(RawOutput::AllowStrings)` restores Blade's behaviour for migrated code. It is per engine, documented as dangerous, and reported by `rustblade check`.

---

## 3. Expression language

RustBlade expressions are deliberately small. They read data; they cannot change it, call methods on application data, or reach anything the application did not pass in or register. There is no `$` prefix.

### 3.1 Grammar

```ebnf
expression  = coalesce ;
coalesce    = or_expr , { "??" , or_expr } ;              (* right-associative *)
or_expr     = and_expr , { "||" , and_expr } ;
and_expr    = equality , { "&&" , equality } ;
equality    = comparison , [ ( "==" | "!=" ) , comparison ] ;          (* non-associative *)
comparison  = unary , [ ( "<" | "<=" | ">" | ">=" ) , unary ] ;        (* non-associative *)
unary       = ( "!" | "-" ) , unary | postfix ;
postfix     = primary , { "." , ident | "?." , ident | "[" , expression , "]" | call_args } ;
call_args   = "(" , [ expression , { "," , expression } , [ "," ] ] , ")" ;
primary     = literal | ident | "(" , expression , ")" | list | map ;
list        = "[" , [ expression , { "," , expression } , [ "," ] ] , "]" ;
map         = "{" , [ entry , { "," , entry } , [ "," ] ] , "}" ;
entry       = ( ident | string ) , ":" , expression ;
literal     = string | integer | float | "true" | "false" | "null" ;
string      = "'" , { char | escape } , "'" | '"' , { char | escape } , '"' ;
escape      = "\\" , ( "\\" | "'" | '"' | "n" | "r" | "t" | "0" | "u{" , hex , { hex } , "}" ) ;
integer     = digit , { digit | "_" } ;                    (* fits i64 *)
float       = digit , { digit | "_" } , "." , digit , { digit | "_" } , [ exponent ] ;
ident       = ( letter | "_" ) , { letter | digit | "_" } ;
```

`a < b < c` and `a == b == c` are syntax errors that ask for parentheses. Calls (`call_args`) are only valid on helper names and built-in methods (§3.8).

**[D-2] No arithmetic or string concatenation in v0.1.** Blade code such as `$a + 1` or `'alert-' . $type` is written as `alert-{{ type }}` in markup, or computed in Rust. Adding `+ - * / %` later is a backwards-compatible extension. Deciding it now keeps the first grammar small.

### 3.2 Precedence (tightest first)

| Level | Operators | Associativity |
|---|---|---|
| 1 | `.`, `?.`, `[ ]`, calls | left |
| 2 | `!`, unary `-` | prefix |
| 3 | `<` `<=` `>` `>=` | none |
| 4 | `==` `!=` | none |
| 5 | `&&` | left |
| 6 | `\|\|` | left |
| 7 | `??` | right |

`??` binds loosest, so `a ?? b || c` means `a ?? (b || c)`.

### 3.3 Evaluation order

Evaluation is strictly left to right. `&&`, `||` and `??` short-circuit. Expressions have no side effects, except helper calls, which hosts must keep side-effect free (documented contract).

### 3.4 Values and types

`null`, `bool`, `int` (i64), `float` (f64), `string`, `list`, `map` (insertion-ordered), and `html` (trusted markup). The engine also provides opaque built-in values: `loop`, attribute bags and slots.

Rust data enters through `serde::Serialize` (§6). `u64` values above `i64::MAX` become floats, and the conversion is documented.

### 3.5 Property access and indexing

- `a.b` reads key `b` of map `a`.
- `a[expr]` reads a map by string key or a list by integer index. A negative index counts from the end (`items[-1]`).
- `a?.b` is optional access: if `a` is null, or `b` is missing, the result is null.
- Property access on a list is an error. The exception is the read-only pseudo-property `length` on lists, maps and strings.

### 3.6 Missing values and null **[D-3]**

**Proposed: strict by default, with explicit leniency**, consistent with Laravel Rust's own behaviour ("references a variable that wasn't passed → 500").

| Situation | `.` / `[ ]` | `?.` | Left of `??` | `@isset(expr)` |
|---|---|---|---|---|
| Undefined variable | error | error | → right side | false |
| Missing map key | error | null | → right side | false |
| Access on null | error | null | → right side | false |
| List index out of range | error | null* | → right side | false |
| Value is null | null | null | → right side | false |
| Type error (e.g. `.name` on an int) | error | error | **error** | error |

\* `a?.[i]` is not in the grammar. Optional indexing is written `a[i] ?? x`.

`??` behaves like PHP's: any *missing* condition on its left-hand side, at any depth, yields the right-hand side. Type errors are never hidden.

Example: `{{ user.nickname ?? 'Guest' }}`.

Errors name the template, line and column, and the full path that failed, e.g. ``map `user` has no key `nickname` ``.

### 3.7 Comparison and truthiness

- `==` / `!=` compare values of the same type structurally. `int` and `float` compare numerically (`1 == 1.0`). Trusted HTML compares equal to a string with the same text. Values of different types are **unequal**. There is no coercion: `'1' == 1` is false.
- `<` `<=` `>` `>=` are defined for number–number and string–string (lexicographic by Unicode scalar value). Anything else is a **render error**, never a silent `false`.
- `!`, `&&` and `||` take truthiness and return `bool`.
- **Truthiness [D-5]:** falsy values are `false`, `null`, `0`, `0.0`, `NaN`, `""`, `[]`, `{}`, empty trusted HTML and empty slots. Everything else is truthy, **including `"0"`**, which deliberately differs from PHP.

### 3.8 Helper functions and built-in methods

- `name(args)` calls a **registered helper**. Helpers live in their own namespace: a data variable named `url` never shadows the `url(..)` helper, and data values can never be called. Calling an unregistered name is an error that lists the registered helpers.
- Helpers are registered from Rust (`engine.helper("upper", |s: &str| s.to_uppercase())`). They receive values, not engine internals.
- **Methods follow Blade [D-6].** The attribute bag and slots expose Blade's own methods, with Blade's names (camelCase), taken from `Illuminate\View\ComponentAttributeBag`, `ComponentSlot` and the `InteractsWithData` trait:
  - attribute bag: `merge(map)`, `class(list|map)`, `style(list|map)`, `only(name|list)`, `except(name|list)`, `get(name, default?)`, `has(name|list)`, `hasAny(name|list)`, `missing(name)`, `whereStartsWith(prefix|list)`, `whereDoesntStartWith(prefix|list)`, `thatStartWith(prefix|list)` (alias), `first(default?)`, `onlyProps(list)`, `exceptProps(list)`, `prepends(value)` (inside `merge` defaults), `isEmpty()`, `isNotEmpty()`, `all()`, `toHtml()`; and calling the bag directly, `attributes({ ... })`, is `merge`;
  - slot: `isEmpty()`, `isNotEmpty()`, `hasActualContent()`, `toHtml()`, and the property `attributes`.

  Not available, because they need PHP closures or mutate state: `filter(callback)`, `hasActualContent(callable)`, `setAttributes`, `withAttributes`, array-style writes. Blade allows arbitrary PHP method calls on application objects. RustBlade cannot, because the spec forbids executing application methods. `.method()` on application data is therefore a render error that names the value, and there is no reflection.
- Core helpers that ship with the engine (M2): `json(v)` (returns string), `length(v)`, `lower(s)`, `upper(s)`. Framework helpers (`url`, `route`, `old`, `csrf_token`, `vite`, …) are registered by the adapter (§5.10).

---

## 4. Contexts and data

- **Standalone:** `engine.render("users.index", &data)` where `data: impl Serialize` serialises to a map, or `context! { user, title => "Users" }`.
- **Laravel Rust:** the adapter builds the context from `Template::data_layers()`: shared < request < view < markup (markup becomes trusted HTML).
- **Scopes:** a stack. `@foreach` introduces `loop` and its loop variables, and these do **not** leak after `@endforeach`. Includes see the caller's scope plus their extra data (§5.6). Components see only their own data plus globals (§7.6).
- **Reserved names:** `loop` (inside loops), `slot` and `attributes` (inside components). Method names on built-in values are Blade's camelCase names (§3.8). Data with these names is shadowed in those scopes.

---

## 5. Directives

### 5.1 Conditionals (M2)

```blade
@if(user.active && user.role == 'admin')
    …
@elseif(user.admin)
    …
@else
    …
@endif

@unless(user.verified) … @endunless
@isset(user.nickname) … @endisset      {{-- defined and not null --}}
@empty(user.posts) … @endempty         {{-- missing or falsy --}}
```

`@empty` **with** arguments is a conditional. `@empty` **without** arguments is only valid as the `@forelse` separator.

```blade
@switch(user.role)
    @case('admin')
        Administrator
        @break
    @case('editor')
    @case('author')
        Writer
        @break
    @default
        Reader
@endswitch
```

**[D-7] Proposed: no fall-through.** Adjacent `@case`s with no body between them share the next body (the common use of fall-through). `@break` inside a `@case` is accepted and optional. A case body that is not followed by `@break` does **not** fall into the next case. `rustblade check` warns on `.blade.php` input whose behaviour would differ.

### 5.2 Loops (M2)

```blade
@foreach(users as user) … @endforeach
@foreach(settings as key => value) … @endforeach

@forelse(users as user)
    <li>{{ user.name }}</li>
@empty
    <li>No users</li>
@endforelse

@break            @break(loop.iteration > 10)
@continue         @continue(user.hidden)
```

- Iterating a list yields its elements. Iterating a map yields values, or `key => value` pairs, in insertion order. Iterating a string, number, bool or null is an **error**.
- There is no `@for` or `@while`: templates cannot create unbounded iteration.
- `@break` inside a `@case` leaves the `@switch`; `@continue` inside a `@switch` continues the enclosing loop. (In PHP, `continue` in a `switch` acts like `break`; RustBlade does what the template says.)
- Every iteration of every loop counts toward the render's iteration budget (default 1,000,000; `Builder::max_loop_iterations`).
- `loop` metadata follows Blade (verified against `ManagesLoops.php`):

| Field | Meaning |
|---|---|
| `loop.index` | **0-based** position |
| `loop.iteration` | **1-based** position |
| `loop.remaining` | items left after this one |
| `loop.count` | total items |
| `loop.first`, `loop.last` | bool |
| `loop.even`, `loop.odd` | by `iteration` (the first item is odd) |
| `loop.depth` | 1 for the outermost loop |
| `loop.parent` | the enclosing loop's `loop`, or null |

### 5.3 Conditional attributes (M2)

```blade
<div @class({ 'p-4': true, 'active': user.active, 'disabled': !user.enabled })></div>
<div @style({ 'color: red': has_error, 'font-weight: bold': true })></div>
<input type="checkbox" @checked(user.subscribed)>
<option @selected(role == 'admin')>   @disabled(x)   @readonly(x)   @required(x)
```

`@class` emits `class="…"` with the truthy keys in source order. If none are truthy it emits `class=""` (Blade's behaviour). `@style` joins its truthy keys with `; ` and ends with `;`. Keys are escaped. `@checked(x)` and the others emit the bare attribute name when `x` is truthy, and nothing otherwise.

### 5.4 Comments, escapes, verbatim (M2)

```blade
{{-- not rendered --}}
@@if           → @if
@{{ name }}    → {{ name }}
@verbatim {{ this.is.not.parsed }} @endverbatim
```

### 5.5 JSON (M2)

`@json(value)` outputs JSON with `<`, `>`, `&` and `'`, and `"` inside strings, written as `\u003C`-style escapes (Blade's `JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT`). It is safe inside `<script>` and inside **single-quoted** attributes. It is **not** safe inside a double-quoted attribute, because the JSON's own quotes would end the attribute; use `@js` there. `@js(value)` emits Laravel Rust's `` JSON.parse(`…`) `` form (the same escaping as `laravel::view::js`), which is safe in `<script>` and in attributes with either quote style. Both are verified in Chromium, Firefox and WebKit by `tests/browser` (SECURITY.md §10).

### 5.6 Includes (M3)

```blade
@include('partials.header')
@include('partials.user-card', { user: user, compact: true })
@includeIf('partials.optional', { … })
@includeWhen(user.admin, 'partials.admin-bar', { … })
@includeUnless(user.admin, 'partials.guest-bar')
@includeFirst(['custom.header', 'partials.header'], { … })
```

- **Inheritance:** the included view sees the caller's whole current scope, including loop variables (as in Blade).
- **Precedence:** explicit data > caller scope > globals.
- **Isolation:** includes cannot write back into the caller's scope.
- **Data** must be a map. The view name must be a string (`@includeFirst`: a list of strings).
- **Missing template:** an error at the `@include`, naming the files tried, except for `@includeIf` (renders nothing) and `@includeFirst` (tries each name, then errors: "none of the views exist: a, b").
- **No layouts in includes:** an included view can't `@extends` a layout; that is an error. Sections and pushes defined in an included view do count, as in Blade.
- **Recursion:** recursion is allowed (useful for trees) but bounded by the render's nesting budget: blocks, includes and layouts **together**, default 64 (`Builder::max_depth`, SECURITY.md §6). Exceeding it is an error that lists the chain of views.
- **Errors** inside an included view point into that view and carry notes such as `included from users.index:12`.
- **Whitespace:** an included view's output is inserted as is, including its final line break (as in Blade).
- The view name may be any string expression; it is resolved through the same finder rules as top-level views (§10).

### 5.7 Layouts (M3)

Child:

```blade
@extends('layouts.app')

@section('title', 'Dashboard')

@section('sidebar')
    @parent
    <p>Extra link</p>
@endsection

@section('content')
    <h1>Dashboard</h1>
@endsection
```

Layout:

```blade
<title>@yield('title', 'My App')</title>
@section('sidebar')
    <a href="/">Home</a>
@show
@yield('content')

@hasSection('sidebar') … @endif
@sectionMissing('footer') … @endif
```

- `@extends` must appear at the top level of the template, not inside a directive block, at most once. Violations are parse errors (this fixes the hoisting problem seen in rustlavel-view).
- Child sections are rendered in the child's scope, eagerly, in source order. Sections inside `@if` therefore work at render time. The layout receives the same data as the child.
- **The first definition of a section wins**, as in Blade: the most derived template's content is kept, and a later definition (a parent layout's, or a repeat in a loop) only fills its `@parent`.
- Content outside sections in an extending template is discarded, as in Blade. `rustblade check` warns when that content is not whitespace.
- `@section('x', expr)`: the inline form is escaped like `{{ }}`.
- `@parent` inserts the parent layout's content for the same section. `@show` ends a section in a layout and yields it immediately. `@parent` produces output, so on its own line it keeps its line break, like `@yield`.
- `@parent` and `@stack` are structured markers in the output, not placeholder strings as in Blade, so template data can't forge them.
- Multi-level inheritance is supported (`page → layouts.admin → layouts.app`). Extends cycles are errors. Depth counts toward the render depth limit.
- Because sections render eagerly, a `@yield` inside the section it names just prints that section's earlier content (or the default). It can't recurse, so no detection is needed.

### 5.8 Stacks and once (M3)

```blade
@push('scripts') <script src="/a.js"></script> @endpush
@prepend('scripts') <script src="/first.js"></script> @endprepend
@pushOnce('scripts') <script src="/chart.js"></script> @endPushOnce
@once … @endonce

@stack('scripts')
```

`@stack` output is assembled **after** the whole render, so a `@push` from a view rendered after the `@stack` (for example a partial in the body) still appears. This deliberately improves on Blade's ordering.

- Order: prepends, newest first (as in Blade), then pushes in order.
- `@once` and `@pushOnce('stack')` are keyed by their source location, per render; `@pushOnce('stack', key)` and `@prependOnce('stack', key)` by the key.
- `@pushIf(condition, 'stack') … @endPushIf` pushes when the condition is truthy.
- A `@stack` nobody pushed to prints nothing.

### 5.9 Fragments (M5)

```blade
@fragment('results')
    @foreach(users as user) <li>{{ user.name }}</li> @endforeach
@endfragment
```

A normal render outputs the contents in place. Laravel Rust's `view(..).fragment("results")` renders only that block, with the template's full layout context available.

### 5.10 Framework directives and helpers (M5, via the host's registered helpers)

| Directive / helper | Output | Provider |
|---|---|---|
| `@csrf`, `csrf_field()`, `csrf_token()` | hidden `_token` input / token | Laravel adapter (needs session) |
| `@method('PUT')` | hidden `_method` input | core |
| `@error('email') {{ message }} @enderror` | first validation message for the field | Laravel adapter |
| `old('email', default)` | old input | Laravel adapter |
| `@session('status') {{ value }} @endsession` | session value | Laravel adapter |
| `@vite(['resources/js/app.ts'])`, `vite_react_refresh()` | asset tags | Laravel adapter |
| `url(path)`, `route(name, params)`, `vendor_asset(ns, path)`, `csp_nonce()`, `app_name()`, `app_url()` | strings | Laravel adapter |

Using a framework directive whose helper is not registered (for example `@csrf` in standalone mode) is a clear render error.

### 5.11 Not supported (by design)

`@php`/`@endphp` and `<?php` are parse errors with a migration hint. Also unsupported: `@inject`, `@use`, `@for`, `@while`, `@auth`/`@can` (use registered helpers with `@if`), and `@lang`/`@choice` (future, through a registered translator). The full list is in COMPATIBILITY.md.

---

## 6. Whitespace **[D-8]**

- A line that contains only **structural** directives (`@if`, `@elseif`, `@else`, `@endif`, loops, `@section` block form, `@endsection`, `@push` … `@endpush`, `@extends`, `@props`, `@switch`/`@case`, `@break`/`@continue`, etc.) and whitespace is removed **entirely**, including its newline.
- Every other construct, including `@yield`, `@stack`, `@include`, echoes and components, keeps the surrounding whitespace exactly.
- No other trimming. Output is byte-for-byte predictable and covered by snapshot tests.

---

## 7. Components (M4)

### 7.1 Resolution

| Tag | View |
|---|---|
| `<x-alert>` | `components.alert` → `components/alert.blade.rs`, else `components/alert/index.blade.rs` |
| `<x-forms.input>` | `components.forms.input` |
| `<x-billing::invoice>` | `billing::components.invoice` (namespace) |
| `<x-dynamic-component :component="name">` | resolved at render time |
| registered Rust component | checked before the file lookup (§7.7) |

### 7.2 Attributes and props

```blade
<x-alert type="success" :user="user" class="mb-4" disabled ::x-on="raw" />
```

| Form | Meaning |
|---|---|
| `name="text"` | string; `{{ }}` inside is interpolated and escaped |
| `:name="expr"` | expression value |
| `::name="text"` | literal attribute `:name="text"`, passed through for JS frameworks |
| `name` (bare) | `true` |
| `{{ attributes }}` inside the tag | forwards an attribute bag (attribute forwarding) |

**[D-9] Attribute names to prop names follow Blade:** kebab-case attributes are camel-cased when they become component data and when they are matched against `@props` (`user-id="1"` → `userId`), as `ComponentTagCompiler` does (`Str::camel`). `<x-slot:user-info>` likewise becomes the slot variable `userInfo`. Attributes that are not props keep their original names in `attributes` (`data-id` stays `data-id`). Rust data passed with snake_case keys is unaffected: `user.created_at` is still `user.created_at`.

Inside the component:

```blade
@props({ type: 'info', message: null })

<div {{ attributes.class({ 'alert': true, 'alert-success': type == 'success', 'alert-info': type == 'info' }).merge({ role: 'alert' }) }}>
    {{ message ?? slot }}
</div>
```

Because there is no string concatenation **[D-2]**, a class built from a value (Blade's `'alert-'.$type`) is written with `attributes.class({...})` conditions as above, or interpolated in a literal attribute: `class="alert alert-{{ type }}"` together with `{{ attributes.except(['class']) }}`. If D-2 is decided in favour of concatenation, `attributes.merge({ class: 'alert alert-' + type })` becomes valid.

- `@props` declares props. Its forms are `@props({ defaults })`, `@props([required names])` and `@props([required names], { defaults })`, e.g. `@props(['user'], { type: 'info' })`. Declared names are removed from `attributes`. A required prop that is not passed is an error naming the component and the call site.
- `attributes` is the bag of everything else. Its merge rules equal Blade's and Laravel Rust's `Attributes::merge`: `class` and `style` append to the defaults (de-duplicated; style values end with `;`), and other attributes replace their defaults.

### 7.3 Slots

```blade
<x-card>
    <x-slot:title class="text-lg">Dashboard</x-slot:title>
    <p>Card content</p>
</x-card>
```

Inside `card`: `{{ title }}`, `{{ title.attributes }}`, `{{ slot }}`, and `@if(title.isEmpty()) … @endif`. Slots are trusted HTML, so they are not escaped twice. Slot content is rendered in the **caller's** scope. Named slots nest: a slot may contain components that have their own slots.

### 7.4 `@aware`

`@aware({ color: 'gray' })` reads a prop from the nearest parent component that has it, or uses the default.

### 7.5 Nesting

Components nest to any depth within the render depth limit. Component tags inside attribute values are not parsed.

### 7.6 Scope

A component sees **only** its props, `attributes`, slots, `@aware` values and globals (application or request shared data). It does not see the caller's local variables, as with Blade anonymous components.

### 7.7 Rust-backed components

Rust code may register a component that prepares data for a template, or renders directly:

```rust
engine.component("user-card", UserCard);   // impl rustblade::Component
```

The exact trait is settled in M4. It receives typed props and attributes and returns data for its view (the analogue of a Blade class component's public properties). It never exposes reflection or arbitrary method calls.

---

## 8. Diagnostics

Every parse and render error carries the template name, file path (or embedded path), and 1-based line and column (columns count Unicode scalar values). Errors show a source excerpt and, where applicable, the include, component and layout chain. Parse errors are reported in batches where recovery is possible (Tolerant mode, used by `rustblade check`).

---

## 9. Decisions (approved 2026-12-02)

| ID | Decision | Outcome |
|---|---|---|
| D-1 | Can `{!! !!}` print plain strings? | **No**: trusted HTML only, with a per-engine opt-out (`RawOutput::AllowStrings`) |
| D-2 | Arithmetic / concatenation in v0.1 | **Left out**; may be added later as a backwards-compatible extension |
| D-3 | Missing variable / key | **Error**, located; `??`, `?.` and `@isset` provide leniency |
| D-4 | Printing booleans | `true` / `false` |
| D-5 | Is `"0"` falsy? | **Truthy** |
| D-6 | Method calls | **As in Blade**: Blade's attribute-bag and slot methods with Blade's camelCase names; no methods on application data (the spec forbids it) |
| D-7 | `@switch` fall-through | **None**; adjacent empty cases share a body |
| D-8 | Whitespace | Remove lines that hold only structural directives |
| D-9 | Prop naming | **As in Blade**: kebab-case attributes → camelCase props (`user-id` → `userId`) |
