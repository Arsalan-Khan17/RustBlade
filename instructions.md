# RustBlade
## Master Engineering Specification & Development Roadmap

**Project:** RustBlade  
**Tagline:** Familiar Blade Experience. Native Rust Underneath.  
**Canonical template extension:** `.blade.rs`  
**Language:** Rust  
**License:** MIT OR Apache-2.0  
**Status:** Pre-development / Research

---

# 1. Project Vision

RustBlade is a Rust-native, Blade-inspired template engine designed to bring the Laravel Blade developer experience into the Rust ecosystem.

The primary objective is to allow Laravel developers to work with familiar Blade-style templates without needing to learn an entirely different templating language.

RustBlade will provide:

1. An independent Rust templating engine.
2. First-class integration with the official Laravel Rust framework.
3. Integration with other Rust web frameworks, initially Axum and potentially Actix.
4. Blade-inspired directives, components, layouts and slots.
5. A Rust-native expression language.
6. A template migration and compatibility CLI.
7. Developer tooling, diagnostics and documentation.
8. A comprehensive testing and benchmarking infrastructure.

## Product philosophy

RustBlade is NOT a PHP interpreter.

It must not require PHP, execute PHP code or reproduce PHP's runtime behavior.

Instead:

- Application logic lives in Rust.
- Application data is passed into templates through Rust-native contexts.
- Presentation logic lives in RustBlade.
- Templates use familiar Blade directives.
- Expressions use Rust-friendly syntax.
- The engine is independent of any specific web framework.

The guiding principle:

**A Laravel developer should understand RustBlade within 15 minutes. They should only need to learn how Rust data is passed into templates, not an entirely new templating language.**

---

# 2. Existing Ecosystem Research

Before implementation, thoroughly investigate the following projects.

## Competitor projects

### 2.1 rustlavel-view

Documentation:
https://docs.rs/rustlavel-view/latest/rustlavel_view/

Crates.io:
https://crates.io/crates/rustlavel-view

Research:

- Rust-native expression syntax.
- Lexer and parser implementation.
- AST structure.
- Template rendering.
- Layout inheritance.
- Includes.
- Loop metadata.
- Hot reload.
- Component support.
- Testing strategy.
- Limitations and missing features.

This is one of the closest existing projects to RustBlade's intended philosophy.

Do not simply recreate its existing functionality.

Investigate where a more complete Blade component experience, framework integration, migration tooling and better developer experience could differentiate RustBlade.

### 2.2 Zeno-RS

Repository:
https://github.com/nextcore/zeno-rs

Documentation:
https://docs.rs/zeno/latest/zeno/

Research:

- Its Blade compatibility approach.
- ZenoLang expression and scripting runtime.
- Component architecture.
- Layouts.
- Hot reload.
- Plugin system.
- Parser implementation.
- Testing and actual feature completeness.

Determine which design decisions are worth learning from and which conflict with RustBlade's Rust-native expression philosophy.

### 2.3 blade-parser.rs

Repository:
https://github.com/ryangjchandler/blade-parser.rs

Research:

- Lexer.
- AST.
- Diagnostics.
- Source spans.
- WASM support.
- Parsing architecture.
- License and reuse possibilities.

Evaluate whether it is useful as a reference, dependency or potential contribution target.

### 2.4 Laravel PHP

Repository:
https://github.com/laravel/framework

Documentation:
https://laravel.com/docs/blade

Laravel Blade is our primary design reference.

Study its actual behavior, particularly:

- Directives.
- Components.
- Anonymous components.
- Named slots.
- Attribute bags.
- Attribute merging.
- Layout inheritance.
- Sections.
- Stacks.
- Loop metadata.
- Conditional attributes.
- Escaping.
- Template comments.
- Component namespaces.

### 2.5 Official Laravel Rust

Repository:
https://github.com/laravel/rust

Documentation:
https://docs.rs/laravel-rust/latest/laravel/

Research its actual:

- View engine.
- Engine trait.
- Template structure.
- ViewFinder.
- ViewConfig.
- Service providers.
- Template data layers.
- Session integration.
- Vite integration.
- Embedded templates.
- Debug behavior.

