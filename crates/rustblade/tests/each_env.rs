//! `@each`, `@env` and `@production` (0.4), as Laravel's `renderEach` and
//! `app()->environment()`.

use rustblade::{MemoryLoader, RustBlade, context};

fn engine(templates: &[(&str, &str)], environment: &str) -> RustBlade {
    let mut loader = MemoryLoader::new();
    for (name, source) in templates {
        loader.insert(name, *source).unwrap();
    }
    RustBlade::builder()
        .loader(loader)
        .environment(environment)
        .share("site", "Acme")
        .build()
}

#[test]
fn each_renders_the_view_per_item_in_its_own_scope() {
    let engine = engine(
        &[
            ("page", "<ul>@each('row', users, 'user', 'none')</ul>"),
            // `key` and the item; shared data; not the caller's `secret`.
            (
                "row",
                "<li>{{ key }}:{{ user }}@ {{ site }}{{ secret ?? '' }}</li>",
            ),
            ("none", "<li>none {{ secret ?? '-' }}</li>"),
        ],
        "production",
    );
    let html = engine
        .render(
            "page",
            &context! { users => vec!["Ada", "Grace"], secret => "s" },
        )
        .unwrap();
    assert_eq!(html, "<ul><li>0:Ada@ Acme</li><li>1:Grace@ Acme</li></ul>");

    let html = engine
        .render(
            "page",
            &context! { users => Vec::<String>::new(), secret => "s" },
        )
        .unwrap();
    assert_eq!(html, "<ul><li>none -</li></ul>");
}

#[test]
fn each_takes_maps_and_raw_text() {
    let engine = engine(
        &[
            (
                "page",
                "@each('row', prices, 'price', 'raw|<em>no prices</em>')",
            ),
            ("row", "{{ key }}={{ price }};"),
        ],
        "production",
    );
    let html = engine
        .render(
            "page",
            &context! { prices => context! { tea => 2, cake => 3 } },
        )
        .unwrap();
    assert_eq!(html, "tea=2;cake=3;");
    let html = engine
        .render("page", &context! { prices => context! {} })
        .unwrap();
    assert_eq!(html, "<em>no prices</em>");

    // `raw|` prints unescaped, so it can't come from data.
    let engine = self::engine(
        &[("page", "@each('row', [], 'x', text)"), ("row", "")],
        "production",
    );
    let error = engine
        .render("page", &context! { text => "raw|<script>" })
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("must be a string written in the template"),
        "{error}"
    );
}

#[test]
fn env_and_production_test_the_environment() {
    let source = "@production\nP\n@endproduction\n@env('local')\nL\n@else\nnot local\n@endenv\n@env(['staging', 'dev*'])\nS\n@endenv\n@env('qa', 'local')\nQ\n@endenv\n";
    let render = |environment: &str| {
        engine(&[("page", source)], environment)
            .render("page", &context! {})
            .unwrap()
    };
    assert_eq!(render("production"), "P\nnot local\n");
    assert_eq!(render("local"), "L\nQ\n");
    assert_eq!(render("development"), "not local\nS\n");
    assert_eq!(render("staging"), "not local\nS\n");
}

#[test]
fn the_environment_defaults_to_production() {
    // Unless `APP_ENV` is set, as in Laravel's `config/app.php`.
    let expected = std::env::var("APP_ENV").unwrap_or_else(|_| "production".to_owned());
    let html = RustBlade::builder()
        .build()
        .render_source("@production yes @else no @endproduction", &context! {})
        .unwrap();
    assert_eq!(
        html.trim(),
        if expected == "production" {
            "yes"
        } else {
            "no"
        }
    );
}

/// `loop` is only built when the body may read it (0.5); everything that can see it still does.
#[test]
fn loop_reaches_includes_nested_loops_and_slots() {
    let engine = engine(
        &[
            // The include reads `loop`, though the loop's own body doesn't mention it.
            ("page", "@foreach(rows as row)@include('row')@endforeach"),
            ("row", "[{{ loop.index }}:{{ row }}]"),
            (
                "nested",
                "@foreach(rows as a)@foreach(rows as b)({{ loop.parent.index }}{{ loop.index }})@endforeach @endforeach",
            ),
            (
                "slots",
                "@foreach(rows as row)<x-box>{{ loop.iteration }}</x-box>@endforeach",
            ),
            ("components.box", "<b>{{ slot }}</b>"),
            (
                "plain",
                "@foreach(rows as row){{ row }}@if(loop.last) last @endif|@endforeach",
            ),
        ],
        "production",
    );
    let render = |name: &str| {
        engine
            .render(name, &context! { rows => ["a", "b"] })
            .unwrap()
    };
    assert_eq!(render("page"), "[0:a][1:b]");
    assert_eq!(render("nested"), "(00)(01) (10)(11) ");
    assert_eq!(render("slots"), "<b>1</b><b>2</b>");
    assert_eq!(render("plain"), "a|b last |");
}
