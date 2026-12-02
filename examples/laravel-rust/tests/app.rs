//! Milestone 5 acceptance: a separate Laravel Rust application renders `.blade.rs` views
//! through its normal view workflow, and its MiniJinja views keep working.

use laravel::testing::MakesHttpRequests;

#[tokio::test]
async fn the_home_page_is_a_blade_rs_view_with_a_layout_a_component_and_csrf() {
    let app = rustblade_example_laravel::configure().create();
    app.get("/")
        .await
        .assert_ok()
        .assert_see_html("<title>Home · Laravel</title>")
        .assert_see_html(r#"<section class="card">"#)
        .assert_see_html("<h1>Hello, Laravel developer</h1>")
        .assert_see_html(r#"<input type="hidden" name="_token" value=""#);
}

#[tokio::test]
async fn pages_and_fragments() {
    let app = rustblade_example_laravel::configure().create();
    app.get("/users")
        .await
        .assert_ok()
        .assert_see_html("<li>Taylor</li>")
        .assert_see_html("<title>Users · Laravel</title>");
    let fragment = app.get("/users/results").await;
    fragment.assert_ok().assert_see_html("<li>Abigail</li>");
    fragment.assert_dont_see("<title>");
}

#[tokio::test]
async fn minijinja_views_keep_working() {
    let app = rustblade_example_laravel::configure().create();
    app.get("/legacy")
        .await
        .assert_ok()
        .assert_see_html("<p>Existing views keep working (rendered by MiniJinja)</p>");
}

#[tokio::test]
async fn views_render_to_strings_outside_requests_but_csrf_needs_a_session() {
    let app = rustblade_example_laravel::configure().create();
    let html = app
        .scope(async || {
            laravel::view::view("legacy", laravel::view::data! { message => "hi" }).render()
        })
        .await
        .unwrap();
    assert!(html.as_str().contains("hi (rendered by MiniJinja)"));

    // Outside a request there is no session, so the home page's `@csrf` fails clearly, as
    // Laravel Rust's MiniJinja `csrf_field()` does, pointing at the template's line.
    let error = app
        .scope(async || rustblade_example_laravel::home().render())
        .await
        .unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("`csrf_field()` needs a session"),
        "{message}"
    );
    assert!(message.contains("home.blade.rs:10"), "{message}");
}