## Research deliverable

Create:

`docs/RESEARCH.md`

It must contain:

1. Existing project comparison.
2. Feature comparison.
3. Architecture comparison.
4. Existing implementation strengths.
5. Existing implementation weaknesses.
6. Licensing considerations.
7. Reusable concepts.
8. Integration opportunities.
9. Identified gaps.
10. RustBlade's proposed differentiators.

Do not rely solely on README claims.

Inspect source code and tests wherever possible.

Do not invent adoption statistics or feature-completeness percentages.

---

# 3. Product Differentiation

RustBlade should not compete merely by implementing `@if` and `@foreach`.

The intended differentiators are:

## 3.1 Familiar Blade experience

Preserve familiar syntax and conventions wherever practical.

## 3.2 Rust-native expressions

Use Rust-friendly variables, property access and data structures.

## 3.3 Rich component system

Provide a comprehensive component and slot system inspired by Laravel Blade.

## 3.4 Laravel Rust integration

Integrate through Laravel Rust's actual view extension architecture.

## 3.5 Framework independence

The rendering engine must work without Laravel Rust.

## 3.6 Migration tooling

Provide tooling that helps developers identify and migrate existing Laravel Blade templates.

## 3.7 Quality

Prioritize correctness, security, diagnostics, documentation and testing over the raw number of supported directives.

---

# 4. Template File Convention

## Canonical extension

The official RustBlade template extension is:

**`.blade.rs`**

Examples:

```text
resources/
└── views/
    ├── layouts/
    │   └── app.blade.rs
    ├── components/
    │   ├── alert.blade.rs
    │   └── user-card.blade.rs
    ├── partials/
    │   └── navigation.blade.rs
    └── users/
        ├── index.blade.rs
        └── show.blade.rs
```

The extension communicates:

- `.blade` identifies the templating language.
- `.rs` identifies the Rust ecosystem.

RustBlade templates are not PHP files.

## Extension policy

| Extension | Purpose |
|---|---|
| `.blade.rs` | Official canonical extension |
| `.blade` | Possible future shorthand |
| `.blade.php` | Existing Laravel templates; migration input |
| `.html` | Existing framework templates; preserve MiniJinja behavior |

Do not register `.blade.php` as a RustBlade runtime extension.

Do not replace Laravel Rust's existing `.html` MiniJinja behavior.

## Template resolution

The engine must:

1. Recognize `.blade.rs` as a complete multi-part extension.
2. Resolve logical view names without requiring extensions.
3. Support nested directories.
4. Support multiple template roots.
5. Prevent path traversal.
6. Respect framework namespaces where supported.
7. Support embedded templates where the framework allows it.
8. Avoid conflicts with other template engines.

Example:

```rust
view("users.index", context)
```

Expected resolution:

```text
resources/views/users/index.blade.rs
```

The exact resolution mechanism must be verified against Laravel Rust's actual ViewFinder implementation.

The loader, CLI and framework adapter must use consistent extension-resolution rules.

---

# 5. RustBlade Syntax Specification

The following is the proposed initial syntax.

All syntax must be formally documented in:

`docs/SYNTAX.md`

## 5.1 Variable output

```blade
<h1>{{ user.name }}</h1>

<p>{{ user.email }}</p>

<p>{{ user.profile.avatar }}</p>

<p>{{ users[0].name }}</p>
```

Escaped output is the default.

## 5.2 Raw HTML

```blade
{!! trusted_html !!}
```

Raw output must require explicit opt-in.

Only explicitly trusted markup should be eligible for raw rendering.

## 5.3 Conditionals

```blade
@if(user.active)
    <p>Active</p>
@elseif(user.admin)
    <p>Administrator</p>
@else
    <p>Inactive</p>
@endif
```

Implement:

- `@if`
- `@elseif`
- `@else`
- `@endif`
- `@unless`
- `@endunless`
- `@isset`
- `@endisset`
- `@empty`
- `@endempty`
- `@switch`
- `@case`
- `@default`
- `@endswitch`

## 5.4 Loops

