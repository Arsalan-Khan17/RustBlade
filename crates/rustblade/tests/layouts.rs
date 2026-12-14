//! Includes, layouts, sections and stacks (Milestone 3).

use rustblade::{Context, ErrorKind, MemoryLoader, RustBlade, context};

fn engine(templates: &[(&str, &str)]) -> RustBlade {
    let mut loader = MemoryLoader::new();
    for (name, source) in templates {
        loader.insert(name, *source).unwrap();
    }
    RustBlade::builder().loader(loader).build()
}

fn render(templates: &[(&str, &str)], name: &str, context: &Context) -> String {
    match engine(templates).render(name, context) {
        Ok(html) => html,
        Err(error) => panic!("{error}"),
    }
}

fn fail(templates: &[(&str, &str)], name: &str, context: &Context) -> rustblade::Error {
    engine(templates).render(name, context).unwrap_err()
}

// --- Includes -------------------------------------------------------------------------------

#[test]
fn includes_see_the_callers_variables_and_their_own_data() {
    let templates = [
        (
            "page",
            "@foreach(users as user)@include('row', { highlight: loop.first }) @endforeach{{ title }}",
        ),
        (
            "row",
            "[{{ user }}@if(highlight)*@endif {{ loop.iteration }} {{ title }}]",
        ),
    ];
    assert_eq!(
        render(
            &templates,
            "page",
            &context! { users => vec!["a", "b"], title => "T" }
        ),
        "[a* 1 T] [b 2 T] T"
    );
}

#[test]
fn include_data_overrides_the_callers_variables_only_inside_the_include() {
    let templates = [
        (
            "page",
            "{{ name }} @include('greet', { name: 'Grace' }) {{ name }}",
        ),
        ("greet", "hi {{ name }}"),
    ];
    assert_eq!(
        render(&templates, "page", &context! { name => "Ada" }),
        "Ada hi Grace Ada"
    );
}

#[test]
fn include_variants() {
    let templates = [
        (
            "page",
            "@includeIf('missing')|@includeIf('a')|@includeWhen(yes, 'a')|@includeWhen(no, 'a')|@includeUnless(yes, 'a')|@includeFirst(['missing', 'b', 'a'])",
        ),
        ("a", "A"),
        ("b", "B"),
    ];
    assert_eq!(
        render(&templates, "page", &context! { yes => true, no => false }),
        "|A|A|||B"
    );
}

#[test]
fn missing_includes_are_located_errors_naming_the_view() {
    let error = fail(
        &[("page", "line one\n  @include('partials.nav')")],
        "page",
        &context! {},
    );
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert_eq!(error.message(), "the view `partials.nav` doesn't exist");
    assert_eq!(error.template(), Some("page"));
    assert_eq!((error.line(), error.column()), (Some(2), Some(3)));

    let error = fail(
        &[("page", "@includeFirst(['a', 'b'])")],
        "page",
        &context! {},
    );
    assert_eq!(error.message(), "none of the views exist: a, b");
}

#[test]
fn errors_inside_includes_point_into_the_include_and_say_how_it_was_reached() {
    let templates = [
        ("page", "a\n@include('outer')"),
        ("outer", "b\nc @include('inner')"),
        ("inner", "{{ nobody }}"),
    ];
    let error = fail(&templates, "page", &context! {});
    assert_eq!(error.message(), "undefined variable `nobody`");
    assert_eq!(error.template(), Some("inner"));
    assert_eq!(
        error.notes(),
        ["included from outer:2", "included from page:2"]
    );
    let shown = error.to_string();
    assert!(shown.contains("= note: included from outer:2"), "{shown}");
}

