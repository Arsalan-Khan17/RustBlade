//! Compiled templates (`#[derive(Template)]`, decision R-8): `{{ }}` and directive arguments are
//! Rust. The equivalence tests render the same template text with the runtime engine and check
//! that both give the same HTML.

use std::collections::BTreeMap;

use rustblade::{Html, RustBlade, Template, context};

// --- Any Rust expression ---------------------------------------------------------------------

struct User {
    name: String,
    age: u32,
    nickname: Option<String>,
    tags: Vec<&'static str>,
}

impl User {
    fn greeting(&self, punctuation: char) -> String {
        format!("Hi, {}{punctuation}", self.name)
    }
}

#[derive(Template)]
#[template(
    source = "{{ user.greeting('!') }}|{{ user.name.to_uppercase() }}|{{ user.tags.iter().filter(|t| t.len() > 3).count() }}|{{ user.nickname.as_deref().unwrap_or(\"none\") }}|{{ format!(\"{:>5}\", user.age * 2) }}|{{ markup }}|{!! markup !!}|{{ text }}"
)]
struct Expressions<'a> {
    user: &'a User,
    markup: Html,
    text: &'a str,
}

#[test]
fn echoes_take_any_rust_expression_and_escape_it() {
    let user = User {
        name: "Ada <3".into(),
        age: 36,
        nickname: None,
        tags: vec!["math", "poet", "engine"],
    };
    let page = Expressions {
        user: &user,
        markup: Html::trusted("<b>trusted</b>"),
        text: "<i>&</i>",
    };
    assert_eq!(
        page.render().unwrap(),
        "Hi, Ada &lt;3!|ADA &lt;3|3|none|   72|<b>trusted</b>|<b>trusted</b>|&lt;i&gt;&amp;&lt;/i&gt;"
    );
}

// --- Control flow --------------------------------------------------------------------------

#[derive(Template)]
#[template(
    source = "@if(count > 3)many @elseif(count == 0)none @else{{ count }}@endif|@unless(admin)guest @endunless|@isset(nickname){{ nickname.as_ref().unwrap() }}@endisset|@if(let Some(n) = nickname)[{{ n }}]@endif|<input @checked(admin) @disabled(!admin)>"
)]
struct Flow {
    count: usize,
    admin: bool,
    nickname: Option<String>,
}

#[test]
fn conditions_are_rust_conditions() {
    let render = |count, admin, nickname: Option<&str>| {
        Flow {
            count,
            admin,
            nickname: nickname.map(str::to_owned),
        }
        .render()
        .unwrap()
    };
    assert_eq!(render(5, false, None), "many |guest |||<input  disabled>");
    assert_eq!(
        render(0, true, Some("Ace")),
        "none ||Ace|[Ace]|<input checked >"
    );
    assert_eq!(render(2, true, None), "2||||<input checked >");
}

#[derive(Template)]
#[template(source = "@isset(nick, mail)both @else not both @endisset")]
struct IssetSeveral {
    nick: Option<&'static str>,
    mail: Option<&'static str>,
}

#[test]
fn isset_takes_several_values_as_php_does() {
    let render = |nick, mail| IssetSeveral { nick, mail }.render().unwrap();
    assert_eq!(render(Some("ada"), Some("a@x")).trim(), "both");
    assert_eq!(render(Some("ada"), None).trim(), "not both");
    assert_eq!(render(None, Some("a@x")).trim(), "not both");
}

#[derive(Template)]
#[template(
    source = "@foreach(rows as row)[{{ loop.iteration }}/{{ loop.count }}@if(loop.first) first @endif @if(loop.last) last @endif:@foreach(row as cell)@continue(*cell == 0){{ cell }}<{{ loop.depth }}.{{ loop.parent.unwrap().iteration }}>@break(*cell > 5)@endforeach]@endforeach|@foreach(scores as (name, score)){{ name }}={{ score }};@endforeach|@foreach(0..3 as i){{ i }}@endforeach|@foreach(rows.iter().rev() as row){{ row.len() }}@endforeach|@forelse(empty as x){{ x }}@empty nothing @endforelse"
)]
struct Loops {
    rows: Vec<Vec<u32>>,
    scores: BTreeMap<&'static str, u32>,
    empty: Vec<u32>,
}

