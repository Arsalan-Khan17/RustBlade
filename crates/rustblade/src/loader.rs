//! Finding templates: view names, the [`Loader`] trait, and the filesystem and in-memory
//! loaders.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

/// The template extension, without its leading dot. It is the only extension RustBlade loads.
///
/// ```
/// assert_eq!(rustblade::EXTENSION, "blade.rs");
/// ```
pub const EXTENSION: &str = "blade.rs";

/// The largest template file the filesystem loader reads by default: 8 MiB.
///
/// ```
/// use rustblade::{DEFAULT_MAX_TEMPLATE_BYTES, RustBlade};
///
/// assert_eq!(DEFAULT_MAX_TEMPLATE_BYTES, 8 * 1024 * 1024);
/// let engine = RustBlade::builder()
///     .root("resources/views")
///     .max_template_bytes(DEFAULT_MAX_TEMPLATE_BYTES / 8)
///     .build();
/// ```
pub const DEFAULT_MAX_TEMPLATE_BYTES: u64 = 8 * 1024 * 1024;

/// A validated view name, such as `users.index`, `users/index.blade.rs` or `billing::invoice`.
///
/// Names follow Laravel Rust's `ViewFinder` rules, so a name resolves to the same file in
/// standalone and framework use:
///
/// * dots separate directories: `users.index` is `users/index.blade.rs`; so does `/`, as in
///   Laravel, whose view finder turns dots into slashes: `users/index` is the same view;
/// * a name may instead be a path with the extension: `users/index.blade.rs`;
/// * `namespace::name` names a view in a registered namespace;
/// * no part may be empty, start with `.`, or contain `/`, `\`, `:` or a control character,
///   so a name can't leave its directory and every file has exactly one name.
///
/// ```
/// use rustblade::ViewName;
///
/// let name = ViewName::parse("users.index")?;
/// assert_eq!(name.relative_path(), "users/index.blade.rs");
/// assert_eq!(ViewName::parse("users/index.blade.rs")?.to_string(), "users.index");
/// assert_eq!(ViewName::parse("users/index")?.to_string(), "users.index");
/// assert!(ViewName::parse("../secrets").is_err());
/// # Ok::<(), rustblade::InvalidName>(())
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ViewName {
    namespace: Option<String>,
    parts: Vec<String>,
}

/// A view name that breaks the [`ViewName`] rules.
///
/// ```
/// use rustblade::ViewName;
///
/// let error = ViewName::parse("users..index").unwrap_err();
/// assert_eq!(error.name, "users..index");
/// ```
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{name}` isn't a valid view name: names are like `users.index`")]
pub struct InvalidName {
    /// The rejected name.
    pub name: String,
}

fn valid_part(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part.contains(['/', '\\', ':'])
        && !part.chars().any(char::is_control)
}

impl ViewName {
    /// Validates a view name.
    ///
    /// ```
    /// use rustblade::ViewName;
    ///
    /// assert!(ViewName::parse("billing::invoice").is_ok());
    /// assert!(ViewName::parse("users/../admin").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when the name breaks the rules above.
    pub fn parse(name: &str) -> Result<Self, InvalidName> {
        let invalid = || InvalidName {
            name: name.to_owned(),
        };

        let (namespace, view) = match name.split_once("::") {
            Some((namespace, view)) => {
                if !valid_part(namespace) || namespace.contains('.') {
                    return Err(invalid());
                }
                (Some(namespace.to_owned()), view)
            }
            None => (None, name),
        };

        let parts: Vec<&str> = match view
            .strip_suffix(EXTENSION)
            .and_then(|stem| stem.strip_suffix('.'))
        {
            Some(stem) => stem.split('/').collect(),
            None => view.split(['.', '/']).collect(),
        };
        if !parts.iter().all(|part| valid_part(part)) {
            return Err(invalid());
        }

        Ok(Self {
            namespace,
            parts: parts.into_iter().map(str::to_owned).collect(),
        })
    }

    /// The namespace, as in `billing` for `billing::invoice`.
    ///
    /// ```
    /// use rustblade::ViewName;
    ///
    /// assert_eq!(ViewName::parse("billing::invoice")?.namespace(), Some("billing"));
    /// assert_eq!(ViewName::parse("invoice")?.namespace(), None);
    /// # Ok::<(), rustblade::InvalidName>(())
    /// ```
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The file's path relative to its root, with `/` separators, such as
    /// `users/index.blade.rs`.
    ///
    /// ```
    /// use rustblade::ViewName;
    ///
    /// let name = ViewName::parse("billing::emails.receipt")?;
    /// assert_eq!(name.relative_path(), "emails/receipt.blade.rs");
    /// # Ok::<(), rustblade::InvalidName>(())
    /// ```
    #[must_use]
    pub fn relative_path(&self) -> String {
        format!("{}.{EXTENSION}", self.parts.join("/"))
    }
}

