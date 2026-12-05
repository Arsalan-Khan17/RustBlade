//! The [`RustBlade`] engine and its [`Builder`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use rustblade_core::{Map, Value};
use serde::Serialize;

use crate::cache::{Cache, DEFAULT_CACHE_CAPACITY};
use crate::components::Component;
use crate::context::to_value;
use crate::error::{Error, ErrorKind};
use crate::helpers::{Helpers, is_helper_name};
use crate::loader::{FileSystemLoader, LoadError, Loader, ViewName};
use crate::renderer::Params;
use crate::renderer::{Compiled, render};

/// The largest output a render may produce by default: 32 MiB.
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 32 * 1024 * 1024;

/// The most loop iterations a render may run in total by default: 1,000,000.
pub const DEFAULT_MAX_LOOP_ITERATIONS: u64 = 1_000_000;

/// How deeply blocks, includes and layouts may nest in one render, together, by default.
/// Measured to fit a 1 MiB stack in a debug build (docs/SECURITY.md §6).
pub const DEFAULT_MAX_DEPTH: usize = 64;

/// What `{!! !!}` may print.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RawOutput {
    /// Only trusted HTML ([`Html`](crate::Html)) and scalars; a plain string is an error.
    #[default]
    TrustedOnly,
    /// **Dangerous.** Plain strings print unescaped too, as in Laravel's Blade. Use only for
    /// migrated templates whose raw output you have audited.
    AllowStrings,
}

/// How `{{ }}` treats strings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Escape {
    /// Escape HTML special characters.
    #[default]
    Html,
    /// Print strings as they are, for plain-text output such as text emails. Never use this
    /// for HTML.
    None,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub(crate) raw_output: RawOutput,
    pub(crate) escape: Escape,
    pub(crate) max_output_bytes: usize,
    pub(crate) max_loop_iterations: u64,
    pub(crate) max_depth: usize,
    pub(crate) reload: bool,
    /// What `@env` and `@production` compare with: Laravel's `app()->environment()`.
    pub(crate) environment: String,
}

/// A template engine: where templates live and how they render.
///
/// The engine is `Send + Sync` and holds no per-render state, so one engine can serve every
/// thread.
///
/// ```
/// use rustblade::{MemoryLoader, RustBlade, context};
///
/// let engine = RustBlade::builder()
///     .loader(MemoryLoader::new().with("welcome", "<h1>Hello, {{ user.name }}</h1>"))
///     .build();
///
/// let user = context! { name => "<Ada>" };
/// let html = engine.render("welcome", &context! { user })?;
/// assert_eq!(html, "<h1>Hello, &lt;Ada&gt;</h1>");
/// # Ok::<(), rustblade::Error>(())
/// ```
pub struct RustBlade {
    loader: Arc<dyn Loader>,
    pub(crate) options: Options,
    pub(crate) helpers: Helpers,
    cache: Cache,
    pub(crate) shared: Arc<Map>,
    pub(crate) components: HashMap<String, Arc<dyn Component>>,
    pub(crate) directives: crate::helpers::Directives,
}

