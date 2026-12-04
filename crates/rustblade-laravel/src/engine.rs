//! The `laravel::view::Engine` for `.blade.rs` views.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock, Weak};

use laravel::view::{Engine, Html, Template, TemplateError, ViewFinder};
use rustblade::{Builder, Escape, RenderRequest, Routes, RustBlade, Value};

use crate::helpers;
use crate::views::{FinderLoader, map_from_json};

type Configure = Arc<dyn Fn(Builder) -> Builder + Send + Sync>;

/// One application's prepared engine.
struct Prepared {
    finder: Weak<ViewFinder>,
    extension: String,
    debug: bool,
    engine: Arc<RustBlade>,
}

/// Renders `.blade.rs` views for Laravel Rust. Register it with [`RustBladeServiceProvider`]
/// or `views.engine("blade.rs", BladeEngine::new())`.
///
/// One engine may serve several applications (as in tests): it prepares a RustBlade engine
/// per application, keyed by the application's [`ViewFinder`], like Laravel Rust's MiniJinja
/// engine, so applications never share parsed templates. In debug mode templates are read
/// again on every render; otherwise each is parsed once and cached.
///
/// [`RustBladeServiceProvider`]: crate::RustBladeServiceProvider
pub struct BladeEngine {
    configure: Option<Configure>,
    routes: Option<Arc<Routes>>,
    handlers: Option<crate::RouteHandlers>,
    prepared: RwLock<Vec<Prepared>>,
}

impl BladeEngine {
    /// An engine with RustBlade's defaults.
    #[must_use]
    pub fn new() -> Self {
        Self {
            configure: None,
            routes: None,
            handlers: None,
            prepared: RwLock::default(),
        }
    }

    /// Configures each application's RustBlade engine, such as to register helpers or
    /// Rust-backed components:
    ///
    /// ```no_run
    /// # use rustblade::Value;
    /// let engine = rustblade_laravel::BladeEngine::new().configure(|builder| {
    ///     builder.helper("money", |args: &[Value]| match args {
    ///         [Value::Int(cents)] => Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100))),
    ///         _ => Err("expects cents".to_owned()),
    ///     })
    /// });
    /// ```
    ///
    /// The template loader is the adapter's, so `root`, `namespace` and `loader` settings are
    /// replaced.
    #[must_use]
    pub fn configure(
        mut self,
        configure: impl Fn(Builder) -> Builder + Send + Sync + 'static,
    ) -> Self {
        self.configure = Some(Arc::new(configure));
        self
    }

    /// Laravel's `route()` helper for these named routes (decision R-7). Absolute URLs start
    /// with the current request's scheme and host, as Laravel's do:
    ///
    /// ```no_run
    /// use rustblade::Routes;
    ///
    /// let engine = rustblade_laravel::BladeEngine::new().routes(
    ///     Routes::new()
    ///         .add("articles", "/articles")
    ///         .add("articles.show", "/articles/{article:slug}"),
    /// );
    /// ```
    ///
    /// Laravel Rust names routes by their handlers (`posts::show`) and doesn't share its route
    /// table, so the names Blade views use (`articles.show`) are registered here.
    #[must_use]
    pub fn routes(mut self, routes: Routes) -> Self {
        self.routes = Some(Arc::new(routes));
        self
    }

    /// Laravel's `route()` for Laravel Rust's routes: Blade route names mapped to handlers, so
    /// URLs come from Laravel Rust's route table (decision R-7). See [`RouteHandlers`]. Names
    /// that aren't handlers fall back to [`routes`](Self::routes).
    ///
    /// [`RouteHandlers`]: crate::RouteHandlers
    #[must_use]
    pub fn route_handlers(mut self, handlers: crate::RouteHandlers) -> Self {
        self.handlers = Some(handlers);
        self
    }

    fn engine_for(&self, template: &Template<'_>) -> Arc<RustBlade> {
        let finder = template.finder();
        let extension = template.extension();
        let debug = template.debug();
        let matches = |prepared: &Prepared| {
            std::ptr::eq(prepared.finder.as_ptr(), Arc::as_ptr(finder))
                && prepared.extension == extension
                && prepared.debug == debug
        };

        if let Some(prepared) = self
            .prepared
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|prepared| matches(prepared))
        {
            return Arc::clone(&prepared.engine);
        }

        // `@env` and `@production` test Laravel Rust's `app.env`, as Blade's test `APP_ENV`.
        let mut builder =
            RustBlade::builder().environment(template.config().app.env.as_str().to_owned());
        if let Some(configure) = &self.configure {
            builder = configure(builder);
        }
        if self.routes.is_some() || self.handlers.is_some() {
            builder = builder.helper(
                "route",
                crate::routes::helper(self.handlers.clone(), self.routes.clone()),
            );
        }
        let mut builder = builder.loader(FinderLoader {
            finder: Arc::downgrade(finder),
            extension: extension.to_owned(),
        });
        if debug {
            // Edited templates show on the next render, as Laravel Rust's debug mode promises.
            builder = builder.cache_capacity(0);
        }
        let engine = Arc::new(builder.build());

        let mut prepared = self
            .prepared
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(existing) = prepared.iter().find(|prepared| matches(prepared)) {
            return Arc::clone(&existing.engine);
        }
        // Drop the engines of applications that are gone.
        prepared.retain(|prepared| prepared.finder.strong_count() > 0);
        prepared.push(Prepared {
            finder: Arc::downgrade(finder),
            extension: extension.to_owned(),
            debug,
            engine: Arc::clone(&engine),
        });
        engine
    }
}

impl Default for BladeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for BladeEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BladeEngine").finish_non_exhaustive()
    }
}

impl Engine for BladeEngine {
    fn render(&self, template: &Template<'_>) -> laravel::Result<Html> {
        let engine = self.engine_for(template);
        let layers = template.data_layers();

        // Shared data, then the request's: visible to every template, including components.
        let mut shared = map_from_json(layers.shared);
        shared.extend(map_from_json(layers.request));
        // The view's own data, with `with_html` markup on top as trusted HTML.
        let mut data = map_from_json(layers.view);
        for (name, markup) in layers.markup {
            data.insert(
                Arc::from(name.as_str()),
                Value::Html(rustblade::Html::trusted(markup.as_str())),
            );
        }

        let mut request = RenderRequest::view(template.name())
            .shared(shared)
            .data(data);
        if template.is_plain_text() {
            request = request.escape(Escape::None);
        }
        if let Some(block) = template.block() {
            request = request.fragment(block);
        }
        request = helpers::register(request, template);

        engine
            .render_with(request)
            .map(Html::raw)
            .map_err(|error| template_error(&error, template))
    }
}

/// A RustBlade error as Laravel Rust's `TemplateError`, so the debug page shows the failing
/// template's file, line and source.
fn template_error(error: &rustblade::Error, template: &Template<'_>) -> laravel::Error {
    let mut message = error.message().to_owned();
    if let Some(help) = error.help() {
        message.push_str(" (help: ");
        message.push_str(help);
        message.push(')');
    }
    for note in error.notes() {
        message.push_str("; ");
        message.push_str(note);
    }
    let path = error.path().unwrap_or_else(|| template.path());
    let mut located = TemplateError::new(message, Path::to_owned(path));
    if let Some(line) = error.line() {
        located = located.line(line);
    }
    if let Some(source) = error.source_text() {
        located = located.contents(source.to_owned());
    }
    located.into()
}
