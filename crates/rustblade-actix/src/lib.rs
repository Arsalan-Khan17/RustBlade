//! [RustBlade](https://github.com/Arsalan-Khan17/RustBlade) templates for
//! [Actix Web](https://docs.rs/actix-web).
//!
//! Register a [`Views`] as app data and render from handlers. Rendering is RustBlade's own:
//! this crate only turns results into Actix responses.
//!
//! ```no_run
//! use actix_web::{App, HttpResponse, web};
//! use rustblade::{RustBlade, context};
//! use rustblade_actix::{ViewError, Views};
//!
//! async fn index(views: web::Data<Views>) -> Result<HttpResponse, ViewError> {
//!     views.render("users.index", &context! { users => vec!["Ada", "Grace"] })
//! }
//!
//! let views = web::Data::new(Views::new(RustBlade::new("resources/views")));
//! let app = App::new().app_data(views).route("/", web::get().to(index));
//! ```

// The README's Rust examples are compiled (and, unless `no_run`, run) as doctests, so the
// crates.io page can't drift from the API.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

use std::fmt;
use std::sync::Arc;

use actix_web::http::StatusCode;
use actix_web::http::header::ContentType;
use actix_web::{HttpResponse, ResponseError};
use rustblade::{RenderRequest, RustBlade};
use serde::Serialize;

/// A shared RustBlade engine for Actix handlers. Cloning is cheap.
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

    /// Whether failed renders respond with the error's details. Turn this on only in
    /// development: details reveal file paths and template source.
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

    fn wrap(&self, result: Result<String, rustblade::Error>) -> Result<HttpResponse, ViewError> {
        match result {
            Ok(html) => Ok(HttpResponse::Ok()
                .content_type(ContentType::html())
                .body(html)),
            Err(error) => Err(ViewError {
                error,
                details: self.details,
            }),
        }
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
    ) -> Result<HttpResponse, ViewError> {
        self.wrap(self.engine.render(name, context))
    }

    /// Renders only a template's `@fragment`.
    ///
    /// # Errors
    ///
    /// Returns a [`ViewError`], which responds `500 Internal Server Error`.
    pub fn render_fragment<C: Serialize + ?Sized>(
        &self,
        name: &str,
        fragment: &str,
        context: &C,
    ) -> Result<HttpResponse, ViewError> {
        self.wrap(self.engine.render_fragment(name, fragment, context))
    }

    /// Renders with per-render settings.
    ///
    /// # Errors
    ///
    /// Returns a [`ViewError`], which responds `500 Internal Server Error`.
    pub fn render_with(&self, request: RenderRequest) -> Result<HttpResponse, ViewError> {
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

/// A failed render: as a response, `500 Internal Server Error` with an HTML page that shows the
/// error's details only when [`Views::show_error_details`] is on.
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

impl ResponseError for ViewError {
    fn status_code(&self) -> StatusCode {
        StatusCode::INTERNAL_SERVER_ERROR
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::InternalServerError()
            .content_type(ContentType::html())
            .body(self.error.to_html_page(self.details))
    }
}
