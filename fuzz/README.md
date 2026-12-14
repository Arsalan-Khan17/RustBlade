# Fuzzing

[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets. They need a nightly toolchain, so this crate is outside the main workspace.

| Target | Input | Checks |
|---|---|---|
| `parse` | template source | the lexer and parser return a result: no panic, no stack overflow |
| `expression` | expression source | `parse_expression` and `parse_foreach` return a result |
| `render` | template source | rendering with layouts, recursive includes, components and data available ends with output or an error, within the output and loop limits |
| `escape` | a string value | `{{ value }}` in text and in double- and single-quoted attributes never contains a raw `<`, `>`, `"` or `'` from the value |
| `view_name` | a view name | a name that parses never resolves to an absolute path, `..`, a hidden part, or a path containing `\`, `:` or NUL |
| `migrate` | Blade source | the Blade reader and migrator never panic, for runtime and for compiled templates (`--compiled`), and a template with nothing to convert or mark comes back unchanged; `check` on the output never panics |
| `compiled` | template source | the compiled-template translation (`view!`, `#[derive(Template)]`) never panics, and what it accepts parses as Rust. It includes `crates/rustblade-macros/src/expand.rs` directly and reads views from `crates/rustblade/tests/compiled`; seed it with those templates (the nightly run does) |

## Running

```sh
rustup toolchain install nightly
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run render -- -max_total_time=300
```

Or in Docker:

```sh
docker run --rm -v "$PWD":/work -w /work/fuzz rustlang/rust:nightly \
  bash -c "cargo install cargo-fuzz && cargo fuzz run render -- -max_total_time=300"
```

A crash is saved under `fuzz/artifacts/<target>/`. Reproduce it with `cargo +nightly fuzz run <target> <file>`. Turn it into a regression test in the crate it belongs to, then fix it.

## Results

See the Milestone 8 entry in `docs/PROGRESS.md` for the recorded runs.