impl RustBlade {
    /// An engine that loads `.blade.rs` templates from `root`, such as `resources/views`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::builder().root(root).build()
    }

    /// Starts configuring an engine.
    #[must_use]
    pub fn builder() -> Builder {
        Builder::default()
    }

    /// Renders the template named `name`, such as `users.index`
    /// (`users/index.blade.rs`), with `context`: a [`Context`](crate::Context), or any
    /// `Serialize` struct or map.
    ///
    /// # Errors
    ///
    /// Fails when the name is invalid, the template can't be found or parsed, the context isn't
    /// a map, or rendering fails, such as on an undefined variable.
    pub fn render<C: Serialize + ?Sized>(&self, name: &str, context: &C) -> Result<String, Error> {
        let view = ViewName::parse(name).map_err(|error| {
            Error::new(ErrorKind::InvalidName, error.to_string()).with_source(error)
        })?;
        let template = self.compiled(&view)?;
        let context = context_map(context)?;
        render(self, template, context, Params::default())
    }

    /// Renders only the `@fragment(fragment) … @endfragment` block of the template `name`,
    /// with the template's layouts and sections evaluated as for a full render.
    ///
    /// # Errors
    ///
    /// Fails as [`render`](Self::render) does, and when the template has no such fragment.
    pub fn render_fragment<C: Serialize + ?Sized>(
        &self,
        name: &str,
        fragment: &str,
        context: &C,
    ) -> Result<String, Error> {
        self.render_with(
            RenderRequest::view(name)
                .data(context_map(context)?)
                .fragment(fragment),
        )
    }

    /// Renders with per-render settings: data layers, escaping, a fragment and helpers. This
    /// is the API framework adapters use; see [`RenderRequest`].
    ///
    /// # Errors
    ///
    /// Fails as [`render`](Self::render) does.
    pub fn render_with(&self, request: RenderRequest) -> Result<String, Error> {
        let template = match request.target {
            Target::View(name) => {
                let view = ViewName::parse(&name).map_err(|error| {
                    Error::new(ErrorKind::InvalidName, error.to_string()).with_source(error)
                })?;
                self.compiled(&view)?
            }
            Target::Source { name, text } => {
                Arc::new(Compiled::parse(name, None, text, &self.directives.names)?)
            }
        };
        render(
            self,
            template,
            request.data,
            Params {
                shared: request.shared,
                escape: request.escape,
                fragment: request.fragment,
                helpers: request.helpers,
            },
        )
    }

    /// Renders a template given as source text. Errors name the template `<inline>`.
    ///
    /// # Errors
    ///
    /// Fails as [`render`](Self::render) does, except for loading.
    pub fn render_source<C: Serialize + ?Sized>(
        &self,
        source: &str,
        context: &C,
    ) -> Result<String, Error> {
        let template = Compiled::parse(
            "<inline>".to_owned(),
            None,
            source.to_owned(),
            &self.directives.names,
        )?;
        let context = context_map(context)?;
        render(self, Arc::new(template), context, Params::default())
    }

    /// Empties the parsed-template cache, so every template is read again on next use.
    pub fn clear_cache(&self) {
        self.cache.clear();
    }

    /// How many parsed templates the cache holds.
    #[must_use]
    pub fn cached_templates(&self) -> usize {
        self.cache.len()
    }

    /// The parsed template `name`, from the cache when it is current.
    pub(crate) fn compiled(&self, name: &ViewName) -> Result<Arc<Compiled>, Error> {
        self.cache.get(
            name,
            &*self.loader,
            self.options.reload,
            &self.directives.names,
        )
    }
}

