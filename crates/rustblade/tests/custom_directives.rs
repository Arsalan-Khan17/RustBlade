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

// --- Custom conditions (`Blade::if`) ----------------------------------------------------------

/// `@disk(name)` is true for `local`, as in Laravel's documentation of `Blade::if`; `@admin`
/// takes no arguments.
fn conditions() -> RustBlade {
    RustBlade::builder()
        .if_directive("disk", |args: &[Value]| match args {
            [Value::Str(name)] => Ok(&**name == "local"),
            _ => Err("@disk(name) takes one disk name".to_owned()),
        })
        .if_directive("admin", |args: &[Value]| Ok(args.is_empty()))
        .build()
}

fn check(source: &str) -> String {
    match conditions().render_source(source, &context! { disk => "s3", flag => true }) {
        Ok(html) => html,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn conditions_make_the_four_directives_blade_makes() {
    // `x@enddisk` would be text, as in Blade (`\B@`), so directives follow a space.
    assert_eq!(
        check("@disk('local')A @elsedisk('s3')B @else C @enddisk"),
        "A "
    );
    assert_eq!(
        check("@disk(disk)A @elsedisk('local')B @else C @enddisk"),
        "B "
    );
    assert_eq!(
        check("@disk(disk)A @elsedisk(disk)B @else C @enddisk"),
        " C "
    );
    assert_eq!(check("@unlessdisk('s3')yes @enddisk"), "yes ");
    assert_eq!(check("@unlessdisk('local')yes @else no @enddisk"), " no ");
    // `@elseif` and `@else` work inside, as Blade compiles all of them to PHP's `if`.
    assert_eq!(check("@disk(disk)A @elseif(flag)D @enddisk"), "D ");
    // Without parentheses, the function gets no arguments.
    assert_eq!(
        check("@admin yes @endadmin|@unlessadmin no @endadmin"),
        " yes |"
    );
    // Nested, and a line holding only the directive disappears, like `@if`'s (D-8).
    assert_eq!(
        check(
            "@disk('local')
@admin
both
@endadmin
@enddisk
"
        ),
        "both
"
    );
}

#[test]
fn condition_errors_name_the_directive() {
    let error = conditions()
        .render_source("@disk(1)x @enddisk", &context! {})
        .unwrap_err();
    assert_eq!(error.message(), "`@disk`: @disk(name) takes one disk name");

    let error = conditions()
        .render_source("@disk('local')x", &context! {})
        .unwrap_err();
    assert_eq!(
        error.message(),
        "`@disk` is never closed: expected `@enddisk`"
    );

    let error = conditions()
        .render_source("@disk('local')x @endadmin", &context! {})
        .unwrap_err();
    assert_eq!(error.message(), "unexpected `@endadmin`");

    let error = conditions()
        .render_source("x @elsedisk('s3')", &context! {})
        .unwrap_err();
    assert_eq!(error.message(), "unexpected `@elsedisk`");
}

#[test]
fn a_condition_can_be_registered_again_as_another_kind() {
    let engine = RustBlade::builder()
        .if_directive("disk", |_: &[Value]| Ok(true))
        .directive("disk", |_: &[Value]| Ok(Value::from("printed")))
        .build();
    assert_eq!(
        engine
            .render_source("@disk('a') @enddisk", &context! {})
            .unwrap(),
        "printed @enddisk"
    );
}

#[test]
#[should_panic(expected = "would make `@endComponentFirst`")]
fn conditions_cant_make_blades_own_directives() {
    let _ = RustBlade::builder().if_directive("ComponentFirst", |_: &[Value]| Ok(true));
}

/// Found in the 0.7 review: an assign directive could set `loop`, a component's `attributes`
/// or `slot`, or the gate's variable, changing what templates see.
#[test]
fn assign_directives_cannot_set_reserved_variables() {
    for variable in [
        "loop",
        "attributes",
        "slot",
        rustblade::GATE_VARIABLE,
        "not a name",
    ] {
        let result = std::panic::catch_unwind(|| {
            rustblade::RustBlade::builder().assign_directive("pick", variable)
        });
        assert!(result.is_err(), "{variable}");
    }
    let _ = rustblade::RustBlade::builder().assign_directive("title", "title");
}
