//! Components, props, slots and attribute bags (Milestone 4).

use rustblade::{Component, Context, ErrorKind, Map, MemoryLoader, RustBlade, Value, context};

fn engine(templates: &[(&str, &str)]) -> RustBlade {
    let mut loader = MemoryLoader::new();
    for (name, source) in templates {
        loader.insert(name, *source).unwrap();
    }
    RustBlade::builder().loader(loader).build()
}

fn render(templates: &[(&str, &str)], context: &Context) -> String {
    match engine(templates).render("page", context) {
        Ok(html) => html,
        Err(error) => panic!("{error}"),
    }
}

fn fail(templates: &[(&str, &str)], context: &Context) -> rustblade::Error {
    engine(templates).render("page", context).unwrap_err()
}

// --- Blade's documented examples -------------------------------------------------------------

#[test]
fn the_alert_example() {
    let templates = [
        (
            "page",
            "<x-alert type=\"success\">\n    Everything worked!\n</x-alert>",
        ),
        (
            "components.alert",
            "<div class=\"alert alert-{{ type }}\">{{ slot }}</div>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        "<div class=\"alert alert-success\">Everything worked!</div>"
    );
}

#[test]
fn prepends_appends_to_a_default_as_blade_does() {
    // Blade's "non-class attribute merging" example.
    let templates = [
        (
            "page",
            "<x-profile data-controller=\"extra\" id=\"p\" />|<x-profile />|<x-profile data-controller=\"profile-controller\" />",
        ),
        (
            "components.profile",
            "<div {{ attributes.merge({ 'data-controller': attributes.prepends('profile-controller'), id: 'x' }) }}></div>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        "<div data-controller=\"profile-controller extra\" id=\"p\"></div>|<div data-controller=\"profile-controller\" id=\"x\"></div>|<div data-controller=\"profile-controller\" id=\"x\"></div>"
    );
    let error = fail(
        &[
            ("page", "<x-p />"),
            ("components.p", "{{ attributes.prepends('a') }}"),
        ],
        &context! {},
    );
    assert!(error.to_string().contains("attributes.merge"), "{error}");
}

#[test]
fn the_x_colon_spelling_is_blades_too() {
    // Blade's tag compiler reads `x[-:]`: `<x:alert>` and `<x:slot:title>` are the same tags.
    let templates = [
        (
            "page",
            "<x:alert type=\"info\">\n    <x:slot:title>T</x:slot>\n    Body\n</x:alert>|<x:alert type=\"a\" />",
        ),
        (
            "components.alert",
            "<div class=\"alert-{{ type }}\">{{ title ?? '' }}:{{ slot }}</div>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        "<div class=\"alert-info\">T:Body</div>|<div class=\"alert-a\">:</div>"
    );
}

#[test]
fn components_repeated_in_a_loop_get_their_own_props_slots_and_errors() {
    // After the first use, a component's view comes from the render's own cache, including
    // a view found by the `index` fallback.
    let templates = [
        (
            "page",
            "@foreach([1, 2, 3] as n)<x-badge :n=\"n\">s{{ n }}</x-badge><x-panel :n=\"n\" />@endforeach",
        ),
        ("components.badge", "@props(['n'])[{{ n }}:{{ slot }}]"),
        ("components.panel.index", "({{ n }})"),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        "[1:s1](1)[2:s2](2)[3:s3](3)"
    );

    let templates = [
        (
            "page",
            "@foreach([{ name: 'a' }, 'not a map'] as item)\n<x-name :item=\"item\" />@endforeach",
        ),
        ("components.name", "{{ item.name }}"),
    ];
    let error = fail(&templates, &context! {});
    assert_eq!(error.template(), Some("components.name"));
    assert_eq!(error.notes(), ["in `<x-name>` at page:2"]);
}

#[test]
fn props_attributes_and_merge() {
    let templates = [
        (
            "page",
            "<x-alert type=\"error\" :message=\"message\" class=\"mb-4\" data-id=\"7\" />",
        ),
        (
            "components.alert",
            "@props({ type: 'info', message: null })\n<div {{ attributes.merge({ class: 'alert alert-' }) }}>{{ type }}: {{ message }}</div>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! { message => "Failed <hard>" }),
        r#"<div class="alert alert- mb-4" data-id="7">error: Failed &lt;hard&gt;</div>"#
    );
}

#[test]
fn prop_defaults_and_required_props() {
    let templates = [
        ("page", "<x-badge />|<x-badge kind=\"new\" />"),
        (
            "components.badge",
            "@props({ kind: 'plain' })\n[{{ kind }}]",
        ),
    ];
    assert_eq!(render(&templates, &context! {}), "[plain]|[new]");

    let templates = [
        ("page", "<x-card />"),
        ("components.card", "@props(['user'])\n{{ user }}"),
    ];
    let error = fail(&templates, &context! {});
    assert_eq!(
        error.message(),
        "`<x-card>` requires the prop `user`, which wasn't passed"
    );
    assert_eq!(error.template(), Some("components.card"));
    assert_eq!(error.notes(), ["in `<x-card>` at page:1"]);
}

#[test]
fn kebab_case_attributes_become_camel_case_props() {
    let templates = [
        (
            "page",
            "<x-profile user-id=\"7\" :is-admin=\"true\" data-role=\"x\" />",
        ),
        (
            "components.profile",
            "@props(['userId', 'isAdmin'])\n{{ userId }} {{ isAdmin }} [{{ attributes }}]",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        // `true` prints `1`, as in PHP.
        r#"7 1 [data-role="x"]"#
    );
}

#[test]
fn class_and_attribute_methods() {
    let templates = [
        (
            "page",
            "<x-button class=\"mt-2\" type=\"submit\" wire:click=\"save\" disabled>Save</x-button>",
        ),
        (
            "components.button",
            "<button {{ attributes.class({ 'btn': true, 'btn-wide': false }).merge({ type: 'button' }) }}>{{ slot }}</button>\n{{ attributes.has('disabled') }} {{ attributes.get('type') }} {{ attributes.whereStartsWith('wire:') }} {{ attributes.only(['type']) }} {{ attributes({ id: 'x' }).get('id') }}",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        // Blade's merge puts the defaults' keys first: `type`, then the rest.
        "<button type=\"submit\" class=\"btn mt-2\" wire:click=\"save\" disabled=\"disabled\">Save</button>\n1 submit wire:click=\"save\" type=\"submit\" x"
    );
}

// --- Slots -----------------------------------------------------------------------------------

#[test]
fn named_slots_with_attributes() {
    let templates = [
        (
            "page",
            "<x-card>\n    <x-slot:title class=\"text-lg\">\n        Dashboard\n    </x-slot>\n    <p>Card content</p>\n    <x-slot name=\"footer\">Footer</x-slot>\n</x-card>",
        ),
        (
            "components.card",
            "<h2 {{ title.attributes }}>{{ title }}</h2><div>{{ slot }}</div><footer>{{ footer }}</footer>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        r#"<h2 class="text-lg">Dashboard</h2><div><p>Card content</p></div><footer>Footer</footer>"#
    );
}

#[test]
fn slot_methods_and_missing_slots() {
    let templates = [
        (
            "page",
            "<x-panel><x-slot:header><!-- nothing --></x-slot:header></x-panel>|<x-panel>Body</x-panel>",
        ),
        (
            "components.panel",
            "{{ slot.isEmpty() ? 'empty' : 'full' }} {{ (header ?? slot).hasActualContent() ? 'content' : 'none' }}",
        ),
    ];
    assert_eq!(render(&templates, &context! {}), "empty none|full content");
}

#[test]
fn slot_content_uses_the_callers_variables_and_may_be_conditional() {
    let templates = [
        (
            "page",
            "@foreach(users as user)<x-row>@if(loop.first)<x-slot:badge>first</x-slot>@endif{{ user }}</x-row>@endforeach",
        ),
        ("components.row", "[{{ slot }}{{ badge ?? '' }}]"),
    ];
    assert_eq!(
        render(&templates, &context! { users => vec!["a", "b"] }),
        "[afirst][b]"
    );
}

#[test]
fn nested_components_and_nested_named_slots() {
    let templates = [
        (
            "page",
            "<x-card><x-slot:title><x-icon name=\"star\" /> Top</x-slot><x-card><x-slot:title>Inner</x-slot>deep</x-card></x-card>",
        ),
        (
            "components.card",
            "<section><h2>{{ title }}</h2>{{ slot }}</section>",
        ),
        ("components.icon", "<i class=\"icon-{{ name }}\"></i>"),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        r#"<section><h2><i class="icon-star"></i> Top</h2><section><h2>Inner</h2>deep</section></section>"#
    );
}

// --- Scope, forwarding, resolution ----------------------------------------------------------

#[test]
fn components_do_not_see_the_callers_variables_but_see_shared_data() {
    let templates = [
        ("page", "<x-hello />"),
        ("components.hello", "{{ secret }}"),
    ];
    let error = fail(&templates, &context! { secret => "page data" });
    assert_eq!(error.message(), "undefined variable `secret`");

    let mut loader = MemoryLoader::new();
    loader.insert("page", "<x-hello />").unwrap();
    loader.insert("components.hello", "{{ app_name }}").unwrap();
    let engine = RustBlade::builder()
        .loader(loader)
        .share("app_name", "RustBlade")
        .build();
    assert_eq!(engine.render("page", &context! {}).unwrap(), "RustBlade");
}

#[test]
fn attributes_forward_into_nested_components() {
    let templates = [
        (
            "page",
            "<x-icon-button class=\"big\" aria-label=\"Close\" />",
        ),
        (
            "components.icon-button",
            "<x-button {{ attributes.merge({ class: 'icon' }) }}>x</x-button>",
        ),
        (
            "components.button",
            "<button {{ attributes }}>{{ slot }}</button>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        r#"<button class="icon big" aria-label="Close">x</button>"#
    );
}

#[test]
fn javascript_framework_attributes_pass_through() {
    let templates = [
        (
            "page",
            "<x-box @click=\"open = true\" ::class=\"{ shown: open }\" x-data />",
        ),
        ("components.box", "<div {{ attributes }}></div>"),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        r#"<div @click="open = true" :class="{ shown: open }" x-data=""></div>"#
    );
}

#[test]
fn component_resolution() {
    let templates = [
        (
            "page",
            "<x-forms.input /> <x-card /> <x-modal /> <x-billing::invoice />",
        ),
        ("components.forms.input", "input"),
        ("components.card.index", "card"),
        ("components.modal.modal", "modal"),
        ("billing::components.invoice", "invoice"),
    ];
    assert_eq!(render(&templates, &context! {}), "input card modal invoice");

    let error = fail(&[("page", "x\n <x-missing />")], &context! {});
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert_eq!(
        error.message(),
        "unknown component `<x-missing>`: no Rust component has that name, and none of these views exist: components.missing, components.missing.index, components.missing.missing"
    );
    assert_eq!((error.line(), error.column()), (Some(2), Some(2)));
}

#[test]
fn dynamic_components() {
    let templates = [
        (
            "page",
            "@foreach(kinds as kind)<x-dynamic-component :component=\"kind\" label=\"L\" />@endforeach",
        ),
        ("components.a", "A{{ label }} "),
        ("components.b", "B{{ attributes }} "),
    ];
    assert_eq!(
        render(&templates, &context! { kinds => vec!["a", "b"] }),
        r#"AL Blabel="L" "#
    );
}

#[test]
fn a_dynamic_components_name_can_be_written_in_the_tag() {
    // `component="b"` without the colon, as Blade allows.
    let templates = [
        (
            "page",
            "<x-dynamic-component component=\"b\" label=\"L\" />",
        ),
        ("components.b", "B{{ attributes }}"),
    ];
    assert_eq!(render(&templates, &context! {}), r#"Blabel="L""#);
}

#[test]
fn aware_ignores_a_parents_prop_defaults_as_blade_does() {
    let templates = [
        ("page", "<x-menu><x-menu-item>One</x-menu-item></x-menu>"),
        ("components.menu", "@props({ color: 'blue' })\n{{ slot }}"),
        (
            "components.menu-item",
            "@aware({ color: 'gray' })\n{{ color }}",
        ),
    ];
    assert_eq!(render(&templates, &context! {}), "gray");
}

#[test]
fn aware_reads_the_nearest_parents_props() {
    let templates = [
        (
            "page",
            "<x-menu color=\"purple\"><x-menu-item>One</x-menu-item><x-menu-item color=\"red\">Two</x-menu-item></x-menu>|<x-menu-item>Alone</x-menu-item>",
        ),
        (
            "components.menu",
            "@props({ color: 'gray' })\n<ul>{{ slot }}</ul>",
        ),
        (
            "components.menu-item",
            "@aware({ color: 'gray' })\n<li class=\"{{ color }}\" {{ attributes }}>{{ slot }}</li>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! {}),
        r#"<ul><li class="purple" >One</li><li class="red" >Two</li></ul>|<li class="gray" >Alone</li>"#
    );
}

struct Avatar;

impl Component for Avatar {
    fn view(&self) -> &str {
        "components.avatar"
    }

    fn props(&self) -> &[&str] {
        &["user"]
    }

    fn data(&self, attributes: &Map) -> Result<Context, String> {
        let Some(Value::Map(user)) = attributes.get("user") else {
            return Err("`user` must be a user".to_owned());
        };
        let Some(Value::Str(name)) = user.get("name") else {
            return Err("the user has no name".to_owned());
        };
        let initials: String = name
            .split_whitespace()
            .filter_map(|word| word.chars().next())
            .collect();
        Ok(context! { initials })
    }
}

#[test]
fn rust_backed_components() {
    let mut loader = MemoryLoader::new();
    loader
        .insert("page", "<x-avatar :user=\"user\" class=\"round\" />")
        .unwrap();
    loader
        .insert(
            "components.avatar",
            "<span {{ attributes }}>{{ initials }}</span>",
        )
        .unwrap();
    let engine = RustBlade::builder()
        .loader(loader)
        .component("avatar", Avatar)
        .build();
    let user = context! { name => "Ada Lovelace" };
    assert_eq!(
        engine.render("page", &context! { user }).unwrap(),
        r#"<span class="round">AL</span>"#
    );
    let error = engine
        .render("page", &context! { user => "not a map" })
        .unwrap_err();
    assert_eq!(error.message(), "`<x-avatar>`: `user` must be a user");
}

// --- Security and errors ---------------------------------------------------------------------

#[test]
fn attribute_values_are_escaped_in_the_bag_and_again_as_props() {
    // As in Blade: the bag prints the attribute escaped once; `{{ title }}` escapes the prop,
    // already escaped, a second time. Nothing is ever printed unescaped.
    let templates = [
        ("page", "<x-box title=\"a {{ evil }}\" :data-x=\"evil\" />"),
        ("components.box", "<div {{ attributes }}></div>{{ title }}"),
    ];
    let evil = "\"><script>alert(1)</script>";
    assert_eq!(
        render(&templates, &context! { evil }),
        r#"<div title="a &quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;" data-x="&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;"></div>a &amp;quot;&amp;gt;&amp;lt;script&amp;gt;alert(1)&amp;lt;/script&amp;gt;"#
    );
}

#[test]
fn component_errors() {
    let error = fail(&[("page", "@props(['x'])")], &context! {});
    assert_eq!(
        error.message(),
        "`@props` can only be used in a component's view"
    );

    let templates = [("page", "<x-a {{ notbag }} />"), ("components.a", "")];
    let error = fail(&templates, &context! { notbag => 1 });
    assert_eq!(
        error.message(),
        "only an attribute bag can be forwarded into a tag, but `notbag` is an int"
    );

    let templates = [("page", "<x-a />"), ("components.a", "@extends('x')")];
    let error = fail(&templates, &context! {});
    assert_eq!(
        error.message(),
        "the component view `components.a` extends a layout, which components can't"
    );

    let templates = [
        ("page", "<x-a />"),
        ("components.a", "{{ attributes.nope() }}"),
    ];
    let error = fail(&templates, &context! {});
    assert!(
        error.message().contains("attributes have no method `nope`"),
        "{error}"
    );

    let templates = [
        ("page", "<x-a :items=\"[1]\" />"),
        ("components.a", "<b {{ attributes }}>"),
    ];
    let error = fail(&templates, &context! {});
    assert_eq!(
        error.message(),
        "can't print `attributes`: the attribute `items` is a list, which has no HTML form"
    );
}

#[test]
fn stacks_and_once_work_from_components() {
    // The page renders before its layout, so the layout's stack sees the widgets' pushes.
    let templates = [
        (
            "page",
            "@extends('layout')@section('body')<x-widget /><x-widget />@endsection",
        ),
        ("layout", "<head>@stack('css')</head>@yield('body')"),
        ("components.widget", "w @pushOnce('css')<link>@endPushOnce"),
        // As in Blade, a stack shows what was pushed before it.
        (
            "same-view",
            "<head>@stack('css')</head><x-widget />@stack('css')",
        ),
    ];
    assert_eq!(render(&templates, &context! {}), "<head><link></head>w w ");
    assert_eq!(
        engine(&templates)
            .render("same-view", &context! {})
            .unwrap(),
        "<head></head>w <link>"
    );
}

#[test]
fn deeply_nested_components_stop_at_the_depth_limit_on_a_small_stack() {
    // On a 1 MiB thread (half of what test threads and Tokio workers get), component chains
    // longer than the nesting budget must end with the depth error, never a stack overflow.
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            // A chain through component views, and a chain through slot content.
            for (view, page) in [
                ("@if(true) <x-c{next} /> @endif", "<x-c0 />"),
                (
                    "@if(true) <x-c{next}>@isset(x) {{ slot }} @endisset</x-c{next}> @endif",
                    "<x-c0 />",
                ),
            ] {
                let mut loader = MemoryLoader::new();
                for level in 0..100 {
                    loader
                        .insert(
                            &format!("components.c{level}"),
                            view.replace("{next}", &(level + 1).to_string()),
                        )
                        .unwrap();
                }
                loader.insert("components.c100", "end").unwrap();
                loader.insert("page", page).unwrap();
                let engine = RustBlade::builder().loader(loader).build();
                let error = engine.render("page", &context! {}).unwrap_err();
                assert!(
                    error
                        .message()
                        .starts_with("templates are nested more than 64 levels deep"),
                    "{error}"
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

// --- Found by comparing with Laravel 13 ------------------------------------------------------

#[test]
fn literal_attribute_text_is_markup_as_in_blade() {
    // Laravel prints a component attribute's literal text as written and escapes only its
    // echoes, and trims every value it prints.
    let templates = [
        (
            "page",
            "<x-dyn title=\"Tom &amp; Jerry\" data-b=\"{{ v }} &amp; more\" :data-c=\"v\" data-h=\"{{ h }}\" class=\"  padded  \" />",
        ),
        ("components.dyn", "<span {{ attributes }}></span>"),
    ];
    let html = rustblade::Html::trusted("<b>bold</b>");
    assert_eq!(
        render(&templates, &context! { v => "A&B <i>", h => html }),
        "<span title=\"Tom &amp; Jerry\" data-b=\"A&amp;B &lt;i&gt; &amp; more\" data-c=\"A&amp;B &lt;i&gt;\" data-h=\"<b>bold</b>\" class=\"padded\"></span>"
    );
}

#[test]
fn attribute_values_used_as_props_are_escaped_as_blade_escapes_them() {
    // Blade passes a quoted attribute as a string with each echo escaped, and `{{ }}`
    // escapes that string again (`A&amp;amp;B`); `{!! !!}` prints it as passed. Checked
    // against Laravel in tests/laravel-conformance (`prop-escaping`).
    let templates = [
        (
            "page",
            "<x-echo title=\"Tom &amp; Jerry\" sub=\"{{ v }} x\" />",
        ),
        (
            "components.echo",
            "@props({ title: null, sub: null })\n<b>{{ title }}</b><i>{{ sub }}</i><u>{!! sub !!}</u>",
        ),
    ];
    assert_eq!(
        render(&templates, &context! { v => "A&B <i>" }),
        "<b>Tom &amp;amp; Jerry</b><i>A&amp;amp;B &amp;lt;i&amp;gt; x</i><u>A&amp;B &lt;i&gt; x</u>"
    );
}

/// Found in the 0.7 review: attribute names were printed as they are, and a map given to
/// `merge` makes its keys attribute names, so data could close the tag. A name with
/// whitespace, a quote, `<`, `>`, `/`, `=` or a control character is now a render error.
#[test]
fn attribute_names_from_data_cannot_inject_markup() {
    let engine = rustblade::RustBlade::builder()
        .loader(rustblade::MemoryLoader::new().with(
            "components.extra",
            "@props(['extra'])\n<input {{ attributes.merge(extra) }}>",
        ))
        .build();
    for name in [
        "a><script>alert(3)</script",
        "x\" onmouseover=\"alert(1)",
        "a b",
        "a=b",
        "a/",
    ] {
        let mut extra = rustblade::Map::new();
        extra.insert(name, rustblade::Value::from("v"));
        let mut data = rustblade::Map::new();
        data.insert("extra", rustblade::Value::from(extra));
        let result = engine.render_with(
            rustblade::RenderRequest::source("page", "<x-extra :extra=\"extra\" />").data(data),
        );
        let error = result.expect_err(name);
        assert!(
            error
                .message()
                .contains("isn't a valid HTML attribute name"),
            "{name}: {error}"
        );
    }
    // Ordinary names still work, including Alpine's and Livewire's.
    let mut extra = rustblade::Map::new();
    for name in [
        "data-id",
        "x-on:click",
        "@click",
        "wire:model.live",
        ":class",
    ] {
        extra.insert(name, rustblade::Value::from("v"));
    }
    let mut data = rustblade::Map::new();
    data.insert("extra", rustblade::Value::from(extra));
    let html = engine
        .render_with(
            rustblade::RenderRequest::source("page", "<x-extra :extra=\"extra\" />").data(data),
        )
        .unwrap();
    assert!(
        html.contains("x-on:click=\"v\"") && html.contains("@click=\"v\""),
        "{html}"
    );
}

#[test]
fn the_line_break_after_a_component_tag_goes_as_in_blade() {
    // Blade compiles a component tag to PHP ending in `?>`, after which PHP drops a line
    // break; the component's own output is trimmed at the start, as every view's is.
    let templates = [
        ("page", "<x-a>b</x-a>\nc\n<x-a />\nd"),
        ("components.a", "\n  [{{ slot }}]"),
    ];
    assert_eq!(render(&templates, &context! {}), "[b]c\n[]d");
}
