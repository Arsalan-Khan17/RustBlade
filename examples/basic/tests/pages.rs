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
    let reply = html.find("You&#039;re welcome.").unwrap();
    assert!(welcome < thanks && thanks < reply);
    assert!(html.contains("Ada &lt;Lovelace&gt;"), "names are escaped");
    assert!(html.contains("Welcome, guest"));
}

/// Milestone 4 acceptance: a dashboard of nested reusable components with named slots.
#[test]
fn the_dashboard_is_built_from_nested_components_and_named_slots() {
    let html = render("admin.dashboard");
    // Two cards, each with its named `title` slot; only the first has an `actions` slot.
    assert_eq!(html.matches(r#"<section class="card"#).count(), 2, "{html}");
    assert!(html.contains("<h2>Overview</h2>"));
    assert!(html.contains("<h2>Needs attention</h2>"));
    assert_eq!(html.matches("card__actions").count(), 1);
    // A component inside a named slot, rendering a link because it got `href`.
    assert!(
        html.contains(r#"<a href="/admin/reports" class="btn btn--secondary">Reports</a>"#),
        "{html}"
    );
    // Components in a loop, with required props.
    assert_eq!(
        html.matches("<strong>").count(),
        3,
        "one <x-stat> per statistic"
    );
    assert!(
        html.contains(
            r#"<div class="stat stat--zero"><span>reports</span> <strong>0</strong></div>"#
        )
    );
    // `@aware`: the alert takes the tone its card was given.
    assert!(html.contains(r#"<div class="alert" data-type="warning" data-tone="warning">2 reports are waiting.</div>"#), "{html}");
    // Attribute merging on a button: classes appended, `type` defaulted, flags kept.
    assert!(
        html.contains(
            r#"<button type="button" class="btn mt-2" disabled="disabled">Dismiss all</button>"#
        ),
        "{html}"
    );
}

#[test]
fn pages_match_their_snapshots() {
    for page in pages() {
        insta::assert_snapshot!(page.view, render(page.view));
    }
}
