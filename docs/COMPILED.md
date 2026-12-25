# Compiled templates

**Decision R-8 (2026-12-04).** Blade allows any PHP inside `{{ }}`, because Blade compiles a template to PHP and PHP runs it. Rust can't run code that wasn't compiled, so RustBlade does the same thing at build time. Compiled templates are turned into Rust code when your crate builds, so **`{{ }}` and directive arguments hold any Rust expression**, checked by the compiler:
- method calls on your own types;
- closures;
- `format!`;
- iterator chains.

They are opt-in; the runtime engine (`RustBlade::new`) stays the default.

| | Runtime templates | Compiled templates |
|---|---|---|
| How | read and interpreted at render time | turned into Rust at build time |
| Expressions | RustBlade's expression language, Rust std methods (D-10) | **any Rust expression** |
| Your types' methods | no (D-6) | **yes** |
| Errors | located render errors | **compile errors**: syntax errors located in the template, type errors at the `view!` or `#[derive]` line ([Compile errors](#compile-errors)) |
| Changing a template | hot reload in development | rebuild |
| Laravel Rust, Axum, Actix adapters | render views by name | render to a `String`; return it as HTML |

Use compiled templates where a rebuild on template changes is acceptable and type checking or full Rust matters. Keep runtime templates for hot reload, views loaded by a framework, or templates edited without a Rust toolchain.

Coming from PHP Laravel, `rustblade migrate --compiled` converts Blade views to compiled templates ([`docs/MIGRATION.md`](MIGRATION.md#migrating-to-compiled-templates---compiled)).

## Setup

```toml
[dependencies]
rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

### `view!`: like Blade's `view()`

```rust
// resources/views/users/index.blade.rs:
//   @foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach
let html: String = rustblade::view!("users.index", users = &users, title);
```

- **The view name** reads `CARGO_MANIFEST_DIR/resources/views/users/index.blade.rs`.
- **Variables:**
  - `name = expr` and `name` (shorthand for `name = name`) are the template's variables;
  - their types are inferred, as `compact('users')` passes them in Blade;
  - an expression is evaluated once;
  - they are the only way in: the template can't name any other local of the calling function (0.7.1). Only the expressions after `=` are the caller's code.
- **Options:**
  - `source = "…"` gives the template inline;
  - `root = "templates"` reads views from another directory of the crate;
  - `fragment = "results"` returns only that `@fragment`.

  These names (`source`, `root`, `fragment`) can't be variable names.
- **Rebuilds.** Every template file used, including layouts, includes and components, is registered with cargo, so changing one rebuilds the crate.

### `#[derive(Template)]`: a typed alternative

```rust
#[derive(rustblade::Template)]
#[template(path = "users/index.blade.rs")]
struct UsersIndex<'a> {
    users: &'a [User],
}
let html = UsersIndex { users: &users }.render()?;
```

The struct's fields are the template's variables (`users` is `self.users`). It suits a view that's rendered from several places, or one passed around as a value. Both forms compile the same way.

## What each construct compiles to

**Template syntax is the same as at runtime.** Templates are read by RustBlade's own lexer, so a directive glued to a word (`yes@endif`) is text, as in Blade, and whitespace is Blade's, as at runtime (D-8). The expressions are Rust.

| Template | Rust |
|---|---|
| `{{ expr }}` | `expr` printed with `Display`, HTML-escaped, except `bool` and floats, which print as PHP prints them, as at runtime: `1` or nothing, `1.0E+25` (0.7). `rustblade::Html` and attribute bags are trusted and printed as is, as at runtime. |
| `{!! expr !!}` | only compiles for trusted HTML (`Html`, attribute bags, a quoted component attribute's `EscapedText`) and a string literal written in the template. A `&str` or `String` value is a compile error: "`str` isn't trusted HTML" (D-1). |
| `{{-- … --}}`, `@verbatim`, `@@`, `@{{ }}` | as at runtime |
| `@if(cond)` / `@elseif` / `@else` | `if cond { … }`. `cond` is any Rust `bool` expression, or `let PATTERN = value`. |
| `@unless(cond)` | `if !(cond)` |
| `@isset(opt)`, `@isset(a, b)` | `if opt.is_some()`, `if a.is_some() && b.is_some()` |
| `@switch(value)` / `@case(pattern)` / `@default` | `match value { pattern => …, _ => … }`. Cases are **Rust patterns** (`"admin"`, `Role::Admin`, `1..=9`). A case without a closing `@break` falls through into the next case's body, as in PHP and at runtime (0.7), so adjacent cases share a body; `@default` comes last. A falling case's arm repeats the next body, so a name bound by the next case's pattern isn't in scope there. |
| `@foreach(items as item)` | `for item in &items`; see "Loops" below |
| `@foreach(map as key => value)` | `for (key, value) in &map` |
| `@for(pattern in iterable)`, `@while(cond)` (0.7) | Rust's `for` (a place is borrowed) and `while` |
| `@code(…)`, `@code … @endcode` (0.7) | Rust statements, as written; a name a `let` binds is a variable for the rest of its block |
| `@forelse … @empty … @endforelse` | a loop with an empty branch |
| `@break`, `@continue`, `@break(cond)` | `break`, `continue`, `if cond { break }` |
| `loop.index` … `loop.parent` | a [`Loop`](https://docs.rs/rustblade/latest/rustblade/compiled/struct.Loop.html) with Blade's fields; `loop.parent` is an `Option` |
| `@include('view', { name: expr })` | the view's code inlined, with `let name = expr;`. It sees the caller's variables, as in Blade. |
| `@extends`, `@section`, `@yield`, `@parent`, `@show`, `@hasSection`, `@sectionMissing` | resolved at build time; sections render first, in the child's scope, as in Blade |
| `@push`, `@prepend`, `@pushOnce`, `@prependOnce`, `@pushIf(cond, 'stack')`, `@stack`, `@once` | as at runtime: `@stack` prints what was pushed before it, as in Blade (0.7), and `@push('name', content)` is the inline form. |
| `@class([("p-4", true), ("active", is_active)])`, `@style([("color: red", has_error)])` | `class="…"`/`style="…"` from the truthy entries; any `IntoIterator` of `(text, bool)` |
| `@json(value)`, `@js(value)` | the runtime's output for any `serde::Serialize` value |
| `@fragment('name') … @endfragment` | `view!(…, fragment = "name")` or `Template::render_fragment` returns only that block |
| `@checked(cond)` … `@required(cond)` | the attribute name when `cond` is true |
| `@method(verb)` | the hidden `_method` input, with `verb` escaped |

The equivalence tests in `crates/rustblade/tests/compiled.rs` render the same pages with both engines and require **byte-identical HTML**:
- the layout chain with includes;
- stacks, `@switch` (four cases), `@json` and fragments;
- components, written once in each syntax.

## Components

```blade
{{-- resources/views/components/alert.blade.rs --}}
@props(['kind' => "info", 'message' => None::<String>])
<div {{ attributes.class([("alert", true), ("alert-error", kind == "error")]).merge([("role", "alert")]) }}>
    {{ message.as_deref().unwrap_or("") }}{{ slot }}
</div>

{{-- a page --}}
<x-alert kind="error" :message="Some(error.clone())" class="mb-4" />
```

- **`@props`** names the props in quotes. A default is a Rust expression, evaluated in the component.
- **Names.** An attribute named in `@props` becomes a variable. Its name is snake_case (`user-id` → `user_id`), and a Rust keyword is written raw (`type` → `r#type`), but templates still write `{{ type }}`.
- **Prop types:**
  - a quoted attribute (`kind="error"`, `title="Hi {{ name }}"`) is a `rustblade::compiled::EscapedText`: the text as written with each echo escaped, as Blade passes it (0.7). It derefs to `str` and compares with strings (`kind == "error"`); `{{ title }}` escapes it again and `{!! title !!}` prints it as it is, as on a Laravel page;
  - `:prop="expr"` has the expression's type;
  - a bare `disabled` is `true`.
- **Other attributes go into `attributes`** (an `Attributes`), which prints with Blade's rules and has `merge`, `prepends`, `class`, `only`, `except`, `get`, `has` and `is_empty`. These are Rust names; their arguments are Rust arrays of tuples: `merge([("class", "btn")])`.
  - **`prepends`** marks a `merge` default as Blade's `$attributes->prepends(value)`, so the caller's value is appended to it (`value given`) instead of replacing it, as `class` is: `merge([("data-controller", attributes.prepends("profile"))])`. Because a Rust array is one type, mix a prepended default with plain ones by chaining: `merge([("id", "x")]).merge([("data-controller", attributes.prepends("profile"))])`.
- **Slots:**
  - `slot` is the content, as trusted `Html`, trimmed as in Blade;
  - `<x-slot:title>` gives a `title` variable;
  - a named slot the component tests with `@isset(footer)` is an `Option<Html>` and may be left out;
  - slot content renders in the caller's scope.
- **A component can't see the caller's variables**, as at runtime. Reading one is a compile error: "a component can't see the caller's variable `secret`: pass it as an attribute". The same goes for `loop` from an enclosing loop.
- **Resolution.** `<x-forms.input>` reads `components/forms/input.blade.rs`, then `components/forms/input/index.blade.rs`.

## How Rust is written in templates

- **Loops:**
  - a place (`users`, `user.posts`, `rows[0]`) is borrowed, as `for x in &items` is;
  - a computed value (`0..10`, `items.iter().rev()`) is consumed.
- **`if let` borrows a place:** `@if(let Some(nick) = nickname)` binds `nick: &String`.
- **`loop` is a Rust keyword.** The macro writes `loop.x` as `r#loop.x`.
- **Strings in expressions are Rust strings:** `"text"`. `'x'` is a `char`. View, section, stack and prop names keep Blade's quotes: `@include('partials.nav')`, `@props(['title'])`.
- **Conditions are `bool`.** There's no truthiness: write `@if(!items.is_empty())`, not `@if(items)`.
- **With `#[derive(Template)]`,** a bare field name is `self.field`. A name bound by `@foreach`, `if let` or include data shadows a field of the same name. Closure parameters don't, so name them differently from fields.

## Not supported

These are compile errors that say so:
- `<x-dynamic-component>`: a compiled component's props and slots are checked when the crate builds, so the component must be known then; a name computed at render time can't be checked. Choose the component with `@if` or `@switch`.
- namespaced components (`<x-pkg::name>`);
- `@extends` with data;
- sections in included views;
- recursive includes and components;
- `@empty(x)`;
- `@append` and `@overwrite` (sections are resolved at build time; `@stop` works);
- custom directives (call a Rust function in `{{ }}` instead).

**Supported since 0.4:**
- `@each('view', items, 'item', 'empty')`: the view is inlined in a scope of its own (`key` and the item only; reading a caller's variable is a compile error). `key` is a list's index or a map's key (`rustblade::compiled::EachItems`).
- `@env(...)` and `@production`: patterns are Rust expressions (`"local"`, `["staging", "dev*"]`). The environment is `rustblade::compiled::set_environment(..)`, else `APP_ENV`, else `production`.
- `@stop`.
- `@aware(['color' => "gray"])`: the component's own attribute, else the nearest enclosing component's passed attribute (cloned), else the default, as Blade's component stack.
- Slot attributes: named slots are `rustblade::compiled::Slot` values, which print as their content and have `attributes` (`{{ title.attributes }}`). `Slot` dereferences to `Html`, so `slot.is_empty()` works as before.

- `route(…)` (one to three arguments, as in Blade): parameters as Laravel Rust takes them, one value, a tuple `(a, b)` or `[("tag", tag)]`, and a model through `rustblade::compiled::model(&post)`. Register the routes once with `rustblade::compiled::set_routes` or, in Laravel Rust, `RouteHandlers::use_in_compiled_templates`. A missing route fails the render; `rustblade::compiled::last_error()` has Laravel's message.
- `@can`, `@cannot`, `@canany`, `@auth`, `@guest` and their `@else…` forms: pass the request's `rustblade::Gate` as `__gate` (`view!("posts.show", __gate = &gate, post)`).
- `@component('view', { data })` / `@componentFirst` with `@slot`: the view is inlined in a scope of its own; `@componentFirst` picks the first view that exists when the crate builds. `@slot` must be directly inside the component.

Equivalence tests render `@each`, `@env`, `@stop`, `@aware`, slot attributes, `route()`, the gate directives and `@component` with both engines and require identical HTML.

Other limits:
- **`'` starts a string for the template lexer**, so a lifetime (`'a`) can't appear inside `{{ }}`.
- **Type errors** are reported at the `view!` or `#[derive]` line, not in the template; see [Compile errors](#compile-errors).
- **Failures.** `view!` panics if a `Display` implementation, or `@json`/`@js` serialization, fails, as `ToString` does. `Template::render` returns the error instead.
- **Framework adapters** render runtime templates. To return a compiled one, render it to a `String` and send it as HTML, such as `axum::response::Html(rustblade::view!(…))`.

## Compile errors

**Template syntax errors** name the template file, line and column, such as `field.blade.rs:4:13: …`. RustBlade finds them itself while it turns the template into Rust.

**Type errors** in a template's Rust are found by rustc afterwards. Rust 1.100 points at:

| How the template is used | Where rustc points | What the snippet shows |
|---|---|---|
| `#[derive(Template)]` | the `Template` in `#[derive(Template)]` | that line only |
| `view!("name", …)` | the whole `view!` call | the view's name |
| `view!(source = "…", …)` | the whole `view!` call | the template, so the expression too |

An error in an included view, a layout or a component points at the same place as one in the main template.

**The message names what's wrong**, so search the templates for it:
- "no field `nmae` on type `&User`";
- "no method named `no_such_method` found for struct `String`";
- "expected `bool`, found `usize`", for a condition;
- "`{{ … }}` can't print `Opaque`", for a value that is neither `Display` nor `rustblade::Html` (0.6). Before 0.6 this was "no method named `__rustblade_echo`", followed by RustBlade's internal traits.

**Why not the template's line:**
- On stable Rust, a procedural macro can only give its output the locations of its own input tokens: the `#[derive]` input or the `view!` arguments. It can't make a location in another file, or inside a string literal; `Span::subspan` and file spans are nightly-only.
- So rustc can't point into a `.blade.rs` file, and `{{ }}` code parsed from a string carries the macro's location.
- RustBlade doesn't generate Rust files to `include!` instead. Writing files from a macro breaks builds that are sandboxed or run in parallel, and confuses rust-analyzer.

## Safety

- **The runtime guarantees carry over:**
  - `{{ }}` escapes;
  - `{!! !!}` accepts only trusted HTML, now checked by the compiler;
  - view and component names in templates (`view!("…")`, `@include`, `@each`, `<x-…>`, `@componentFirst`) are checked and stay under the template root;
  - components and `@each` views are isolated (below).
- **`path = "…"` and `root = "…"` aren't confined.** Like `include_str!`, they are paths in your Rust code, so `..` and absolute paths work, and the file is built into the binary. Don't build them from anything but literals you wrote.
- **A template sees only what `view!` is given** (0.7.1). Every token the macro writes, the template's code included, has mixed-site hygiene, as in a `macro_rules!` macro: a local variable it names must be one the macro bound (an argument, a loop variable, a `@code` let), while functions, types, methods and paths still resolve at the call site. A local of the calling function that wasn't passed is "cannot find value" (E0425), in the template, a component and an `@each` view alike. Until 0.7.1 all three could print such a local, though this section said they couldn't (GHSA-j48m-gcx9-f35p). `#[derive(Template)]` was never affected: its template is the body of a method. Four `compile_fail` doctests in `compiled.rs`'s module docs cover it.
- **How isolation works:** a component or `@each` view is inlined into the caller's code, so the caller's variables passed to `view!` are still in Rust's scope.
  - Reading one by name is a compile error with RustBlade's message.
  - Every other use is a compile error too: indexing it, calling it, capturing it in `format!("{name}")`. Inside the component, the generated code shadows each caller variable with `compiled::HiddenCallerVariable`, which implements nothing.
  - `self` is refused inside a component.
  - Before 0.7, the name check alone was the guard, and the 0.7 review got past it four ways.
- **Generated names aren't hygienic:** template code can name the generated variables (`__out` and others) and write to the output directly. Only a template's author can do that, and an author can already print `Html::trusted(…)`, so it isn't an escalation; data can't reach them.
- **The runtime's nesting, loop and output limits don't apply,** because a compiled template is ordinary Rust code written by the application's own developers. The trust model in `docs/SECURITY.md` ("template authors are trusted") is unchanged.
- **D-6 now applies to runtime templates only.** Compiled templates call your methods, because that is the point of the mode. The template author is the application's developer, and the compiler checks every call.
