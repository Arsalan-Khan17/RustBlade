# RustBlade

**Familiar Blade Experience. Native Rust Underneath.**

RustBlade is a Rust-native, Blade-inspired template engine. Templates use the `.blade.rs` extension, familiar Blade directives and components, and a small, safe, Rust-native expression language. It is not a PHP interpreter.

```blade
@extends('layouts.app')

@section('content')
    @forelse(users as user)
        <x-user-card :user="user" class="mb-4" />
    @empty
        <p>No users yet.</p>
    @endforelse
@endsection
```

## Status

**1.0.0-rc.1, released 2026-12-25** on crates.io ([release notes](docs/RELEASE-NOTES.md)). **The template language is frozen for 1.0**: from the release candidate on, only bug fixes until 1.0.0; new syntax waits for 1.1 ([roadmap](docs/ROADMAP.md)). The adapters stay 0.x (`rustblade-axum`/`-actix`/`-laravel` 0.9).

```toml
[dependencies]
rustblade = "1.0.0-rc.1"
# For compiled templates, with any Rust expression in {{ }}:
# rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

RustBlade renders `.blade.rs` templates with:

- escaped and raw echoes, and comments;
- conditionals, loops with Blade's `loop` metadata, `@class`, `@style`, `@json` and `@js`;
- includes, layout inheritance (`@extends`, `@section`, `@yield`, `@parent`) and stacks (`@push`, `@stack`, `@once`);
- Blade-style components: `<x-alert type="success">`, `@props`, named slots, attribute bags with `merge`/`class`, `@aware`, and Rust-backed components;
- a small Rust-native expression language with `??`, `?.`, Rust's std methods on values (`name.to_uppercase()`, `items.len()`) and `format(..)`;
- **compiled templates** (opt-in): `rustblade::view!("users.index", users = &users)` compiles a template at build time, so `{{ }}` takes any Rust expression ([below](#compiled-templates-any-rust-in-)).

**New in 0.4:** `rustblade migrate --compiled`; the conditional operator; `route()` (in Laravel Rust, through your handlers); custom directives; `@each`; `@env`/`@production`; `@stop`/`@append`/`@overwrite`; `@can`/`@auth` through a `Gate`; `@component`/`@slot`; and in compiled templates `@aware`, slot attributes, `route()` and the above. Each has an example below.

Parsed templates are cached, with optional development reload. `.blade.rs` views work in [Laravel Rust](https://github.com/laravel/rust-framework) through `rustblade-laravel` (below); `docs/COMPATIBILITY.md` shows exactly what is supported and tested. Escaping is verified in Chromium, Firefox and WebKit (`tests/browser`). See `examples/basic` for a small multi-page site (`cargo run -p rustblade-example-basic -- users.index`).

```rust
use rustblade::{RustBlade, context};

// resources/views/welcome.blade.rs:  <h1>Hello, {{ user.name }}</h1>
let engine = RustBlade::new("resources/views");
let user = context! { name => "Taylor" };
let html = engine.render("welcome", &context! { user })?;
assert_eq!(html, "<h1>Hello, Taylor</h1>\n");
```

## Examples

One example for each feature. Each shows the template, the data, and the exact output. The output blocks are not hand-written: `crates/rustblade/tests/readme.rs` renders every example in this section and fails if the README differs from the real output. Unless a file name is given, the template is a single view; files live under `resources/views`, and a view named `users.index` is `resources/views/users/index.blade.rs`. Whitespace in the outputs is exactly what the engine produces: lines holding only directives such as `@if` disappear, while other lines, including `@yield` and `@parent`, keep their indentation and line breaks, as in Blade.

| Feature | Example |
|---|---|
| Output | [Escaped output, raw output, comments](#escaped-output-raw-output-comments) |
| Expressions | [`??`, `?.`, indexing, Rust methods, `format`](#expressions) · [`a ? b : c`](#the-conditional-operator) · [your own helpers](#your-own-helpers) · [custom directives](#custom-directives) |
| Control flow | [Conditionals and `@switch`](#conditionals-and-switch) · [Loops](#loops) |
| Attributes | [`@class`, `@style`, `@checked`, `@disabled`](#conditional-attributes) · [`@method`](#forms) |
| Data for JavaScript | [`@json`, `@js`](#json-and-js) · [`@@`, `@{{ }}`, `@verbatim`](#escaping-blade-syntax) |
| Composition | [Includes](#includes) · [`@each`](#each) · [Layouts](#layouts) · [Stacks](#stacks) · [Fragments](#fragments) |
| Application | [`route()`](#named-routes) · [`@env`, `@production`](#env-and-production) · [`@can`, `@auth`](#can-and-auth) |
| Components | [Props, attributes, slots](#components) · [`@aware`](#aware) · [`@component`, `@slot`](#component-and-slot) · [Rust-backed components](#rust-backed-components) |
| Migration | [`rustblade migrate`](#migrating-a-blade-view) |

<!-- example: output -->
### Escaped output, raw output, comments

```blade
<h1>{{ title }}</h1>
<div>{!! body !!}</div>
{{-- Comments are not rendered. --}}
<p>{{ count }} items, active: {{ active }}, nothing: "{{ nothing }}"</p>
```

Data: `title => "Tom & Jerry <3"`, `body => Html::trusted("<em>Trusted</em> markup")`, `count => 3`, `active => true`, `nothing => None::<String>`.

```html
<h1>Tom &amp; Jerry &lt;3</h1>
<div><em>Trusted</em> markup</div>