#[test]
fn an_include_repeated_in_a_loop_takes_new_data_and_reports_errors_each_time() {
    // After its first iteration, the include's view comes from the render's own cache.
    let templates = [
        (
            "page",
            "@foreach([{ n: 1 }, { n: 2, extra: '!' }, { n: 3 }] as item)@include('row', { n: item.n })@endforeach|@include('row', { n: 9 })",
        ),
        ("row", "[{{ n }}{{ item.extra ?? '' }}]"),
    ];
    assert_eq!(render(&templates, "page", &context! {}), "[1][2!][3]|[9]");

    let templates = [
        (
            "page",
            "@foreach([{ name: 'a' }, 'not a map'] as item)
@include('row')@endforeach",
        ),
        ("row", "{{ item.name }}"),
    ];
    let error = fail(&templates, "page", &context! {});
    assert_eq!(error.template(), Some("row"));
    assert_eq!(error.notes(), ["included from page:2"]);
}

#[test]
fn include_names_and_data_are_checked() {
    let error = fail(
        &[("page", "@include(name)")],
        "page",
        &context! { name => 3 },
    );
    assert_eq!(
        error.message(),
        "a view name must be a string, but `name` is an int"
    );
    let error = fail(&[("page", "@include('../x')")], "page", &context! {});
    assert_eq!(error.kind(), ErrorKind::InvalidName);
    let error = fail(
        &[("page", "@include('a', [1])"), ("a", "")],
        "page",
        &context! {},
    );
    assert!(
        error
            .message()
            .starts_with("an include's data must be a map"),
        "{error}"
    );
}

#[test]
fn recursive_includes_render_trees_and_stop_at_the_depth_limit() {
    let templates = [(
        "tree",
        "<li>{{ node.name }}@if(!node.children.is_empty())<ul>@foreach(node.children as child)@include('tree', { node: child })@endforeach</ul>@endif</li>",
    )];
    let leaf = |name: &str| context! { name => name, children => Vec::<Context>::new() };
    let node = context! { name => "root", children => vec![leaf("a"), context! { name => "b", children => vec![leaf("c")] }] };
    assert_eq!(
        render(&templates, "tree", &context! { node }),
        "<li>root<ul><li>a</li><li>b<ul><li>c</li></ul></li></ul></li>"
    );

    let error = fail(&[("loop", "@include('loop')")], "loop", &context! {});
    assert!(
        error
            .message()
            .starts_with("templates are nested more than 64 levels deep"),
        "{error}"
    );
    assert!(
        error.notes()[0].starts_with("views: loop → loop → loop"),
        "{:?}",
        error.notes()
    );
}

#[test]
fn a_view_that_extends_a_layout_cannot_be_included() {
    let templates = [
        ("page", "@include('child')"),
        ("child", "@extends('layout')"),
        ("layout", "L"),
    ];
    let error = fail(&templates, "page", &context! {});
    assert_eq!(
        error.message(),
        "`child` extends a layout, so it can't be included"
    );
    assert_eq!(error.template(), Some("child"));
}

// --- Layouts --------------------------------------------------------------------------------

const LAYOUT: &str = "<title>@yield('title', 'Site')</title>\n<nav>\n@section('sidebar')\n<a>Home</a>\n@show\n</nav>\n<main>@yield('content')</main>\n";

#[test]
fn a_child_fills_its_layouts_sections() {
    let templates = [
        ("layouts.app", LAYOUT),
        (
            "page",
            "@extends('layouts.app')\n@section('title', 'Dashboard')\n@section('content')\n<h1>{{ heading }}</h1>\n@endsection\ntext outside sections\n",
        ),
    ];
    // Text outside the sections prints before the layout, as in Blade (checked against
    // Laravel in tests/laravel-conformance, `layouts--output-outside-sections`).
    assert_eq!(
        render(&templates, "page", &context! { heading => "<Hi>" }),
        "text outside sections\n\n<title>Dashboard</title>\n<nav>\n<a>Home</a>\n</nav>\n<main><h1>&lt;Hi&gt;</h1>\n</main>\n"
    );
}

#[test]
fn yield_defaults_are_escaped_and_missing_sections_are_empty() {
    let templates = [("layouts.app", LAYOUT), ("page", "@extends('layouts.app')")];
    assert_eq!(
        render(&templates, "page", &context! {}),
        "<title>Site</title>\n<nav>\n<a>Home</a>\n</nav>\n<main></main>\n"
    );
    let templates = [("page", "@yield('x', tricky)")];
    assert_eq!(
        render(&templates, "page", &context! { tricky => "<b>" }),
        "&lt;b&gt;"
    );
}