impl std::fmt::Debug for RustBlade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustBlade")
            .field("options", &self.options)
            .field("helpers", &self.helpers)
            .field("shared", &self.shared.keys().collect::<Vec<_>>())
            .field("components", &self.components.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

pub(crate) fn load_error(error: LoadError) -> Error {
    let kind = match error {
        LoadError::NotFound { .. } | LoadError::UnknownNamespace { .. } => ErrorKind::NotFound,
        _ => ErrorKind::Load,
    };
    Error::new(kind, error.to_string()).with_source(error)
}

fn context_map<C: Serialize + ?Sized>(context: &C) -> Result<Map, Error> {
    match to_value(context) {
        Ok(Value::Map(map)) => Ok(Arc::unwrap_or_clone(map)),
        Ok(Value::Null) => Ok(Map::new()),
        Ok(other) => Err(Error::new(
            ErrorKind::Context,
            format!(
                "a template's context must be a struct or a map, not a {}",
                other.type_name()
            ),
        )),
        Err(error) => Err(Error::new(ErrorKind::Context, error.to_string()).with_source(error)),
    }
}

enum Target {
    View(String),
    Source { name: String, text: String },
}

/// One render with per-render settings, for [`RustBlade::render_with`]. Framework adapters use
/// it to pass a request's shared data, plain-text escaping, a fragment and request-bound
/// helpers (such as a CSRF field built from the request's session).
///
/// ```
/// use rustblade::{Escape, Map, MemoryLoader, RenderRequest, RustBlade, Value};
///
/// let engine = RustBlade::builder()
///     .loader(MemoryLoader::new().with("mail", "Hi {{ name }}, {{ token() }}"))
///     .build();
/// let mut data = Map::new();
/// data.insert("name", Value::from("Tom & Jerry"));
/// let text = engine.render_with(
///     RenderRequest::view("mail")
///         .data(data)
///         .escape(Escape::None)
///         .helper("token", |_: &[Value]| Ok(Value::from("abc"))),
/// )?;
/// assert_eq!(text, "Hi Tom & Jerry, abc");
/// # Ok::<(), rustblade::Error>(())
/// ```
pub struct RenderRequest {
    target: Target,
    data: Map,
    shared: Map,
    escape: Option<Escape>,
    fragment: Option<String>,
    helpers: Helpers,
}

impl RenderRequest {
    /// Renders the template named `name`.
    pub fn view(name: impl Into<String>) -> Self {
        Self::new(Target::View(name.into()))
    }

    /// Renders `text` as a template named `name` (for messages).
    pub fn source(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self::new(Target::Source {
            name: name.into(),
            text: text.into(),
        })
    }

    fn new(target: Target) -> Self {
        Self {
            target,
            data: Map::new(),
            shared: Map::new(),
            escape: None,
            fragment: None,
            helpers: Helpers::empty(),
        }
    }

    /// The template's data.
    #[must_use]
    pub fn data(mut self, data: Map) -> Self {
        self.data = data;
        self
    }

    /// Data shared with every template of this render, including components, over the
    /// engine's [`Builder::share`] data and under the template's data.
    #[must_use]
    pub fn shared(mut self, shared: Map) -> Self {
        self.shared = shared;
        self
    }

    /// The answers of the application's authorization, for `@can`, `@cannot`, `@canany`,
    /// `@auth` and `@guest` in this render and its components. See [`Gate`].
    ///
    /// [`Gate`]: crate::Gate
    ///
    /// # Panics
    ///
    /// Panics if a model in the gate can't be serialized.
    #[must_use]
    pub fn gate(mut self, gate: &crate::Gate) -> Self {
        let value = crate::to_value(gate).expect("a gate serializes");
        self.shared.insert(crate::gate::GATE_VARIABLE, value);
        self
    }

    /// Escaping for this render, such as [`Escape::None`] for a plain-text email.
    #[must_use]
    pub const fn escape(mut self, escape: Escape) -> Self {
        self.escape = Some(escape);
        self
    }

    /// Renders only this `@fragment`.
    #[must_use]
    pub fn fragment(mut self, fragment: impl Into<String>) -> Self {
        self.fragment = Some(fragment.into());
        self
    }

    /// A helper for this render only, over the engine's helper with the same name.
    ///
    /// # Panics
    ///
    /// Panics when `name` isn't an identifier, or is `true`, `false` or `null`.
    #[must_use]
    #[track_caller]
    pub fn helper(
        mut self,
        name: &str,
        helper: impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Self {
        assert!(is_helper_name(name), "`{name}` isn't a valid helper name");
        self.helpers.insert(name, helper);
        self
    }
}

impl std::fmt::Debug for RenderRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderRequest")
            .field("escape", &self.escape)
            .field("fragment", &self.fragment)
            .finish_non_exhaustive()
    }
}

/// Configures a [`RustBlade`] engine.
#[derive(Default)]
pub struct Builder {
    filesystem: Option<FileSystemLoader>,
    loader: Option<Arc<dyn Loader>>,
    raw_output: RawOutput,
    escape: Escape,
    max_output_bytes: Option<usize>,
    max_template_bytes: Option<u64>,
    max_loop_iterations: Option<u64>,
    max_depth: Option<usize>,
    reload: bool,
    cache_capacity: Option<usize>,
    helpers: Helpers,
    shared: Map,
    components: HashMap<String, Arc<dyn Component>>,
    directives: crate::helpers::Directives,
    environment: Option<String>,
}

