//! [RustBlade](https://github.com/Arsalan-Khan17/RustBlade) templates for
//! [Axum](https://docs.rs/axum).
//!
//! Put a [`Views`] in your router's state and render from handlers. Rendering is RustBlade's
//! own: this crate only turns results into Axum responses.
//!
//! ```no_run
//! use axum::{Router, extract::State, response::Html, routing::get};
//! use rustblade::{RustBlade, context};
//! use rustblade_axum::{ViewError, Views};
//!
//! async fn index(State(views): State<Views>) -> Result<Html<String>, ViewError> {
//!     views.render("users.index", &context! { users => vec!["Ada", "Grace"] })
//! }
//!
//! # async fn run() {
//! let views = Views::new(RustBlade::new("resources/views"));
//! let app: Router = Router::new().route("/", get(index)).with_state(views);
//! # }
//! ```
//!
//! With a larger state, implement `FromRef` (or `#[derive(FromRef)]`) so handlers can still take
//! `State<Views>`.

// The README's Rust examples are compiled (and, unless `no_run`, run) as doctests, so the
// crates.io page can't drift from the API.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

use std::fmt;
use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::header::{CONTENT_TYPE, HeaderValue};
use axum::response::{Html, IntoResponse, Response};
use rustblade::{RenderRequest, RustBlade};
use serde::Serialize;

/// A shared RustBlade engine for Axum handlers. Cloning is cheap.
#[derive(Clone)]
pub struct Views {
    engine: Arc<RustBlade>,
    details: bool,
}

impl Views {
    /// Shares `engine` with every handler. Error pages show no details.
    #[must_use]
    pub fn new(engine: RustBlade) -> Self {
        Self::from_arc(Arc::new(engine))
    }

    /// Shares an engine that is already shared elsewhere.
    #[must_use]
    pub const fn from_arc(engine: Arc<RustBlade>) -> Self {
        Self {
            engine,
            details: false,
        }
    }

    /// Whether failed renders respond with the error's details: message, template, line and
    /// source excerpt. Turn this on only in development, as in
    /// `.show_error_details(cfg!(debug_assertions))`: details reveal file paths and template
    /// source.
    #[must_use]
    pub const fn show_error_details(mut self, details: bool) -> Self {
        self.details = details;
        self
    }

    /// The engine.
    #[must_use]
    pub fn engine(&self) -> &RustBlade {
        &self.engine
    }

    fn wrap(&self, result: Result<String, rustblade::Error>) -> Result<Html<String>, ViewError> {
        result.map(Html).map_err(|error| ViewError {
            error,
            details: self.details,
        })
    }

    /// Renders the template `name` (such as `users.index`) with `context`.
    ///
    /// # Errors
    ///
    /// Returns a [`ViewError`], which responds `500 Internal Server Error`.
    pub fn render<C: Serialize + ?Sized>(
        &self,
        name: &str,
        context: &C,
    ) -> Result<Html<String>, ViewError> {
        self.wrap(self.engine.render(name, context))
    }

    /// Renders only a template's `@fragment`, such as for an htmx request.
    ///
    /// # Errors
    ///
    /// Returns a [`ViewError`], which responds `500 Internal Server Error`.
    pub fn render_fragment<C: Serialize + ?Sized>(
        &self,
        name: &str,
        fragment: &str,
        context: &C,
    ) -> Result<Html<String>, ViewError> {
        self.wrap(self.engine.render_fragment(name, fragment, context))
    }

    /// Renders with per-render settings, such as a request's shared data or helpers.
    ///
    /// # Errors
    ///
    /// Returns a [`ViewError`], which responds `500 Internal Server Error`.
    pub fn render_with(&self, request: RenderRequest) -> Result<Html<String>, ViewError> {
        self.wrap(self.engine.render_with(request))
    }
}

impl fmt::Debug for Views {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Views")
            .field("engine", &self.engine)
            .field("details", &self.details)
            .finish()
    }
}

/// A failed render. As a response it is `500 Internal Server Error` with an HTML page, which
/// shows the error's details only when [`Views::show_error_details`] is on.
pub struct ViewError {
    error: rustblade::Error,
    details: bool,
}

impl ViewError {
    /// The RustBlade error, such as for logging.
    #[must_use]
    pub const fn error(&self) -> &rustblade::Error {
        &self.error
    }
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error, f)
    }
}

impl fmt::Debug for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.error, f)
    }
}

impl std::error::Error for ViewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl IntoResponse for ViewError {
    fn into_response(self) -> Response {
        let mut response = (
            StatusCode::INTERNAL_SERVER_ERROR,
            self.error.to_html_page(self.details),
        )
            .into_response();
        response.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        response
    }
}
