//! Custom directives (decision R-6): the two ways applications use Laravel's
//! `Blade::directive`, printing a value and setting a variable.

use rustblade::{Html, MemoryLoader, RustBlade, Value, context};

fn engine(templates: &[(&str, &str)]) -> RustBlade {
    let mut loader = MemoryLoader::new();
    for (name, source) in templates {
        loader.insert(name, *source).unwrap();
    }
    RustBlade::builder()
        .loader(loader)
        .directive("upper", |args: &[Value]| match args {
            [Value::Str(text)] => Ok(Value::from(text.to_uppercase())),
            _ => Err("@upper(text) takes one string".to_owned()),
        })
        .directive("icon", |args: &[Value]| {
            let name = match args {
                [] => "default".to_owned(),
                [Value::Str(name)] => name.to_string(),
                _ => return Err("@icon(name)".to_owned()),
            };
            Ok(Value::Html(Html::trusted(format!(
                "<svg id=\"{name}\"></svg>"
            ))))
        })
        .assign_directive("title", "title")
        .assign_directive("canonical", "canonical")
        .build()
}

fn render(templates: &[(&str, &str)], name: &str) -> String {
    match engine(templates).render(name, &context! { name => "a<b>" }) {
        Ok(html) => html,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn output_directives_print_like_echoes() {
    let html = render(
        &[(
            "page",
            "<p>@upper(name)</p><p>@icon('logo')</p><p>@icon</p>",
        )],
        "page",
    );
    // A string is escaped; trusted HTML isn't.
    assert_eq!(
        html,
        "<p>A&lt;B&gt;</p><p><svg id=\"logo\"></svg></p><p><svg id=\"default\"></svg></p>"
    );
}

#[test]
fn errors_name_the_directive() {
    let error = engine(&[("page", "@upper(1)")])
        .render("page", &context! {})
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("`@upper` failed: @upper(text) takes one string"),
        "{error}"
    );
    let error = engine(&[("page", "@title('a', 'b')")])
        .render("page", &context! {})
        .unwrap_err();
    assert!(error.to_string().contains("takes 1 argument"), "{error}");
}

/// laravel.io's `@title`: the child sets it, and the layout reads it.
#[test]
fn assigning_directives_reach_the_layout_and_later_includes() {
    // The layout alone: nothing set.
    let html = render(
        &[(
            "layout",
            "<title>{{ title ?? 'Site' }}</title>\n<link href=\"{{ canonical ?? '/' }}\">\n@yield('content')",
        )],
        "layout",
    );
    assert_eq!(html, "<title>Site</title>\n<link href=\"/\">\n");

    let html = render(
        &[
            (
                "layout",
                "<title>{{ title ?? 'Site' }}</title>\n<link href=\"{{ canonical ?? '/' }}\">\n@yield('content')",
            ),
            ("partials.heading", "<h1>{{ title }}</h1>"),
            (
                "page",
                "@extends('layout')\n@title('News & views')\n@canonical('/news')\n@section('content')\n@include('partials.heading')\n@endsection",
            ),
        ],
        "page",
    );
    assert_eq!(
        html,
        "<title>News &amp; views</title>\n<link href=\"/news\">\n<h1>News &amp; views</h1>\n"
    );
}

#[test]
fn unregistered_names_stay_text_as_in_blade() {
    let html = RustBlade::builder()
        .build()
        .render_source("@title('x') @@title", &context! {})
        .unwrap();
    assert_eq!(html, "@title('x') @title");
    // `@@` escapes a registered directive too.
    let html = render(&[("page", "@@upper(name)")], "page");
    assert_eq!(html, "@upper(name)");
}

#[test]
#[should_panic(expected = "one of Blade's own directives")]
fn blades_own_directives_cant_be_registered() {
    let _ = RustBlade::builder().assign_directive("section", "section");
}
