use std::fmt;
use std::path::{Path, PathBuf};

use rustblade_core::diagnostics::{Diagnostic, DiagnosticKind, Location, line_text, locate};

/// What kind of failure an [`Error`] is.
///
/// ```
/// use rustblade::{ErrorKind, RustBlade, context};
///
/// let engine = RustBlade::builder().build();
/// let syntax = engine.render_source("@if(", &context! {}).unwrap_err();
/// assert_eq!(syntax.kind(), ErrorKind::Syntax);
/// let missing = engine.render("no.such.view", &context! {}).unwrap_err();
/// assert_eq!(missing.kind(), ErrorKind::NotFound);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The view name breaks the naming rules.
    InvalidName,
    /// No template has the name.
    NotFound,
    /// A template exists but couldn't be loaded.
    Load,
    /// The template isn't valid syntax.
    Syntax,
    /// The template failed while rendering, such as reading an undefined variable.
    Render,
    /// The context data couldn't be converted, or isn't a map.
    Context,
}

/// A RustBlade error, with the template, file, line and column where they are known.
///
/// `Display` shows the message followed by a source excerpt:
///
/// ```text
/// undefined variable `usr`
///   --> resources/views/welcome.blade.rs:1:16
///    |
///  1 | <h1>Hello, {{ usr.name }}</h1>
///    |               ^^^
///    = help: pass `usr` in the template's context, check its spelling, or write `usr ?? default`
/// ```
pub struct Error(Box<Inner>);

struct Inner {
    kind: ErrorKind,
    message: String,
    help: Option<String>,
    template: Option<String>,
    path: Option<PathBuf>,
    location: Option<Location>,
    excerpt: Option<Excerpt>,
    /// The failing template's whole source, for hosts that show it.
    source_text: Option<std::sync::Arc<str>>,
    notes: Vec<String>,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

struct Excerpt {
    line: String,
    caret_width: usize,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self(Box::new(Inner {
            kind,
            message: message.into(),
            help: None,
            template: None,
            path: None,
            location: None,
            excerpt: None,
            source_text: None,
            notes: Vec::new(),
            source: None,
        }))
    }

    pub(crate) fn with_template(
        mut self,
        template: impl Into<String>,
        path: Option<&Path>,
    ) -> Self {
        self.0.template = Some(template.into());
        self.0.path = path.map(Path::to_owned);
        self
    }

    /// Adds a note, such as how the failing template was reached.
    pub(crate) fn with_note(mut self, note: impl Into<String>) -> Self {
        self.0.notes.push(note.into());
        self
    }

    pub(crate) const fn with_kind(mut self, kind: ErrorKind) -> Self {
        self.0.kind = kind;
        self
    }

    pub(crate) fn with_source(
        mut self,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        self.0.source = Some(Box::new(source));
        self
    }

    /// Builds an error from a diagnostic in a template's source.
    pub(crate) fn from_diagnostic(
        diagnostic: Diagnostic,
        template: &str,
        path: Option<&Path>,
        source: &str,
    ) -> Self {
        let kind = match diagnostic.kind {
            DiagnosticKind::Syntax => ErrorKind::Syntax,
            _ => ErrorKind::Render,
        };
        let location = locate(source, diagnostic.span.start);
        let line = line_text(source, location.line);
        let end = locate(source, diagnostic.span.end);
        let caret_width = if end.line == location.line {
            end.column.saturating_sub(location.column).max(1)
        } else {
            line.chars()
                .count()
                .saturating_sub(location.column - 1)
                .max(1)
        };

        let mut error = Self::new(kind, diagnostic.message).with_template(template, path);
        error.0.help = diagnostic.help;
        error.0.location = Some(location);
        error.0.source_text = Some(std::sync::Arc::from(source));
        error.0.excerpt = Some(Excerpt {
            line: line.to_owned(),
            caret_width,
        });
        error
    }