```blade
@foreach(users as user)
    <p>{{ user.name }}</p>
@endforeach
```

Implement:

- `@foreach`
- `@endforeach`
- `@forelse`
- `@empty`
- `@endforelse`
- `@break`
- `@continue`

Loop metadata:

```blade
@foreach(users as user)
    {{ loop.index }}
    {{ loop.iteration }}
    {{ loop.first }}
    {{ loop.last }}
    {{ loop.count }}
    {{ loop.remaining }}
    {{ loop.depth }}
@endforeach
```

Nested loops must expose appropriate parent loop metadata.

Document whether indexes are zero-based or one-based.

Use consistent semantics throughout the engine.

## 5.5 Includes

```blade
@include('partials.header')

@include('partials.user-card', {
    user: user
})
```

Define:

- Parent context inheritance.
- Additional context behavior.
- Override precedence.
- Missing-template behavior.
- Include recursion protection.

## 5.6 Layout inheritance

Child:

```blade
@extends('layouts.app')

@section('title', 'Dashboard')

@section('content')
    <h1>Dashboard</h1>
@endsection
```

Layout:

```blade
<html>
<head>
    <title>@yield('title')</title>
</head>
<body>
    @yield('content')
</body>
</html>
```

Implement:

- `@extends`
- `@section`
- `@endsection`
- `@yield`
- `@show`
- `@parent`
- `@hasSection`
- `@sectionMissing`

## 5.7 Stacks

```blade
@push('scripts')
    <script src="/app.js"></script>
@endpush

@stack('scripts')
```

Also investigate:

- `@prepend`
- `@endprepend`
- `@pushOnce`
- `@endPushOnce`
- `@once`
- `@endonce`

## 5.8 Comments

```blade
{{-- This is a template comment --}}
```

Implement escaped directive output:

```blade
@@if
```

Support verbatim blocks:

```blade
@verbatim
    {{ this.should.not.render }}
@endverbatim
```

## 5.9 Conditional classes and styles

```blade
<div @class({
    'active': user.active,
    'disabled': !user.enabled
})>
```

Implement:

- `@class`
- `@style`

Use explicitly documented Rust-native expression semantics.

---

# 6. Rust-Native Expression Language

This is a foundational design decision.

RustBlade must not reproduce PHP expressions.

The initial expression language should support:

- Identifiers.
- Property access using dots.
- Array indexing.
- String literals.
- Integer literals.
- Floating-point literals.
- Boolean literals.
- Null.
- Equality and inequality.
- Comparison operators.
- Logical AND.
- Logical OR.
- Logical NOT.
- Parentheses.
- Null-coalescing.
- Optional property access if included in the final grammar.

Examples:

```blade
{{ user.name }}

@if(user.active && user.role == 'admin')
    <p>Administrator</p>
@endif

{{ user.nickname ?? 'Guest' }}
```

## Expression restrictions

Do not support arbitrary PHP method execution.

Do not introduce unrestricted reflection.

Do not allow templates to access arbitrary application internals.

If helper functions are introduced, they must be explicitly registered and controlled.

Define:

- Operator precedence.
- Evaluation order.
- Missing-value behavior.
- Null behavior.
- Type conversion rules.
- Truthiness rules.
- Error behavior.

Document all expression semantics.

Write comprehensive parser tests.

---

# 7. Component System

The component system is a major differentiator and must receive significant engineering attention.

## 7.1 Basic components

```blade
<x-alert type="success">
    Everything worked!
</x-alert>
```

Component template:

```blade
<div class="alert alert-{{ type }}">
    {{ slot }}
</div>
```

## 7.2 Component properties

```blade
<x-user-card :user="user" />
```

The colon indicates a dynamic expression rather than a literal string.

## 7.3 Named slots

```blade
<x-card>
    <x-slot:title>
        Dashboard
    </x-slot:title>

    <p>Card content</p>
</x-card>
```

## 7.4 Required component features

Implement progressively:

