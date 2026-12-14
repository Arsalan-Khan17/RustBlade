//! Rendering: variable output, values, raw output and errors (Milestone 1 acceptance).

mod common;

use rustblade::{ErrorKind, Escape, Html, MemoryLoader, RawOutput, RustBlade, context};
use serde::Serialize;

#[derive(Serialize)]
struct User {
    name: String,
    email: String,
}

fn user(name: &str) -> User {
    User {
        name: name.to_owned(),
        email: format!("{}@example.com", name.to_lowercase()),
    }
}

fn engine() -> RustBlade {
    RustBlade::new(common::fixtures("basic"))
}

fn inline(source: &str, context: &rustblade::Context) -> Result<String, rustblade::Error> {
    RustBlade::builder().build().render_source(source, context)
}

#[test]
fn renders_the_milestone_one_template() {
    let html = engine()
        .render("welcome", &context! { user => user("Taylor") })
        .unwrap();
    assert_eq!(html, "<h1>Hello, Taylor</h1>\n");
}

#[test]
fn renders_nested_views_with_indexes_and_comments() {
    let users = vec![user("Ada"), user("Grace"), user("Linus")];
    let html = engine()
        .render("users.index", &context! { users, title => "Users" })
        .unwrap();
    assert_eq!(
        html,
        "<h1>Users</h1>\n<p>First: Ada &lt;ada@example.com&gt;</p>\n<p>Last: Linus</p>\n<p>Total: 3</p>\n"
    );
}

#[test]
fn renders_a_struct_as_the_whole_context() {
    #[derive(Serialize)]
    struct Page {
        user: User,
    }
    let html = engine()
        .render("welcome", &Page { user: user("Ada") })
        .unwrap();
    assert_eq!(html, "<h1>Hello, Ada</h1>\n");
}

#[test]
fn prints_each_kind_of_value() {
    let context = context! {
        nothing => Option::<i32>::None,
        yes => true,
        no => false,
        count => -42,
        ratio => 1.5,
        whole => 2.0,
        text => "plain",
    };
    let html = inline(
        "[{{ nothing }}][{{ yes }}][{{ no }}][{{ count }}][{{ ratio }}][{{ whole }}][{{ text }}]",
        &context,
    )
    .unwrap();
    // As PHP prints them: `true` is `1`, `false` nothing.
    assert_eq!(html, "[][1][][-42][1.5][2][plain]");
}

#[test]
fn prints_literals_and_keeps_text_byte_for_byte() {
    let html = inline(
        "  {{ 'it\\'s' }} é ✓ {{ 7 }}\r\n{{-- gone --}}{ not an echo }\n",
        &context! {},
    )
    .unwrap();
    assert_eq!(html, "it&#039;s é ✓ 7\r\n{ not an echo }\n");
}

#[test]
fn lists_and_maps_cannot_be_printed() {
    let error = inline("{{ users }}", &context! { users => vec![1, 2] }).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Render);
    assert_eq!(error.message(), "can't print `users`, which is a list");
}

#[test]
fn raw_output_prints_trusted_html() {
    let html = inline(
        "{!! body !!}|{{ body }}",
        &context! { body => Html::trusted("<b>bold</b>") },
    )
    .unwrap();
    assert_eq!(html, "<b>bold</b>|<b>bold</b>");
}

#[test]
fn trusted_html_inside_structs_stays_trusted() {
    #[derive(Serialize)]
    struct Post {
        title: String,
        body: Html,
    }
    let post = Post {
        title: "<Hi>".into(),
        body: Html::trusted("<p>Body</p>"),
    };
    let html = inline("{{ post.title }}{!! post.body !!}", &context! { post }).unwrap();
    assert_eq!(html, "&lt;Hi&gt;<p>Body</p>");
}

#[test]
fn raw_output_refuses_plain_strings() {
    let error = inline(
        "\n  {!! bio !!}",
        &context! { bio => "<script>alert(1)</script>" },
    )
    .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Render);
    assert_eq!(
        error.message(),
        "`{!! bio !!}` would print an untrusted string without escaping"
    );
    assert_eq!((error.line(), error.column()), (Some(2), Some(7)));
    assert!(error.help().unwrap().contains("Html::trusted"));
}

#[test]
fn raw_output_prints_scalars_which_cannot_carry_markup() {
    let html = inline(
        "{!! a !!}{!! b !!}{!! c !!}",
        &context! { a => 1, b => true, c => Option::<String>::None },
    )
    .unwrap();
    assert_eq!(html, "11");
}

#[test]
fn raw_strings_can_be_allowed_explicitly() {
    let engine = RustBlade::builder()
        .raw_output(RawOutput::AllowStrings)
        .build();
    let html = engine
        .render_source("{!! bio !!}", &context! { bio => "<em>hi</em>" })
        .unwrap();
    assert_eq!(html, "<em>hi</em>");
}