#[test]
fn parent_includes_the_layouts_section_content() {
    let templates = [
        ("layouts.app", LAYOUT),
        (
            "page",
            "@extends('layouts.app')\n@section('sidebar')\n@parent\n<a>Extra</a>\n@endsection\n",
        ),
    ];
    assert_eq!(
        render(&templates, "page", &context! {}),
        // `@parent` produces output, so its own line keeps its line break, like `@yield`.
        "<title>Site</title>\n<nav>\n<a>Home</a>\n<a>Extra</a>\n</nav>\n<main></main>\n"
    );
}

#[test]
fn layouts_can_extend_layouts_with_parent_at_every_level() {
    let templates = [
        ("app", "[@section('nav')app @show]{{ who }}"),
        (
            "admin",
            "@extends('app')@section('nav')admin(@parent) @endsection",
        ),
        (
            "page",
            "@extends('admin')@section('nav')page(@parent) @endsection",
        ),
    ];
    assert_eq!(
        render(&templates, "page", &context! { who => "!" }),
        "[page(admin(app ) ) ]!"
    );
}

#[test]
fn sections_render_in_the_childs_scope_and_may_be_conditional() {
    let templates = [
        ("app", "@yield('a')|@yield('b', 'no b')"),
        (
            "page",
            "@extends('app')@foreach(items as item)@section('a'){{ item }}@endsection @endforeach @if(show)@section('b', 'B') @endif",
        ),
    ];
    // Like Blade, the first definition of a section wins; later ones only fill its @parent.
    // The spaces between the directives are output outside the sections, printed before the
    // layout, and the page's output is trimmed at the start, as Laravel trims a view's.
    assert_eq!(
        render(
            &templates,
            "page",
            &context! { items => vec![1, 2], show => false }
        ),
        "1|no b"
    );
    assert_eq!(
        render(
            &templates,
            "page",
            &context! { items => vec![1], show => true }
        ),
        "1|B"
    );
}

#[test]
fn has_section_and_section_missing() {
    let templates = [
        (
            "app",
            "@hasSection('side')<aside>@yield('side')</aside>@else no side @endif|@sectionMissing('foot')no foot @endif",
        ),
        ("with", "@extends('app')@section('side', 'S')"),
        ("without", "@extends('app')"),
    ];
    assert_eq!(
        render(&templates, "with", &context! {}),
        "<aside>S</aside>|no foot "
    );
    assert_eq!(
        render(&templates, "without", &context! {}),
        "no side |no foot "
    );
}

#[test]
fn an_empty_section_counts_as_missing() {
    // Blade compiles `@hasSection` to `! empty(trim($__env->yieldContent(…)))`: a section
    // that is empty, white space or `0` is missing (checked against Laravel in
    // tests/laravel-conformance, `layouts--has-section-*`).
    let templates = [
        (
            "app",
            "@hasSection('side')has @endif|@sectionMissing('side')missing @endif",
        ),
        ("empty", "@extends('app')@section('side')@endsection"),
        ("blank", "@extends('app')@section('side')\n \t\n@endsection"),
        ("zero", "@extends('app')@section('side', '0')"),
        ("text", "@extends('app')@section('side', ' x ')"),
        (
            "stacked",
            "@extends('app')@push('s')<i>x</i>@endpush\n@section('side')@stack('s')@endsection",
        ),
        (
            "unstacked",
            "@extends('app')@section('side')@stack('s')@endsection",
        ),
    ];
    for (page, expected) in [
        ("empty", "|missing "),
        ("blank", "|missing "),
        ("zero", "|missing "),
        ("text", "has |"),
        // The line break after `@endpush` is output outside the sections.
        ("stacked", "has |"),
        ("unstacked", "|missing "),
    ] {
        assert_eq!(render(&templates, page, &context! {}), expected, "{page}");
    }
}

