//! Compiled templates (decision R-8): `.blade.rs` files turned into Rust code at build time by
//! `#[derive(Template)]`, so `{{ }}` and directive arguments hold **any Rust expression**.
//!
//! ```
//! use rustblade::Template;
//!
//! struct User {
//!     first: String,
//!     last: String,
//! }
//!
//! impl User {
//!     fn full_name(&self) -> String {
//!         format!("{} {}", self.first, self.last)
//!     }
//! }
//!
//! #[derive(Template)]
//! #[template(source = "@foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach")]
//! struct Users<'a> {
//!     users: &'a [User],
//! }
//!
//! let users = [User { first: "Ada".into(), last: "Lovelace <3".into() }];
//! assert_eq!(Users { users: &users }.render()?, "<li>Ada Lovelace &lt;3</li>");
//! # Ok::<(), std::fmt::Error>(())
//! ```
//!
//! What would be unsafe or unsupported fails **at compile time**. `{!! !!}` prints only trusted
//! HTML ([`IsHtml`]), so a plain string there is a type error, not unescaped output:
//!
//! ```compile_fail,E0277
//! #[derive(rustblade::Template)]
//! #[template(source = "{!! comment !!}")]
//! struct Page<'a> {
//!     comment: &'a str,
//! }
//! ```
//!
//! A value that `{{ }}` can't print (no `Display`) is a type error too:
//!
//! ```compile_fail,E0599
//! #[derive(rustblade::Template)]
//! #[template(source = "{{ tags }}")]
//! struct Page {
//!     tags: Vec<String>,
//! }
//! ```
//!
//! Template errors name the template, line and column, such as
//! `<source>:1:18: `@if` is never closed: expected `@endif``. Directives not yet supported in
//! compiled templates, components among them, are errors that say so:
//!
//! ```compile_fail
//! #[derive(rustblade::Template)]
//! #[template(source = "@if(ok) yes")]
//! struct Unclosed {
//!     ok: bool,
//! }
//! ```
//!
//! ```compile_fail
//! #[derive(rustblade::Template)]
//! #[template(source = "<x-alert>Hi</x-alert>")]
//! struct WithComponent;
//! ```
//!
//! Compiled templates are opt-in: the runtime engine ([`RustBlade`](crate::RustBlade)) stays the
//! default, with hot reload and framework view loading. See `docs/COMPILED.md` for what each
//! directive compiles to and what differs from runtime templates.
//!
//! Everything below except [`Template`], [`Loop`], [`IsHtml`] and [`render_to_string`] is used
//! by generated code and is not meant to be called directly.

use std::fmt::{self, Display, Write as _};

use crate::Html;

/// A template compiled into Rust by `#[derive(Template)]`.
pub trait Template {
    /// Renders into `out`.
    ///
    /// # Errors
    ///
    /// Fails only if a value's `Display` implementation fails.
    fn render_into(&self, out: &mut String) -> fmt::Result;

    /// Renders into a new string.
    ///
    /// # Errors
    ///
    /// Fails only if a value's `Display` implementation fails.
    fn render(&self) -> Result<String, fmt::Error> {
        render_to_string(self)
    }
}

/// Renders `template` into a new string.
///
/// # Errors
///
/// Fails only if a value's `Display` implementation fails.
pub fn render_to_string<T: Template + ?Sized>(template: &T) -> Result<String, fmt::Error> {
    let mut out = String::new();
    template.render_into(&mut out)?;
    Ok(out)
}

/// The `loop` variable inside `@foreach`, with Blade's fields.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Loop<'a> {
    /// 0-based position.
    pub index: usize,
    /// 1-based position.
    pub iteration: usize,
    /// Items left after this one.
    pub remaining: usize,
    /// Total items.
    pub count: usize,
    /// Whether this is the first item.
    pub first: bool,
    /// Whether this is the last item.
    pub last: bool,
    /// Whether `iteration` is even.
    pub even: bool,
    /// Whether `iteration` is odd (the first item is odd).
    pub odd: bool,
    /// 1 for the outermost loop.
    pub depth: usize,
    /// The enclosing loop's `loop`.
    pub parent: Option<&'a Loop<'a>>,
}

impl<'a> Loop<'a> {
    #[doc(hidden)]
    #[must_use]
    pub fn new(index: usize, count: usize, depth: usize, parent: Option<&'a Loop<'a>>) -> Self {
        let iteration = index + 1;
        Self {
            index,
            iteration,
            remaining: count - iteration,
            count,
            first: index == 0,
            last: iteration == count,
            even: iteration % 2 == 0,
            odd: iteration % 2 == 1,
            depth,
            parent,
        }
    }
}

/// Writes `value` HTML-escaped, as `{{ }}` does.
struct Escaper<'a>(&'a mut String);

impl fmt::Write for Escaper<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        rustblade_core::escape_html_into(self.0, s);
        Ok(())
    }
}

/// Trusted HTML, or a reference to it. `{!! !!}` accepts only these (decision D-1), and
/// `{{ }}` prints them as is.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't trusted HTML",
    label = "`{{!! … !!}}` prints only `rustblade::Html`",
    note = "mark markup as trusted in Rust with `rustblade::Html::trusted(..)`, or print it escaped with `{{{{ … }}}}`"
)]
pub trait IsHtml {
    /// The markup.
    fn html(&self) -> &Html;
}

impl IsHtml for Html {
    fn html(&self) -> &Html {
        self
    }
}

impl<T: IsHtml + ?Sized> IsHtml for &T {
    fn html(&self) -> &Html {
        (**self).html()
    }
}

/// Wraps an echoed value. Generated code calls `(&&Echo(&value)).__rustblade_echo(out)`, so
/// method resolution picks [`EchoHtml`] for trusted HTML and [`EchoDisplay`] otherwise.
#[doc(hidden)]
pub struct Echo<'a, T: ?Sized>(pub &'a T);

/// `{{ html }}` for trusted HTML: printed as is, as in runtime templates.
#[doc(hidden)]
pub trait EchoHtml {
    fn __rustblade_echo(&self, out: &mut String) -> fmt::Result;
}

impl<T: IsHtml + ?Sized> EchoHtml for &Echo<'_, T> {
    fn __rustblade_echo(&self, out: &mut String) -> fmt::Result {
        out.push_str(self.0.html().as_str());
        Ok(())
    }
}

/// `{{ value }}` for anything else that implements `Display`: escaped.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{{{{ … }}}}` can't print `{Self}`",
    note = "an echoed value must implement `Display`, or be `rustblade::Html`"
)]
pub trait EchoDisplay {
    fn __rustblade_echo(&self, out: &mut String) -> fmt::Result;
}

impl<T: Display + ?Sized> EchoDisplay for Echo<'_, T> {
    fn __rustblade_echo(&self, out: &mut String) -> fmt::Result {
        write!(Escaper(out), "{}", self.0)
    }
}

/// `{!! html !!}`: only trusted HTML compiles here (decision D-1).
#[doc(hidden)]
pub fn raw<H: IsHtml + ?Sized>(out: &mut String, html: &H) {
    out.push_str(html.html().as_str());
}

/// A section's rendered content, for `@yield` and `@section … @show`.
#[doc(hidden)]
pub fn section(out: &mut String, content: &str) {
    out.push_str(content);
}
