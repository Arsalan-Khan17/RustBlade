# RustBlade Architecture

**Status:** Approved 2026-12-02 (Milestone 0). Type and method names are indicative; they are finalised in the milestone that implements them (spec §11).

---

## 1. Principles

1. One renderer. Standalone use, Laravel Rust, Axum and Actix all call the same `rustblade` render path; adapters only translate data, templates and errors.
2. Synchronous core. Laravel Rust's `Engine::render` is synchronous, and so is RustBlade.
3. No global mutable state. Every render gets its own state, and caches are owned by an engine instance.
4. A hand-written lexer and recursive-descent parser. No regex parsing.
5. Trusted HTML is a type, not a convention.
6. Every failure is loud and located: template, line, column, chain.

## 2. Workspace layout

```text
rustblade/
├── Cargo.toml                 # workspace, resolver = "3"
├── crates/
│   ├── rustblade-core/        # no framework deps; deps: thiserror (+ serde, optional)
│   │   └── src/{lexer,parser,ast,expression,evaluator,diagnostics}/
│   ├── rustblade/             # public engine API; deps: rustblade-core, serde
│   │   └── src/{engine,renderer,context,components,layouts,loader,cache}.rs
│   └── rustblade-laravel/     # deps: rustblade, laravel-rust (0.2)
│       └── src/{engine,provider,views,helpers}.rs
├── examples/{basic,components,laravel-rust}/
├── tests/{fixtures,parser,rendering,components,security,integration}/
├── docs/
└── benches/
```

`rustblade-axum` and `rustblade-actix` were added in Milestone 6, and `rustblade-cli` in Milestone 7.

### MSRV and edition

| Crate | Edition | MSRV | Reason |
|---|---|---|---|
| rustblade-core, rustblade | 2024 | **1.85** (proposed) | edition 2024 minimum; the planned deps need ≤ 1.85 (thiserror 1.77, serde_json 1.71, indexmap 1.85) |
| rustblade-laravel | 2024 | **1.99** | forced by `laravel-rust` (0.1.4 and 0.2.0: `rust-version = "1.99"`) |
| rustblade-cli (M7) | 2024 | 1.85 | clap 4.6 needs 1.85 |

CI runs an MSRV job for 1.85 with `-p rustblade-core -p rustblade`, and the full workspace on stable. The policy for raising them is A11 (§6). Dev-dependencies (proptest 1.88, criterion 1.86) are excluded from the MSRV job's test step.

## 3. Pipeline

```text
source (&str) ──► Lexer ──► tokens with spans ──► Parser ──► Template AST (+ expression ASTs, spans)
                                                         │
                                          cache: Arc<CompiledTemplate>
                                                         │
context (Value) + helpers + loader ──► Renderer (AST interpreter, per-render state) ──► String
```

### 3.1 Lexer (`rustblade-core::lexer`)

- Works on byte offsets into the source. Tokens borrow the source (`&'src str`) and carry a `Span { start: u32, end: u32 }`. Line and column are computed lazily from a line-start index.
- **Modes:** text, echo, raw echo, comment, directive name, directive arguments, verbatim, component tag.
- **Expression regions** (echo bodies, directive arguments, `:attr` values) are scanned by a string- and bracket-aware scanner that only finds where the region ends. The expression parser then re-lexes that region.
- **Directive recognition** follows SYNTAX §1. The lexer consults a `DirectiveSet` (built in, plus registered names), so unknown `@words` stay text.

### 3.2 Parser (`rustblade-core::parser`, `ast`)

- Recursive descent over tokens. Block directives are paired into a tree (`If { branches, else }`, `Foreach { .. }`, `Section { .. }`, `Component { .. }`).
- Mismatched or unexpected closers produce errors that point at both the opener and the closer.
- **Tolerant mode** collects multiple errors and recovers at the next directive or closing tag (used by `rustblade check`). **Strict mode** (rendering) stops at the first error.
- Parse-time validation:
  - `@extends` only at top level, at most once;
  - `@empty` without arguments only inside `@forelse`;
  - `@break`/`@continue` only inside loops (or `@switch` for `@break`);
  - `@parent` only inside `@section`;
  - `@props` only once.
- **Nesting limits** guard against stack exhaustion from hostile input: 256 nested blocks, and expressions 128 levels deep.

AST sketch (indicative):