<p>3 items, active: 1, nothing: ""</p>
```

`{{ }}` escapes, and prints values as PHP does: `true` as `1`, `false` and `None` as nothing. `{!! !!}` prints values marked as trusted in Rust with `rustblade::Html::trusted`, and strings written in the template itself (`{!! '<br>' !!}`); a string from data there is a render error, not unescaped output.

<!-- example: expressions -->
### Expressions

```blade
<p>{{ user.nickname ?? 'Guest' }}</p>
<p>{{ user.address?.city ?? 'No city' }}</p>
<p>{{ user.name.to_uppercase() }} wrote {{ user.posts.len() }} posts; the latest is {{ user.posts[-1] }}.</p>
<p>{{ user.posts.len() > 2 && !user.banned }} {{ format('{:.2}', user.score) }} {{ user.score.round() }}</p>
```

Data: `user => { name: "Ada", address: null, posts: ["One", "Two", "Three"], banned: false, score: 4.567 }` (no `nickname` key).

```html
<p>Guest</p>
<p>No city</p>
<p>ADA wrote 3 posts; the latest is Three.</p>
<p>1 4.57 5</p>
```

Values have Rust's standard methods, with Rust's names and behaviour: `to_uppercase()`, `len()`, `trim()`, `contains(..)`, `round()`, `join(..)` and more (`docs/SYNTAX.md` §3.8). `format(spec, …)` is Rust's `format!` at render time. A missing key is an error unless `??` or `?.` handles it. There is no arithmetic or string concatenation in runtime templates; compute such values in Rust, or use [compiled templates](#compiled-templates-any-rust-in-).

<!-- example: conditionals -->
### Conditionals and `@switch`

```blade
@if(user.role == 'admin')
    <p>Administrator</p>
@elseif(user.active && !user.banned)
    <p>Member</p>
@else
    <p>Inactive</p>
@endif
@unless(user.verified)
    <p>Please verify your email.</p>
@endunless
@isset(user.nickname)
    <p>Hi {{ user.nickname }}</p>
@endisset
@switch(user.role)
    @case('admin')
        <p>Can do anything</p>
        @break
    @case('editor')
    @case('author')
        <p>Can write</p>
        @break
    @default
        <p>Can read</p>
@endswitch
```

Data: `user => { role: "editor", active: true, banned: false, verified: false }`.

```html
<p>Member</p>
    <p>Please verify your email.</p>
            <p>Can write</p>
        
```

Whitespace is Blade's, byte for byte: the line break right after a directive goes, as PHP drops it after Blade's compiled `?>`, and indentation before it stays. A case without `@break` falls through into the next, as in PHP, so adjacent `@case`s share a body.

<!-- example: loops -->
### Loops

```blade
<ul>
@foreach(users as user)
    @continue(user.hidden)
    <li>{{ loop.iteration }} of {{ loop.count }}: {{ user.name }}@if(loop.last) (last)@endif</li>
