# Security review brief

This brief is for someone reviewing RustBlade's security who didn't write it. It says what to review, what RustBlade promises, where each promise is enforced, what has already been found, and how to run everything. It should take about an hour to read and set up, and leave the rest of your time for the review itself.

RustBlade is a Rust implementation of Laravel's Blade templates. It has two modes:
- **runtime templates**, interpreted at render time (`RustBlade::render`);
- **compiled templates**, turned into Rust at build time by a procedural macro (`view!`, `#[derive(Template)]`).

## 1. What we ask

1. **Try to break the promises in section 3.** Each one should hold for any data an attacker controls.
2. **Report what you find, including "checked and sound".** Knowing what you looked at, and how, is as useful as the findings.
3. **Say how each finding was established:**
   - **run**: you rendered a template and saw the output;
   - **read**: you followed the code;
   - **AI-suggested**: a tool or AI model proposed it. Say whether a person then confirmed it by running or reading.

**Using AI tools is fine; please say so.** RustBlade was written, and its earlier reviews were done, largely by Claude (Anthropic's model). A review that only repeats that process will share its blind spots. So, if you use AI:
- **Check some areas by hand.** We'd most like hand checks of section 3's promises 1, 2 and 5.
- **Vary the approach.** Ask questions the code's own documentation doesn't suggest, or use other tools or models.
- **Confirm before reporting.** Run or read each finding before reporting it as real.

## 2. The threat model

| Who or what | Trusted? |
|---|---|
| Template authors (`.blade.rs` files) | **Trusted**, like the application's own code, but a template must not be able to read files, the environment, or anything it wasn't given. |
| Data passed to templates | **Untrusted.** Any string, map key or number may come from an attacker. |
| View names from requests (`@include(name)` with `name` from data) | **Untrusted.** They must not reach outside the template directories. |
| Template source written by end users (a CMS) | **Not supported.** Limits reduce the risk; no isolation is promised. |

Compiled templates are Rust code the application's developers wrote. Their template-author trust is the same; they have no runtime resource limits.

Full model: `docs/SECURITY.md` §1.

## 3. The promises, and where they are enforced

Paths are relative to the repository root. Function names are given rather than line numbers, so they stay correct.

| # | Promise | Runtime | Compiled |
|---|---|---|---|
| 1 | **`{{ }}` escapes** `& < > " '` in element content and quoted attributes | `escape_html` in `crates/rustblade-core/src/html.rs`; `Renderer::write_value` in `crates/rustblade/src/renderer.rs` | `Echo` and the `EchoHtml`/`EchoDisplay` traits in `crates/rustblade/src/compiled.rs`; the macro emits them (`Generator::escaped` in `crates/rustblade-macros/src/lib.rs`) |
| 2 | **`{!! !!}` prints only trusted HTML** (`Html`), never a plain string | `Renderer::write_value` (`RawOutput`) | the `IsHtml` trait in `compiled.rs`: a string doesn't compile |
| 3 | **`@json` and `@js` are safe inside `<script>` and event attributes** (`@js` in double-quoted ones only; single quotes are a documented limitation since 0.7.1) | `to_json`, `to_js` in `crates/rustblade-core/src/json.rs` | the same functions |
| 4 | **Attribute bags** (`{{ attributes }}`, `merge`, `class`, `style`) escape values; names from data can't inject markup | `AttributeBag::to_html`, `is_attribute_name`, `merge` in `crates/rustblade-core/src/component.rs` | `IsHtml for Attributes`, `join_css` in `compiled.rs` |
| 5 | **Components and `@each` views can't read the caller's variables** | the renderer gives a component only its props, attributes and slots (`Renderer::component_body` in `renderer.rs`) | `Generator::rewrite` (name check) and `Generator::shadows` (caller variables shadowed with `compiled::HiddenCallerVariable`) in the macro |
| 6 | **View names can't leave the template directories** | `ViewName::parse`, `valid_part` and `FileSystemLoader::load` (canonicalised, must stay inside its root) in `crates/rustblade/src/loader.rs` | `Expander::valid_name` in the macro. `path =` and `root =` are Rust code and aren't confined, by design (`docs/COMPILED.md`, "Safety"). |
| 7 | **`@can`, `@auth` and the rest can't be forged by data** | the gate comes only from the render's shared data: `Layered`'s `gate` field in `crates/rustblade/src/helpers.rs`, set in `render` in `renderer.rs` | `gate_test` in `compiled.rs`, on the `__gate` variable the application passes to `view!` |
| 8 | **Stack and `@parent` markers can't be forged by data** | stacks and `@parent` are pieces in the output, not strings (`Piece` in `renderer.rs`) | byte offsets in `Buffer` (`compiled.rs`) |
| 9 | **Renders are bounded:** nesting, loop iterations, output size, template size; limits fail loudly | `Renderer::nodes_inner`, `Renderer::flatten` and the loop counter in `renderer.rs`; the parser's nesting caps in `crates/rustblade-core/src/parser` | none, by design |
| 10 | **`route()` keeps parameters inside the URL** | `Routes::url`, `rawurlencode`, `encode_parameter` in `crates/rustblade/src/routes.rs` | the same, through `compiled::route` |

Known limits that aren't promises (`docs/SECURITY.md` §3):
- an unquoted attribute (`title={{ x }}`) isn't safe;
- `javascript:` URLs pass HTML escaping;
- user CSS isn't safe in `style`.

## 4. Already found

- **`docs/SECURITY.md` §13:** the 0.1 review.
- **`docs/SECURITY.md` §15:** the 0.7 review. 14 findings: 8 fixed with regression tests, 6 documented.

Please check that the fixes hold. The two medium findings were:
- gate forgery through `__gate` in data;
- attribute names from a data map printed raw.

## 5. Out of scope

- **Laravel Rust's own code**, and the Axum and Actix adapters' web servers. The adapters themselves are in scope, but they are thin.
- **The `rustblade` command (`rustblade-cli`).** It runs on a developer's own files (`docs/SECURITY.md` §11). Review it if you have time.
- **Denial of service by a template's author**, such as a template that loops a million times on purpose. That's within the limits by design.

## 6. Running things

**Requirements:** Rust 1.85 or later, with the `derive` feature for compiled templates. Docker works too: the commands below run in `rust:1`.

```sh
# Every test: unit, integration, doctests (including compile_fail checks).
cargo test --workspace --all-features

# The XSS browser tests: render the pages, then load them in three browsers.
RUSTBLADE_BROWSER_PAGES=$PWD/target/browser-pages cargo test -p rustblade --features derive --test browser_pages
cd tests/browser && npm ci && npx playwright install --with-deps
RUSTBLADE_BROWSER_PAGES=$PWD/../../target/browser-pages npx playwright test

# Fuzzing (nightly): targets parse, expression, render, escape, view_name, migrate.
cd fuzz && cargo +nightly fuzz run render -- -max_total_time=300
```

**Quickest way to try an attack:** a scratch crate depending on `rustblade = { path = "<checkout>/crates/rustblade", features = ["derive"] }`:

```rust
use rustblade::{RustBlade, context};

let engine = RustBlade::builder().build();
let payload = "\"><script>alert(1)</script>";
println!("{}", engine.render_source("<div title=\"{{ x }}\"></div>", &context! { x => payload })?);
```

For compiled templates, use `rustblade::view!(source = "…", x)` or `#[derive(rustblade::Template)]` with `#[template(source = "…")]`. `MemoryLoader` holds several runtime templates (layouts, components) without files.

## 7. Reporting

- **A vulnerability:** report it privately through GitHub (**Security** tab → **Report a vulnerability**), as the root `SECURITY.md` says.
- **Everything else:** a written report to the maintainer.

For each finding, please give:
- **severity:** high, medium, low or informational, with your reasoning in the threat model above;
- **a minimal reproducer:** template, data and the Rust call;
- **the output you observed**;
- **the code responsible**;
- **how it was established:** run, read or AI-suggested (section 1).

Then list the areas you checked and found sound, and how.

The findings will go into `docs/SECURITY.md` with your name, if you agree, and each will be fixed or documented before 1.0.