/// Displays the name in its canonical form: dotted when possible (`billing::users.index`), or
/// as a path when a part contains a dot (`users/index.v2.blade.rs`).
impl fmt::Display for ViewName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(namespace) = &self.namespace {
            write!(f, "{namespace}::")?;
        }
        if self.parts.iter().any(|part| part.contains('.')) {
            f.write_str(&self.relative_path())
        } else {
            f.write_str(&self.parts.join("."))
        }
    }
}

impl fmt::Debug for ViewName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ViewName({self})")
    }
}

/// A template's source, as a [`Loader`] found it.
///
/// ```
/// use rustblade::Source;
///
/// let source = Source::new("<h1>{{ title }}</h1>", None);
/// assert_eq!(source.text, "<h1>{{ title }}</h1>");
/// assert!(source.path.is_none());
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Source {
    /// The template text.
    pub text: String,
    /// The file it came from, for messages, or `None` for templates that aren't files.
    pub path: Option<PathBuf>,
}

impl Source {
    /// A source with an optional path for messages.
    ///
    /// ```
    /// use std::path::PathBuf;
    /// use rustblade::Source;
    ///
    /// let source = Source::new("Hello", Some(PathBuf::from("templates/hello.blade.rs")));
    /// assert_eq!(source.path.as_deref(), Some(std::path::Path::new("templates/hello.blade.rs")));
    /// ```
    #[must_use]
    pub fn new(text: impl Into<String>, path: Option<PathBuf>) -> Self {
        Self {
            text: text.into(),
            path,
        }
    }
}

/// Why a [`Loader`] couldn't load a template.
///
/// ```
/// use rustblade::{LoadError, Loader, MemoryLoader, ViewName};
///
/// let loader = MemoryLoader::new();
/// let error = loader.load(&ViewName::parse("missing").unwrap()).unwrap_err();
/// assert!(matches!(error, LoadError::NotFound { .. }));
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LoadError {
    /// No template has this name.
    #[error("the view `{name}` doesn't exist{}", tried_list(.tried))]
    NotFound {
        /// The view's name.
        name: String,
        /// The files that were looked for.
        tried: Vec<PathBuf>,
    },
    /// The name's namespace isn't registered.
    #[error("the view `{name}` is in the namespace `{namespace}`, which isn't registered")]
    UnknownNamespace {
        /// The view's name.
        name: String,
        /// Its namespace.
        namespace: String,
    },
    /// The file resolves, through a symbolic link, to somewhere outside its root.
    #[error("the view file {} resolves outside its template directory", .path.display())]
    OutsideRoot {
        /// The file.
        path: PathBuf,
    },
    /// The file is larger than the loader's limit.
    #[error("the view file {} is {size} bytes, more than the {limit}-byte limit", .path.display())]
    TooLarge {
        /// The file.
        path: PathBuf,
        /// Its size.
        size: u64,
        /// The limit.
        limit: u64,
    },
    /// Any other failure a custom loader reports, such as a framework's own lookup error.
    #[error("the view `{name}` can't be loaded: {message}")]
    Other {
        /// The view's name.
        name: String,
        /// What went wrong.
        message: String,
    },
    /// The file couldn't be read, or isn't UTF-8.
    #[error("the view file {} can't be read: {source}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
}

