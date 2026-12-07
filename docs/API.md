# Public API

What each crate promises, and the complete list of its public items.

**Examples:** every public item of `rustblade`, including what it re-exports from `rustblade-core`, has an example in its documentation (0.6). The examples run as doctests. CI's `public-api` job runs `scripts/count-examples.py` on rustdoc's JSON and fails if an item has none. The listings in `docs/api/` are generated with [`cargo public-api`](https://github.com/cargo-public-api/cargo-public-api) (`-sss`: items only, no blanket or auto-trait impls). CI regenerates them and fails if they differ, so they always match the code. A change to a listing in a pull request is a change to the API, and it is reviewed as one.

To regenerate (needs nightly Rust for rustdoc JSON):

```sh
cargo install --locked cargo-public-api@0.53.0
for c in rustblade rustblade-axum rustblade-actix rustblade-laravel rustblade-cli rustblade-core rustblade-macros; do
    cargo +nightly public-api -p $c -sss > docs/api/$c.txt
done
```

## What each crate promises

| Crate | Listing | Promise |
|---|---|---|
| `rustblade` | [`api/rustblade.txt`](api/rustblade.txt) (264 lines) | **The API.** Breaking changes follow semver: a new minor version in 0.x, a new major version from 1.0. `cargo semver-checks` runs in CI against the latest release. |
| `rustblade-axum` | [`api/rustblade-axum.txt`](api/rustblade-axum.txt) | Versioned with its framework (R-4): it exposes `axum::response::Html`, so an axum major release is a breaking release of this crate. |
| `rustblade-actix` | [`api/rustblade-actix.txt`](api/rustblade-actix.txt) | The same, for actix-web (`HttpResponse`, `ResponseError`, `http::StatusCode`). |
| `rustblade-laravel` | [`api/rustblade-laravel.txt`](api/rustblade-laravel.txt) | The same, for `laravel-rust` (`ServiceProvider`, `view::Engine`, `Template`, `serde_json::Value`). |
| `rustblade-cli` | [`api/rustblade-cli.txt`](api/rustblade-cli.txt) | **The command** is the interface: subcommands, flags, exit codes and `--json` output. The library exists for the binary and its tests, and may change in any release. |
| `rustblade-macros` | [`api/rustblade-macros.txt`](api/rustblade-macros.txt) | `#[derive(Template)]` and its `#[template(path, source, root)]` attribute are the interface, used through `rustblade`'s `derive` feature. The code it generates calls `rustblade::compiled`'s hidden items, which may change between versions; the two crates move in lock-step. |
| `rustblade-core` | [`api/rustblade-core.txt`](api/rustblade-core.txt) | **Internal** (R-3). `rustblade` re-exports what applications use. The rest, including the AST, may change in any release. The version moves in lock-step with `rustblade`. |

## Dependencies in the public API

- `rustblade` exposes only `serde`'s `Serialize`, `Serializer` and `ser::Error` (serde 1.x), through `render` and `to_value`, which take any `Serialize` data. Nothing else external: `Map` is RustBlade's own type (0.2) rather than an `indexmap::IndexMap` alias, so the storage can change without breaking callers.
- The adapters expose their framework's types, listed above.

## Rules for changing the API

- **Enums that may grow are `#[non_exhaustive]`:** `Value`, `ErrorKind`, `LoadError`, `RawOutput`, `Escape` and `Node`.
- **The fields of `LoadError`'s variants are not `#[non_exhaustive]`**, on purpose: custom `Loader`s construct them. Adding a field to one of them is a breaking change.
- **New trait methods get default implementations**, so existing implementations keep compiling. This covers `Component` and `Loader`.
- **New builder options are new methods**, never new required parameters. This covers `Builder` and `RenderRequest`.
- **Template-language changes count as API changes even though no Rust signature changes.** Examples are D-10's removal of `upper`, `lower`, `length` and `number_format`. They are listed under "Changed (breaking)" in `CHANGELOG.md`, because `cargo semver-checks` can't see them.

## Breaking changes in 0.2

`cargo semver-checks` against 0.1.0 reports no Rust API break for `rustblade`. The changes it can't see are:

- **`Map`** changed from a type alias of `indexmap::IndexMap<Arc<str>, Value>` to a RustBlade struct.
  - It has `new`, `with_capacity`, `len`, `is_empty`, `get`, `get_mut`, `contains_key`, `insert`, `remove`, `iter`, `iter_mut`, `keys`, `values`, `Index<&str>`, `Extend`, `FromIterator` and `IntoIterator`.
  - `IndexMap`'s other methods, such as `entry`, `shift_remove` and `get_index`, are gone.
  - `insert` takes any `Into<Arc<str>>` key, so `map.insert("name", value)` works, but `map.insert("name".into(), value)` is now ambiguous.
- **Template functions (D-10):** see `CHANGELOG.md`.