@endforeach
</ul>
@foreach(settings as key => value)
<p>{{ key }} = {{ value }}</p>
@endforeach
@forelse(posts as post)
<p>{{ post }}</p>
@empty
<p>No posts yet.</p>
@endforelse
```

Data: `users => [{ name: "Ada", hidden: false }, { name: "Bob", hidden: true }, { name: "Cy", hidden: false }]`, `settings => { theme: "dark", lang: "en" }`, `posts => []`.

```html
<ul>
        <li>1 of 3: Ada</li>
            <li>3 of 3: Cy (last)</li>
</ul>
<p>theme = dark</p>
<p>lang = en</p>
<p>No posts yet.</p>

```

`loop` has Blade's fields: `index`, `iteration`, `remaining`, `count`, `first`, `last`, `even`, `odd`, `depth` and `parent`. `@break(condition)` works like `@continue(condition)`. `@for(i in 0..10)` loops with Rust's syntax, and `@while(cond)` as in Blade; `@code(total += price)` assigns, as `@php` does in Blade (`docs/SYNTAX.md` §5.2a, §5.2b).

<!-- example: attributes -->
### Conditional attributes

```blade
<div @class({ 'card': true, 'active': user.active, 'disabled': !user.enabled })></div>
<p @style({ 'color: red': has_error, 'font-weight: bold': true })></p>
<input type="checkbox" @checked(user.subscribed)>
<button @disabled(!user.enabled)>Save</button>
```

Data: `user => { active: true, enabled: false, subscribed: true }`, `has_error => false`.

```html
<div class="card active disabled"></div>
<p style="font-weight: bold;"></p>
<input type="checkbox" checked>
<button disabled>Save</button>
```

<!-- example: forms -->
### Forms

```blade
<form method="POST" action="/users/7">
    @method('PUT')
    <button>Save</button>
</form>
```

```html
<form method="POST" action="/users/7">
    <input type="hidden" name="_method" value="PUT">    <button>Save</button>
</form>
```

`@csrf`, `@error`, `@session` and `old(..)` need a session, so they come from the host: `rustblade-laravel` provides them (see `examples/laravel-rust`).

<!-- example: json -->
### `@json` and `@js`

```blade
<script>
    const user = @json(user);
</script>
<div x-data="{ settings: @js(settings) }"></div>
```

Data: `user => { name: "Ada </script>", admin: false }`, `settings => { theme: "dark" }`.

```html
<script>
    const user = {"name":"Ada \u003C\/script\u003E","admin":false};
</script>
<div x-data="{ settings: JSON.parse('{\u0022theme\u0022:\u0022dark\u0022}') }"></div>
```

`@json` is safe inside `<script>`; `@js` is also safe inside **double-quoted** attributes, but not single-quoted ones, where its own `'` ends the value (`rustblade check` warns). Both write exactly what Laravel writes.

<!-- example: escaping -->
### Escaping Blade syntax

```blade
<p>@@if is printed as text, and @{{ name }} is left for JavaScript.</p>
@verbatim
<div id="app">{{ message }}</div>
@endverbatim
```

```html
<p>@if is printed as text, and {{ name }} is left for JavaScript.</p>

<div id="app">{{ message }}</div>

```

<!-- example: includes -->
### Includes

`resources/views/team.blade.rs`

```blade
<h2>{{ team }}</h2>
@foreach(members as member)
@include('partials.member', { highlight: loop.first })
@endforeach
@includeWhen(is_admin, 'partials.admin-bar')
@includeIf('partials.does-not-exist')
```

`resources/views/partials/member.blade.rs`

```blade
<p @class({ 'highlight': highlight })>{{ member }} ({{ team }})</p>
```

`resources/views/partials/admin-bar.blade.rs`

```blade
<nav>Admin tools</nav>
```

Data: `team => "Core"`, `members => ["Ada", "Bob"]`, `is_admin => true`.

```html
<h2>Core</h2>
<p class="highlight">Ada (Core)</p><p class="">Bob (Core)</p><nav>Admin tools</nav>
```

An included view sees the caller's variables, including loop variables, plus the data passed to it. `@includeIf` renders nothing for a missing view; `@includeUnless` and `@includeFirst` are also available.

<!-- example: layouts -->
### Layouts