impl Builder {
    /// Adds a template root directory. Roots are searched in the order they're added.
    #[must_use]
    pub fn root(mut self, root: impl Into<PathBuf>) -> Self {
        let loader = self.filesystem.take().unwrap_or_default();
        self.filesystem = Some(loader.with_root(root));
        self
    }

    /// Registers the directory of views named `namespace::…`.
    #[must_use]
    pub fn namespace(
        mut self,
        namespace: impl Into<String>,
        directory: impl Into<PathBuf>,
    ) -> Self {
        let loader = self.filesystem.take().unwrap_or_default();
        self.filesystem = Some(loader.with_namespace(namespace, directory));
        self
    }

    /// Loads templates with a custom [`Loader`] instead of from directories. It replaces any
    /// roots and namespaces.
    #[must_use]
    pub fn loader(mut self, loader: impl Loader) -> Self {
        self.loader = Some(Arc::new(loader));
        self
    }

    /// Sets what `{!! !!}` may print. The default allows only trusted HTML.
    #[must_use]
    pub const fn raw_output(mut self, raw_output: RawOutput) -> Self {
        self.raw_output = raw_output;
        self
    }

    /// Sets how `{{ }}` treats strings. The default escapes HTML.
    #[must_use]
    pub const fn escape(mut self, escape: Escape) -> Self {
        self.escape = escape;
        self
    }

    /// Sets the largest output, in bytes, a render may produce. The default is 32 MiB.
    #[must_use]
    pub const fn max_output_bytes(mut self, bytes: usize) -> Self {
        self.max_output_bytes = Some(bytes);
        self
    }

    /// Sets the largest template file, in bytes, the directory loader reads. The default is
    /// 8 MiB.
    #[must_use]
    pub const fn max_template_bytes(mut self, bytes: u64) -> Self {
        self.max_template_bytes = Some(bytes);
        self
    }

    /// Sets the most loop iterations one render may run, counting every iteration of every
    /// loop. The default is 1,000,000.
    #[must_use]
    pub const fn max_loop_iterations(mut self, iterations: u64) -> Self {
        self.max_loop_iterations = Some(iterations);
        self
    }

    /// Sets how deeply blocks, includes and layouts may nest in one render, counted together.
    /// The default, 64, is measured to fit a 1 MiB stack in a debug build. Raising it needs a
    /// bigger thread stack.
    #[must_use]
    pub const fn max_depth(mut self, depth: usize) -> Self {
        self.max_depth = Some(depth);
        self
    }

    /// Turns development reload on or off (default off). With reload on, every render checks
    /// whether each template it uses changed, through the loader's [`Stamp`](crate::Stamp),
    /// and reparses the ones that did. With it off, templates are parsed once and cached.
    #[must_use]
    pub const fn reload(mut self, reload: bool) -> Self {
        self.reload = reload;
        self
    }

    /// Sets how many parsed templates the cache keeps (default 1,024). The least recently used
    /// is evicted first. `0` turns the cache off.
    #[must_use]
    pub const fn cache_capacity(mut self, capacity: usize) -> Self {
        self.cache_capacity = Some(capacity);
        self
    }

    /// Shares a value with every template the engine renders, including components, under
    /// `name`. A template's own data replaces a shared value with the same name.
    ///
    /// # Panics
    ///
    /// Panics when the value can't be serialized, such as a map whose keys aren't strings.
    #[must_use]
    #[track_caller]
    pub fn share<T: Serialize + ?Sized>(mut self, name: &str, value: &T) -> Self {
        match to_value(value) {
            Ok(value) => {
                self.shared.insert(Arc::from(name), value);
            }
            Err(error) => panic!("the shared value `{name}` can't be serialized: {error}"),
        }
        self
    }

    /// Registers a Rust-backed component, used as `<x-name>`. It takes precedence over an
    /// anonymous component file with the same name.
    #[must_use]
    pub fn component(mut self, name: &str, component: impl Component) -> Self {
        self.components.insert(name.to_owned(), Arc::new(component));
        self
    }