1. Anonymous components.
2. Self-closing components.
3. Nested components.
4. Component properties.
5. Default property values.
6. Default slots.
7. Named slots.
8. Nested named slots.
9. Component attribute bags.
10. Attribute merging.
11. Attribute forwarding.
12. Component namespaces.
13. Dynamic components.
14. Parent component context.
15. Rust-backed component registration.

Do not implement PHP component classes or arbitrary PHP methods.

Provide a clean API for registering Rust-backed components.

Component behavior must be documented and tested.

---

# 8. Architecture

Use a Cargo workspace.

Do not create every possible crate immediately.

Initial structure:

```text
rustblade/
│
├── Cargo.toml
├── README.md
├── LICENSE-MIT
├── LICENSE-APACHE
├── CONTRIBUTING.md
├── SECURITY.md
├── CHANGELOG.md
│
├── crates/
│   ├── rustblade-core/
│   │   └── src/
│   │       ├── lexer/
│   │       ├── parser/
│   │       ├── ast/
│   │       ├── expression/
│   │       ├── evaluator/
│   │       └── diagnostics/
│   │
│   ├── rustblade/
│   │   └── src/
│   │       ├── engine.rs
│   │       ├── renderer.rs
│   │       ├── context.rs
│   │       ├── components.rs
│   │       ├── layouts.rs
│   │       ├── loader.rs
│   │       └── cache.rs
│   │
│   └── rustblade-laravel/
│       └── src/
│           ├── engine.rs
│           ├── provider.rs
│           ├── views.rs
│           └── helpers.rs
│
├── examples/
│   ├── basic/
│   ├── components/
│   └── laravel-rust/
│
├── tests/
│   ├── fixtures/
│   ├── parser/
│   ├── rendering/
│   ├── components/
│   ├── security/
│   └── integration/
│
├── docs/
│   ├── RESEARCH.md
│   ├── ARCHITECTURE.md
│   ├── SYNTAX.md
│   ├── COMPATIBILITY.md
│   ├── SECURITY.md
│   └── PROGRESS.md
│
└── benches/
```

## Crate responsibilities

### rustblade-core

Responsible for:

- Lexer.
- Parser.
- AST.
- Expression parser.
- Expression evaluator.
- Source spans.
- Syntax diagnostics.
- Parsing errors.

Must not depend on any web framework.

### rustblade

Responsible for:

- Public rendering API.
- Context.
- Template loading.
- HTML escaping.
- Components.
- Slots.
- Layouts.
- Includes.
- Caching.
- Hot reload.
- Standalone rendering.

### rustblade-laravel

Responsible for:

- Laravel Rust Engine implementation.
- Template data adaptation.
- ViewFinder integration.
- Framework helpers.
- Session integration where supported.
- CSRF integration.
- Vite integration.
- Framework-specific behavior.

Future crates, once the core stabilizes:

- rustblade-axum
- rustblade-actix
- rustblade-cli
- rustblade-vscode

Avoid unnecessary abstractions and premature crate splitting.

---

# 9. Rendering Pipeline

Implement a proper compiler/rendering pipeline.

Do not use regular expressions as the primary template parser.

Proposed pipeline:

```text
.blade.rs source
       |
       v
     Lexer
       |
       v
     Parser
       |
       v
      AST
       |
       v
Expression Evaluation
       |
       v
    Renderer
       |
       v
   HTML Output
```

## AST

Use structured nodes for:

- Text.
- Escaped echo.
- Raw echo.
- Conditional.
- Loop.
- Include.
- Layout.
- Section.
- Yield.
- Component.
- Slot.
- Stack.
- Verbatim.

The AST must preserve source spans for diagnostics.

Example:

```rust
Node::If {
    condition: Expression::Property {
        object: "user",
        property: "active",
    },
    then_branch: vec![
        Node::Text("<h1>Welcome</h1>"),
    ],
    else_branch: None,
}
```

This is conceptual pseudocode. Design actual AST types based on the finalized grammar.

The renderer must handle nested structures correctly.

---

# 10. Laravel Rust Integration

This is a flagship feature.

Official API:

https://docs.rs/laravel-rust/latest/laravel/view/trait.Engine.html

The documented engine interface is:

```rust
pub trait Engine: Send + Sync + 'static {
    fn render(
        &self,
        template: &Template<'_>,
    ) -> Result<Html, Error>;
}
```

Verify the exact API against the framework version being targeted.

The framework provides:

- Engine.
- Template.
- Html.
- ViewConfig.
- ViewFinder.
- Template data layers.
- Embedded templates.
- View helpers.

## Integration requirements

Implement the actual Engine trait.

Register RustBlade through the real ViewConfig engine-registration mechanism.

Do not invent APIs.

The adapter must investigate and correctly handle:

- `Template::source()`
- `Template::data()`
- `Template::data_layers()`
- `Template::finder()`
- `Template::block()`
- `Template::is_plain_text()`
- `Template::session()`
- `Template::old_input()`
- `Template::debug()`
- `Template::config()`

Important requirements:

1. Do not assume templates are always filesystem-backed.
2. Respect embedded package templates.
3. Preserve shared and view-specific data precedence.
4. Respect trusted markup passed through framework APIs.
5. Do not HTML-escape plain-text email templates.
6. Implement or explicitly reject block rendering until supported.
7. Provide source-aware framework errors.
8. Avoid cross-application cache contamination.
9. Respect debug-mode template refresh.
10. Preserve existing MiniJinja functionality.

## Synchronous rendering

Laravel Rust's Engine trait is synchronous.

Therefore, the core rendering API should also be synchronous.

Do not make the core async unnecessarily.

## First integration test

The first framework proof of concept must render:

`resources/views/welcome.blade.rs`

```blade
<h1>Hello, {{ user.name }}</h1>
```

Through Laravel Rust's actual normal view workflow.

This must be an actual integration test, not a mocked Engine invocation.

Do not implement all Blade directives before this proof of concept works.

---

# 11. Standalone API

Provide a clean standalone API.

Conceptual usage:

```rust
let engine = RustBlade::new("resources/views");

let html = engine.render(
    "users.index",
    context
)?;
```

The public API should support:

- Rendering templates by logical name.
- Rendering source strings.
- Passing contexts.
- Registering helpers.
- Registering components.
- Configuring escaping.
- Configuring cache.
- Configuring template roots.
- Development reload.

Finalize exact method signatures after the core design is established.

Keep the API ergonomic.

Do not expose internal AST implementation details unnecessarily.

---

# 12. Framework Integrations

## Axum

Implement Axum integration after the core API is stable.

Provide:

- Shared engine state.
- Handler integration.
- HTML response integration.
- Error handling.
- Example application.

## Actix Web

Evaluate Actix after Axum.

Do not duplicate rendering logic.

Both integrations must use the same core renderer.

---

# 13. Security Requirements

Security is non-negotiable.

Implement:

- HTML escaping by default.
- Explicit trusted HTML output.
- Safe attribute rendering.
- Safe template path resolution.
- No arbitrary code execution.
- No unrestricted reflection.
- No unrestricted filesystem access.
- No arbitrary method execution.
- No path traversal.
- Recursive include protection.
- Resource limits for deeply nested templates.

Test malicious inputs:

```text
<script>alert(1)</script>

<img src=x onerror=alert(1)>

"><script>alert(1)</script>
```

Verify that escaped output cannot execute as HTML.

Raw output must require explicit opt-in.

Document all security implications.

Do not treat ordinary strings as trusted HTML.

---

# 14. Testing Strategy

Testing must be part of every milestone.

A milestone is not complete merely because the project compiles.

## 14.1 Unit tests

### Lexer

Test:

- Directive recognition.
- Escaped directives.
- Comments.
- Nested delimiters.
- String literals.
- HTML preservation.
- Malformed syntax.
- Verbatim blocks.

### Parser

Test:

- Nested conditionals.
- Nested loops.
- Components.
- Named slots.
- Layouts.
- Includes.
- Expression precedence.
- Invalid directive nesting.
- Unexpected closing directives.

### Evaluator

Test:

- Property lookup.
- Array indexing.
- Missing values.
- Null values.
- Boolean evaluation.
- Comparisons.
- Nested contexts.
- Loop metadata.