fn tried_list(tried: &[PathBuf]) -> String {
    let paths: Vec<String> = tried
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    match paths.as_slice() {
        [] => String::new(),
        [path] => format!(": there's no {path}"),
        [rest @ .., last] => format!(": there's no {} or {last}", rest.join(", ")),
    }
}

/// A cheap fingerprint of a template's current version, such as its file's modification time
/// and size. With development reload on, the engine compares stamps to decide whether a cached
/// template is still current.
///
/// ```
/// use rustblade::Stamp;
///
/// // Such as a file's modification time and size, or a database row's version.
/// let before = Stamp::of(&(1_733_600_000_u64, 120_u64));
/// let after = Stamp::of(&(1_733_600_060_u64, 128_u64));
/// assert_ne!(before, after);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stamp(u64);

impl Stamp {
    /// A stamp from anything hashable that changes when the template changes.
    ///
    /// ```
    /// use rustblade::Stamp;
    ///
    /// assert_eq!(Stamp::of(&"v1"), Stamp::of(&"v1"));
    /// assert_ne!(Stamp::of(&"v1"), Stamp::of(&"v2"));
    /// ```
    pub fn of(value: &impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        Self(hasher.finish())
    }
}

/// Finds templates by name.
///
/// Implement it to load templates from somewhere other than the filesystem. Loaders must only
/// return templates for names they own, and must not let a name reach outside their storage.
///
/// ```
/// use std::collections::HashMap;
/// use rustblade::{LoadError, Loader, RustBlade, Source, Stamp, ViewName, context};
///
/// /// Templates stored with a version number, such as rows in a database.
/// struct Stored(HashMap<String, (u32, String)>);
///
/// impl Loader for Stored {
///     fn load(&self, name: &ViewName) -> Result<Source, LoadError> {
///         match self.0.get(&name.to_string()) {
///             Some((_, text)) => Ok(Source::new(text.clone(), None)),
///             None => Err(LoadError::NotFound { name: name.to_string(), tried: Vec::new() }),
///         }
///     }
///
///     fn stamp(&self, name: &ViewName) -> Option<Stamp> {
///         self.0.get(&name.to_string()).map(|(version, _)| Stamp::of(version))
///     }
/// }
///
/// let stored = Stored(HashMap::from([("home".to_owned(), (3, "Home v3".to_owned()))]));
/// let engine = RustBlade::builder().loader(stored).build();
/// assert_eq!(engine.render("home", &context! {})?, "Home v3");
/// # Ok::<(), rustblade::Error>(())
/// ```
pub trait Loader: Send + Sync + 'static {
    /// Loads the template named `name`.
    ///
    /// ```
    /// use rustblade::{Loader, MemoryLoader, ViewName};
    ///
    /// let loader = MemoryLoader::new().with("home", "Home");
    /// let source = loader.load(&ViewName::parse("home").unwrap()).unwrap();
    /// assert_eq!(source.text, "Home");
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when there's no such template or it can't be read.
    fn load(&self, name: &ViewName) -> Result<Source, LoadError>;

    /// The template's current [`Stamp`], without reading it, for development reload. `None`,
    /// the default, means "unknown": with reload on, such templates are loaded on every
    /// render. Loaders whose templates never change can return a constant stamp.
    ///
    /// ```
    /// use rustblade::{Loader, MemoryLoader, ViewName};
    ///
    /// let loader = MemoryLoader::new().with("home", "Home");
    /// let name = ViewName::parse("home").unwrap();
    /// // A memory loader's templates never change, so its stamp is constant.
    /// assert_eq!(loader.stamp(&name), loader.stamp(&name));
    /// assert!(loader.stamp(&name).is_some());
    /// ```
    fn stamp(&self, name: &ViewName) -> Option<Stamp> {
        let _ = name;
        None
    }
}