```rust
pub enum Node {
    Text(Span),
    Echo { expr: Expr, raw: bool, span: Span },
    If { branches: Vec<(Expr, Vec<Node>)>, otherwise: Option<Vec<Node>>, span: Span },
    Foreach { subject: Expr, key: Option<Ident>, value: Ident, body: Vec<Node>, empty: Option<Vec<Node>>, span: Span },
    Switch { .. }, Break { when: Option<Expr> }, Continue { when: Option<Expr> },
    Include { kind: IncludeKind, name: Expr, data: Option<Expr>, span: Span },
    Extends { name: Expr, span: Span },
    Section { name: Expr, body: SectionBody, span: Span },   // block | inline | show
    Yield { name: Expr, default: Option<Expr> }, Parent,
    Push { stack: Expr, body: Vec<Node>, mode: PushMode }, Stack { name: Expr }, Once { body: Vec<Node> },
    Component { name: ComponentName, attrs: Vec<Attr>, slots: Vec<Slot>, default_slot: Vec<Node>, span: Span },
    Props { .. }, Aware { .. }, Fragment { name: Expr, body: Vec<Node> },
    AttrDirective { kind: AttrKind, expr: Expr },             // @class @style @checked ...
    Directive { name: Ident, args: Vec<Expr>, span: Span },   // registered/framework directives
}

pub enum Expr {
    Literal(Literal), Var(Ident), Get { object: Box<Expr>, key: Ident, optional: bool },
    Index { object: Box<Expr>, index: Box<Expr> }, Call { helper: Ident, args: Vec<Expr> },
    Method { object: Box<Expr>, method: Ident, args: Vec<Expr> },
    Unary { op: UnOp, expr: Box<Expr> }, Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr> },
    List(Vec<Expr>), Map(Vec<(MapKey, Expr)>),
}   // every variant carries a Span
```

The AST is **not** public API in 0.x. It is exposed to the CLI through a `#[doc(hidden)]` module until it stabilises.

### 3.3 Values (`rustblade-core::value`)

```rust
pub enum Value {
    Null, Bool(bool), Int(i64), Float(f64),
    Str(Arc<str>), List(Arc<[Value]>), Map(Arc<Map>),       // Map preserves insertion order
    Html(Html),                                              // trusted markup
    Builtin(Arc<dyn BuiltinObject>),                          // loop, attribute bag, slot (sealed)
}
```

- `Arc` sharing makes cloning a value O(1), which avoids rustlavel-view's clone-per-lookup cost. Lookups return `&Value` wherever possible.
- `BuiltinObject` is a **sealed** trait, so applications cannot add method-bearing objects. That closes the reflection door (SECURITY §5).
- **Serde ingestion:** a custom `serde::Serializer` builds `Value` directly. It recognises serde_json's `arbitrary_precision` number token (`$serde_json::private::Number`) and parses it, because Laravel Rust turns that feature on (RESEARCH §1.1, trap 1). A `From<&serde_json::Value>` impl (feature `serde_json`) converts through the `Number` API.

### 3.4 Renderer (`rustblade::renderer`)

- Interprets the AST against a **scope stack**: globals → template data → include data → loop frames. The render state holds the section map, stacks, once-keys, the frame chain and resource counters.
- **Output buffer with deferred stack slots:** `@stack` writes a placeholder segment, filled after the outermost render completes (SYNTAX §5.8).
- **Layout algorithm:**
  1. Render the child. Sections are recorded; other output is printed, before the layout's, as in Blade.
  2. Resolve `@extends`, then render the parent with the recorded sections; `@parent` is resolved at that point.
  3. Repeat up the chain. Cycle detection uses the set of templates in the chain.
- **Fragments:** render normally with a "capture only fragment X" flag. Output is discarded except for fragment X, which is returned. Layouts and sections are still evaluated, so the fragment sees the same data as a full render.
- **Components:** resolve the name (registered Rust components first, then the loader). Evaluate attributes in the caller's scope, render slots in the caller's scope to `Html`, then render the component template in a fresh scope (props, attributes, slots, globals, and the `@aware` chain).
- **Resource limits** (configurable, all fail with a located error):

| Limit | Default |
|---|---|
| render depth (includes + components + layouts) | 64 |
| output size | 32 MiB |
| loop iterations per render | 1,000,000 |

These defaults are proposals with no measured basis yet. They are set to be far above legitimate pages and are revisited with benchmark data in M8.

### 3.5 Loading and resolution (`rustblade::loader`)

```rust
pub trait Loader: Send + Sync {
    fn load(&self, name: &ViewName) -> Result<Source, LoadError>;   // Source { text, path_for_messages, version }
}
```

