# Benchmarks

Criterion benchmarks comparing RustBlade (runtime and compiled templates) with MiniJinja 2.24.0 (the version Laravel Rust 0.1.4 and 0.2.0 use) and rustlavel-view 0.9.1, on the same pages.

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

**Equal work is tested, not assumed.** `cargo test -p rustblade-benchmarks` checks that all four engines produce the same page for every scenario, once whitespace and entity spelling (`&#39;` / `&#x27;`) are normalised. It also checks each page's content: 1,000 rows, 20 escaped values, 10 true flags and the default footer.

- **Warm:** rendering a cached template with data converted in advance into each engine's value type. Template parsing and serde conversion are excluded for all three. RustBlade's figure includes cloning the top-level data map, which its `render_with` takes by value.
- **Cold:** parsing one template from source. MiniJinja's figure includes creating an `Environment`, because that is how a template is compiled there.

## Results

### 2026-12-05: RustBlade 0.5 in progress (runtime optimisations)

The same machine and setup as the 0.4.0 run below, after the optimisations in `docs/PROGRESS.md` (0.5, steps 1 and 2). Medians from one run, so each ratio compares figures from the same run.

| Scenario | RustBlade runtime | RustBlade compiled | MiniJinja | rustlavel-view | Runtime ÷ MiniJinja |
|---|---:|---:|---:|---:|---:|
| warm `plain` | 485 ns | 78 ns | 382 ns | 108 ns | 1.27× |
| warm `interpolation` | 3.53 µs | 1.80 µs | 3.60 µs | 3.14 µs | 0.98× |
| warm `conditionals` | 5.74 µs | 1.49 µs | 4.37 µs | 3.14 µs | 1.31× |
| warm `loop` (1,000 rows) | 386 µs | 80 µs | 342 µs | 846 µs | 1.13× |
| warm `includes` (1,000) | 585 µs | 77 µs | 429 µs | 849 µs | 1.36× |
| warm `layout` | 3.89 µs | 1.61 µs | 3.01 µs | 2.23 µs | 1.29× |
| warm `components` (1,000) | 2.96 ms | 314 µs | 1.98 ms | — | 1.49× |
| cold `loop` | 2.51 µs | — | 2.30 µs | 2.56 µs | 1.09× |
| cold `conditionals` | 48.2 µs | — | 35.4 µs | 38.7 µs | 1.36× |
| cold `layout` | 5.50 µs | — | 4.64 µs | 4.79 µs | 1.19× |

**What the numbers say:**
- **Against the 0.4.0 run below,** runtime `loop` went from 860 to 386 µs (−55%), `includes` from 1.17 ms to 585 µs (−50%) and `components` from 4.46 to 2.96 ms (−34%).
- **All three are within 0.5's target of 1.5× MiniJinja's time,** `components` only just (1.49×). The small pages weren't worked on and stay at 0.98–1.31×.
- **Compiled templates** didn't change; their figures moved by a few percent, within run-to-run noise.
- **Later the same day,** a per-render cache for component views took `components` to 2.44 ms, 1.18× MiniJinja's 2.06 ms in the same run (`docs/PROGRESS.md`, step 3).

### 2026-12-05: RustBlade 0.4.0, with compiled templates

The same machine and setup as the earlier run below: Intel Core i9-11900H (16 threads), Docker on WSL2, `rust:1` image, rustc 1.100.1, `cargo bench` release profile. "Compiled" is `rustblade::view!` (feature `derive`), rendering the same pages from `templates/compiled/`; the tests check that all four engines produce the same page.

Medians from Criterion's estimate; the full confidence intervals are in Criterion's output. These figures are for this machine only.

| Scenario | RustBlade runtime | RustBlade compiled | MiniJinja | rustlavel-view |
|---|---:|---:|---:|---:|
| warm `plain` | 479 ns | 75 ns | 436 ns | 110 ns |
| warm `interpolation` | 3.51 µs | 1.91 µs | 3.44 µs | 3.22 µs |
| warm `conditionals` | 5.79 µs | 1.51 µs | 4.49 µs | 3.27 µs |
| warm `loop` (1,000 rows) | 860 µs | 88 µs | 343 µs | 872 µs |
| warm `includes` (1,000) | 1.17 ms | 84 µs | 488 µs | 866 µs |
| warm `layout` | 3.81 µs | 1.64 µs | 2.95 µs | 2.33 µs |
| warm `components` (1,000) | 4.46 ms | 314 µs | 2.07 ms | — |
| cold `loop` | 2.60 µs | — | 2.34 µs | 2.64 µs |
| cold `conditionals` | 49.7 µs | — | 36.0 µs | 41.3 µs |
| cold `layout` | 5.72 µs | — | 4.91 µs | 5.21 µs |