`resources/views/dashboard.blade.rs`

```blade
@extends('layouts.app')

@section('title', 'Dashboard')

@section('sidebar')
    @parent
    <a href="/reports">Reports</a>
@endsection

@section('content')
    <h1>Welcome back, {{ name }}</h1>
@endsection
```

`resources/views/layouts/app.blade.rs`

```blade
<title>@yield('title', 'My App')</title>
<nav>
@section('sidebar')
    <a href="/">Home</a>
@show
</nav>
<main>
@yield('content')
</main>
@sectionMissing('footer')
<footer>Default footer</footer>
@endif
```

Data: `name => "Ada"`. Rendering `dashboard`:

```html
<title>Dashboard</title>
<nav>
        <a href="/">Home</a>
    <a href="/reports">Reports</a>
</nav>
<main>
    <h1>Welcome back, Ada</h1>
</main>
<footer>Default footer</footer>

```

As in Blade, a child's output outside its sections prints before the layout, and every view's output starts without white space, as Laravel trims it.

Layouts can extend layouts. `@hasSection('name')` is the opposite of `@sectionMissing`; both count a section that is empty or only white space as missing, as Blade does. `@stop` ends a section as `@endsection` does, and `@append` and `@overwrite` add to or replace a section, as in Laravel (0.4).

<!-- example: stacks -->
### Stacks

`resources/views/charts.blade.rs`

```blade
@extends('layouts.page')
@push('scripts')
<script src="/app.js"></script>
@endpush
@prepend('scripts')
<script src="/vendor.js"></script>
@endprepend
@section('content')
@foreach(charts as chart)
@pushOnce('scripts')
<script src="/chart.js"></script>
@endPushOnce
<canvas id="chart-{{ chart }}"></canvas>
@endforeach
@endsection
```

`resources/views/layouts/page.blade.rs`

```blade
<head>
@stack('scripts')
</head>
@yield('content')
```

Data: `charts => [1, 2, 3]`. Rendering `charts`:

```html
<head>
<script src="/vendor.js"></script>
<script src="/app.js"></script>
<script src="/chart.js"></script>
</head>
<canvas id="chart-1"></canvas>
<canvas id="chart-2"></canvas>
<canvas id="chart-3"></canvas>

```

As in Blade, `@stack` prints what has been pushed before it. A page renders before its layout, so the layout's stacks hold the page's pushes, including those from its partials and components. A push below a `@stack` in the same view doesn't reach it. `@once … @endonce` prints its content the first time only.

<!-- example: fragments -->
### Fragments

`resources/views/users.blade.rs`

```blade
<h1>Users</h1>
@fragment('results')
<ul>
@foreach(users as user)
    <li>{{ user }}</li>
@endforeach
</ul>
@endfragment
```

```rust
let html = engine.render_fragment("users", "results", &context! { users => ["Ada", "Bob"] })?;
```

```html
<ul>
    <li>Ada</li>
    <li>Bob</li>
</ul>

```

Useful for htmx-style partial updates. In Laravel Rust it is `view(..).fragment("results")`.

<!-- example: components -->
### Components

`resources/views/profile.blade.rs`

```blade
<x-alert type="success" class="mb-4" data-id="7">
    Profile saved for {{ name }}.
</x-alert>
<x-card>
    <x-slot:title class="text-lg">Settings</x-slot>
    <p>Card body</p>
    <x-slot:footer>Updated today</x-slot>
</x-card>
```

`resources/views/components/alert.blade.rs`

```blade
@props({ type: 'info' })
<div {{ attributes.class({ 'alert': true, 'alert-success': type == 'success' }).merge({ role: 'alert' }) }}>
    {{ slot }}
</div>
```

`resources/views/components/card.blade.rs`

```blade
<section class="card">
    <h2 {{ title.attributes }}>{{ title }}</h2>
    {{ slot }}
@isset(footer)
    <footer>{{ footer }}</footer>
@endisset
</section>
```

Data: `name => "Ada"`. Rendering `profile`:

```html
<div role="alert" class="alert alert-success mb-4" data-id="7">
    Profile saved for Ada.
</div><section class="card">
    <h2 class="text-lg">Settings</h2>
    <p>Card body</p>
    <footer>Updated today</footer>
</section>
```