/// Loads `.blade.rs` files from template directories.
///
/// Roots are searched in order and the first match wins. A namespaced name `ns::view` is
/// looked up in each root's `vendor/ns` directory first, so applications can override a
/// package's views, and then in the namespace's own directory.
///
/// Every file found is canonicalised and must lie inside the directory it was found in, so a
/// symbolic link can't expose files elsewhere. Files over 8 MiB are refused by default.
///
/// ```
/// use rustblade::{FileSystemLoader, RustBlade};
///
/// let loader = FileSystemLoader::new("resources/views")
///     .with_namespace("mail", "vendor/mail/views")
///     .with_max_bytes(1024 * 1024);
/// let engine = RustBlade::builder().loader(loader).build();
/// ```
#[derive(Clone, Debug, Default)]
pub struct FileSystemLoader {
    roots: Vec<PathBuf>,
    namespaces: BTreeMap<String, PathBuf>,
    max_bytes: Option<u64>,
}

impl FileSystemLoader {
    /// A loader with one root directory.
    ///
    /// ```
    /// use rustblade::{FileSystemLoader, Loader, ViewName};
    ///
    /// let root = std::env::temp_dir().join("rustblade-doc-fs-new");
    /// std::fs::create_dir_all(&root)?;
    /// std::fs::write(root.join("home.blade.rs"), "Home")?;
    ///
    /// let loader = FileSystemLoader::new(&root);
    /// assert_eq!(loader.load(&ViewName::parse("home")?)?.text, "Home");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::default().with_root(root)
    }

    /// Adds a root directory, searched after the existing ones.
    ///
    /// ```
    /// use rustblade::FileSystemLoader;
    ///
    /// // The theme's views first, then the application's.
    /// let loader = FileSystemLoader::new("themes/dark/views").with_root("resources/views");
    /// ```
    #[must_use]
    pub fn with_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.roots.push(root.into());
        self
    }

    /// Registers the directory for views named `namespace::…`, replacing any earlier one.
    ///
    /// ```
    /// use rustblade::FileSystemLoader;
    ///
    /// // `billing::invoice` is `vendor/billing/views/invoice.blade.rs`, unless the application
    /// // overrides it in `resources/views/vendor/billing/invoice.blade.rs`.
    /// let loader = FileSystemLoader::new("resources/views")
    ///     .with_namespace("billing", "vendor/billing/views");
    /// ```
    #[must_use]
    pub fn with_namespace(
        mut self,
        namespace: impl Into<String>,
        directory: impl Into<PathBuf>,
    ) -> Self {
        self.namespaces.insert(namespace.into(), directory.into());
        self
    }

    /// Sets the largest file, in bytes, the loader reads.
    ///
    /// ```
    /// use rustblade::{FileSystemLoader, LoadError, Loader, ViewName};
    ///
    /// let root = std::env::temp_dir().join("rustblade-doc-fs-max");
    /// std::fs::create_dir_all(&root)?;
    /// std::fs::write(root.join("big.blade.rs"), "x".repeat(100))?;
    ///
    /// let loader = FileSystemLoader::new(&root).with_max_bytes(10);
    /// let error = loader.load(&ViewName::parse("big")?).unwrap_err();
    /// assert!(matches!(error, LoadError::TooLarge { size: 100, limit: 10, .. }));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = Some(max_bytes);
        self
    }

    fn directories(&self, name: &ViewName) -> Result<Vec<PathBuf>, LoadError> {
        let Some(namespace) = name.namespace() else {
            return Ok(self.roots.clone());
        };
        let Some(directory) = self.namespaces.get(namespace) else {
            return Err(LoadError::UnknownNamespace {
                name: name.to_string(),
                namespace: namespace.to_owned(),
            });
        };
        Ok(self
            .roots
            .iter()
            .map(|root| root.join("vendor").join(namespace))
            .chain(std::iter::once(directory.clone()))
            .collect())
    }
}

