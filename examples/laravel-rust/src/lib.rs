//! A Laravel Rust application that renders `.blade.rs` views with RustBlade, beside a MiniJinja
//! `.html` view.
//!
//! Run it with `cargo run -p rustblade-example-laravel -- serve` and open the URL it prints.

use std::path::PathBuf;

use laravel::Application;
use laravel::crypt::{Cipher, Encrypter};
use laravel::foundation::ApplicationBuilder;
use laravel::routing::Router;
use laravel::view::{View, data, view};
use serde::Serialize;

#[derive(Serialize)]
struct User {
    name: &'static str,
}

fn users() -> Vec<User> {
    vec![User { name: "Taylor" }, User { name: "Abigail" }]
}

/// The application: RustBlade's service provider, and a few routes.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_config(|config, _| {
            // The views live next to this crate, wherever it is run from.
            config.app.base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            // Sessions and CSRF need a key. A real application sets APP_KEY; this example makes
            // one up when it is missing, so sessions last until the server restarts.
            if config.app.key.is_none() {
                config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
            }
        })
        .with_providers(|providers| {
            providers.add(rustblade_laravel::RustBladeServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", || async {
                    view("home", data! { name => "Laravel developer" })
                });
                route.get("/users", || async {
                    view("users.index", data! { users => users() })
                });
                // The same view, but only its `results` fragment, for an htmx-style update.
                route.get("/users/results", || async {
                    view("users.index", data! { users => users() }).fragment("results")
                });
                route.get("/legacy", || async {
                    view("legacy", data! { message => "Existing views keep working" })
                });
            });
        })
}

/// The home page's view, for tests.
pub fn home() -> View {
    view("home", data! { name => "Laravel developer" })
}