#[test]
fn escaping_can_be_turned_off_for_plain_text() {
    let engine = RustBlade::builder().escape(Escape::None).build();
    let text = engine
        .render_source("Hi {{ name }}", &context! { name => "Tom & Jerry" })
        .unwrap();
    assert_eq!(text, "Hi Tom & Jerry");
}

#[test]
fn missing_variables_are_located_errors() {
    let error = engine().render("welcome", &context! {}).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Render);
    assert_eq!(error.message(), "undefined variable `user`");
    assert_eq!(error.template(), Some("welcome"));
    assert!(error.path().unwrap().ends_with("welcome.blade.rs"));
    assert_eq!((error.line(), error.column()), (Some(1), Some(15)));

    let shown = error.to_string();
    assert!(shown.contains("welcome.blade.rs:1:15"), "{shown}");
    assert!(
        shown.contains("1 | <h1>Hello, {{ user.name }}</h1>"),
        "{shown}"
    );
    assert!(shown.contains("|               ^^^^"), "{shown}");
    assert!(shown.contains("= help: pass `user`"), "{shown}");
}

#[test]
fn missing_keys_are_located_errors() {
    let error = engine()
        .render("welcome", &context! { user => context! { email => "x" } })
        .unwrap_err();
    assert_eq!(error.message(), "`user` has no key `name`");
    assert_eq!((error.line(), error.column()), (Some(1), Some(15)));
}

#[test]
fn null_values_print_nothing_but_cannot_be_read_through() {
    let html = inline(
        "[{{ user.nickname }}]",
        &context! { user => context! { nickname => Option::<String>::None } },
    )
    .unwrap();
    assert_eq!(html, "[]");

    let error = inline(
        "{{ user.nickname.first }}",
        &context! { user => context! { nickname => Option::<String>::None } },
    )
    .unwrap_err();
    assert_eq!(
        error.message(),
        "can't read `first` because `user.nickname` is null"
    );
}

#[test]
fn invalid_syntax_is_a_located_error() {
    for (source, message, line, column) in [
        (
            "<p>\n  {{ user.name </p>",
            "unclosed `{{`: expected `}}`",
            2,
            3,
        ),
        (
            "{{-- never closed",
            "unclosed comment: `{{--` has no matching `--}}`",
            1,
            1,
        ),
        ("a {{ }}", "empty `{{ }}`: expected an expression", 1, 3),
        ("{{ user. }}", "expected a name after `.`", 1, 9),
        ("{{ a b }}", "unexpected `b` after the expression", 1, 6),
        ("{{ 'oops }}", "unterminated string literal", 1, 4),
        (
            "{{ a = b }}",
            "`=` is not supported: an expression can't assign (did you mean `==`?); assign in `@code(name = value)`",
            1,
            6,
        ),
    ] {
        let error = inline(source, &context! { user => 1, a => 1, b => 1 }).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Syntax, "{source}");
        assert_eq!(error.message(), message, "{source}");
        assert_eq!(
            (error.line(), error.column()),
            (Some(line), Some(column)),
            "{source}"
        );
        assert_eq!(error.template(), Some("<inline>"));
    }
}

#[test]
fn syntax_errors_in_files_name_the_file() {
    let dir = common::TempDir::with_files("syntax", &[("broken.blade.rs", "ok\n{{ x")]);
    let error = RustBlade::new(dir.path())
        .render("broken", &context! {})
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Syntax);
    assert!(error.path().unwrap().ends_with("broken.blade.rs"));
    assert!(error.to_string().contains("broken.blade.rs:2:1"), "{error}");
}

#[test]
fn the_context_must_be_a_map() {
    let error = inline_value("x", &vec![1, 2]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Context);
    assert_eq!(
        error.message(),
        "a template's context must be a struct or a map, not a list"
    );
    assert_eq!(inline_value("x", &()).unwrap(), "x");
}

fn inline_value<C: Serialize + ?Sized>(
    source: &str,
    context: &C,
) -> Result<String, rustblade::Error> {
    RustBlade::builder().build().render_source(source, context)
}

#[test]
fn unserializable_context_values_fail_the_render() {
    let tuple_keys = std::collections::HashMap::from([((1, 2), 3)]);
    let error = inline("x", &context! { bad => tuple_keys }).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Context);
    assert!(
        error
            .message()
            .starts_with("the context value `bad` can't be serialized"),
        "{error}"
    );
}

#[test]
fn output_size_is_limited() {
    let engine = RustBlade::builder()
        .loader(MemoryLoader::new().with("big", "{{ text }}{{ text }}"))
        .max_output_bytes(10)
        .build();
    let error = engine
        .render("big", &context! { text => "123456" })
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Render);
    assert!(error.message().contains("10-byte limit"), "{error}");
}

#[test]
fn the_engine_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<RustBlade>();
}