### Renderer

Test:

- Escaped output.
- Raw output.
- Conditionals.
- Loops.
- Includes.
- Layouts.
- Sections.
- Components.
- Slots.
- Stacks.

## 14.2 Integration tests

Create complete template fixtures for:

1. Dashboard.
2. User listing.
3. User detail.
4. Authentication layout.
5. Nested card components.
6. Forms with validation errors.
7. Email templates.
8. Reusable navigation.
9. Nested layout inheritance.
10. Component-heavy pages.

## 14.3 Security tests

Test:

- XSS.
- Path traversal.
- Malformed templates.
- Recursive includes.
- Excessive nesting.
- Resource limits.
- Untrusted raw output.
- Attribute escaping.

## 14.4 Regression tests

Every discovered bug must receive a regression test.

Do not fix a bug without adding a test that reproduces it.

## 14.5 Property-based testing

Use property-based testing and fuzzing where practical.

Test malformed and deeply nested template input.

## 14.6 Snapshot testing

Use snapshots for representative rendered HTML.

Whitespace behavior must be deliberate and documented.

## 14.7 Laravel integration tests

Test:

- Normal views.
- Shared data.
- View-specific data.
- Data precedence.
- Embedded templates.
- Session helpers.
- CSRF helpers.
- Trusted HTML.
- Plain-text rendering.
- Blocks and fragments.
- Debug mode.
- Multiple application contexts.
- Existing MiniJinja compatibility.

---

# 15. Performance and Caching

Use a two-stage rendering architecture:

1. Parse template into AST.
2. Render AST against context.

Cache compiled templates.

Requirements:

- Thread-safe caching.
- No mutable global render context.
- Development reload.
- Production caching.
- Correct invalidation.
- Bounded cache growth.
- Recursive include protection.
- Application-aware cache keys.

Do not optimize prematurely.

## Benchmarks

Benchmark:

- Plain HTML.
- Variable interpolation.
- Conditionals.
- Large loops.
- Nested components.
- Layout inheritance.
- Includes.
- Cold compilation.
- Warm rendering.

Compare with:

- MiniJinja.
- rustlavel-view.

Use equivalent template complexity and equivalent output semantics.

Publish reproducible benchmark instructions.

Never advertise performance claims without measured results.

---

# 16. Migration CLI

Implement after the core engine and syntax are stable.

Crate:

`rustblade-cli`

Proposed commands:

```bash
rustblade check ./resources/views

rustblade report ./resources/views

rustblade migrate ./resources/views --dry-run

rustblade migrate ./resources/views
```

## CLI functionality

- Scan Blade templates.
- Identify PHP-specific expressions.
- Detect unsupported directives.
- Detect embedded PHP.
- Identify custom directives.
- Identify incompatible components.
- Detect missing templates.
- Generate compatibility reports.
- Convert supported syntax.
- Preserve original files.
- Support dry-run mode.
- Provide clear diagnostics.

The CLI must never silently discard unsupported syntax.

## Migration behavior

Input:

`.blade.php`

Output:

`.blade.rs`

The migration tool must convert only syntax it understands.

It must report constructs requiring manual conversion.

Do not promise automatic conversion of arbitrary PHP application logic into Rust.

---

# 17. Developer Experience

Prioritize:

- Helpful syntax errors.
- Source file and line numbers.
- Clear runtime errors.
- Hot reload.
- Documentation.
- Example applications.
- VS Code syntax highlighting.
- Snippets.
- Template diagnostics.

Potential future features:

- Language Server Protocol.
- Template formatter.
- Template linter.
- IDE navigation.
- Go-to-component.
- Find template references.

Do not delay the engine to build IDE features.

---

# 18. Technology Choices

Proposed technology stack:

| Area | Technology |
|---|---|
| Language | Rust |
| Workspace | Cargo |
| Serialization | Serde |
| Context values | Serde-compatible values initially |
| Parser | Custom lexer and recursive-descent parser |
| Error handling | thiserror |
| Diagnostics | Source spans and structured errors |
| CLI | Clap |
| File watching | notify |
| Cache | In-memory cache initially |
| Testing | Cargo test |
| Property testing | proptest |
| Fuzzing | cargo-fuzz |
| Benchmarking | Criterion |
| Documentation | Markdown / mdBook |
| CI | GitHub Actions |

