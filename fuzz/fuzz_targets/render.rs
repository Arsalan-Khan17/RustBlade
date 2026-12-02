//! Rendering an arbitrary template, with layouts, includes and components available, must
//! end with output or an error: no panic, overflow, hang or unbounded output.
#![no_main]

use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use rustblade::{Context, MemoryLoader, RustBlade, context};

fn engine() -> &'static (RustBlade, Context) {
    static ENGINE: OnceLock<(RustBlade, Context)> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let loader = MemoryLoader::new()
            .with("layout", "<main>@yield('content', 'none')</main>@stack('scripts')")
            .with("partial", "<p>{{ name }}</p>@include('partial')")
            .with("row", "<li>{{ item ?? 'x' }}</li>")
            .with(
                "components.card",
                "@props(['title' => 't'])<div {{ attributes.merge({ 'class': 'card' }) }}>{{ title }}{{ slot }}</div>",
            )
            .with("components.nested", "<x-card title=\"n\">{{ slot }}</x-card><x-nested />");
        let engine = RustBlade::builder()
            .loader(loader)
            .max_output_bytes(1 << 20)
            .max_loop_iterations(10_000)
            .build();
        let user = context! { name => "<b>Ada</b>", admin => true };
        let items = vec![1, 2, 3];
        let context = context! { name => "<x>", items, user, empty => Vec::<i32>::new() };
        (engine, context)
    })
}

fuzz_target!(|source: &str| {
    let (engine, context) = engine();
    let _ = engine.render_source(source, context);
});
