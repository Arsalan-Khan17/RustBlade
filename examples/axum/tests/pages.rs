//! Milestone 6: the Axum app serves the basic site's pages exactly as RustBlade renders them.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn every_page_is_served_and_identical_to_a_direct_render() {
    for page in rustblade_example_basic::pages() {
        let response = rustblade_example_axum::app()
            .oneshot(
                Request::builder()
                    .uri(rustblade_example_axum::path(page.view))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{}", page.view);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let direct = rustblade_example_basic::engine()
            .render(page.view, &page.context)
            .unwrap();
        assert_eq!(
            String::from_utf8(body.to_vec()).unwrap(),
            direct,
            "{}",
            page.view
        );
    }
}

#[tokio::test]
async fn unknown_paths_are_404() {
    let response = rustblade_example_axum::app()
        .oneshot(Request::builder().uri("/nope").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