#[test]
fn loops_borrow_places_consume_values_and_have_blades_loop() {
    let page = Loops {
        rows: vec![vec![1, 0, 7, 9], vec![2]],
        scores: BTreeMap::from([("ada", 3), ("bob", 5)]),
        empty: vec![],
    };
    assert_eq!(
        page.render().unwrap(),
        "[1/2 first  :1<2.1>7<2.1>][2/2  last :2<2.2>]|ada=3;bob=5;|012|14| nothing "
    );
}

#[derive(Template)]
#[template(source = "<form>@method(verb)</form>")]
struct Form {
    verb: &'static str,
}

#[test]
fn method_spoofing_escapes_its_value() {
    assert_eq!(
        Form { verb: "PUT\"x" }.render().unwrap(),
        "<form><input type=\"hidden\" name=\"_method\" value=\"PUT&quot;x\"></form>"
    );
}

// --- Layouts and includes, and equivalence with the runtime engine ---------------------------

#[derive(serde::Serialize)]
struct Member {
    name: String,
}

#[derive(Template)]
#[template(path = "dashboard.blade.rs", root = "tests/compiled")]
struct Dashboard {
    title: String,
    users: Vec<Member>,
}

fn dashboard(names: &[&str]) -> Dashboard {
    Dashboard {
        title: "Team <A>".into(),
        users: names
            .iter()
            .map(|name| Member {
                name: (*name).to_owned(),
            })
            .collect(),
    }
}

#[test]
fn layouts_includes_and_sections_compile() {
    let html = dashboard(&["Ada", "Bob"]).render().unwrap();
    assert!(html.contains("<title>Team &lt;A&gt;</title>"), "{html:?}");
    assert!(
        // The line break after `@parent` goes, as after any directive in Blade (SYNTAX §6).
        html.contains(
            "<a href=\"/\">Home</a>\n<a href=\"/admin\">Admin</a>\n<a href=\"/users\">Users</a>"
        ),
        "{html:?}"
    );
    assert!(html.contains("<aside>Admin tools\n</aside>"), "{html:?}");
    assert!(html.contains("<footer>default footer</footer>"), "{html:?}");
    assert!(
        // An included view keeps its final line break; the one after `@include` goes.
        html.contains(
            "<li class=\"hl\">1/2 Ada (Team &lt;A&gt;)</li>\n<li >2/2 Bob (Team &lt;A&gt;)</li>"
        ),
        "{html:?}"
    );
    assert!(dashboard(&[]).render().unwrap().contains("<p>No users</p>"));
}

