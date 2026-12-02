//! Milestone 6: the Actix app serves the basic site's pages exactly as RustBlade renders them,
//! and so exactly as the Axum app does.

use actix_web::http::StatusCode;
use actix_web::{App, test};

#[actix_web::test]
async fn every_page_is_served_and_identical_to_a_direct_render() {
    let app = test::init_service(
        App::new()
            .app_data(rustblade_example_actix::views())
            .configure(rustblade_example_actix::configure),
    )
    .await;
    for page in rustblade_example_basic::pages() {
        let request = test::TestRequest::get()
            .uri(rustblade_example_actix::path(page.view))
            .to_request();
        let response = test::call_service(&app, request).await;
        assert_eq!(response.status(), StatusCode::OK, "{}", page.view);
        let body = test::read_body(response).await;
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
