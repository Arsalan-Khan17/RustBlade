//! The `examples/basic` site served with Axum: the same templates and data, rendered by the
//! same RustBlade engine.
//!
//! Run it with `cargo run -p rustblade-example-axum` and open <http://127.0.0.1:3000>.

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use rustblade_axum::Views;

/// The URL path for each page of the basic site.
#[must_use]
pub fn path(view: &str) -> &'static str {
    match view {
        "home" => "/",
        "users.index" => "/members",
        _ => "/admin",
    }
}

/// The router: one route per page.
pub fn app() -> Router {
    let views =
        Views::new(rustblade_example_basic::engine()).show_error_details(cfg!(debug_assertions));
    let mut router = Router::new();
    for page in rustblade_example_basic::pages() {
        let (view, context) = (page.view, page.context);
        router = router.route(
            path(view),
            get(move |State(views): State<Views>| {
                let context = context.clone();
                async move { views.render(view, &context) }
            }),
        );
    }
    router.with_state(views)
}