fn io_error(path: &Path, source: io::Error) -> LoadError {
    LoadError::Io {
        path: path.to_owned(),
        source,
    }
}

impl Loader for FileSystemLoader {
    /// The first matching file's path, modification time and size. Filesystems with coarse
    /// timestamps can miss an edit that keeps the size and lands within the same tick.
    fn stamp(&self, name: &ViewName) -> Option<Stamp> {
        let relative = name.relative_path();
        self.directories(name)
            .ok()?
            .into_iter()
            .find_map(|directory| {
                let path = directory.join(&relative);
                let metadata = std::fs::metadata(&path)
                    .ok()
                    .filter(std::fs::Metadata::is_file)?;
                Some(Stamp::of(&(path, metadata.modified().ok(), metadata.len())))
            })
    }

    fn load(&self, name: &ViewName) -> Result<Source, LoadError> {
        let relative = name.relative_path();
        let mut tried = Vec::new();

        for directory in self.directories(name)? {
            let path = directory.join(&relative);
            let Ok(metadata) = std::fs::metadata(&path) else {
                tried.push(path);
                continue;
            };
            if !metadata.is_file() {
                tried.push(path);
                continue;
            }

            let real_directory = directory
                .canonicalize()
                .map_err(|error| io_error(&directory, error))?;
            let real_path = path
                .canonicalize()
                .map_err(|error| io_error(&path, error))?;
            if !real_path.starts_with(&real_directory) {
                return Err(LoadError::OutsideRoot { path });
            }

            let limit = self.max_bytes.unwrap_or(DEFAULT_MAX_TEMPLATE_BYTES);
            if metadata.len() > limit {
                return Err(LoadError::TooLarge {
                    path,
                    size: metadata.len(),
                    limit,
                });
            }

            let text =
                std::fs::read_to_string(&real_path).map_err(|error| io_error(&path, error))?;
            return Ok(Source::new(text, Some(path)));
        }

        Err(LoadError::NotFound {
            name: name.to_string(),
            tried,
        })
    }
}

/// Holds templates in memory, for tests, generated templates or templates embedded in the
/// binary.
///
/// ```
/// use rustblade::{MemoryLoader, RustBlade, context};
///
/// let engine = RustBlade::builder()
///     .loader(
///         MemoryLoader::new()
///             .with("layouts.app", "<main>@yield('content')</main>")
///             .with("home", "@extends('layouts.app')@section('content') Home @endsection"),
///     )
///     .build();
/// assert_eq!(engine.render("home", &context! {})?, "<main> Home </main>");
/// # Ok::<(), rustblade::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct MemoryLoader {
    templates: HashMap<ViewName, String>,
}

impl MemoryLoader {
    /// An empty loader.
    ///
    /// ```
    /// use rustblade::MemoryLoader;
    ///
    /// let mut loader = MemoryLoader::new();
    /// loader.insert("home", "Home")?;
    /// # Ok::<(), rustblade::InvalidName>(())
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a template, replacing any template with the same name.
    ///
    /// ```
    /// use rustblade::MemoryLoader;
    ///
    /// let mut loader = MemoryLoader::new();
    /// // Such as templates embedded in the binary.
    /// for (name, text) in [("home", "Home"), ("about", "About")] {
    ///     loader.insert(name, text)?;
    /// }
    /// assert!(loader.insert("../escape", "x").is_err());
    /// # Ok::<(), rustblade::InvalidName>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when `name` isn't a valid [`ViewName`].
    pub fn insert(&mut self, name: &str, source: impl Into<String>) -> Result<(), InvalidName> {
        self.templates.insert(ViewName::parse(name)?, source.into());
        Ok(())
    }