#[test]
fn parent_markers_cannot_be_forged_by_data() {
    // Blade marks @parent with a placeholder string; RustBlade's markers aren't text at all.
    let templates = [
        ("app", "@section('a')APP @show"),
        (
            "page",
            "@extends('app')@section('a'){{ text }} @parent @endsection",
        ),
    ];
    let text = "##parent-placeholder-c5f9b1b0d0e5e0e5##";
    assert_eq!(
        render(&templates, "page", &context! { text }),
        format!("{text} APP  ")
    );
}

#[test]
fn layout_errors() {
    let error = fail(
        &[("a", "@extends('b')"), ("b", "@extends('a')")],
        "a",
        &context! {},
    );
    assert_eq!(error.message(), "layout cycle: a → b → a");
    let error = fail(&[("a", "@extends('missing')")], "a", &context! {});
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert_eq!((error.template(), error.line()), (Some("a"), Some(1)));
    let error = fail(
        &[("a", "@extends('b')"), ("b", "{{ nobody }}")],
        "a",
        &context! {},
    );
    assert_eq!(error.template(), Some("b"));
    assert_eq!(error.notes(), ["the layout of `a`"]);
}

// --- Stacks ---------------------------------------------------------------------------------

#[test]
fn stacks_show_what_was_pushed_before_them() {
    let templates = [
        (
            "app",
            "<head>@stack('scripts')</head><body>@yield('body')@include('widget')</body>",
        ),
        (
            "page",
            "@extends('app')\n@push('scripts')\n[page]\n@endpush\n@section('body')\nB\n@prepend('scripts')\n[first]\n@endprepend\n@endsection\n",
        ),
        // The widget renders after @stack in the layout, so its pushes don't appear there, as
        // in Blade (checked against Laravel in tests/laravel-conformance, `stacks--*`).
        (
            "widget",
            "W\n@push('scripts')\n[widget]\n@endpush\n@prepend('scripts')\n[very first]\n@endprepend\n",
        ),
    ];
    // Prepends: newest first, as in Blade. Pushes: in order. The page renders before its
    // layout, so its pushes are there.
    assert_eq!(
        render(&templates, "page", &context! {}),
        "<head>[first]\n[page]\n</head><body>B\nW\n</body>"
    );
}

#[test]
fn once_and_push_once() {
    let templates = [
        (
            "page",
            "@foreach(items as item)@include('item')@endforeach|@stack('js')",
        ),
        (
            "item",
            "{{ item }}\n@once\n(once)\n@endonce\n@pushOnce('js')\n<chart>\n@endPushOnce\n@pushOnce('js', 'lib')\n<lib>\n@endPushOnce\n@pushOnce('js', 'lib')\n<lib again>\n@endPushOnce\n",
        ),
    ];
    assert_eq!(
        render(&templates, "page", &context! { items => vec![1, 2, 3] }),
        "1\n(once)\n2\n3\n|<chart>\n<lib>\n"
    );
}

#[test]
fn push_if_and_unknown_stacks() {
    let templates = [(
        "page",
        "@pushIf(yes, 'a')<A>@endPushIf @pushIf(no, 'a')<X>@endPushIf [@stack('a')][@stack('none')]",
    )];
    assert_eq!(
        render(&templates, "page", &context! { yes => true, no => false }),
        "[<A>][]"
    );
}

#[test]
fn stack_markers_cannot_be_forged_by_data() {
    let templates = [("page", "@push('js')<js>@endpush{{ text }}@stack('js')")];
    assert_eq!(
        render(&templates, "page", &context! { text => "@stack('js')" }),
        "@stack(&#039;js&#039;)<js>"
    );
}

// --- Depth ----------------------------------------------------------------------------------

