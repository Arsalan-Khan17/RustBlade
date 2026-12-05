//! RustBlade (runtime and compiled), MiniJinja and rustlavel-view on the same pages. See `benchmarks/README.md`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use rustblade_benchmarks::{Engines, SCENARIOS, source};

fn warm(c: &mut Criterion) {
    let engines = Engines::new();
    for scenario in SCENARIOS {
        let mut group = c.benchmark_group(format!("warm/{scenario}"));
        group.bench_function("rustblade", |b| {
            b.iter(|| engines.rustblade(black_box(scenario)));
        });
        group.bench_function("rustblade-compiled", |b| {
            b.iter(|| engines.compiled(black_box(scenario)));
        });
        group.bench_function("minijinja", |b| {
            b.iter(|| engines.minijinja(black_box(scenario)));
        });
        if engines.rustlavel(scenario).is_some() {
            group.bench_function("rustlavel-view", |b| {
                b.iter(|| engines.rustlavel(black_box(scenario)));
            });
        }
        group.finish();
    }
}

fn cold(c: &mut Criterion) {
    for scenario in ["loop", "conditionals", "layout"] {
        let rustblade = source("rustblade", scenario);
        let minijinja = source("minijinja", scenario);
        let rustlavel = source("rustlavel", scenario);
        let mut group = c.benchmark_group(format!("cold/{scenario}"));
        group.bench_function("rustblade", |b| {
            b.iter(|| rustblade_core::parser::parse(black_box(&rustblade)).unwrap());
        });
        group.bench_function("minijinja", |b| {
            b.iter(|| {
                let mut env = minijinja::Environment::new();
                env.add_template("t.html", black_box(&minijinja)).unwrap();
                env
            });
        });
        group.bench_function("rustlavel-view", |b| {
            b.iter(|| rustlavel_view::parser::parse("t", black_box(&rustlavel)).unwrap());
        });
        group.finish();
    }
}

criterion_group!(benches, warm, cold);
criterion_main!(benches);