#[test]
fn compiled_and_runtime_templates_render_the_same_page() {
    let engine = RustBlade::builder()
        .root(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compiled"))
        .build();
    for names in [&["Ada", "Bob", "Cy"][..], &["Solo"][..], &[][..]] {
        let page = dashboard(names);
        let runtime = engine
            .render(
                "dashboard",
                &context! { title => page.title, users => page.users },
            )
            .unwrap();
        assert_eq!(page.render().unwrap(), runtime, "users: {names:?}");
    }
}

// --- view! and phase 2, compared with the runtime engine --------------------------------------

fn runtime(root: &str) -> RustBlade {
    RustBlade::builder()
        .root(format!("{}/tests/{root}", env!("CARGO_MANIFEST_DIR")))
        .build()
}

#[test]
fn view_renders_like_the_derive_and_the_runtime_engine() {
    let page = dashboard(&["Ada", "Bob"]);
    let compiled = rustblade::view!(
        "dashboard",
        root = "tests/compiled",
        title = page.title.clone(),
        users = &page.users
    );
    assert_eq!(compiled, page.render().unwrap());
}

#[derive(serde::Serialize)]
struct Data {
    name: &'static str,
    ids: Vec<u32>,
}

#[test]
fn stacks_switch_json_and_fragments_match_the_runtime_engine() {
    let engine = runtime("compiled-runtime");
    let data = Data {
        name: "</script> & 'x'",
        ids: vec![1, 2],
    };
    let charts = vec![1, 2, 3];
    for (role, admin) in [
        ("admin", true),
        ("editor", false),
        ("author", true),
        ("guest", false),
    ] {
        let compiled = rustblade::view!(
            "stacks",
            root = "tests/compiled",
            charts = &charts,
            admin,
            role,
            data = &data
        );
        let expected = engine
            .render(
                "stacks",
                &context! { charts => charts, admin => admin, role => role, data => data },
            )
            .unwrap();
        assert_eq!(compiled, expected, "role {role}");
    }
    let fragment = rustblade::view!(
        "stacks",
        root = "tests/compiled",
        fragment = "results",
        charts = &charts,
        admin = false,
        role = "guest",
        data = &data
    );
    let expected = engine
        .render_fragment(
            "stacks",
            "results",
            &context! { charts => charts, admin => false, role => "guest", data => data },
        )
        .unwrap();
    assert_eq!(fragment, expected);
    assert!(fragment.starts_with("<ul>"), "{fragment:?}");
}

#[test]
fn components_match_the_runtime_engine() {
    let message = "Failed <hard>".to_owned();
    let name = "Ada";
    let count = 5u32;
    let compiled = rustblade::view!("components", root = "tests/compiled", message, name, count);
    let expected = runtime("compiled-runtime")
        .render(
            "components",
            &context! { message => "Failed <hard>", name => name, count => count },
        )
        .unwrap();
    assert_eq!(compiled, expected);
    // The page really exercises the bag, slots and markup rules.
    assert!(compiled.contains("role=\"alert\""), "{compiled:?}");
    assert!(
        compiled.contains("title=\"Tom &amp; Jerry\""),
        "{compiled:?}"
    );
    assert!(compiled.contains("<footer>Foot</footer>"), "{compiled:?}");
}

#[test]
fn class_and_style_take_rust_tuples() {
    let active = true;
    let html = rustblade::view!(
        source = "<div @class([(\"p-4\", true), (\"active\", active), (\"off\", !active)])></div><p @style([(\"color: red\", active), (\"font-weight: bold\", true)])></p>",
        active
    );
    assert_eq!(
        html,
        "<div class=\"p-4 active\"></div><p style=\"color: red; font-weight: bold;\"></p>"
    );
}

/// `attributes.prepends(..)` in compiled templates (0.8): the caller's value is appended to the
/// default, as Blade's non-class attribute merging does. The expected output matches the runtime
/// engine's `prepends_appends_to_a_default_as_blade_does` test, which is checked against Laravel.
#[test]
fn prepends_appends_to_a_default_in_compiled_templates() {
    let with_extra = rustblade::view!(
        source = r#"<x-profile data-controller="extra" id="p" />"#,
        root = "tests/compiled",
    );
    let bare = rustblade::view!(source = "<x-profile />", root = "tests/compiled");
    let same = rustblade::view!(
        source = r#"<x-profile data-controller="profile-controller" />"#,
        root = "tests/compiled",
    );
    assert_eq!(
        with_extra,
        r#"<div data-controller="profile-controller extra" id="p"></div>"#
    );
    assert_eq!(
        bare,
        r#"<div data-controller="profile-controller" id="x"></div>"#
    );
    assert_eq!(
        same,
        r#"<div data-controller="profile-controller" id="x"></div>"#
    );
}

/// Regression test: a child's `@push` outside its sections was dropped (0.3.0). Blade runs the
/// whole child template, in source order, before its layout, and prints its output outside
/// the sections before the layout's (0.7; checked against Laravel in tests/laravel-conformance).
#[test]
fn pushes_outside_sections_reach_the_layouts_stacks() {
    let title = "Pushed";
    let compiled = rustblade::view!("pushing", root = "tests/compiled", title);
    let expected = runtime("compiled-runtime")
        .render("pushing", &context! { title => title })
        .unwrap();
    assert_eq!(compiled, expected);
    assert!(
        compiled.contains("<link rel=\"c\">\n<link rel=\"a\">\n<link rel=\"b\">"),
        "{compiled:?}"
    );
    assert!(
        compiled.starts_with("<p>outside Pushed</p>\n"),
        "{compiled:?}"
    );
}

/// `@each`, `@env`/`@production` and `@stop` (0.4) render as the runtime engine renders them.
#[test]
fn each_env_and_stop_match_the_runtime_engine() {
    let engine = RustBlade::builder()
        .root(format!(
            "{}/tests/compiled-runtime",
            env!("CARGO_MANIFEST_DIR")
        ))
        .environment("staging")
        .build();
    let users = vec!["Ada <A>", "Grace"];
    let none: Vec<&str> = Vec::new();
    let compiled = rustblade::view!(
        "each",
        root = "tests/compiled",
        users = &users,
        none = &none
    );
    let expected = engine
        .render("each", &context! { users => users, none => none })
        .unwrap();
    assert_eq!(compiled, expected);
    assert!(
        compiled.contains("<li>0: Ada &lt;A&gt;</li><li>1: Grace</li>"),
        "{compiled:?}"
    );

    rustblade::compiled::set_environment("staging");
    let compiled = rustblade::view!("env", root = "tests/compiled");
    assert_eq!(compiled, engine.render("env", &context! {}).unwrap());
    assert_eq!(
        compiled,
        "<p>staging</p>\n<p>matched</p>\n<p>not prod</p>\n"
    );

    let title = "Stopped";
    let compiled = rustblade::view!("stopped", root = "tests/compiled", title);
    assert_eq!(
        compiled,
        engine
            .render("stopped", &context! { title => title })
            .unwrap()
    );
}

/// The constructs that have no data-expression form of their own, so they compile the same way
/// they parse: `@verbatim`, `@@`, `@{{ }}`, `{{-- --}}`, the remaining boolean attributes
/// (`@selected`, `@required`, `@readonly`), and `@prepend`/`@prependOnce`. They render as the
/// runtime engine renders them (the compiled-mode equivalence audit, C3).
#[test]
fn verbatim_escapes_boolean_attributes_and_prepends_match_the_runtime_engine() {
    let a = true;
    let b = false;
    let compiled = rustblade::view!("extras", root = "tests/compiled", a, b);
    let expected = runtime("compiled-runtime")
        .render("extras", &context! { a => a, b => b })
        .unwrap();
    // The audit's point: compiled output equals the runtime engine's, byte for byte.
    assert_eq!(compiled, expected);
    // @verbatim keeps its content literal; @@ and @{{ }} escape Blade syntax; a comment is gone.
    assert!(
        compiled.contains("{{ keep }} @at "),
        "verbatim: {compiled:?}"
    );
    assert!(compiled.contains("@bang"), "@@: {compiled:?}");
    assert!(
        compiled.contains("{{ mustache }}"),
        "@{{{{ }}: {compiled:?}"
    );
    assert!(
        !compiled.contains("hidden") && compiled.contains("shown"),
        "comment: {compiled:?}"
    );
    // The remaining boolean attributes: true prints the name, false omits it.
    assert!(
        compiled.contains("<option selected>o</option>"),
        "selected: {compiled:?}"
    );
    assert!(
        compiled.contains("<input required >"),
        "required/readonly: {compiled:?}"
    );
    // @prepend and @prependOnce feed @stack, newest first (prependOnce was added last).
    assert!(
        compiled.contains("<b>once</b>\n<i>first</i>"),
        "prepends: {compiled:?}"
    );
}

/// `@aware` and slot attributes (0.4) render as the runtime engine renders them.
#[test]
fn aware_and_slot_attributes_match_the_runtime_engine() {
    let compiled = rustblade::view!("aware", root = "tests/compiled");
    let expected = runtime("compiled-runtime")
        .render("aware", &context! {})
        .unwrap();
    assert_eq!(compiled, expected);
    assert_eq!(
        compiled,
        // The line break after each component tag goes, as in Blade.
        "<ul class=\"menu-purple\"><li class=\"item-purple\">One</li><li class=\"item-red\">Two</li></ul><ul class=\"menu-gray\"><li class=\"item-gray\">Three</li></ul><li class=\"item-gray\">Alone</li><section><h2 class=\"font-bold\" id=\"t\">Title</h2>Body</section>"
    );
}

/// `route()` in compiled templates (decision R-7): Blade's one to three arguments, Laravel
/// Rust's parameter forms, and the runtime engine's URLs.
#[test]
fn route_matches_the_runtime_engine() {
    let routes = rustblade::Routes::new()
        .root("https://acme.test")
        .add("articles", "/articles")
        .add("articles.show", "/articles/{article:slug}")
        .add("archive", "/archive/{year}/{month?}");
    rustblade::compiled::set_routes(routes.clone());
    #[derive(serde::Serialize)]
    struct Article {
        id: u32,
        slug: &'static str,
    }
    let article = Article {
        id: 1,
        slug: "hello-world",
    };
    let tag = "rust lang";
    let compiled = rustblade::view!(
        source = "{{ route(\"articles\") }}|{{ route(\"articles\", [(\"tag\", tag)]) }}|{{ route(\"articles.show\", rustblade::compiled::model(&article)) }}|{{ route(\"articles.show\", article.slug, false) }}|{{ route(\"archive\", (2024, 5)) }}|{{ route(\"archive\", 2024) }}",
        article = &article,
        tag,
    );
    let engine = RustBlade::builder().routes(routes).build();
    let runtime = engine
        .render_source(
            "{{ route('articles') }}|{{ route('articles', { 'tag': tag }) }}|{{ route('articles.show', [article]) }}|{{ route('articles.show', article.slug, false) }}|{{ route('archive', [2024, 5]) }}|{{ route('archive', 2024) }}",
            &context! { tag => tag, article => context! { id => 1, slug => "hello-world" } },
        )
        .unwrap();
    assert_eq!(compiled, runtime);
    assert_eq!(
        compiled,
        "https://acme.test/articles|https://acme.test/articles?tag=rust%20lang|https://acme.test/articles/hello-world|/articles/hello-world|https://acme.test/archive/2024/5|https://acme.test/archive/2024"
    );

    // A missing route fails the render with Laravel's message.
    let page = MissingRoute;
    assert!(page.render().is_err());
    assert_eq!(
        rustblade::compiled::last_error().as_deref(),
        Some("Route [nope] not defined.")
    );
}

#[derive(rustblade::Template)]
#[template(source = "{{ route(\"nope\") }}")]
struct MissingRoute;

/// `@can`, `@cannot`, `@canany`, `@auth` with `@elsecan` (0.4) render as the runtime engine
/// renders them, from the same `Gate`.
#[test]
fn gate_directives_match_the_runtime_engine() {
    #[derive(serde::Serialize)]
    struct Post {
        id: i64,
        author_id: i64,
    }
    let post = Post {
        id: 1,
        author_id: 7,
    };
    let other = Post {
        id: 2,
        author_id: 8,
    };
    let gate = rustblade::Gate::new()
        .authenticated(true)
        .allow("update", &post)
        .deny("update", &other)
        .deny("delete", &post)
        .allow("publish", ());
    let compiled = rustblade::view!(
        "gate",
        root = "tests/compiled",
        __gate = &gate,
        post = &post,
        other = &other
    );
    let mut data = rustblade::Map::new();
    data.insert("post", rustblade::to_value(&post).unwrap());
    data.insert("other", rustblade::to_value(&other).unwrap());
    let expected = runtime("compiled-runtime")
        .render_with(
            rustblade::RenderRequest::view("gate")
                .data(data)
                .gate(&gate),
        )
        .unwrap();
    assert_eq!(compiled, expected);
    assert_eq!(
        compiled,
        "<p>in</p>\n<p>edit</p>\n<p>publish instead</p>\n<p>keep</p>\n<p>any</p>\n"
    );
}

/// `@component`/`@componentFirst` with `@slot` (0.4) render as the runtime engine renders them.
#[test]
fn directive_components_match_the_runtime_engine() {
    let compiled = rustblade::view!("directive-component", root = "tests/compiled");
    let expected = runtime("compiled-runtime")
        .render("directive-component", &context! {})
        .unwrap();
    assert_eq!(compiled, expected);
    assert!(
        compiled.contains(
            "<h3 class=\"big\">Oops & more</h3>Something went wrong.<small>Fix &lt;it&gt;</small>"
        ),
        "{compiled:?}"
    );
}

// --- Isolation, found in the 0.7 review ------------------------------------------------------

/// The generated code shadows the caller's variables inside a component; the component's own
/// attributes and slot are untouched. The bypasses the review found (indexing, calling,
/// `format!` captures, `self`) are `compile_fail` doctests on `compiled::HiddenCallerVariable`.
#[test]
fn components_still_see_their_own_attributes_and_slots() {
    let html = rustblade::view!(
        source = r#"<x-alert kind="error">body</x-alert>"#,
        root = "tests/compiled",
    );
    assert!(
        html.contains("alert-error") && html.contains("body"),
        "{html}"
    );
}

/// Blade's other tag spelling, `<x:name>`, names the same component.
#[test]
fn the_x_colon_spelling_names_the_same_component() {
    let dash = rustblade::view!(
        source = r#"<x-alert kind="error">body</x-alert>"#,
        root = "tests/compiled",
    );
    let colon = rustblade::view!(
        source = r#"<x:alert kind="error">body</x:alert>"#,
        root = "tests/compiled",
    );
    assert_eq!(dash, colon);
}

/// Found in the 0.7 review: a caller's class (text) merged with a trusted default (markup)
/// became markup, printed with only `"` escaped, so `<`, `>` and `&` from data came out raw.
#[test]
fn merged_classes_keep_untrusted_text_escaped() {
    let user = "&quot; onmouseover=alert(1) <script>";
    let html = rustblade::view!(
        source = r#"<x-trusted-class :class="user" />"#,
        root = "tests/compiled",
        user,
    );
    assert_eq!(
        html,
        r#"<b class="x&amp;y &amp;quot; onmouseover=alert(1) &lt;script&gt;"></b>"#
    );
}

/// Found in the 0.7 review: `last_error` was never cleared, so a later failure (or success)
/// on the same thread still reported an earlier render's route error.
#[test]
fn last_error_belongs_to_the_last_render() {
    use rustblade::Template;

    #[derive(Template)]
    #[template(source = r#"{{ route("missing") }}"#)]
    struct Missing;

    #[derive(Template)]
    #[template(source = "ok")]
    struct Fine;

    rustblade::compiled::set_routes(rustblade::Routes::new());
    assert!(Missing.render().is_err());
    assert!(rustblade::compiled::last_error().is_some());
    assert_eq!(Fine.render().unwrap(), "ok");
    assert_eq!(rustblade::compiled::last_error(), None);
}

/// Booleans and floats print as PHP prints them, as in runtime templates (0.7).
#[test]
fn booleans_and_floats_print_as_php_prints_them() {
    let (yes, no, big, half, whole) = (true, false, 1e25_f64, 2.5_f64, 2.0_f64);
    let html = rustblade::view!(
        source = "{{ yes }}|{{ no }}|{{ big }}|{{ half }}|{{ whole }}|{{ &yes }}",
        yes,
        no,
        big,
        half,
        whole
    );
    assert_eq!(html, "1||1.0E+25|2.5|2|1");
}

/// A case without `@break` falls through into the next, as in PHP and runtime templates (0.7).
#[test]
fn switch_cases_fall_through() {
    let render = |n: i32| {
        let html = rustblade::view!(
            source = "@switch(n) @case(1) one @case(2) two @break @case(3) three @default other @endswitch",
            n
        );
        html.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    assert_eq!(render(1), "one two");
    assert_eq!(render(2), "two");
    assert_eq!(render(3), "three other");
    assert_eq!(render(9), "other");
}

/// Quoted component attributes are escaped strings, as in Blade and runtime templates (0.7):
/// `{{ }}` of the prop escapes them again; the bag prints them once.
#[test]
fn quoted_component_attributes_escape_as_in_blade() {
    let v = "A&B <i>";
    let source = "<x-echo-prop title=\"Tom &amp; Jerry\" sub=\"{{ v }} x\" data-z=\"{{ v }}\" />";
    let compiled = rustblade::view!(
        source = "<x-echo-prop title=\"Tom &amp; Jerry\" sub=\"{{ v }} x\" data-z=\"{{ v }}\" />",
        root = "tests/compiled/docs",
        v
    );
    let runtime = RustBlade::builder()
        .root(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compiled/docs"))
        .build()
        .render_source(source, &context! { v })
        .unwrap();
    assert_eq!(
        runtime,
        "<b>Tom &amp;amp; Jerry</b><i>A&amp;amp;B &amp;lt;i&amp;gt; x</i><u data-z=\"A&amp;B &lt;i&gt;\"></u>\n"
    );
    assert_eq!(compiled, runtime);
}

/// `@code`, `@for` and `@while` (0.7): Rust statements and Rust's loops.
#[test]
fn code_for_and_while_are_rust() {
    let items = vec!["a", "b"];
    let html = rustblade::view!(
        source = "@code\n    let mut total = 0;\n    let label = \"n\";\n@endcode\n@for(i in (1..=4).rev())@continue(i == 2)@code(total += i){{ i }}@endfor|{{ label }}={{ total }}|@for(item in items){{ item }}@endfor|@code(let mut n = 3)@while(n > 0){{ n }}@code(n -= 1)@endwhile",
        items
    );
    assert_eq!(html, "431|n=8|ab|321");
    // The same template, runtime: RustBlade's assignments give the same page.
    let runtime = RustBlade::builder()
        .build()
        .render_source(
            "@code\n    let mut total = 0;\n    let label = 'n';\n@endcode\n@for(i in (1..=4).rev())@continue(i == 2)@code(total += i){{ i }}@endfor|{{ label }}={{ total }}|@for(item in items){{ item }}@endfor|@code(let mut n = 3)@while(n > 0){{ n }}@code(n -= 1)@endwhile",
            &context! { items => vec!["a", "b"] },
        )
        .unwrap();
    assert_eq!(runtime, html);
}

/// In `#[derive(Template)]`, a name bound in `@code` is a variable, not `self.name`.
#[test]
fn code_bindings_in_derived_templates() {
    #[derive(rustblade::Template)]
    #[template(
        source = "@code(let mut sum = 0)@for(p in prices)@code(sum += *p)@endfor{{ sum }} of {{ prices.len() }}"
    )]
    struct Cart {
        prices: Vec<i64>,
    }
    use rustblade::Template as _;
    let cart = Cart { prices: vec![2, 3] };
    assert_eq!(cart.render().unwrap(), "5 of 2");
}
