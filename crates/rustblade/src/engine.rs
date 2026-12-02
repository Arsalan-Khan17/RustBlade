//! The [`RustBlade`] engine and its [`Builder`].

use std::path::PathBuf;
use std::sync::Arc;

use rustblade_core::{Map, Value};
use serde::Serialize;

use crate::context::to_value;
use crate::error::{Error, ErrorKind};
use crate::loader::{FileSystemLoader, LoadError, Loader, ViewName};
use crate::renderer::{Compiled, render};

/// The largest output a render may produce by default: 32 MiB.
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 32 * 1024 * 1024;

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
    options: Options,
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
        let source = self.loader.load(&view).map_err(load_error)?;
        let template = Compiled::parse(view.to_string(), source.path, source.text)?;
        let context = context_map(context)?;
        render(&template, &context, &self.options)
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
        let template = Compiled::parse("<inline>".to_owned(), None, source.to_owned())?;
        let context = context_map(context)?;
        render(&template, &context, &self.options)
    }
}

impl std::fmt::Debug for RustBlade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustBlade")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

fn load_error(error: LoadError) -> Error {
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

/// Configures a [`RustBlade`] engine.
#[derive(Default)]
pub struct Builder {
    filesystem: Option<FileSystemLoader>,
    loader: Option<Arc<dyn Loader>>,
    raw_output: RawOutput,
    escape: Escape,
    max_output_bytes: Option<usize>,
    max_template_bytes: Option<u64>,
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
            },
        }
    }
}