    /// Registers a helper that templates call as `name(arguments)`, replacing any helper with
    /// that name, including the built-in `json`, `length`, `lower`, `number_format` and `upper`.
    ///
    /// Helpers receive values, not engine internals, and should not have side effects: a
    /// template may call them any number of times.
    ///
    /// ```
    /// use rustblade::{RustBlade, Value, context};
    ///
    /// let engine = RustBlade::builder()
    ///     .helper("initial", |args: &[Value]| match args {
    ///         [Value::Str(name)] => Ok(Value::from(name.chars().take(1).collect::<String>())),
    ///         _ => Err("expects one string".to_owned()),
    ///     })
    ///     .build();
    /// let html = engine.render_source("{{ initial(name) }}", &context! { name => "Ada" })?;
    /// assert_eq!(html, "A");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    ///
    /// # Panics
    ///
    /// Panics when `name` isn't an identifier, or is `true`, `false` or `null`.
    #[must_use]
    #[track_caller]
    pub fn helper(
        mut self,
        name: &str,
        helper: impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Self {
        assert!(is_helper_name(name), "`{name}` isn't a valid helper name");
        self.helpers.insert(name, helper);
        self
    }

    /// The application's environment, which `@env('local')` and `@production` test, as
    /// Laravel's `app()->environment()` (`APP_ENV`). Without this, it's the `APP_ENV`
    /// environment variable, or `production` when that isn't set, as in Laravel's
    /// `config/app.php`. The Laravel Rust adapter sets it from the application's `app.env`.
    #[must_use]
    pub fn environment(mut self, environment: impl Into<String>) -> Self {
        self.environment = Some(environment.into());
        self
    }

    /// Registers a custom directive that prints, as Laravel's `Blade::directive` does when it
    /// returns `<?php echo … ?>` (decision R-6). `@name(args)` evaluates the arguments,
    /// calls `directive`, and prints the result as `{{ }}` does: escaped, unless it is trusted
    /// HTML. `@name` without parentheses calls it with no arguments.
    ///
    /// ```
    /// use rustblade::{Html, RustBlade, Value, context};
    ///
    /// let engine = RustBlade::builder()
    ///     .directive("svg", |args: &[Value]| match args {
    ///         [Value::Str(name)] => Ok(Value::Html(Html::trusted(format!(
    ///             "<svg><use href=\"#{}\"/></svg>",
    ///             rustblade::escape_html(name)
    ///         )))),
    ///         _ => Err("@svg(name) takes an icon name".to_owned()),
    ///     })
    ///     .build();
    /// let html = engine.render_source("@svg('logo')", &context! {})?;
    /// assert_eq!(html, "<svg><use href=\"#logo\"/></svg>");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    ///
    /// # Panics
    ///
    /// When `name` isn't a valid directive name, or is one of Blade's own directives.
    #[must_use]
    #[track_caller]
    pub fn directive(
        mut self,
        name: &str,
        directive: impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Self {
        if let Err(message) = self
            .directives
            .names
            .insert(name, rustblade_core::directives::CustomKind::Output)
        {
            panic!("{message}");
        }
        self.directives.forget(name);
        self.directives
            .output
            .insert(name.to_owned(), Arc::new(directive));
        self
    }

    /// Registers a custom directive that sets a variable, as
    /// `Blade::directive('title', fn ($e) => "<?php \$title = $e ?>")` does (decision R-6).
    /// `@title('Articles')` prints nothing; the rest of the template, its layout, and the views
    /// it includes afterwards see `title`, as they see a PHP variable in Blade. A line holding
    /// only the directive is removed (D-8).
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().assign_directive("title", "title").build();
    /// let html = engine.render_source("@title('News')\n<h1>{{ title }}</h1>", &context! {})?;
    /// assert_eq!(html, "<h1>News</h1>");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    ///
    /// A variable set inside `@foreach` lasts until the loop ends; in PHP it would outlive it.
    ///
    /// # Panics
    ///
    /// When `name` isn't a valid directive name, or is one of Blade's own directives.
    #[must_use]
    #[track_caller]
    pub fn assign_directive(mut self, name: &str, variable: &str) -> Self {
        if let Err(message) = self
            .directives
            .names
            .insert(name, rustblade_core::directives::CustomKind::Assign)
        {
            panic!("{message}");
        }
        self.directives.forget(name);
        self.directives
            .assign
            .insert(name.to_owned(), Arc::from(variable));
        self
    }

    /// Registers a custom condition, as Laravel's `Blade::if('name', …)` does (decision R-6).
    /// `@name(args)` … `@endname` renders its content when `condition` returns `true` for the
    /// arguments, and registering `name` also makes the forms Blade makes:
    ///
    /// - `@unlessname(args)`, which renders when it returns `false`, also closed by `@endname`;
    /// - `@elsename(args)`, a branch like `@elseif`;
    /// - `@else` and `@elseif(…)` work inside the block, as in Blade.
    ///
    /// ```
    /// use rustblade::{RustBlade, Value, context};
    ///
    /// let engine = RustBlade::builder()
    ///     .if_directive("disk", |args: &[Value]| match args {
    ///         [Value::Str(name)] => Ok(&**name == "local"),
    ///         _ => Err("@disk(name) takes a disk name".to_owned()),
    ///     })
    ///     .build();
    /// let html = engine.render_source(
    ///     "@disk('local')local @elsedisk('s3')s3 @else other @enddisk",
    ///     &context! {},
    /// )?;
    /// assert_eq!(html, "local ");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    ///
    /// Runtime templates only: in compiled templates, `@if(disk("local"))` calls a Rust
    /// function directly.
    ///
    /// # Panics
    ///
    /// When `name` isn't a valid directive name, is one of Blade's own directives, or would
    /// make one (`@unless…`, `@else…`, `@end…`).
    #[must_use]
    #[track_caller]
    pub fn if_directive(
        mut self,
        name: &str,
        condition: impl Fn(&[Value]) -> Result<bool, String> + Send + Sync + 'static,
    ) -> Self {
        if let Err(message) = self
            .directives
            .names
            .insert(name, rustblade_core::directives::CustomKind::Condition)
        {
            panic!("{message}");
        }
        self.directives.forget(name);
        self.directives
            .condition
            .insert(name.to_owned(), Arc::new(condition));
        self
    }

    /// Registers Laravel's `route()` helper for these named routes (decision R-7):
    /// `{{ route('articles.show', [article]) }}` gives the URL Laravel gives. See [`Routes`].
    ///
    /// [`Routes`]: crate::Routes
    #[must_use]
    pub fn routes(self, routes: crate::Routes) -> Self {
        self.helper("route", crate::routes::helper(Arc::new(routes)))
    }

    /// Builds the engine.
    #[must_use]
    pub fn build(self) -> RustBlade {
        let loader = self.loader.unwrap_or_else(|| {
            let mut filesystem = self.filesystem.unwrap_or_default();
            if let Some(bytes) = self.max_template_bytes {
                filesystem = filesystem.with_max_bytes(bytes);
            }
            Arc::new(filesystem)
        });
        RustBlade {
            loader,
            options: Options {
                raw_output: self.raw_output,
                escape: self.escape,
                max_output_bytes: self.max_output_bytes.unwrap_or(DEFAULT_MAX_OUTPUT_BYTES),
                max_loop_iterations: self
                    .max_loop_iterations
                    .unwrap_or(DEFAULT_MAX_LOOP_ITERATIONS),
                max_depth: self.max_depth.unwrap_or(DEFAULT_MAX_DEPTH),
                reload: self.reload,
                environment: self.environment.unwrap_or_else(|| {
                    std::env::var("APP_ENV").unwrap_or_else(|_| "production".to_owned())
                }),
            },
            helpers: self.helpers,
            cache: Cache::new(self.cache_capacity.unwrap_or(DEFAULT_CACHE_CAPACITY)),
            shared: Arc::new(self.shared),
            components: self.components,
            directives: self.directives,
        }
    }
}