    /// What kind of failure this is.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    /// assert_eq!(error.kind(), rustblade::ErrorKind::Render);
    /// ```
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        self.0.kind
    }

    /// The error message, without location or excerpt.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    /// assert_eq!(error.message(), "undefined variable `usr`");
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// A suggestion for fixing the error, if any.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    /// assert_eq!(
    ///     error.help(),
    ///     Some("pass `usr` in the template's context, check its spelling, or write `usr ?? default`")
    /// );
    /// ```
    #[must_use]
    pub fn help(&self) -> Option<&str> {
        self.0.help.as_deref()
    }

    /// The name of the template that failed, such as `users.index`, or `<inline>` for a
    /// source string.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    /// assert_eq!(error.template(), Some("<inline>"));
    /// ```
    #[must_use]
    pub fn template(&self) -> Option<&str> {
        self.0.template.as_deref()
    }

    /// The file of the template that failed, when it came from a file.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let root = std::env::temp_dir().join("rustblade-doc-error-path");
    /// std::fs::create_dir_all(&root)?;
    /// std::fs::write(root.join("home.blade.rs"), "{{ missing }}")?;
    ///
    /// let error = RustBlade::new(&root).render("home", &context! {}).unwrap_err();
    /// assert_eq!(error.template(), Some("home"));
    /// assert!(error.path().is_some_and(|path| path.ends_with("home.blade.rs")));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.0.path.as_deref()
    }

    /// Notes on how the failing template was reached, innermost first, such as
    /// "included from users.index:3".
    ///
    /// ```
    /// use rustblade::{MemoryLoader, RustBlade, context};
    ///
    /// let engine = RustBlade::builder()
    ///     .loader(
    ///         MemoryLoader::new()
    ///             .with("page", "<main>\n@include('row')\n</main>")
    ///             .with("row", "{{ missing }}"),
    ///     )
    ///     .build();
    /// let error = engine.render("page", &context! {}).unwrap_err();
    /// assert_eq!(error.template(), Some("row"));
    /// assert_eq!(error.notes(), ["included from page:2"]);
    /// ```
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.0.notes
    }

    /// The whole source of the template that failed, when the error has a location, so a
    /// host such as a framework's debug page can show the code around the line.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    /// assert_eq!(error.source_text(), Some("<h1>{{ usr.name }}</h1>"));
    /// ```
    #[must_use]
    pub fn source_text(&self) -> Option<&str> {
        self.0.source_text.as_deref()
    }

    /// A minimal HTML error page for web framework adapters, so they don't each format one.
    ///
    /// With `details`, the page shows the error with its location, source excerpt and notes,
    /// escaped. Use details only in development: they reveal file paths and template source.
    /// Without, the page only says that the server failed.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    ///
    /// // In production: no details.
    /// let page = error.to_html_page(false);
    /// assert!(page.contains("<h1>Internal Server Error</h1>") && !page.contains("usr"));
    ///
    /// // In development: the message, location and excerpt, escaped.
    /// let page = error.to_html_page(true);
    /// assert!(page.contains("undefined variable `usr`") && page.contains("&lt;h1&gt;"));
    /// ```
    #[must_use]
    pub fn to_html_page(&self, details: bool) -> String {
        let body = if details {
            format!(
                "<h1>Template error</h1>\n<pre>{}</pre>",
                rustblade_core::escape_html(&self.to_string())
            )
        } else {
            "<h1>Internal Server Error</h1>".to_owned()
        };
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><title>Error</title></head>\n<body>\n{body}\n</body>\n</html>\n"
        )
    }

    /// The 1-based line, when known.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<p>\n  {{ missing }}\n</p>", &context! {}).unwrap_err();
    /// assert_eq!(error.line(), Some(2));
    /// ```
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        self.0.location.map(|location| location.line)
    }

    /// The 1-based column, in characters, when known.
    ///
    /// ```
    /// use rustblade::{RustBlade, context};
    ///
    /// let engine = RustBlade::builder().build();
    /// let error = engine.render_source("<h1>{{ usr.name }}</h1>", &context! {}).unwrap_err();
    /// // `usr` starts at the 8th character of the line.
    /// assert_eq!(error.column(), Some(8));
    /// ```
    #[must_use]
    pub fn column(&self) -> Option<usize> {
        self.0.location.map(|location| location.column)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.message)?;
        let Some(location) = self.0.location else {
            if let Some(template) = &self.0.template {
                write!(f, " (in `{template}`)")?;
            }
            for note in &self.0.notes {
                write!(f, "\n = note: {note}")?;
            }
            return Ok(());
        };

        let place = self.0.path.as_ref().map_or_else(
            || self.0.template.clone().unwrap_or_default(),
            |path| path.display().to_string(),
        );
        let number = location.line.to_string();
        let gutter = " ".repeat(number.len());
        write!(f, "\n{gutter}--> {place}:{location}")?;

        if let Some(excerpt) = &self.0.excerpt {
            let indent: String = excerpt
                .line
                .chars()
                .take(location.column - 1)
                .map(|c| if c == '\t' { '\t' } else { ' ' })
                .collect();
            write!(f, "\n{gutter} |\n{number} | {}", excerpt.line)?;
            write!(
                f,
                "\n{gutter} | {indent}{}",
                "^".repeat(excerpt.caret_width)
            )?;
        }
        if let Some(help) = &self.0.help {
            write!(f, "\n{gutter} = help: {help}")?;
        }
        for note in &self.0.notes {
            write!(f, "\n{gutter} = note: {note}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.0.kind)
            .field("message", &self.0.message)
            .field("template", &self.0.template)
            .field("path", &self.0.path)
            .field("location", &self.0.location)
            .field("notes", &self.0.notes)
            .finish_non_exhaustive()
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0
            .source
            .as_deref()
            .map(|source| source as &(dyn std::error::Error + 'static))
    }
}