Before selecting dependencies:

- Verify maintenance status.
- Verify licensing.
- Verify compatibility with the minimum Rust version.
- Avoid unnecessary dependencies.

Investigate existing parser projects before implementing a custom parser.

---

# 19. Development Milestones

Work in strict milestone order.

Do not attempt to implement everything in one pass.

## Milestone 0 — Research and architecture

Deliver:

- `docs/RESEARCH.md`
- `docs/ARCHITECTURE.md`
- `docs/SYNTAX.md`
- `docs/COMPATIBILITY.md`
- `docs/SECURITY.md`

Acceptance criteria:

- Existing projects inspected.
- Licenses verified.
- Existing parser implementations evaluated.
- Syntax documented.
- Architecture established.
- Laravel Rust API verified.
- `.blade.rs` resolution strategy documented.
- Risks identified.

Do not begin full implementation until this milestone is complete.

## Milestone 1 — Minimal rendering engine

Implement:

- Cargo workspace.
- Core data context.
- HTML text nodes.
- Escaped variable interpolation.
- Trusted HTML representation.
- Basic rendering API.
- Source-aware errors.
- `.blade.rs` template loading.

Acceptance:

Successfully render:

```blade
<h1>Hello, {{ user.name }}</h1>
```

Test:

- Correct variable output.
- HTML escaping.
- Missing variables.
- Invalid syntax.
- Template loading.
- Extension recognition.

## Milestone 2 — Lexer, parser and expressions

Implement:

- Lexer.
- Parser.
- AST.
- Expression parser.
- Expression evaluator.
- Conditionals.
- Nested directives.
- Loops.
- Loop metadata.

Acceptance:

Render a realistic user listing with nested conditions and loops.

Malformed templates must produce useful errors.

## Milestone 3 — Includes and layouts

Implement:

- Includes.
- Layout inheritance.
- Sections.
- Yields.
- Parent sections.
- Stacks.
- Recursive include protection.

Acceptance:

A multi-page example application must share layouts and partials correctly.

## Milestone 4 — Components

Implement:

- Anonymous components.
- Properties.
- Default values.
- Default slots.
- Named slots.
- Nested components.
- Attribute bags.
- Attribute merging.
- Component registration.

Acceptance:

Render a dashboard containing nested reusable components and named slots.

## Milestone 5 — Laravel Rust integration

Implement:

- Actual Engine trait.
- ViewConfig registration.
- Template data adaptation.
- ViewFinder resolution.
- Framework helpers.
- Session integration.
- CSRF integration.
- Vite integration.
- Debug refresh.
- Embedded template handling.
- Plain-text behavior.
- Block rendering or documented limitations.

Acceptance:

A separate Laravel Rust application renders `.blade.rs` templates through its normal view workflow.

Existing MiniJinja templates continue to work.

## Milestone 6 — Standalone framework integrations

Implement Axum integration.

Evaluate Actix integration.

Provide working examples.

Acceptance:

Both integrations use the same core renderer without duplicated rendering logic.

## Milestone 7 — Migration CLI

Implement:

- Compatibility scanner.
- Dry-run migration.
- Migration reports.
- Supported syntax conversion.
- Unsupported syntax diagnostics.

Acceptance:

Run against a representative Laravel Blade fixture project and produce a correct migration report.

## Milestone 8 — Quality and release

Complete:

- Security review.
- Regression tests.
- Performance benchmarks.
- Documentation.
- Example applications.
- CI.
- Clippy.
- Formatting.
- Dependency review.
- Crates.io packaging.
- Release notes.

Do not label the project v1.0 until the compatibility and stability criteria are satisfied.

---

# 20. Continuous Integration

Set up GitHub Actions.

For every pull request:

```bash
cargo fmt --all -- --check

cargo clippy --workspace --all-targets --all-features -- -D warnings

cargo test --workspace

cargo build --workspace
```