- `ViewName::parse` applies **the same rules as Laravel Rust's `ViewFinder`** (verified in RESEARCH §1.1):
  - dots are directories;
  - an optional explicit `.blade.rs` suffix is allowed;
  - each part must be non-empty, must not start with `.`, and must not contain `/`, `\` or `:`;
  - an optional `namespace::` prefix is allowed.

  Standalone and framework resolution therefore agree, and the CLI uses the same type.
- `FileSystemLoader`: an ordered list of roots (first match wins) plus namespaces (`vendor/<ns>` override, then the namespace root). Resolved paths are canonicalised and must stay inside their root, which rejects symlink escapes. This is stricter than Laravel Rust, and the difference is documented.
- `MemoryLoader`: for tests, embedded templates and `render_source`.
- Only `.blade.rs` is registered. `.blade.php` is never loaded at runtime (spec §4).

### 3.6 Caching (`rustblade::cache`)

- Key: `(loader identity, ViewName)`. Value: `Arc<CompiledTemplate>` plus the `Source.version` (mtime and length for files; constant for embedded files).
- **Production:** templates are parsed once and kept in a bounded LRU (default 1,024 entries). They can be cleared explicitly with `engine.clear_cache()`.
- **Development (`reload(true)`):** a cheap mtime/length check before each use, re-parsing only changed files. There is no `notify` dependency, which is simpler and portable, and works on network filesystems where file-watch events are unreliable.
- Thread safety: `RwLock`, with templates compiled outside the lock (as in MiniJinja-in-Laravel), and double-checked on insert.

## 4. Public API (indicative)

```rust
let engine = RustBlade::builder()
    .root("resources/views")
    .namespace("billing", "vendor/billing/views")
    .helper("upper", |s: &str| s.to_uppercase())
    .component("user-card", UserCard)
    .reload(cfg!(debug_assertions))
    .build()?;

let html: String = engine.render("users.index", &context! { users, title => "Users" })?;
let html: String = engine.render_source("<p>{{ name }}</p>", &context! { name => "Ada" })?;
let html: String = engine.render_fragment("users.index", "results", &ctx)?;
```

- `rustblade::Html::trusted(String)` marks trusted markup. It is the only public constructor of `Value::Html`.
- `rustblade::Error` is a structured error (kind, message, template, path, span, chain) whose `Display` shows a source excerpt.

## 5. Laravel Rust adapter (`rustblade-laravel`)

Every API named here was verified in `laravel-rust` 0.1.4 / `rust-framework@a748eb4f` (RESEARCH §1.1), and again for 0.2.0 (2026-12-05): its only breaking change is the `migrations!` macro, which the adapter doesn't use, and the adapter's tests pass unchanged.

```rust
pub struct RustBladeServiceProvider;
impl laravel::foundation::ServiceProvider for RustBladeServiceProvider {
    fn register(&self, app: &mut laravel::container::Registrar) {
        app.views().engine("blade.rs", BladeEngine::new());
    }
}
// or in the app: .with_views(|views, _| { views.engine("blade.rs", rustblade_laravel::BladeEngine::new()); })