Attributes that are not `@props` stay in `attributes`; `class` and `style` merge with defaults as in Blade, and a default written `attributes.merge({ 'data-controller': attributes.prepends('x') })` is appended to by the caller's value the same way (runtime and compiled templates). `:name="expr"` passes any value instead of a string. Slot content renders in the caller's scope, which is why `{{ name }}` works inside `<x-alert>`. A component's view sees only its own attributes, props and slots.

<!-- example: aware -->
### `@aware`

`resources/views/nav.blade.rs`

```blade
<x-menu color="purple">
    <x-menu-item>Home</x-menu-item>
</x-menu>
```

`resources/views/components/menu.blade.rs`

```blade
@props({ color: 'gray' })
<ul class="menu-{{ color }}">
    {{ slot }}
</ul>
```

`resources/views/components/menu-item.blade.rs`

```blade
@aware({ color: 'gray' })
<li class="text-{{ color }}">{{ slot }}</li>
```

```html
<ul class="menu-purple">
    <li class="text-purple">Home</li>
</ul>
```

<!-- example: rust-component -->
### Rust-backed components

```rust
use rustblade::{Component, Context, Map, RustBlade, Value, context};

struct Avatar;

impl Component for Avatar {
    fn view(&self) -> &str {
        "components.avatar"
    }

    fn props(&self) -> &[&str] {
        &["name"]
    }

    fn data(&self, attributes: &Map) -> Result<Context, String> {
        let Some(Value::Str(name)) = attributes.get("name") else {
            return Err("`name` must be a string".to_owned());
        };
        let initials: String = name.split_whitespace().filter_map(|word| word.chars().next()).collect();
        Ok(context! { initials })
    }
}

let engine = RustBlade::builder()
    .root("resources/views")
    .component("avatar", Avatar)
    .build();
```

`resources/views/team.blade.rs`

```blade
<x-avatar :name="user.name" class="small" />
```

`resources/views/components/avatar.blade.rs`

```blade
<span {{ attributes.merge({ class: 'avatar' }) }}>{{ initials }}</span>
```

Data: `user => { name: "Ada Lovelace" }`.

```html
<span class="avatar small">AL</span>
```

The Rust side computes data; the template still does the markup. There is no reflection and no method calls on Rust values.

<!-- example: helpers -->
### Your own helpers

```rust
use rustblade::{RustBlade, Value};

let engine = RustBlade::builder()
    .root("resources/views")
    .helper("money", |args: &[Value]| match args {
        [Value::Int(cents)] => Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100))),
        _ => Err("money(cents) expects an integer".to_owned()),
    })
    .build();
```

```blade
<p>Total: {{ money(total) }}</p>
```

Data: `total => 123456`.

```html
<p>Total: $1234.56</p>
```

