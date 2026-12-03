//! The API framework adapters use: `RenderRequest`, fragments, helper-backed directives.

use rustblade::{Escape, Html, Map, MemoryLoader, RenderRequest, RustBlade, Value, context};

fn engine(templates: &[(&str, &str)]) -> RustBlade {
    let mut loader = MemoryLoader::new();
    for (name, source) in templates {
        loader.insert(name, *source).unwrap();
    }
    RustBlade::builder().loader(loader).build()
}

fn map(entries: &[(&str, Value)]) -> Map {
    entries
        .iter()
        .map(|(name, value)| ((*name).into(), value.clone()))
        .collect()
}

#[test]
fn data_layers_shared_under_view_data_and_visible_to_components() {
    let engine = engine(&[
        ("page", "{{ user }} {{ app }} <x-who />"),
        ("components.who", "[{{ user }}]"),
    ]);
    let html = engine
        .render_with(
            RenderRequest::view("page")
                .shared(map(&[
                    ("user", Value::from("shared")),
                    ("app", Value::from("Laravel")),
                ]))
                .data(map(&[("user", Value::from("view"))])),
        )
        .unwrap();
    // The view's data wins in the view; the component sees only shared data.
    assert_eq!(html, "view Laravel [shared]");
}

#[test]
fn plain_text_renders_are_not_escaped() {
    let engine = engine(&[("mail", "Hi {{ name }}")]);
    let request = || RenderRequest::view("mail").data(map(&[("name", Value::from("Tom & Jerry"))]));
    assert_eq!(engine.render_with(request()).unwrap(), "Hi Tom &amp; Jerry");
    assert_eq!(
        engine.render_with(request().escape(Escape::None)).unwrap(),
        "Hi Tom & Jerry"
    );
}

#[test]
fn fragments_render_alone_with_their_layout_evaluated() {
    let engine = engine(&[
        ("layout", "<html>@stack('js')@yield('content')</html>"),
        (
            "users.index",
            "@extends('layout')@section('content')<form>search</form><ul>@fragment('results')@foreach(users as u)<li>{{ u }}</li>@endforeach @endfragment</ul>@endsection",
        ),
    ]);
    let context = context! { users => vec!["Ada", "Grace"] };
    assert_eq!(
        engine.render("users.index", &context).unwrap(),
        "<html><form>search</form><ul><li>Ada</li><li>Grace</li> </ul></html>"
    );
    assert_eq!(
        engine
            .render_fragment("users.index", "results", &context)
            .unwrap(),
        "<li>Ada</li><li>Grace</li> "
    );
    let error = engine
        .render_fragment("users.index", "nope", &context)
        .unwrap_err();
    assert_eq!(error.message(), "the view has no fragment `nope`");
}

#[test]
fn error_and_session_directives_bind_the_helpers_result() {
    let engine = engine(&[(
        "form",
        "@error('email')<p>{{ message }}</p>@else ok @enderror|@error('name', 'login')<p>{{ message }}</p>@enderror|@session('status')<b>{{ value }}</b>@endsession",
    )]);
    let html = engine
        .render_with(
            RenderRequest::view("form")
                .helper("error", |args: &[Value]| {
                    Ok(match args {
                        [Value::Str(field)] if &**field == "email" => {
                            Value::from("Invalid <email>")
                        }
                        [Value::Str(_), Value::Str(form)] if &**form == "login" => {
                            Value::from("Required")
                        }
                        _ => Value::Null,
                    })
                })
                .helper("session", |_: &[Value]| Ok(Value::from("Saved"))),
        )
        .unwrap();
    assert_eq!(
        html,
        "<p>Invalid &lt;email&gt;</p>|<p>Required</p>|<b>Saved</b>"
    );
}

#[test]
fn csrf_and_vite_print_what_their_helpers_return() {
    let engine = engine(&[("page", "<form>@csrf</form>@vite(['resources/js/app.ts'])")]);
    let html = engine
        .render_with(
            RenderRequest::view("page")
                .helper("csrf_field", |_: &[Value]| {
                    Ok(Value::Html(Html::trusted(
                        r#"<input type="hidden" name="_token" value="t">"#,
                    )))
                })
                .helper("vite", |args: &[Value]| {
                    Ok(Value::Html(Html::trusted(format!(
                        "<script src=\"{}\"></script>",
                        args.len()
                    ))))
                }),
        )
        .unwrap();
    assert_eq!(
        html,
        r#"<form><input type="hidden" name="_token" value="t"></form><script src="1"></script>"#
    );
}

#[test]
fn framework_directives_without_their_helpers_say_what_is_missing() {
    let engine = engine(&[("a", "@csrf"), ("b", "@error('x') @enderror")]);
    let error = engine.render("a", &context! {}).unwrap_err();
    assert_eq!(error.message(), "unknown helper `csrf_field`");
    let error = engine.render("b", &context! {}).unwrap_err();
    assert_eq!(
        error.message(),
        "`@error` needs the `error` helper, which isn't registered"
    );
}

#[test]
fn request_helpers_override_engine_helpers_for_one_render() {
    let engine = RustBlade::builder()
        .loader(MemoryLoader::new().with("page", "{{ json('a') }}"))
        .build();
    assert_eq!(
        engine.render("page", &context! {}).unwrap(),
        "&quot;a&quot;"
    );
    let html = engine
        .render_with(
            RenderRequest::view("page").helper("json", |_: &[Value]| Ok(Value::from("override"))),
        )
        .unwrap();
    assert_eq!(html, "override");
    assert_eq!(
        engine.render("page", &context! {}).unwrap(),
        "&quot;a&quot;",
        "only that render"
    );
}

#[test]
fn errors_carry_the_whole_template_source() {
    let engine = engine(&[("page", "line one\n{{ nobody }}\n")]);
    let error = engine.render("page", &context! {}).unwrap_err();
    assert_eq!(error.source_text(), Some("line one\n{{ nobody }}\n"));
    assert_eq!(error.line(), Some(2));
}