impl laravel::view::Engine for BladeEngine {
    fn render(&self, template: &laravel::view::Template<'_>) -> laravel::Result<laravel::view::Html> { … }
}
```

How each requirement in spec §10 maps to the design:

| Requirement | Design |
|---|---|
| Not filesystem-only | The root template comes from `template.source()`. Referenced templates come from `template.finder().find_with(name, &["blade.rs"])` → `ViewFile::contents()`, through a `FinderLoader: Loader`. The adapter never uses `std::fs`. |
| Embedded package views | `ns::name` passes straight to the finder, which handles `vendor/<ns>` overrides and `embed!`ed files. |
| Data precedence | Build globals from `data_layers()`: shared < request < view, then `markup` as `Value::Html`. `template.data()` is never used, because it flattens markup to strings. |
| Trusted markup | `with_html` markup becomes `Value::Html`. `laravel::view::Html` in ordinary data stays a string, as the framework documents. |
| Plain-text email | `is_plain_text()` → escaping disabled for this render (a per-render flag, never a cached global). |
| Blocks | `block() = Some(name)` → `render_fragment`. If the template has no such fragment, the error names it. Until M5 lands fragments, the adapter returns an error, as the `Engine` docs require. |
| Source-aware errors | `rustblade::Error` → `TemplateError::new(msg, path).line(l).contents(src).caused_by(e)`, using the path and contents of the template that actually failed (an include or component), not just the root. |
| No cross-app cache contamination | Caches keyed by `Weak<ViewFinder>` pointer identity, pruned when `strong_count() == 0` (same scheme as the built-in MiniJinja engine). |
| Debug refresh | `template.debug()` → bypass the parse cache entirely. |
| MiniJinja unaffected | Only the `blade.rs` extension is registered. `.html` views keep MiniJinja. When `x.blade.rs` and `x.html` both exist, the most recently registered engine's extension wins (`ViewConfig::engine` inserts at the front). This is documented, and covered by a test. |
| Helpers | Registered per render with access to `template.session()`, `old_input()` and `config()`: `@csrf`/`csrf_field`/`csrf_token` (`Session::token`), `old` (view input, then `Session::old`), `@error` (`errors`/`form_errors` from the layers), `@session`, `@vite`/`vite_react_refresh` (`laravel::view::vite`), `url`, `route`, `vendor_asset`, `csp_nonce`, `@js` (`laravel::view::js`), `app_name`, `app_url`. |
| Attribute interop | Conversion between RustBlade attribute bags and `laravel::view::Attributes`. |

**Known limitations (documented, not worked around):**

- An external engine can't detect `Format::TextVersion` (`Template::format()` is `pub(crate)`), so mail text versions render as HTML, which the framework then converts to text.
- `route('name')` can't look a name up in Laravel Rust's route table: name-based lookup is internal to the framework. Since 0.4 the application maps Blade's names to its handlers (`RouteHandlers`), and the URL comes from Laravel Rust's public `laravel::url::route` (SYNTAX §5.10). A public lookup was proposed upstream (laravel/rust-framework#901) and closed without merging, so the mapping stays.

**As built (M5):**

- The adapter builds one RustBlade engine per application, keyed by `Weak<ViewFinder>`, extension and debug flag; in debug mode the engine's cache is off.
- Shared and request data go into the render's shared layer, which components see; the view's data and `with_html` markup go into its data layer.
- Helpers are registered per render through `RenderRequest`.
- Errors become `TemplateError`s carrying the failing file's path, line and full source.

**First integration test (M5 gate)** — the pattern is copied from the framework's own `tests/view_engines.rs`:

```rust
let root = TempDir::with_files("welcome", &[("resources/views/welcome.blade.rs", "<h1>Hello, {{ user.name }}</h1>")]);
let app = Application::configure()
    .replace_env(Env::from_iter([("APP_BASE_PATH", root.to_str().unwrap())]))
    .with_providers(|p| { p.add(RustBladeServiceProvider); })
    .with_routing(|r, _| r.routes(|route| { route.get("/", || async { view("welcome", data! { user => User { name: "Taylor" } }) }); }))
    .create();
app.get("/").await.assert_ok().assert_see_html("<h1>Hello, Taylor</h1>");
```

`TempDir::with_files` is a helper from the framework's own test-support module (`tests/support`). It is not public API, so RustBlade writes an equivalent helper. The other calls (`Application::configure`, `replace_env`, `with_providers`, `with_routing`, `assert_see_html`) are used exactly as in `tests/view_engines.rs`.

It runs through the real router, `View::into_response`, `Views::find` and the `ViewFinder`, with no mocked `Engine` call. A sibling test proves that an `.html` MiniJinja view in the same app still renders.

## 6. Decisions recorded (ADR summary)

| # | Decision | Reason |
|---|---|---|
| A1 | Interpret an AST; no code generation | hot reload, embedded templates, simplicity; MiniJinja and rustlavel-view show this is fast enough. To be measured in M8. |
| A2 | Own `Value` type with `Html` variant | trusted-HTML discipline end-to-end |
| A3 | Write the parser from scratch; do not depend on blade-parser.rs | it has no licence, flat directives, PHP-specific string rules (RESEARCH §1.5) |
| A4 | Mirror Laravel Rust's view-name rules in `ViewName` | identical resolution in standalone, framework and CLI use |
| A5 | mtime polling instead of `notify` | fewer deps, works everywhere, cost is one `stat` per used template in dev only |
| A6 | Sealed built-in objects; helpers in a separate call namespace | no reflection; data can't shadow helpers |
| A7 | Deferred `@stack` placeholders | pushes from anywhere in the render are honoured |
| A8 | Split MSRV (1.85 core / 1.99 adapter) | the core stays usable on older toolchains |
| A9 (R-3, 2026-12-03) | `rustblade-core` is internal; `rustblade` re-exports what applications use | stabilising the AST would freeze every parser change; versioned in lock-step with `rustblade` |
| A10 (R-4, 2026-12-03) | Adapters are versioned with their framework; `rustblade` and `rustblade-cli` go to 1.0 alone | axum, actix-web and laravel-rust types are in the adapters' APIs (`docs/API.md`), so their major releases would otherwise force a RustBlade major release |
| A11 (R-5, 2026-12-03) | MSRV policy: never newer than the stable Rust of six months before a release; raised only in a minor release and listed in the changelog. Adapters follow their framework's MSRV | users on slightly older toolchains keep working; raises stay deliberate |
| A12 (D-10, 2026-12-03) | Functions on values are Rust std methods and `format!`; no PHP-named helpers | templates behave as the same Rust code would (SYNTAX §3.8) |
| A14 (R-8, 2026-12-04) | Opt-in compiled templates: `#[derive(Template)]` (crate `rustblade-macros`) turns `.blade.rs` into Rust at build time, reusing `rustblade-core`'s lexer; includes and layouts are inlined | arbitrary Rust in `{{ }}` needs compilation (an interpreter or LSP can't run Rust); the runtime engine stays the default for hot reload and framework view loading (`docs/COMPILED.md`) |
| A13 (0.2, 2026-12-03) | `Map` is RustBlade's own struct, not an `indexmap` alias | the storage can change without breaking callers; `docs/API.md` lists the public API, generated and checked in CI |

## 7. Risks

| ID | Risk | Mitigation |
|---|---|---|
| R1 | Multi-dot extension `blade.rs` is supported by `ViewFinder` code, but no upstream test covers it | M5's first test proves it; if it ever breaks, report upstream |
| R2 | `laravel-rust` is pre-1.0 (0.1.x during research, 0.2 since 2026-12-05) | depend on the current minor version (`0.2`); adapter kept thin |
| R3 | Text-version emails indistinguishable | documented limitation; raise an upstream issue requesting a public `format()` |
| R4 | `serde_json` `arbitrary_precision` via feature unification | custom serializer handles the token; regression test with the feature on |
| R5 | Strict semantics (D-1, D-3) add migration friction | per-engine opt-outs; the CLI reports affected spots |
| R6 | **`.rs` suffix tooling collisions:** editors highlight templates as Rust; GitHub Linguist counts them as Rust; blanket `rustfmt **/*.rs` hooks would fail on them | ship `.gitattributes` (`*.blade.rs linguist-language=Blade`), a VS Code language contribution (`editors/vscode`, 0.6), and document "keep templates out of `src/`" |
| R7 | Expectations of full Blade parity | COMPATIBILITY.md is the single source of truth; no claims without tests |
| R8 | Hostile templates exhausting the stack or memory | parser nesting caps, render depth, output and iteration limits; fuzzing in M8 |

## 8. Milestone plan

| M | Scope | Acceptance (tests that must pass) |
|---|---|---|
| 0 | Research, architecture, syntax, compatibility, security docs | owner review and sign-off of D-1…D-9 and A1…A8 |
| 1 | Workspace; `Value` + serde ingestion; lexer for text, `{{ }}`, `{!! !!}`, `{{-- --}}`; minimal expressions (identifiers, `.`, `[int/string]`); `Html`; `ViewName` + `FileSystemLoader` + `MemoryLoader`; `RustBlade::render` / `render_source`; located errors | renders `<h1>Hello, {{ user.name }}</h1>`; XSS payloads escaped; missing variable is a located error; invalid syntax is a located error; `users.index` → `users/index.blade.rs`; traversal names rejected; `.blade.php` not loaded |
| 2 | Full lexer and parser, expression grammar (SYNTAX §3), conditionals, loops with full `loop`, `@class`/`@style`/`@checked`…, `@json`/`@js`, verbatim/escapes, whitespace rule | user-listing fixture with nested loops and conditions (snapshot); precedence table tests; malformed templates produce errors that point at opener and closer |
| 3 | Includes (all forms), layouts (`@extends`/`@section`/`@yield`/`@parent`/`@show`/`@hasSection`/`@sectionMissing`), stacks, `@once`, depth limits, cache + reload | multi-page fixture app sharing layout and partials; recursive include stops at the limit with the chain shown |
| 4 | Components: anonymous, self-closing, nested, `@props`, slots, named slots, attribute bags and merging, forwarding, namespaces, dynamic, `@aware`, Rust-registered | dashboard fixture with nested components and named slots (snapshot) |
| 5 | `rustblade-laravel`: Engine, provider, finder loader, data layers, helpers, session/CSRF/Vite, debug refresh, fragments, plain text | §5 integration test through a real `Application`; MiniJinja `.html` still renders; the §14.7 test list |
| 6 | `rustblade-axum` (+ Actix evaluation) | example app; no rendering logic outside `rustblade` |
| 7 | `rustblade-cli`: check/report/migrate --dry-run/migrate | correct report on a representative `.blade.php` fixture project |
| 8 | Security review, fuzzing, benchmarks vs MiniJinja and rustlavel-view, docs, CI, packaging | release checklist |
