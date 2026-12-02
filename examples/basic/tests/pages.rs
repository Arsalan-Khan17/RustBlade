//! Milestone 3 acceptance: a multi-page application shares layouts and partials correctly.

use rustblade_example_basic::{engine, pages};

fn render(view: &str) -> String {
    let page = pages()
        .into_iter()
        .find(|page| page.view == view)
        .expect("page exists");
    match engine().render(page.view, &page.context) {
        Ok(html) => html,
        Err(error) => panic!("{view}: {error}"),
    }
}

#[test]
fn every_page_shares_the_layout_and_navigation() {
    for page in pages() {
        let html = render(page.view);
        assert_eq!(html.matches("<!DOCTYPE html>").count(), 1, "{}", page.view);
        assert_eq!(html.matches("<nav>").count(), 1, "{}", page.view);
        assert_eq!(html.matches("<footer>").count(), 1, "{}", page.view);
        assert_eq!(
            html.matches(r#"class="active""#).count(),
            1,
            "{}",
            page.view
        );
        assert!(html.trim_end().ends_with("</html>"), "{}", page.view);
    }
}

#[test]
fn the_admin_layout_extends_the_site_layout() {
    let html = render("admin.dashboard");
    assert!(
        html.contains("<title>Admin · Dashboard · RustBlade Example</title>"),
        "{html}"
    );
    assert!(html.contains(r#"<ul class="menu">"#));
    // The admin footer keeps the site footer through @parent.
    let footer = html.find("<footer>").unwrap();
    let note = html.find("admin-note").unwrap();
    assert!(footer < note);
    // The page's script push lands in the layout's stack, at the end of the body.
    let script = html.find("window.stats").unwrap();
    assert!(script > note && script < html.find("</body>").unwrap());
}

#[test]
fn push_once_adds_shared_styles_once() {
    let html = render("users.index");
    assert_eq!(
        html.matches("/css/card.css").count(),
        1,
        "two cards, one stylesheet"
    );
    assert_eq!(html.matches("/css/members.css").count(), 1);
    let head_end = html.find("</head>").unwrap();
    assert!(
        html.find("/css/card.css").unwrap() < head_end,
        "styles go in <head>"
    );
}

#[test]
fn recursive_partials_render_threads() {
    let html = render("home");
    let welcome = html.find("Welcome!").unwrap();
    let thanks = html.find("Thanks!").unwrap();
    let reply = html.find("You&#39;re welcome.").unwrap();
    assert!(welcome < thanks && thanks < reply);
    assert!(html.contains("Ada &lt;Lovelace&gt;"), "names are escaped");
    assert!(html.contains("Welcome, guest"));
}

#[test]
fn pages_match_their_snapshots() {
    for page in pages() {
        insta::assert_snapshot!(page.view, render(page.view));
    }
}
