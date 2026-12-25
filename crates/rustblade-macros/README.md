# rustblade-macros

The `view!` and `#[derive(Template)]` macros for [RustBlade](https://crates.io/crates/rustblade)'s compiled templates. They turn a `.blade.rs` template into Rust at build time, so `{{ }}` takes any Rust expression.

**Use them through `rustblade`**, with its `derive` feature, which re-exports them next to the `Template` trait and the runtime support they call:

```toml
[dependencies]
rustblade = { version = "1.0.0-rc.1", features = ["derive"] }
```

```rust,ignore
let html = rustblade::view!("users.index", users = &users);
```

See [`docs/COMPILED.md`](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/COMPILED.md) for what compiled templates support.

## License

MIT or Apache-2.0, at your option.
