//! The `examples/basic` site served with Actix Web: the same templates and data, rendered by
//! the same RustBlade engine.
//!
//! Run it with `cargo run -p rustblade-example-actix` and open <http://127.0.0.1:3001>.

use actix_web::web;
use rustblade_actix::Views;

/// The URL path for each page of the basic site.
#[must_use]
pub fn path(view: &str) -> &'static str {
    match view {
        "home" => "/",
        "users.index" => "/members",
        _ => "/admin",
    }
}

/// The views, shared by every worker.
#[must_use]
pub fn views() -> web::Data<Views> {
    web::Data::new(
        Views::new(rustblade_example_basic::engine()).show_error_details(cfg!(debug_assertions)),
    )
}

/// Registers one route per page.
pub fn configure(config: &mut web::ServiceConfig) {
    for page in rustblade_example_basic::pages() {
        let (view, context) = (page.view, page.context);
        config.route(
            path(view),
            web::get().to(move |views: web::Data<Views>| {
                let context = context.clone();
                async move { views.render(view, &context) }
            }),
        );
    }
}
