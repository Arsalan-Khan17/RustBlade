# Benchmarks

Criterion benchmarks comparing RustBlade with MiniJinja 2.24.0 (the version Laravel Rust 0.1.4 and 0.2.0 use) and rustlavel-view 0.9.1, on the same pages.

## What is measured

Each scenario is written once per engine in `templates/<engine>/`:

| Scenario | Page |
|---|---|
| `plain` | 20 static sections, no template syntax |
| `interpolation` | 20 escaped echoes of strings that need escaping, in text and attributes |
| `conditionals` | 30 `if` / `elseif` / `else` blocks |
| `loop` | a 1,000-row table with 3 echoes and a conditional per row |
| `includes` | 1,000 includes of a one-line partial |
| `layout` | a page extending a layout with three sections, one defaulted |
| `components` | 1,000 card components, each with a prop, a slot and a nested badge component (MiniJinja: `{% macro %}` and `{% call %}`; rustlavel-view has no components and is left out) |

**Equal work is tested, not assumed.** `cargo test -p rustblade-benchmarks` checks that all three engines produce the same page for every scenario, once whitespace and entity spelling (`&#39;` / `&#x27;`) are normalised. It also checks each page's content: 1,000 rows, 20 escaped values, 10 true flags and the default footer.

- **Warm:** rendering a cached template with data converted in advance into each engine's value type. Template parsing and serde conversion are excluded for all three. RustBlade's figure includes cloning the top-level data map, which its `render_with` takes by value.
- **Cold:** parsing one template from source. MiniJinja's figure includes creating an `Environment`, because that is how a template is compiled there.

## Results

One run on 2026-12-03:
- Intel Core i9-11900H (16 threads);
- Docker on WSL2 (Linux 6.18), `rust:1` image;
- rustc 1.100.1, `cargo bench` release profile.

Medians from Criterion's estimate; the full confidence intervals are in Criterion's output. These figures are for this machine only, and absolute times will differ elsewhere.

| Scenario | RustBlade | MiniJinja | rustlavel-view |
|---|---:|---:|---:|
| warm `plain` | 509 ns | 411 ns | 131 ns |
| warm `interpolation` | 3.79 µs | 3.56 µs | 3.44 µs |
| warm `conditionals` | 5.91 µs | 4.57 µs | 3.43 µs |
| warm `loop` (1,000 rows) | 869 µs | 349 µs | 875 µs |
| warm `includes` (1,000) | 1.17 ms | 438 µs | 897 µs |
| warm `layout` | 4.00 µs | 3.10 µs | 2.80 µs |
| warm `components` (1,000) | 4.33 ms | 2.07 ms | — |
| cold `loop` | 2.51 µs | 2.36 µs | 2.88 µs |
| cold `conditionals` | 49.0 µs | 35.4 µs | 42.1 µs |
| cold `layout` | 5.56 µs | 4.80 µs | 4.97 µs |

**What the numbers say:**
- **Warm rendering:**
  - RustBlade is slower than MiniJinja in every scenario: 7% slower for interpolation, 24% to 29% for plain pages, conditionals and layouts, and 2.1 to 2.7 times MiniJinja's time for loops, includes and components.
  - RustBlade is also slower than rustlavel-view everywhere, except the 1,000-row loop, where the two are level (869 µs against 875 µs).
- **Cold parsing:**
  - 6% slower than MiniJinja for `loop` and 16% slower for `layout`;
  - 38% slower than MiniJinja for `conditionals`;
  - faster than rustlavel-view only for `loop`.

RustBlade makes no performance claims beyond these measurements.

**One optimisation came from this work.** The `loop` variable's ten field names are now allocated once per process, not once per iteration. In the same environment this cut warm `loop` by 16% (from 1.018 ms), `includes` by 7% and `components` by 5%. The rest of the gap to MiniJinja hasn't been profiled yet.

## Reproducing

```sh
cargo test -p rustblade-benchmarks               # the engines produce the same pages
cargo bench -p rustblade-benchmarks              # all scenarios (about 5 minutes)
cargo bench -p rustblade-benchmarks -- warm/loop # one scenario
```

Or in Docker, as these results were produced:

```sh
docker run --rm -v "$PWD":/work -w /work rust:1 cargo bench -p rustblade-benchmarks
```

Close other heavy programs while measuring. Criterion compares each run with the previous one in `target/criterion`.

CI only compiles the benchmarks (`cargo bench --no-run`). Shared CI runners are too noisy for useful timings.

This crate needs Rust 1.88 (rustlavel-view's minimum) and is never published.
