# rustblade-macros

The `#[derive(Template)]` macro for [RustBlade](https://crates.io/crates/rustblade)'s compiled templates.

**Use it through `rustblade`**, with its `derive` feature, which re-exports the macro next to the `Template` trait:

```toml
[dependencies]
rustblade = { version = "0.2", features = ["derive"] }
```

See [`docs/COMPILED.md`](https://github.com/Arsalan-Khan17/RustBlade/blob/main/docs/COMPILED.md) for what compiled templates support.

## License

MIT or Apache-2.0, at your option.
