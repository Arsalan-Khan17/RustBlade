//! [RustBlade](https://github.com/Arsalan-Khan17/RustBlade) templates for the
//! [Laravel Rust](https://github.com/laravel/rust-framework) framework.
//!
//! Register the engine for the `.blade.rs` extension, next to Laravel Rust's MiniJinja `.html`
//! views, with the service provider:
//!
//! ```no_run
//! use laravel::Application;
//!
//! # fn configure() -> laravel::foundation::ApplicationBuilder {
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(rustblade_laravel::RustBladeServiceProvider);
//!     })
//! # }
//! ```
//!
//! Then `view("users.index", data! { users })` renders `resources/views/users/index.blade.rs`
//! through Laravel Rust's normal view workflow: its finder, package namespaces and embedded
//! views, shared data, `with_html` markup, sessions, fragments and debug reloading.
//!
//! Templates get Laravel's helpers in Blade form: `@csrf`, `@vite([...])`,
//! `@error('field') … @enderror`, `@session('key') … @endsession`, and the helpers
//! `csrf_token()`, `csrf_field()`, `old(name, default)`, `session(key)`, `url(path)`,
//! `asset(path)`, `vendor_asset(namespace, path)`, `vite_react_refresh()`, `csp_nonce()`,
//! `head()`, `app_name()`, `app_url()` and `config(key, default)`, which reads `app.name`,
//! `app.url`, `app.env` and `app.debug` only. RustBlade's own `format` and `json`,
//! and Rust std methods on values, are available too.

// The README's Rust examples are compiled (and, unless `no_run`, run) as doctests, so the
// crates.io page can't drift from the API.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod engine;
mod helpers;
mod provider;
mod routes;
mod views;

pub use engine::BladeEngine;
pub use provider::RustBladeServiceProvider;
pub use routes::{RouteHandlers, share_gate};
pub use views::from_json;
