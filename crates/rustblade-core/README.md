# rustblade-core

The language core of [RustBlade](https://crates.io/crates/rustblade): lexer, parser, AST, expression language, evaluator, values and diagnostics.

**This crate is internal. Depend on [`rustblade`](https://crates.io/crates/rustblade) instead.**

- `rustblade` re-exports the types applications use: `Value`, `Map`, `Html`, `AttributeBag`, `Slot` and `escape_html`.
- Everything else here, in particular the AST, may change in any release.
- The version moves in lock-step with `rustblade`.

It has no framework dependencies. The [repository](https://github.com/Arsalan-Khan17/RustBlade) documents the design and syntax.

## License

MIT or Apache-2.0, at your option.