    /// Adds a template and returns the loader, for chaining.
    ///
    /// ```
    /// use rustblade::MemoryLoader;
    ///
    /// let loader = MemoryLoader::new()
    ///     .with("home", "Home")
    ///     .with("partials.nav", "<nav></nav>");
    /// ```
    ///
    /// # Panics
    ///
    /// Panics when `name` isn't a valid [`ViewName`].
    #[must_use]
    #[track_caller]
    pub fn with(mut self, name: &str, source: impl Into<String>) -> Self {
        if let Err(error) = self.insert(name, source) {
            panic!("{error}");
        }
        self
    }
}

impl Loader for MemoryLoader {
    /// A memory loader can't change once the engine owns it, so its stamp is constant.
    fn stamp(&self, name: &ViewName) -> Option<Stamp> {
        self.templates.contains_key(name).then(|| Stamp::of(&0_u8))
    }

    fn load(&self, name: &ViewName) -> Result<Source, LoadError> {
        self.templates
            .get(name)
            .map(|text| Source::new(text.clone(), None))
            .ok_or_else(|| LoadError::NotFound {
                name: name.to_string(),
                tried: Vec::new(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_names_become_paths() {
        let name = ViewName::parse("users.index").unwrap();
        assert_eq!(name.relative_path(), "users/index.blade.rs");
        assert_eq!(name.to_string(), "users.index");
        assert_eq!(name.namespace(), None);
    }

    #[test]
    fn names_may_carry_the_extension_as_a_path() {
        let name = ViewName::parse("users/index.blade.rs").unwrap();
        assert_eq!(name, ViewName::parse("users.index").unwrap());
        // Laravel's view finder turns dots into slashes, so `users/index` is the same view.
        assert_eq!(
            ViewName::parse("users/index").unwrap(),
            ViewName::parse("users.index").unwrap()
        );
        let versioned = ViewName::parse("emails/welcome.v2.blade.rs").unwrap();
        assert_eq!(versioned.relative_path(), "emails/welcome.v2.blade.rs");
        assert_eq!(versioned.to_string(), "emails/welcome.v2.blade.rs");
    }

    #[test]
    fn namespaces_are_parsed() {
        let name = ViewName::parse("billing::invoices.show").unwrap();
        assert_eq!(name.namespace(), Some("billing"));
        assert_eq!(name.relative_path(), "invoices/show.blade.rs");
        assert_eq!(name.to_string(), "billing::invoices.show");
    }

    #[test]
    fn names_that_could_escape_or_be_spelled_twice_are_rejected() {
        for name in [
            "",
            "../secret",
            "..\\secret",
            "/etc/passwd",
            "/etc/passwd.blade.rs",
            "C:\\Windows\\win.ini",
            "C:secret",
            "users..index",
            ".hidden",
            "users.",
            "users//index.blade.rs",
            "users/./index.blade.rs",
            "users/../index.blade.rs",
            "users\\index",
            "billing::../x.blade.rs",
            "::index",
            "bill.ing::index",
            "a::b::c",
            "users.in\0dex",
            "users.in\ndex",
            ".blade.rs",
        ] {
            assert!(
                ViewName::parse(name).is_err(),
                "{name:?} should be rejected"
            );
        }
    }

    #[test]
    fn php_blade_files_are_never_named() {
        // `.blade.php` is not an extension RustBlade knows: the name is read as dotted parts.
        let name = ViewName::parse("welcome.blade.php").unwrap();
        assert_eq!(name.relative_path(), "welcome/blade/php.blade.rs");
    }

    #[test]
    fn memory_loader_finds_by_canonical_name() {
        let loader = MemoryLoader::new().with("users/index.blade.rs", "hi");
        let source = loader
            .load(&ViewName::parse("users.index").unwrap())
            .unwrap();
        assert_eq!(source.text, "hi");
        assert!(source.path.is_none());
        let error = loader
            .load(&ViewName::parse("users.show").unwrap())
            .unwrap_err();
        assert_eq!(error.to_string(), "the view `users.show` doesn't exist");
    }
}