Also include:

- Documentation checks.
- Dependency security checks.
- Platform testing where supported.
- Minimum supported Rust version checks.
- Benchmark compilation.

Document the minimum supported Rust version.

---

# 21. Documentation Requirements

The repository must contain:

- README.md
- CONTRIBUTING.md
- CHANGELOG.md
- SECURITY.md
- LICENSE-MIT
- LICENSE-APACHE

The documentation must cover:

1. Installation.
2. Quick start.
3. Rust context and data passing.
4. Expression syntax.
5. Directives.
6. Loops.
7. Layouts.
8. Components.
9. Slots.
10. Filters and helpers.
11. Security.
12. Laravel Rust integration.
13. Axum integration.
14. Migration from Laravel PHP.
15. Performance.
16. Caching.
17. Troubleshooting.
18. Compatibility matrix.

Every documented feature must have a working example or corresponding test.

All examples must use `.blade.rs`.

---

# 22. Engineering Rules

These rules are mandatory.

1. Never implement the entire project in one pass.
2. Never invent framework APIs.
3. Verify dependencies against their actual source and documentation.
4. Do not use regex as the primary template parser.
5. Do not introduce PHP execution.
6. Do not sacrifice security for compatibility.
7. Do not claim feature support without tests.
8. Avoid unnecessary abstractions.
9. Keep the public API small and coherent.
10. Avoid premature optimization.
11. Document architectural decisions.
12. Make every milestone independently testable.
13. Preserve public API compatibility once released.
14. Do not silently change documented syntax.
15. Report limitations honestly.
16. Inspect existing repositories before modifying files.
17. Never overwrite existing project files without understanding their purpose.
18. Keep `.blade.rs` as the canonical extension throughout the project.
19. Keep framework-specific functionality outside the core crate.
20. Do not confuse Laravel Blade syntax compatibility with PHP runtime compatibility.

Use small, reviewable commits where Git is available.

Maintain:

`docs/PROGRESS.md`

After every milestone record:

- Implemented features.
- Files changed.
- Tests added.
- Commands executed.
- Test results.
- Known limitations.
- Remaining work.
- Deviations from architecture.

---

# 23. Working Method

The project owner will review important architectural decisions.

For decisions that materially affect:

- Expression syntax.
- Public API.
- Component semantics.
- Compatibility.
- Security.
- Crate boundaries.

Present trade-offs and a recommendation.

Do not interrupt for trivial implementation decisions.

Use engineering judgment for routine implementation.

When working in an existing repository, inspect it before making changes.

Keep milestones small and reviewable.

---

# 24. Immediate First Task

Start with Milestone 0 only.

Do not begin full implementation.

Your first task is to:

1. Inspect all relevant existing repositories.
2. Research their source code and tests.
3. Verify their licenses.
4. Inspect the official Laravel Rust view architecture.
5. Confirm how `.blade.rs` can be registered and resolved.
6. Compare existing expression languages.
7. Identify gaps.
8. Propose the final RustBlade syntax.
9. Produce the architecture.
10. Produce the milestone plan.

Create the research and architecture documents.

Then present the findings to the project owner for review.

Do not proceed to Milestone 1 without approval.

---

# 25. Definition of Success

RustBlade should ultimately provide:

- Familiar Blade-inspired syntax.
- Rust-native expressions.
- Rich components and slots.
- Layout inheritance.
- Includes and stacks.
- Safe HTML rendering.
- Standalone rendering.
- First-class Laravel Rust integration.
- Axum integration.
- Migration diagnostics.
- Excellent documentation.
- Comprehensive testing.
- Reproducible performance benchmarks.

The project should be useful independently, not merely as a Laravel Rust plugin.

It should be possible to install the core crate in an ordinary Rust application and use it without Laravel.

The Laravel Rust adapter should make integration feel native.

The migration CLI should help existing Laravel developers understand what can and cannot be migrated automatically.

## Final product principle

**Familiar Blade Experience. Native Rust Underneath.**

Build a reliable, maintainable and genuinely useful open-source project rather than optimizing for the number of features implemented in the shortest amount of time.