**What the numbers say:**
- **Compiled templates are the fastest of the four in every warm scenario.** They take 15% to 55% of MiniJinja's time (6.6× faster on `components`, 3.9× on `loop`) and are ahead of rustlavel-view too, including on `plain` (75 ns against 110 ns). They have no cold figure: they're compiled with the crate.
- **Runtime templates** take 1.02× to 1.29× MiniJinja's time on the small pages, and **2.16× to 2.51×** on `loop`, `includes` and `components`, the scenarios 0.5 works on (`docs/ROADMAP.md`; the run above has the result).
- **Since the 2026-12-03 run** (RustBlade 0.2), runtime figures moved by a few percent either way (`loop` 869 → 860 µs, `components` 4.33 → 4.46 ms), within what this setup shows between runs; nothing in 0.3 or 0.4 targeted speed.

### 2026-12-03: RustBlade 0.2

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

## Benchmarks in CI

The `Benchmarks` workflow (`.github/workflows/benchmarks.yml`) runs on every push and pull request that changes the code. It fails if a benchmark got markedly slower **relative to MiniJinja**.

**Why ratios.** GitHub's runners aren't all the same machine: eight runs on 2026-12-06 got four CPU models (AMD EPYC 7763, 9V74 and 9V45, and an Intel Xeon 6975P-C). Absolute medians varied with a coefficient of variation of 11–26%, and one was 1.84× the median of the eight. So each engine's median is divided by MiniJinja's median for the same page, from the same run. A slower runner slows MiniJinja too, so the ratio is what's left of a change in RustBlade. Across the same eight runs, the ratios varied with a coefficient of variation of 2–11% for runtime templates and 5–17% for compiled ones.

**The remaining spread comes from the CPU model, not chance.** On the Xeon, `includes` took 1.48× MiniJinja's time, against 1.07–1.32× on the AMD runners, and compiled templates were relatively fastest on the EPYC 9V45. Repeating runs on one runner wouldn't narrow this.

**Baseline and threshold:**
- **Baseline:** `baseline.json` holds, for each benchmark, the median across eight runs (`bench-report --merge`). It was remade by the workflow's `noise` mode on 2026-12-25, at commit `05d5933`, for 0.7's code. The 0.5 baseline (2026-12-06, c181794) had gone stale: 0.7's Blade-alignment features — the D-8 whitespace trim on every view, `@stack` timing and component-attribute escaping — raised the warm runtime ratios (`warm/includes` 1.17→1.39, `warm/components` 1.33→1.52, `warm/plain` 1.31→1.48) while `cold/conditionals` fell 1.27→0.94. The compiled-template ratios barely moved.
- **Threshold:** a check fails if any ratio is more than **1.35×** its baseline.
  - The largest rise of a RustBlade ratio above its eight-run median was 1.29× in the first batch and 1.25× in the second, both for `includes` on the Xeon.
  - So the check catches a change that makes an engine about 35% or more slower relative to MiniJinja, but not smaller regressions; those still need the measurements above.
  - Eight samples are few. A runner type not seen yet could fail the check without a real regression. If that happens, re-measure rather than raise the threshold blindly.
- **Benchmarks under 1 µs aren't checked** (`--min-time 1000`): the three `warm/plain` pages, about 100–510 ns. They stay in the table, and the small pages measured in microseconds (`interpolation`, `conditionals`, `layout`) are still checked.
  - The first check after the new baseline (run 47560489403, commit a14ea9d, which changed no code) failed: `warm/plain/rustblade-compiled`, about 100 ns, came out at 1.59× its baseline on an EPYC 7763.
  - In the 16 noise runs, that ratio never rose more than 1.17× above its median. It had the widest spread of all (CV 14–17%), alongside rustlavel-view's `plain`.
  - At this length, a single run can be far off.
- **A new baseline:** after a change that moves the ratios on purpose, or to re-measure the noise:
  1. Run the workflow by hand with mode `noise`. It runs the benchmarks on eight runners and uploads a merged `baseline` artifact.
  2. Commit that file as `benchmarks/baseline.json`.

**The tool itself:**

```sh
cargo run -p rustblade-benchmarks --bin bench-report -- target/criterion                 # a table of medians and ratios
cargo run -p rustblade-benchmarks --bin bench-report -- target/criterion \
    --check benchmarks/baseline.json --tolerance 1.35 --min-time 1000     # as in CI
cargo run -p rustblade-benchmarks --bin bench-report -- --merge a.json b.json --json out.json
```

**Medians on the runners** (the baseline) differ from the figures above, which are from one development machine. In the baseline:
- `loop` takes 1.05× MiniJinja's time;
- `includes` takes 1.17×;
- `components` takes 1.33× (1.29–1.41× across the eight runners).

## Reproducing

```sh
cargo test -p rustblade-benchmarks               # the engines produce the same pages
cargo bench -p rustblade-benchmarks --bench engines   # all scenarios (about 8 minutes)
cargo bench -p rustblade-benchmarks --bench engines -- warm/loop # one scenario
```

Or in Docker, as these results were produced:

```sh
docker run --rm -v "$PWD":/work -w /work rust:1 cargo bench -p rustblade-benchmarks
```

Close other heavy programs while measuring. Criterion compares each run with the previous one in `target/criterion`.

This crate needs Rust 1.88 (rustlavel-view's minimum) and is never published.