#[test]
fn nesting_at_the_depth_limit_renders_on_a_small_stack() {
    // 64 levels counted together: an include chain whose views each nest blocks. Run on a
    // 1 MiB thread: half of what test threads and Tokio workers get.
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let mut loader = MemoryLoader::new();
            // 16 views × (1 view + 3 blocks) = 64.
            for level in 0..16 {
                let next = if level == 15 {
                    "{{ x }}".to_owned()
                } else {
                    format!("@include('v{}')", level + 1)
                };
                loader
                    .insert(
                        &format!("v{level}"),
                        format!(
                            "@foreach(xs as x) @if(x) @isset(x) {next} @endisset @endif @endforeach"
                        ),
                    )
                    .unwrap();
            }
            let engine = RustBlade::builder().loader(loader).build();
            let html = engine.render("v0", &context! { xs => vec![7] }).unwrap();
            assert!(html.contains('7'));
        })
        .unwrap()
        .join()
        .unwrap();
}

// --- Found by comparing with Laravel 13 ------------------------------------------------------

#[test]
fn extends_passes_data_to_the_layout_over_the_childs_variables() {
    // Blade: `@extends('layouts.default', ['hasShadow' => true])` (laravel.io).
    let templates = [
        (
            "page",
            "@extends('layout', { shadow: true, title: 'From extends' })\n@section('body')<p>{{ title }}</p>@endsection",
        ),
        (
            "layout",
            "<main @class({ 'shadow': shadow })><h1>{{ title }}</h1>@yield('body')</main>",
        ),
    ];
    assert_eq!(
        render(&templates, "page", &context! { title => "From data" }),
        "<main class=\"shadow\"><h1>From extends</h1><p>From data</p></main>"
    );
    let error = fail(
        &[("page", "@extends('layout', 'x')"), ("layout", "")],
        "page",
        &context! {},
    );
    assert!(error.message().contains("must be a map"), "{error}");
}

/// `@stop`, `@append` and `@overwrite`, Laravel's other section endings (0.4); the same page
/// is in the Laravel conformance suite (`section-ends`).
#[test]
fn stop_append_and_overwrite_end_sections_as_in_laravel() {
    let html = render(
        &[
            (
                "layout",
                "[@yield('a')][@yield('b')][@yield('c')]\n@section('e')\nlayout e\n@overwrite\n[@yield('e')]",
            ),
            (
                "page",
                "@extends('layout')\n@section('a')\na\n@stop\n@section('b')\nb1\n@endsection\n@section('b')\nb2\n@append\n@section('c')\nc1\n@endsection\n@section('c')\nc2\n@overwrite\n@section('e')\nchild e\n@endsection",
            ),
        ],
        "page",
        &context! {},
    );
    // `@overwrite` in the layout replaces the child's `e`, as in Laravel.
    assert_eq!(html, "[a\n][b1\nb2\n][c2\n]\n[layout e\n]");
}

/// Found in the 0.7 review: stacks were filled in after rendering, and that output wasn't
/// counted against `max_output_bytes`, so `@stack` in a loop, or pushed content holding
/// `@stack`, could produce many times the limit. Each `@stack` now writes its content as it
/// renders, counted like any output.
#[test]
fn stacks_count_against_the_output_limit() {
    let engine = rustblade::RustBlade::builder()
        .max_output_bytes(100_000)
        .build();
    let s = "x".repeat(1_000);
    let in_a_loop = "@push('a')\n{{ s }}\n@endpush\n@foreach(list as i)\n@stack('a')\n@endforeach";
    let list: Vec<i32> = (0..1_000).collect();
    let error = engine
        .render_source(in_a_loop, &rustblade::context! { s, list })
        .unwrap_err();
    assert!(error.message().contains("byte limit"), "{error}");

    let s = "x".repeat(1_000);
    // Each push holds the stack so far, so the content doubles with each one.
    let nested = "@push('a')\n{{ s }} @stack('a')\n@endpush\n".repeat(8) + "@stack('a')";
    let error = engine
        .render_source(&nested, &rustblade::context! { s })
        .unwrap_err();
    assert!(error.message().contains("byte limit"), "{error}");

    // Under the limit, stacks render as before.
    let html = engine
        .render_source(
            "@push('a')<b>A</b>@endpush[@stack('a')]",
            &rustblade::context! {},
        )
        .unwrap();
    assert_eq!(html, "[<b>A</b>]");
}