Helpers are the functions templates can call. The engine ships `format` and `json`, and `route(..)` with [named routes](#named-routes); `rustblade-laravel` adds framework helpers such as `url(..)`, `asset(..)`, `config('app.name')` and `vite(..)`. Everything else is a Rust std method on the value, or computed in Rust.

<!-- example: conditional-operator -->
### The conditional operator

```blade
<p>{{ count > 1 ? 'many' : 'one' }}, {{ nickname ?: 'Anonymous' }}, {{ user.admin ? 'Admin' : user.name ?? 'Guest' }}</p>
```

Data: `count => 3`, `nickname => ""`, `user => { admin: false, name: "Ada" }`.

```html
<p>many, Anonymous, Ada</p>
```

`a ? b : c` and `a ?: b` work as in PHP 8, including their precedence: `??` binds tighter, and `a ? b : c ? d : e` needs parentheses.

<!-- example: routes -->
### Named routes

```rust
use rustblade::{RustBlade, Routes};

let engine = RustBlade::builder()
    .root("resources/views")
    .routes(
        Routes::new()
            .root("https://example.com")
            .add("articles", "/articles")
            .add("articles.show", "/articles/{article:slug}"),
    )
    .build();
```

```blade
<a href="{{ route('articles', { 'tag': 'rust' }) }}">Rust</a>
<a href="{{ route('articles.show', [article]) }}">{{ article.title }}</a>
<a href="{{ route('articles.show', [article], false) }}">relative</a>
```

Data: `article => { id: 7, slug: "hello-world", title: "Hello" }`.

```html
<a href="https://example.com/articles?tag=rust">Rust</a>
<a href="https://example.com/articles/hello-world">Hello</a>
<a href="/articles/hello-world">relative</a>
```

`route()` builds the URLs Laravel's does: placeholders by position or by name, the rest in the query string, `{name:field}` for a model's field, and `false` for a relative URL. In Laravel Rust, map the names to your handlers instead (`rustblade-laravel`'s `RouteHandlers`), so the URL comes from Laravel Rust's routes.

<!-- example: custom-directives -->
### Custom directives

```rust
use rustblade::{RustBlade, Value};

let engine = RustBlade::builder()
    .root("resources/views")
    // Blade::directive('title', fn ($e) => "<?php $title = $e ?>")
    .assign_directive("title", "title")
    // Blade::directive('shout', fn ($e) => "<?php echo e(strtoupper($e)); ?>")
    .directive("shout", |args: &[Value]| match args {
        [Value::Str(text)] => Ok(Value::from(text.to_uppercase())),
        _ => Err("@shout(text)".to_owned()),
    })
    .build();
```

`resources/views/news.blade.rs`

```blade
@extends('layouts.site')
@title('News & views')
@section('content')
<p>@shout(name)</p>
@endsection
```

`resources/views/layouts/site.blade.rs`

```blade
<title>{{ title ?? 'Site' }}</title>
@yield('content')
```

Data: `name => "ada <3"`.

```html
<title>News &amp; views</title>
<p>ADA &lt;3</p>

```

Laravel's `Blade::directive` returns PHP code, so here the application registers what the directive does: print a value (escaped, unless it's trusted HTML), or set a variable that the layout and later includes see. As in Blade, an unregistered `@name` stays text.

<!-- example: each -->
### `@each`

```blade
<ul>@each('partials.user', users, 'user', 'raw|<li>No users</li>')</ul>
<ul>@each('partials.user', nobody, 'user', 'raw|<li>No users</li>')</ul>
```

`resources/views/partials/user.blade.rs`

```blade
<li>{{ key }}: {{ user }}</li>
```

Data: `users => ["Ada", "Grace"]`, `nobody => []`.

```html
<ul><li>0: Ada</li><li>1: Grace</li></ul>
<ul><li>No users</li></ul>
```

The view sees only `key`, the item and shared data, as in Laravel. The fourth argument is a view, or text after `raw|`.

<!-- example: environment -->
### `@env` and `@production`

```blade
@production
<script src="/analytics.js"></script>
@endproduction
@env(['local', 'stag*'])
<p>Not live</p>
@else
<p>Live</p>
@endenv
```

With `RustBlade::builder().environment("staging")` (by default, `APP_ENV`, or `production`):

```html
<p>Not live</p>

```


<!-- example: authorization -->
### `@can` and `@auth`

```rust
use rustblade::{Gate, RenderRequest};

// The answers of your authorization, asked in Rust before rendering.
let gate = Gate::new()
    .authenticated(true)
    .check("update", &post, true)
    .check("delete", &post, false);
let html = engine.render_with(RenderRequest::view("post").data(data).gate(&gate))?;
```

`resources/views/post.blade.rs`

```blade
@auth
<p>Signed in</p>
@endauth
@can('update', post)
<a href="/posts/{{ post.id }}/edit">Edit</a>
@endcan
@cannot('delete', post)
<p>You can't delete this post.</p>
@endcannot
```

Data: `post => { id: 7 }`.

```html
<p>Signed in</p>
<a href="/posts/7/edit">Edit</a>
<p>You can't delete this post.</p>

```

Laravel asks its gate while it renders; Rust policies are typed (and in Laravel Rust, asynchronous), so the application asks first and passes the answers. A question the gate wasn't asked is a render error, never a silent "no". `@canany`, `@guest` and the `@else…` forms work too.

<!-- example: directive-components -->
### `@component` and `@slot`

```blade
@component('alerts.box', { type: 'error' })
@slot('title')
Oops
@endslot
Something went wrong.
@endcomponent
```

`resources/views/alerts/box.blade.rs`

```blade
<div class="alert alert-{{ type }}"><strong>{{ title }}</strong> {{ slot }}</div>
```

```html
<div class="alert alert-error"><strong>Oops</strong> Something went wrong.</div>
```

Blade's directive form of components: the view renders in a scope of its own with the data, `slot` and the named slots.

<!-- example: migrate -->
### Migrating a Blade view

`resources/views/welcome.blade.php`

```blade
<h1>{{ $title ?? 'Home' }}</h1>
@if($user->active && $user->role === 'admin')
    <p>{{ count($items) }} items for {{ $user->name }}</p>
@endif
@foreach($items as $item)
    <x-item :item="$item" class="row" />
@endforeach
<p>{{ $total + 1 }} for {{ $user->fullName() }}</p>
```

`rustblade migrate resources/views` writes `resources/views/welcome.blade.rs` beside it:

```blade
<h1>{{ title ?? 'Home' }}</h1>
@if(user.active && user.role == 'admin')
    <p>{{ items.len() }} items for {{ user.name }}</p>
@endif
@foreach(items as item)
    <x-item :item="item" class="row" />
@endforeach
<p>{{ total + 1 }} for {{-- RUSTBLADE-TODO: the method call `user->fullName()` runs PHP on application data; compute the value in Rust (decision D-6) --}}{{ $user->fullName() }}</p>
```

and prints:

```text
wrote welcome.blade.php -> welcome.blade.rs: 9 converted, 1 TODO, needs work before it parses
1 file(s); 1 RUSTBLADE-TODO item(s). Run `rustblade report` for the reasons and `rustblade check` after finishing them.
```

Nine constructs had exact equivalents. `$user->fullName()` did not, because it calls PHP on your data, so it is kept as written behind a TODO, and `rustblade check` fails until it is replaced, for example with a value computed in Rust. The `.blade.php` file is not changed.

<!-- /examples -->

## Editor support

**VS Code:** [`editors/vscode`](editors/vscode) is an extension that highlights `.blade.rs` templates: echoes, directives, expressions, components and escapes, on top of VS Code's HTML grammar. It isn't on the Marketplace yet; its README says how to build and install it.

**GitHub:** add these lines to your application's `.gitattributes`, so GitHub counts and highlights `.blade.rs` files as Blade rather than Rust:

```gitattributes
*.blade.rs linguist-language=Blade
*.blade.rs linguist-detectable=true
```

## Documentation

| Document | Contents |
|---|---|
| [docs/RESEARCH.md](docs/RESEARCH.md) | Source-level review of Laravel Rust, Blade, rustlavel-view, zeno-rs, blade-parser.rs |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crates, pipeline, Laravel Rust adapter, risks, milestones |
| [docs/GUIDE.md](docs/GUIDE.md) | A guide from a first template to a framework application: both modes, Laravel Rust, Axum, migration |
| [docs/SYNTAX.md](docs/SYNTAX.md) | Template and expression syntax |
| [docs/COMPILED.md](docs/COMPILED.md) | Compiled templates: what they support and how they differ |
| [docs/API.md](docs/API.md) | The public API of each crate, and how it is checked |
| [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) | Blade compatibility matrix |
| [docs/SECURITY.md](docs/SECURITY.md) | Threat model and controls |
| [docs/SECURITY-REVIEW.md](docs/SECURITY-REVIEW.md) | Brief for an independent security reviewer |
| [docs/MIGRATION.md](docs/MIGRATION.md) | Migrating `.blade.php` views with the `rustblade` command |
| [benchmarks/README.md](benchmarks/README.md) | Measured comparison with MiniJinja and rustlavel-view |
| [docs/RELEASE-NOTES.md](docs/RELEASE-NOTES.md) | Release notes, with upgrade steps between versions |
| [docs/ROADMAP.md](docs/ROADMAP.md) | The plan from 0.1.0 to 1.0, with the decisions it needs |
| [docs/PROGRESS.md](docs/PROGRESS.md) | Milestone log |

## Laravel Rust

Register the provider **once**, and from then on every `.blade.rs` view renders through the framework's normal `view(..)` — just like Blade in PHP Laravel, beside your existing `.html` MiniJinja views. There is nothing else to wire up per view.

```rust
// Once, where your application registers its providers:
Application::configure()
    .with_providers(|providers| {
        providers.add(rustblade_laravel::RustBladeServiceProvider);
    })
```

```rust
// Then anywhere — a controller, say — exactly as you'd call Blade:
view("users.index", data! { users })   // renders resources/views/users/index.blade.rs
```

That one registration gives every view Laravel Rust's view finder (including package namespaces and `vendor/` overrides), shared/request/view data in Laravel's order of precedence, sessions, fragments (`view(..).fragment("results")`), hot reload, and the framework helpers and directives: `@csrf`, `@method`, `@error`, `@session`, `@vite`, `old(..)`, `url(..)`, `asset(..)`, `config(..)` and `route(..)` (named routes, mapped to your handlers). When a view exists as both `.blade.rs` and `.html`, the `.blade.rs` one wins.

See `examples/laravel-rust` (`cargo run -p rustblade-example-laravel -- serve`) for a full application. The adapter needs Rust 1.99, as Laravel Rust does. It targets Laravel Rust 0.2 or 0.3 (RustBlade 0.3 targeted 0.1).

## Axum and Actix Web

```rust
// Axum: `rustblade-axum`
async fn index(State(views): State<rustblade_axum::Views>) -> Result<Html<String>, rustblade_axum::ViewError> {
    views.render("users.index", &context! { users })
}

// Actix Web: `rustblade-actix`
async fn index(views: web::Data<rustblade_actix::Views>) -> Result<HttpResponse, rustblade_actix::ViewError> {
    views.render("users.index", &context! { users })
}
```

Both are thin wrappers over the same engine: a failed render becomes a `500` page, with details only when you turn them on for development. `examples/axum` and `examples/actix` serve the `examples/basic` site; their tests check that every page is byte-identical to a direct render.

## Compiled templates: any Rust in `{{ }}`

Blade allows any PHP inside `{{ }}` because PHP runs the compiled template. Rust can't run code at render time without compiling it, so RustBlade offers an opt-in **compiled mode** (feature `derive`). `view!` turns a `.blade.rs` template into Rust when your crate builds, so `{{ user.full_name() }}`, closures and iterator chains work, and the compiler checks them. Variables are passed like Blade's `view('users.index', compact('users'))`:

```rust
// resources/views/users/index.blade.rs:  @foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach
let html = rustblade::view!("users.index", users = &users);
```

Layouts, includes, components, stacks, `@switch` and fragments all compile; equivalence tests check that they render the same HTML as runtime templates. Runtime templates stay the default, for hot reload and framework view loading. [docs/COMPILED.md](docs/COMPILED.md) covers what compiled templates support and how they differ.

## Migrating Blade views

```sh
cargo install rustblade-cli                  # installs the `rustblade` command
rustblade report resources/views             # what converts, what needs work, and why
rustblade migrate resources/views --dry-run  # what would be written
rustblade migrate resources/views            # writes .blade.rs beside each .blade.php
rustblade check resources/views              # parses every .blade.rs; exit code 1 on errors
rustblade migrate resources/views --compiled # compiled templates for view!: expressions become Rust
```

The tool never runs PHP and never changes `.blade.php` files. It converts only constructs with an exact RustBlade equivalent; everything else is kept as written behind a `{{-- RUSTBLADE-TODO: reason --}}` comment. With `--compiled`, method calls on your data, arithmetic, concatenation and the ternary operator become Rust, which `cargo build` checks. On laravel.io's views, with its four custom directives registered (`--directive title …`), 337 items are left for manual work with `--compiled`, and 597 without (793 at 0.3.0). See [docs/MIGRATION.md](docs/MIGRATION.md).

## Crates

- `rustblade-core`: lexer, parser, AST, expressions, diagnostics. No framework dependencies.
- `rustblade`: the engine. Standalone rendering, loading, caching, components, layouts.
- `rustblade-laravel`: the `laravel::view::Engine` for the official Laravel Rust framework (`.blade.rs` beside MiniJinja's `.html`).
- `rustblade-axum`, `rustblade-actix`: web framework integrations.
- `rustblade-cli`: the `rustblade` command (`check`, `report`, `migrate`).
- `rustblade-macros`: `view!` and `#[derive(Template)]` for compiled templates; use them through `rustblade`'s `derive` feature.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
