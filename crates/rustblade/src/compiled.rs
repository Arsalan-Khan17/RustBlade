//! Compiled templates (decision R-8): `.blade.rs` templates turned into Rust code at build time,
//! so `{{ }}` and directive arguments hold **any Rust expression**, checked by the compiler.
//!
//! The usual way in is `rustblade::view!` (feature `derive`), which works like Blade's
//! `view('users.index', compact('users'))`: the template uses the variables you pass, with their
//! types inferred.
//!
//! ```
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
//! let users = vec![User { first: "Ada".into(), last: "Lovelace <3".into() }];
//! let html = rustblade::view!(
//!     source = "@foreach(users as user)<li>{{ user.full_name() }}</li>@endforeach",
//!     users = &users,
//! );
//! assert_eq!(html, "<li>Ada Lovelace &lt;3</li>");
//! ```
//!
//! With a view file, `rustblade::view!("users.index", users = &users)` reads
//! `resources/views/users/index.blade.rs`. `#[derive(Template)]` is the typed alternative: a
//! struct whose fields are the template's variables.
//!
//! What would be unsafe or unsupported fails **at compile time**. `{!! !!}` prints only trusted
//! HTML ([`IsHtml`]), so a plain string there is a type error, not unescaped output:
//!
//! ```compile_fail,E0277
//! let comment = "<script>";
//! let html = rustblade::view!(source = "{!! comment !!}", comment);
//! ```
//!
//! A value that `{{ }}` can't print (no `Display`) is a type error too, "`{{ … }}` can't print
//! `Vec<&str>`":
//!
//! ```compile_fail,E0277
//! let tags = vec!["a"];
//! let html = rustblade::view!(source = "{{ tags }}", tags);
//! ```
//!
//! Template errors name the template, line and column:
//!
//! ```compile_fail
//! let ok = true;
//! let html = rustblade::view!(source = "@if(ok) yes", ok);
//! ```
//!
//! View names stay under the template root, in `view!` and in templates:
//!
//! ```compile_fail
//! let html = rustblade::view!("../secret");
//! ```
//!
//! ```compile_fail
//! let html = rustblade::view!(source = "@include('../secret')", root = "tests/compiled");
//! ```
//!
//! A component can't read the caller's variables, as at runtime: pass them as attributes.
//!
//! ```compile_fail
//! let secret = 1;
//! let html = rustblade::view!(
//!     source = "<x-show />",
//!     root = "tests/compiled",
//!     secret,
//! );
//! ```
//!
//! A view rendered by `@each` sees only `key` and the item, as in Blade:
//!
//! ```compile_fail
//! let secret = 1;
//! let items = vec![1];
//! let html = rustblade::view!(
//!     source = "@each('partials.each-leak', items, 'item')",
//!     root = "tests/compiled",
//!     items,
//!     secret,
//! );
//! ```
//!
//! A local of the calling function that isn't passed to `view!` can't be read at all: not by
//! the template, a component or an `@each` view (0.7.1; until then all three could print it).
//! Only the arguments' expressions see the caller's locals.
//!
//! ```compile_fail,E0425
//! let secret = 1;
//! let html = rustblade::view!(source = "{{ secret }}");
//! ```
//!
//! ```compile_fail,E0425
//! let secret = 1;
//! let html = rustblade::view!(source = "<x-show />", root = "tests/compiled");
//! ```
//!
//! ```compile_fail,E0425
//! let secret = 1;
//! let items = vec![1];
//! let html = rustblade::view!(
//!     source = "@each('partials.each-leak', items, 'item')",
//!     root = "tests/compiled",
//!     items,
//! );
//! ```
//!
//! ```compile_fail,E0425
//! let secret = 1;
//! let html = rustblade::view!(source = r#"{{ format!("{secret}") }}"#);
//! ```
//!
//! Compiled templates are opt-in: the runtime engine ([`RustBlade`](crate::RustBlade)) stays the
//! default, with hot reload and framework view loading. See `docs/COMPILED.md`.
//!
//! Items marked hidden are used by generated code and may change in any release.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display, Write as _};

use serde::Serialize;

use crate::Html;

/// A template compiled into Rust by `#[derive(Template)]`.
///
/// ```
/// use rustblade::Template;
///
/// #[derive(Template)]
/// #[template(source = "<h1>{{ title }}</h1><p>{{ users.len() }} users</p>")]
/// struct UsersPage {
///     title: String,
///     users: Vec<String>,
/// }
///
/// let page = UsersPage { title: "Team".into(), users: vec!["Ada".into()] };
/// assert_eq!(page.render()?, "<h1>Team</h1><p>1 users</p>");
/// # Ok::<(), std::fmt::Error>(())
/// ```
pub trait Template {
    #[doc(hidden)]
    fn __rustblade_render(&self, out: &mut Buffer, render: &mut Render) -> fmt::Result;

    /// Renders into `out`.
    ///
    /// ```
    /// use rustblade::Template;
    ///
    /// #[derive(Template)]
    /// #[template(source = "<li>{{ name }}</li>")]
    /// struct Item<'a> {
    ///     name: &'a str,
    /// }
    ///
    /// let mut out = String::from("<ul>");
    /// for name in ["Ada", "Bob"] {
    ///     Item { name }.render_into(&mut out)?;
    /// }
    /// out.push_str("</ul>");
    /// assert_eq!(out, "<ul><li>Ada</li><li>Bob</li></ul>");
    /// # Ok::<(), std::fmt::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Fails if a value's `Display` implementation fails, or `@json`/`@js` data can't be
    /// serialized.
    fn render_into(&self, out: &mut String) -> fmt::Result {
        let mut render = Render::new(None);
        let mut buffer = Buffer::new();
        self.__rustblade_render(&mut buffer, &mut render)?;
        out.push_str(&buffer.finish(&render));
        Ok(())
    }

    /// Renders into a new string.
    ///
    /// ```
    /// use rustblade::Template;
    ///
    /// #[derive(Template)]
    /// #[template(source = "Hello, {{ name }}!")]
    /// struct Greeting {
    ///     name: String,
    /// }
    ///
    /// assert_eq!(Greeting { name: "<Ada>".into() }.render()?, "Hello, &lt;Ada&gt;!");
    /// # Ok::<(), std::fmt::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`render_into`](Self::render_into).
    fn render(&self) -> Result<String, fmt::Error> {
        let mut out = String::new();
        self.render_into(&mut out)?;
        Ok(out)
    }

    /// Renders only the `@fragment(name) … @endfragment` block, with the whole template
    /// evaluated as for a full render. `None` if the template has no such fragment.
    ///
    /// ```
    /// use rustblade::Template;
    ///
    /// #[derive(Template)]
    /// #[template(source = "<h1>Users</h1>@fragment('count')<span>{{ count }}</span>@endfragment")]
    /// struct Users {
    ///     count: usize,
    /// }
    ///
    /// let users = Users { count: 3 };
    /// assert_eq!(users.render_fragment("count")?.as_deref(), Some("<span>3</span>"));
    /// assert_eq!(users.render_fragment("missing")?, None);
    /// # Ok::<(), std::fmt::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`render_into`](Self::render_into).
    fn render_fragment(&self, name: &str) -> Result<Option<String>, fmt::Error> {
        let mut render = Render::new(Some(name));
        let mut buffer = Buffer::new();
        self.__rustblade_render(&mut buffer, &mut render)?;
        Ok(render.captured)
    }
}

/// The `loop` variable inside `@foreach`, with Blade's fields.
///
/// ```
/// let users = vec!["Ada", "Bob"];
/// let html = rustblade::view!(
///     source = "@foreach(users as user)<li>{{ loop.iteration }}/{{ loop.count }} {{ user }}</li>@endforeach",
///     users,
/// );
/// assert_eq!(html, "<li>1/2 Ada</li><li>2/2 Bob</li>");
/// ```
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

// --- Output ----------------------------------------------------------------------------------

/// Rendered output, with the positions where `@stack`s go. Stacks are filled in after the
/// whole render, as at runtime, and their positions are recorded, not written as markers, so
/// template data can't forge them.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Buffer {
    text: String,
    stacks: Vec<(usize, &'static str)>,
}

impl Buffer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_str(&mut self, text: &str) {
        self.text.push_str(text);
    }

    /// Where a view's output starts, for [`trim_start_from`](Self::trim_start_from).
    #[must_use]
    pub fn mark(&self) -> usize {
        self.text.len()
    }

    /// PHP's `ltrim` on the output since `mark`: Laravel's PHP engine returns
    /// `ltrim(ob_get_clean())`, so every view's output starts without white space.
    pub fn trim_start_from(&mut self, mark: usize) {
        let rest = &self.text[mark..];
        let cut = rest.len()
            - rest
                .trim_start_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                .len();
        self.text.replace_range(mark..mark + cut, "");
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.text.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// `@stack('name')`.
    pub fn stack(&mut self, name: &'static str) {
        self.stacks.push((self.text.len(), name));
    }

    /// Appends a section's or a slot's output, with its stack positions.
    pub fn append(&mut self, other: &Buffer) {
        let offset = self.text.len();
        self.text.push_str(&other.text);
        self.stacks
            .extend(other.stacks.iter().map(|(at, name)| (at + offset, *name)));
    }

    /// The output with every stack filled in.
    #[must_use]
    pub fn finish(self, render: &Render) -> String {
        if self.stacks.is_empty() {
            return self.text;
        }
        let mut out = String::with_capacity(self.text.len());
        let mut from = 0;
        for (at, name) in &self.stacks {
            out.push_str(&self.text[from..*at]);
            render.write_stack(&mut out, name);
            from = *at;
        }
        out.push_str(&self.text[from..]);
        out
    }
}

/// The state of one render: stacks, `@once` blocks and the requested fragment.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Render {
    /// Each stack: prepends (newest first when written), then pushes in order.
    stacks: HashMap<&'static str, (Vec<String>, Vec<String>)>,
    once: HashSet<String>,
    fragment: Option<String>,
    captured: Option<String>,
}

impl Render {
    #[must_use]
    pub fn new(fragment: Option<&str>) -> Self {
        // Each render starts without an error, so `last_error` never reports an earlier
        // render's (on a pooled thread, possibly another request's).
        LAST_ERROR.with(|error| *error.borrow_mut() = None);
        Self {
            fragment: fragment.map(str::to_owned),
            ..Self::default()
        }
    }

    pub fn push(&mut self, stack: &'static str, content: &Buffer) {
        self.stacks
            .entry(stack)
            .or_default()
            .1
            .push(content.text.clone());
    }

    pub fn prepend(&mut self, stack: &'static str, content: &Buffer) {
        self.stacks
            .entry(stack)
            .or_default()
            .0
            .push(content.text.clone());
    }

    /// Whether a `@once` block (keyed by its location, or by `@pushOnce`'s key) runs now.
    pub fn once(&mut self, key: &str) -> bool {
        self.once.insert(key.to_owned())
    }

    /// `@stack(name)`: what has been pushed so far, as in Blade.
    pub fn stack_into(&self, out: &mut Buffer, name: &str) {
        self.write_stack(&mut out.text, name);
    }

    fn write_stack(&self, out: &mut String, name: &str) {
        if let Some((prepends, pushes)) = self.stacks.get(name) {
            for content in prepends.iter().rev() {
                out.push_str(content);
            }
            for content in pushes {
                out.push_str(content);
            }
        }
    }

    /// Whether `@fragment(name)` is the one requested and not yet captured.
    #[must_use]
    pub fn wants_fragment(&self, name: &str) -> bool {
        self.captured.is_none() && self.fragment.as_deref() == Some(name)
    }

    pub fn capture_fragment(&mut self, content: &str) {
        self.captured = Some(content.to_owned());
    }

    /// The captured fragment, for `view!(…, fragment = "name")`.
    #[must_use]
    pub fn take_fragment(&mut self) -> Option<String> {
        self.captured.take()
    }
}

// --- Echoes ----------------------------------------------------------------------------------

struct Escaper<'a>(&'a mut String);

impl fmt::Write for Escaper<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        rustblade_core::escape_html_into(self.0, s);
        Ok(())
    }
}

/// Trusted HTML: printed as is by `{{ }}`, and the only thing `{!! !!}` accepts (decision D-1).
/// `Html`, component attribute bags, `Option`s of these, and references to them.
///
/// ```
/// use rustblade::compiled::IsHtml;
///
/// /// An icon whose markup the application builds itself.
/// struct Icon(&'static str);
///
/// impl IsHtml for Icon {
///     fn write_html(&self, out: &mut String) {
///         out.push_str("<svg><use href=\"#");
///         out.push_str(&rustblade::escape_html(self.0));
///         out.push_str("\"/></svg>");
///     }
/// }
///
/// let icon = Icon("logo");
/// let html = rustblade::view!(source = "{{ icon }}", icon);
/// assert_eq!(html, "<svg><use href=\"#logo\"/></svg>");
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't trusted HTML",
    label = "`{{!! … !!}}` prints only `rustblade::Html`",
    note = "mark markup as trusted in Rust with `rustblade::Html::trusted(..)`, or print it escaped with `{{{{ … }}}}`"
)]
pub trait IsHtml {
    /// Writes the markup.
    ///
    /// ```
    /// use rustblade::{Html, compiled::IsHtml};
    ///
    /// let mut out = String::new();
    /// Html::trusted("<b>bold</b>").write_html(&mut out);
    /// Some(Html::trusted("<i>!</i>")).write_html(&mut out);
    /// assert_eq!(out, "<b>bold</b><i>!</i>");
    /// ```
    fn write_html(&self, out: &mut String);
}

impl IsHtml for Html {
    fn write_html(&self, out: &mut String) {
        out.push_str(self.as_str());
    }
}

impl<T: IsHtml> IsHtml for Option<T> {
    fn write_html(&self, out: &mut String) {
        if let Some(html) = self {
            html.write_html(out);
        }
    }
}

impl<T: IsHtml + ?Sized> IsHtml for &T {
    fn write_html(&self, out: &mut String) {
        (**self).write_html(out);
    }
}

/// Wraps an echoed value. Generated code calls `(&&&Echo(&value)).__rustblade_echo(out)`, so
/// method resolution picks [`EchoHtml`] for trusted HTML and [`EchoDisplay`] otherwise.
#[doc(hidden)]
pub struct Echo<'a, T: ?Sized>(pub &'a T);

#[doc(hidden)]
pub trait EchoHtml {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result;
}

impl<T: IsHtml + ?Sized> EchoHtml for &Echo<'_, T> {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result {
        self.0.write_html(&mut out.text);
        Ok(())
    }
}

/// A quoted component attribute in a compiled template, as Blade passes it: the text as
/// written, with each echo escaped (`title="{{ name }} & co"` holds `e(name)`). It is a string
/// in Blade, and here it acts like one (it derefs to `str` and compares with strings), but
/// `{{ }}` escapes it again, so `&` shows as `&amp;` as on a Laravel page, while `{!! !!}` and
/// attribute bags print it as it is.
///
/// ```
/// use rustblade::compiled::EscapedText;
///
/// let title = EscapedText::new("Tom &amp; Jerry".to_owned());
/// assert_eq!(title, "Tom &amp; Jerry");
/// assert_eq!(title.len(), 15);
/// assert_eq!(
///     rustblade::view!(source = "{{ title }}|{!! title !!}", title),
///     "Tom &amp;amp; Jerry|Tom &amp; Jerry"
/// );
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EscapedText(String);

impl EscapedText {
    /// Wraps text that is already escaped.
    ///
    /// ```
    /// use rustblade::compiled::EscapedText;
    ///
    /// assert_eq!(EscapedText::new("a &lt; b".to_owned()).as_str(), "a &lt; b");
    /// ```
    #[must_use]
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// The escaped text.
    ///
    /// ```
    /// use rustblade::compiled::EscapedText;
    ///
    /// assert_eq!(EscapedText::new("x".to_owned()).as_str(), "x");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for EscapedText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl Display for EscapedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialEq<str> for EscapedText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for EscapedText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for EscapedText {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

impl AsRef<str> for EscapedText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// `{!! !!}` prints it as it is.
impl IsHtml for EscapedText {
    fn write_html(&self, out: &mut String) {
        out.push_str(&self.0);
    }
}

impl ToAttrValue for EscapedText {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Markup(self.0.clone()))
    }
}

/// Picked first: `{{ }}` escapes [`EscapedText`] again, as `e()` escapes a string in Blade.
#[doc(hidden)]
pub trait EchoEscaped {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result;
}

impl EchoEscaped for &&Echo<'_, EscapedText> {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result {
        rustblade_core::escape_html_into(&mut out.text, self.0.as_str());
        Ok(())
    }
}

impl EchoEscaped for &&Echo<'_, &EscapedText> {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result {
        rustblade_core::escape_html_into(&mut out.text, self.0.as_str());
        Ok(())
    }
}

/// Values PHP prints its own way, so compiled templates print them as Blade does: `true` as
/// `1`, `false` as nothing, floats with 14 significant digits (`1.0E+25`).
#[doc(hidden)]
pub trait PhpScalar {
    fn php_text(&self) -> std::borrow::Cow<'static, str>;
}

impl PhpScalar for bool {
    fn php_text(&self) -> std::borrow::Cow<'static, str> {
        if *self { "1" } else { "" }.into()
    }
}

impl PhpScalar for f64 {
    fn php_text(&self) -> std::borrow::Cow<'static, str> {
        rustblade_core::number::php_echo(*self).into()
    }
}

impl PhpScalar for f32 {
    fn php_text(&self) -> std::borrow::Cow<'static, str> {
        rustblade_core::number::php_echo(f64::from(*self)).into()
    }
}

impl<T: PhpScalar + ?Sized> PhpScalar for &T {
    fn php_text(&self) -> std::borrow::Cow<'static, str> {
        (**self).php_text()
    }
}

/// Picked, like [`EchoHtml`], before [`EchoDisplay`]: booleans and floats print as PHP prints
/// them.
#[doc(hidden)]
pub trait EchoPhp {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result;
}

impl<T: PhpScalar + ?Sized> EchoPhp for &Echo<'_, T> {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result {
        out.text.push_str(&self.0.php_text());
        Ok(())
    }
}

#[doc(hidden)]
pub trait EchoDisplay {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result;
}

impl<T: Display + ?Sized> EchoDisplay for Echo<'_, T> {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result {
        write!(Escaper(&mut out.text), "{}", self.0)
    }
}

/// What a caller's variable is inside a component or an `@each` view: the generated code
/// shadows each with this, so a component can't read one by indexing it, calling it or
/// capturing it in `format!`. It implements nothing, so any use is a compile error.
///
/// Found in the 0.7 review, when each of these printed the caller's value:
///
/// ```compile_fail,E0277
/// // tests/compiled/docs/components/leak-format.blade.rs: <p>{{ format!("{secret:?}") }}</p>
/// let secret = vec!["s"];
/// rustblade::view!(source = "<x-leak-format />", root = "tests/compiled/docs", secret = &secret);
/// ```
///
/// ```compile_fail,E0608
/// // tests/compiled/docs/components/leak-index.blade.rs: <p>{{ secret[0] }}</p>
/// let secret = vec!["s"];
/// rustblade::view!(source = "<x-leak-index />", root = "tests/compiled/docs", secret = &secret);
/// ```
///
/// ```compile_fail,E0618
/// // tests/compiled/docs/components/leak-call.blade.rs: <p>{{ getter() }}</p>
/// let getter = || "s";
/// rustblade::view!(source = "<x-leak-call />", root = "tests/compiled/docs", getter);
/// ```
///
/// ```compile_fail
/// // tests/compiled/docs/components/leak-self.blade.rs: <p>{{ self.secret }}</p>
/// #[derive(rustblade::Template)]
/// #[template(source = "<x-leak-self />", root = "tests/compiled/docs")]
/// struct Page {
///     secret: String,
/// }
/// ```
///
/// ```compile_fail,E0277
/// // tests/compiled/docs/partials/leak-each.blade.rs: <i>{{ item }}:{{ format!("{secret:?}") }}</i>
/// let (secret, items) = (vec!["s"], vec!["a"]);
/// rustblade::view!(source = "@each('partials.leak-each', items, 'item')", root = "tests/compiled/docs", secret = &secret, items);
/// ```
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct HiddenCallerVariable;

/// Never implemented: [`EchoFallback`] requires it, so echoing a value that is neither
/// `Display` nor trusted HTML fails with this message, not "no method named
/// `__rustblade_echo`".
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{{{{ … }}}}` can't print `{Self}`",
    label = "neither `Display` nor `rustblade::Html`",
    note = "an echoed value must implement `std::fmt::Display`, or be trusted HTML (`rustblade::Html`)",
    note = "to print one of its fields, echo the field: `{{{{ value.name }}}}`"
)]
pub trait Printable {}

/// Found last by method resolution, after [`EchoHtml`] and [`EchoDisplay`]: its receiver is
/// `Echo` by value, one dereference further than theirs. Its bound is checked only after it
/// is chosen, so the compiler reports [`Printable`]'s message.
#[doc(hidden)]
pub trait EchoFallback<T: ?Sized> {
    fn __rustblade_echo(self, out: &mut Buffer) -> fmt::Result
    where
        T: Printable;
}

impl<T: ?Sized> EchoFallback<T> for Echo<'_, T> {
    fn __rustblade_echo(self, _out: &mut Buffer) -> fmt::Result
    where
        T: Printable,
    {
        // Unreachable: nothing implements `Printable`.
        Err(fmt::Error)
    }
}

/// `{!! html !!}`.
#[doc(hidden)]
pub fn raw<H: IsHtml + ?Sized>(out: &mut Buffer, html: &H) {
    html.write_html(&mut out.text);
}

/// Text escaped, as `{{ }}` writes it.
#[doc(hidden)]
pub fn escaped(out: &mut Buffer, text: &str) {
    rustblade_core::escape_html_into(&mut out.text, text);
}

// --- Directives ------------------------------------------------------------------------------

/// `@class([("p-4", true), ("active", is_active)])`: the truthy classes, as runtime `@class`.
#[doc(hidden)]
pub fn class_attribute<I, C>(out: &mut Buffer, entries: I)
where
    I: IntoIterator<Item = (C, bool)>,
    C: Display,
{
    css_attribute(out, "class", entries, false);
}

/// `@style([("color: red", has_error)])`: each truthy part ends with `;`, as runtime `@style`.
#[doc(hidden)]
pub fn style_attribute<I, C>(out: &mut Buffer, entries: I)
where
    I: IntoIterator<Item = (C, bool)>,
    C: Display,
{
    css_attribute(out, "style", entries, true);
}

fn css_attribute<I, C>(out: &mut Buffer, name: &str, entries: I, style: bool)
where
    I: IntoIterator<Item = (C, bool)>,
    C: Display,
{
    let parts: Vec<String> = entries
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(part, _)| {
            let part = part.to_string();
            let part = part.trim();
            if style && !part.ends_with(';') {
                format!("{part};")
            } else {
                part.to_owned()
            }
        })
        .filter(|part| !part.is_empty())
        .collect();
    out.push_str(name);
    out.push_str("=\"");
    escaped(out, &parts.join(" "));
    out.push_str("\"");
}

fn value_of<T: Serialize + ?Sized>(value: &T) -> Result<crate::Value, fmt::Error> {
    crate::to_value(value).map_err(|_| fmt::Error)
}

/// `@json(value)`: the same output as runtime `@json`.
///
/// # Errors
///
/// Fails if `value` can't be serialized.
#[doc(hidden)]
pub fn json<T: Serialize + ?Sized>(out: &mut Buffer, value: &T) -> fmt::Result {
    out.push_str(&rustblade_core::json::to_json(&value_of(value)?, true));
    Ok(())
}

/// `@js(value)`: the same output as runtime `@js`.
///
/// # Errors
///
/// Fails if `value` can't be serialized.
#[doc(hidden)]
pub fn js<T: Serialize + ?Sized>(out: &mut Buffer, value: &T) -> fmt::Result {
    out.push_str(&rustblade_core::json::to_js(&value_of(value)?));
    Ok(())
}

// --- Components ------------------------------------------------------------------------------

/// A value in a component's attribute bag.
///
/// ```
/// use rustblade::compiled::AttrValue;
///
/// // `<x-alert class="mb-4" dismissible />` gives these values.
/// let class = AttrValue::Text("mb-4".into());
/// let dismissible = AttrValue::Flag(true);
/// assert_eq!(class.as_str(), Some("mb-4"));
/// assert_eq!(dismissible.as_str(), None);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum AttrValue {
    /// Text, escaped when printed.
    Text(String),
    /// Trusted markup: a literal attribute whose text contains `&`, or `Html`.
    Markup(String),
    /// `true` prints the bare name; `false` leaves the attribute out.
    Flag(bool),
}

impl AttrValue {
    /// The value as text, if it has one.
    ///
    /// ```
    /// use rustblade::compiled::AttrValue;
    ///
    /// assert_eq!(AttrValue::Text("primary".into()).as_str(), Some("primary"));
    /// assert_eq!(AttrValue::Flag(true).as_str(), None);
    /// ```
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) | Self::Markup(text) => Some(text),
            Self::Flag(_) => None,
        }
    }
}

impl Display for AttrValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) | Self::Markup(text) => f.write_str(text),
            // As PHP prints a boolean.
            Self::Flag(flag) => f.write_str(if *flag { "1" } else { "" }),
        }
    }
}

/// What a bound attribute (`:name="value"`) can be in an attribute bag.
///
/// ```
/// use rustblade::compiled::{AttrValue, ToAttrValue};
///
/// /// A width in pixels, for `:width="Pixels(120)"`.
/// struct Pixels(u32);
///
/// impl ToAttrValue for Pixels {
///     fn to_attr_value(&self) -> Option<AttrValue> {
///         Some(AttrValue::Text(format!("{}px", self.0)))
///     }
/// }
///
/// assert_eq!(Pixels(120).to_attr_value(), Some(AttrValue::Text("120px".into())));
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be an HTML attribute value",
    note = "attribute values are strings, numbers, `bool`, `Html` or `Option`s of these; convert others with `.to_string()`"
)]
pub trait ToAttrValue {
    /// The bag value; `None` leaves the attribute out.
    ///
    /// ```
    /// use rustblade::compiled::{AttrValue, ToAttrValue};
    ///
    /// assert_eq!("card".to_attr_value(), Some(AttrValue::Text("card".into())));
    /// assert_eq!(None::<&str>.to_attr_value(), None);
    /// ```
    fn to_attr_value(&self) -> Option<AttrValue>;
}

impl ToAttrValue for str {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Text(self.to_owned()))
    }
}

impl ToAttrValue for String {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Text(self.clone()))
    }
}

impl ToAttrValue for bool {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Flag(*self))
    }
}

impl ToAttrValue for Html {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Markup(self.as_str().to_owned()))
    }
}

impl<T: ToAttrValue> ToAttrValue for Option<T> {
    fn to_attr_value(&self) -> Option<AttrValue> {
        self.as_ref().and_then(ToAttrValue::to_attr_value)
    }
}

impl<T: ToAttrValue + ?Sized> ToAttrValue for &T {
    fn to_attr_value(&self) -> Option<AttrValue> {
        (**self).to_attr_value()
    }
}

macro_rules! numeric_attr_values {
    ($($t:ty),*) => {$(
        impl ToAttrValue for $t {
            fn to_attr_value(&self) -> Option<AttrValue> {
                Some(AttrValue::Text(self.to_string()))
            }
        }
    )*};
}

numeric_attr_values!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, char
);

impl ToAttrValue for f64 {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Text(self.php_text().into_owned()))
    }
}

impl ToAttrValue for f32 {
    fn to_attr_value(&self) -> Option<AttrValue> {
        Some(AttrValue::Text(self.php_text().into_owned()))
    }
}

/// A `merge` default marked by [`Attributes::prepends`], so the caller's value is appended to
/// it (`default given`) instead of replacing it, as Blade's `$attributes->prepends(value)` does.
/// It can't be printed on its own: use it only inside `merge`.
///
/// ```
/// // tests/compiled/docs/components/widget.blade.rs:
/// // <div {{ attributes.merge([("data-controller", attributes.prepends("profile"))]) }}>
/// let html = rustblade::view!(
///     source = r#"<x-widget data-controller="extra" />"#,
///     root = "tests/compiled/docs",
/// );
/// assert_eq!(html, r#"<div data-controller="profile extra"></div>"#);
/// ```
pub struct Prepend(Option<AttrValue>);

/// A value that can be a `merge` default: any [`ToAttrValue`], or a [`Prepend`] from
/// [`Attributes::prepends`]. It is glue between those and [`Attributes::merge`]; you never name
/// it.
#[doc(hidden)]
pub trait MergeDefault {
    /// The value and whether the caller's value is appended to it rather than replacing it.
    fn into_merge_default(self) -> (Option<AttrValue>, bool);
}

impl<T: ToAttrValue> MergeDefault for T {
    fn into_merge_default(self) -> (Option<AttrValue>, bool) {
        (self.to_attr_value(), false)
    }
}

impl MergeDefault for Prepend {
    fn into_merge_default(self) -> (Option<AttrValue>, bool) {
        (self.0, true)
    }
}

/// A component's `attributes`: the attributes that aren't props, with Blade's merge rules and
/// Rust method names (`merge`, `prepends`, `class`, `only`, `except`, `get`, `has`).
///
/// ```
/// // tests/compiled/docs/components/button.blade.rs:
/// // <button {{ attributes.class([("btn", true), ("btn-wide", wide)]).merge([("type", "button")]) }}>{{ slot }}</button>
/// let html = rustblade::view!(
///     source = r#"<x-button class="primary" :wide="true">Save</x-button>"#,
///     root = "tests/compiled/docs",
/// );
/// // `merge`'s defaults come first, as in Blade's `array_merge($defaults, $attributes)`.
/// assert_eq!(html, r#"<button type="button" class="btn btn-wide primary">Save</button>"#);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attributes(Vec<(String, AttrValue)>);

impl Attributes {
    #[doc(hidden)]
    #[must_use]
    pub fn from_entries(entries: Vec<(String, Option<AttrValue>)>) -> Self {
        Self(
            entries
                .into_iter()
                .filter_map(|(name, value)| value.map(|value| (name, value)))
                .collect(),
        )
    }

    /// Adds another bag's attributes (`{{ attributes }}` forwarded inside a tag).
    #[doc(hidden)]
    pub fn forward(&mut self, other: &Attributes) {
        for (name, value) in &other.0 {
            self.set(name.clone(), value.clone());
        }
    }

    fn set(&mut self, name: String, value: AttrValue) {
        match self.0.iter_mut().find(|(n, _)| *n == name) {
            Some((_, existing)) => *existing = value,
            None => self.0.push((name, value)),
        }
    }

    /// The attribute `name`, if present.
    ///
    /// ```
    /// // tests/compiled/docs/components/field.blade.rs:
    /// // <label>{{ attributes.get("label").and_then(|value| value.as_str()).unwrap_or("Field") }}</label>…
    /// let html = rustblade::view!(
    ///     source = r#"<x-field label="Email" name="email" />"#,
    ///     root = "tests/compiled/docs",
    /// );
    /// assert_eq!(html, r#"<label>Email</label><input name="email">"#);
    /// ```
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&AttrValue> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Whether the attribute `name` is present.
    ///
    /// ```
    /// // tests/compiled/docs/components/link.blade.rs:
    /// // <a {{ attributes.only(&["href"]) }}>{{ slot }}</a>@if(attributes.has("target")) (new tab)@endif
    /// let html = rustblade::view!(
    ///     source = r#"<x-link href="/docs" target="_blank">Docs</x-link>"#,
    ///     root = "tests/compiled/docs",
    /// );
    /// assert_eq!(html, r#"<a href="/docs">Docs</a> (new tab)"#);
    /// ```
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Whether the bag is empty.
    ///
    /// ```
    /// // tests/compiled/docs/components/note.blade.rs:
    /// // @if(attributes.is_empty())<p>{{ slot }}</p>@else<p {{ attributes }}>{{ slot }}</p>@endif
    /// let plain = rustblade::view!(source = "<x-note>Hi</x-note>", root = "tests/compiled/docs");
    /// let styled = rustblade::view!(source = r#"<x-note class="tip">Hi</x-note>"#, root = "tests/compiled/docs");
    /// assert_eq!(plain, "<p>Hi</p>");
    /// assert_eq!(styled, r#"<p class="tip">Hi</p>"#);
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Only the named attributes.
    ///
    /// ```
    /// // tests/compiled/docs/components/link.blade.rs: <a {{ attributes.only(&["href"]) }}>…
    /// let html = rustblade::view!(
    ///     source = r#"<x-link href="/" class="nav" id="home">Home</x-link>"#,
    ///     root = "tests/compiled/docs",
    /// );
    /// assert_eq!(html, r#"<a href="/">Home</a>"#);
    /// ```
    #[must_use]
    pub fn only(&self, names: &[&str]) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(n, _)| names.contains(&n.as_str()))
                .cloned()
                .collect(),
        )
    }

    /// All but the named attributes.
    ///
    /// ```
    /// // tests/compiled/docs/components/field.blade.rs: …<input {{ attributes.except(&["label"]) }}>
    /// let html = rustblade::view!(
    ///     source = r#"<x-field label="Name" name="name" required />"#,
    ///     root = "tests/compiled/docs",
    /// );
    /// assert_eq!(html, r#"<label>Name</label><input name="name" required="required">"#);
    /// ```
    #[must_use]
    pub fn except(&self, names: &[&str]) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(n, _)| !names.contains(&n.as_str()))
                .cloned()
                .collect(),
        )
    }

    /// Blade's `merge`: `class` and `style` are appended to their defaults (defaults first,
    /// duplicates dropped, styles ending with `;`); a default from [`prepends`](Self::prepends)
    /// is appended the same way; every other attribute replaces its default. The defaults come
    /// first, in their order, then the remaining attributes.
    ///
    /// ```
    /// // tests/compiled/docs/components/button.blade.rs: ….merge([("type", "button")])
    /// let submit = rustblade::view!(
    ///     source = r#"<x-button type="submit">Send</x-button>"#,
    ///     root = "tests/compiled/docs",
    /// );
    /// // The caller's `type` replaces the default, which keeps its place.
    /// assert_eq!(submit, r#"<button type="submit" class="btn">Send</button>"#);
    /// ```
    #[must_use]
    pub fn merge<I, V>(&self, defaults: I) -> Self
    where
        I: IntoIterator<Item = (&'static str, V)>,
        V: MergeDefault,
    {
        let mut merged: Vec<(String, AttrValue)> = Vec::new();
        let mut prepended: Vec<&'static str> = Vec::new();
        for (name, value) in defaults {
            let (value, prepend) = value.into_merge_default();
            if prepend {
                prepended.push(name);
            }
            if let Some(value) = value {
                merged.push((name.to_owned(), value));
            }
        }
        let mut rest = Vec::new();
        for (name, given) in &self.0 {
            let prepend = prepended.contains(&name.as_str());
            match merged.iter_mut().find(|(n, _)| n == name) {
                Some((_, default)) if prepend => *default = join_prepend(Some(default), given),
                Some((_, default)) if name == "class" || name == "style" => {
                    *default = join_css(default, given, name == "style");
                }
                Some((_, default)) => *default = given.clone(),
                None if prepend => rest.push((name.clone(), join_prepend(None, given))),
                None => rest.push((name.clone(), given.clone())),
            }
        }
        merged.extend(rest);
        Self(merged)
    }

    /// Marks a `merge` default as Blade's `$attributes->prepends(value)`: the caller's value for
    /// that attribute is appended to this one (`value given`, a repeated value kept once, empty
    /// and `"0"` dropped) instead of replacing it, as `class` does.
    ///
    /// ```
    /// // tests/compiled/docs/components/widget.blade.rs:
    /// // <div {{ attributes.merge([("data-controller", attributes.prepends("profile"))]) }}>
    /// let html = rustblade::view!(
    ///     source = r#"<x-widget data-controller="extra" />"#,
    ///     root = "tests/compiled/docs",
    /// );
    /// assert_eq!(html, r#"<div data-controller="profile extra"></div>"#);
    /// ```
    #[must_use]
    pub fn prepends<V: ToAttrValue>(&self, value: V) -> Prepend {
        Prepend(value.to_attr_value())
    }

    /// Blade's `class([...])`: merges the truthy classes as `class` defaults.
    ///
    /// ```
    /// // tests/compiled/docs/components/button.blade.rs:
    /// // <button {{ attributes.class([("btn", true), ("btn-wide", wide)])… }}>
    /// let html = rustblade::view!(source = "<x-button>OK</x-button>", root = "tests/compiled/docs");
    /// assert_eq!(html, r#"<button type="button" class="btn">OK</button>"#);
    /// ```
    #[must_use]
    pub fn class<I, C>(&self, entries: I) -> Self
    where
        I: IntoIterator<Item = (C, bool)>,
        C: Display,
    {
        let classes: Vec<String> = entries
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(class, _)| class.to_string())
            .collect();
        self.merge([("class", classes.join(" "))])
    }
}

/// Blade's prepend merge for a non-class attribute: `implode(' ', array_unique(array_filter([
/// e($default), $given])))`. A value from a quoted attribute is already escaped (`Markup`); a
/// plain one is escaped here. The result is escaped text, printed as is.
fn join_prepend(default: Option<&AttrValue>, given: &AttrValue) -> AttrValue {
    let escaped = |value: &AttrValue| match value {
        AttrValue::Markup(markup) => markup.clone(),
        AttrValue::Text(text) => rustblade_core::escape_html(text),
        AttrValue::Flag(flag) => {
            if *flag {
                "1".to_owned()
            } else {
                String::new()
            }
        }
    };
    let mut parts: Vec<String> = Vec::new();
    for part in [default.map(escaped).unwrap_or_default(), escaped(given)] {
        if !part.is_empty() && part != "0" && !parts.contains(&part) {
            parts.push(part);
        }
    }
    AttrValue::Markup(parts.join(" "))
}

fn join_css(default: &AttrValue, given: &AttrValue, style: bool) -> AttrValue {
    // A result with a markup side is markup, printed with only `"` escaped, so a text side is
    // escaped here; otherwise untrusted text would lose its escaping by being joined.
    let markup = matches!(default, AttrValue::Markup(_)) || matches!(given, AttrValue::Markup(_));
    let text = |v: &AttrValue| {
        let text = v.as_str().unwrap_or("").trim();
        if markup && matches!(v, AttrValue::Text(_)) {
            rustblade_core::escape_html(text)
        } else {
            text.to_owned()
        }
    };
    let (a, b) = (text(default), text(given));
    let joined = if style {
        let end = |s: &str| {
            if s.is_empty() || s.ends_with(';') {
                s.to_owned()
            } else {
                format!("{s};")
            }
        };
        [end(&a), end(&b)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        let mut seen = Vec::new();
        for part in [a, b] {
            if !part.is_empty() && !seen.contains(&part) {
                seen.push(part);
            }
        }
        seen.join(" ")
    };
    if markup {
        AttrValue::Markup(joined)
    } else {
        AttrValue::Text(joined)
    }
}

/// `{{ attributes }}`: `name="value"`, each value escaped (markup has only `"` escaped) and
/// trimmed; `true` prints `name="name"` (`name=""` for `x-data` and `wire:`); `false` is left
/// out. The same rules as runtime attribute bags.
impl IsHtml for Attributes {
    fn write_html(&self, out: &mut String) {
        let mut first = true;
        for (name, value) in &self.0 {
            let rendered = match value {
                AttrValue::Flag(false) => continue,
                AttrValue::Flag(true) if name == "x-data" || name.starts_with("wire:") => {
                    String::new()
                }
                AttrValue::Flag(true) => name.clone(),
                AttrValue::Markup(markup) => markup.replace('"', "&quot;"),
                AttrValue::Text(text) => rustblade_core::escape_html(text),
            };
            if !first {
                out.push(' ');
            }
            first = false;
            out.push_str(name);
            out.push_str("=\"");
            out.push_str(rendered.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']));
            out.push('"');
        }
    }
}

/// A slot's content, trimmed as in Blade.
#[doc(hidden)]
#[must_use]
pub fn slot(content: &Buffer) -> Html {
    Html::trusted(content.text().trim())
}

/// A component's slot: its content as trusted HTML (`{{ slot }}` prints it as is), and the
/// attributes written on its `<x-slot>` tag, as Blade's `$slot->attributes`. It dereferences to
/// [`Html`], so `slot.is_empty()` and `slot.as_str()` work as before.
///
/// ```
/// // tests/compiled/docs/components/panel.blade.rs:
/// // <section><h2 {{ title.attributes }}>{{ title.html() }}</h2>{{ slot }}</section>
/// let html = rustblade::view!(
///     source = r#"<x-panel><x-slot:title class="big">Settings</x-slot>Body</x-panel>"#,
///     root = "tests/compiled/docs",
/// );
/// assert_eq!(html, r#"<section><h2 class="big">Settings</h2>Body</section>"#);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    html: Html,
    /// The `<x-slot>` tag's attributes other than its name, such as `class`.
    pub attributes: Attributes,
}

impl Slot {
    #[doc(hidden)]
    #[must_use]
    pub fn new(content: &Buffer, attributes: Attributes) -> Self {
        Self {
            html: slot(content),
            attributes,
        }
    }

    /// The content.
    ///
    /// ```
    /// // tests/compiled/docs/components/panel.blade.rs: …<h2 {{ title.attributes }}>{{ title.html() }}</h2>…
    /// let html = rustblade::view!(
    ///     source = "<x-panel><x-slot:title><em>New</em></x-slot></x-panel>",
    ///     root = "tests/compiled/docs",
    /// );
    /// assert_eq!(html, "<section><h2 ><em>New</em></h2></section>");
    /// ```
    #[must_use]
    pub const fn html(&self) -> &Html {
        &self.html
    }
}

impl std::ops::Deref for Slot {
    type Target = Html;
    fn deref(&self) -> &Html {
        &self.html
    }
}

impl IsHtml for Slot {
    fn write_html(&self, out: &mut String) {
        out.push_str(self.html.as_str());
    }
}

impl Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.html.as_str())
    }
}

// --- `route()` ----------------------------------------------------------------------------------

type RouteResolver = dyn Fn(&str, &crate::Value, bool) -> Result<String, String> + Send + Sync;

static ROUTES: std::sync::RwLock<Option<std::sync::Arc<RouteResolver>>> =
    std::sync::RwLock::new(None);

thread_local! {
    static LAST_ERROR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Makes `route()` in compiled templates use these named routes (decision R-7). Compiled
/// templates have no engine to register them with, so this is process-wide; call it once at
/// startup. The Laravel Rust adapter's `RouteHandlers::use_in_compiled_templates` uses
/// Laravel Rust's handlers instead.
///
/// ```
/// use rustblade::{Routes, compiled::set_routes};
///
/// set_routes(Routes::new().root("https://example.com").add("users.show", "/users/{user}"));
/// let id = 5;
/// let html = rustblade::view!(source = r#"<a href="{{ route("users.show", id) }}">Profile</a>"#, id);
/// assert_eq!(html, r#"<a href="https://example.com/users/5">Profile</a>"#);
/// ```
pub fn set_routes(routes: crate::Routes) {
    set_route_resolver(move |name, parameters, absolute| routes.url(name, parameters, absolute));
}

/// Makes `route(name, parameters, absolute)` in compiled templates call `resolver`, which
/// returns the URL or Laravel's error message.
///
/// ```
/// use rustblade::compiled::set_route_resolver;
///
/// set_route_resolver(|name, _parameters, _absolute| match name {
///     "home" => Ok("/".to_owned()),
///     _ => Err(format!("Route [{name}] not defined.")),
/// });
/// let html = rustblade::view!(source = r#"<a href="{{ route("home") }}">Home</a>"#);
/// assert_eq!(html, r#"<a href="/">Home</a>"#);
/// ```
pub fn set_route_resolver(
    resolver: impl Fn(&str, &crate::Value, bool) -> Result<String, String> + Send + Sync + 'static,
) {
    *ROUTES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::sync::Arc::new(resolver));
}

/// The message of the last `route()` that failed on this thread: a failed `route()` makes the
/// render fail with `fmt::Error`, as compiled templates' other render errors do.
///
/// ```
/// use rustblade::{Routes, Template, compiled::{last_error, set_routes}};
///
/// #[derive(Template)]
/// #[template(source = r#"<a href="{{ route("missing") }}">?</a>"#)]
/// struct Link;
///
/// set_routes(Routes::new());
/// assert!(Link.render().is_err());
/// assert_eq!(last_error().as_deref(), Some("Route [missing] not defined."));
/// ```
#[must_use]
pub fn last_error() -> Option<String> {
    LAST_ERROR.with(|error| error.borrow().clone())
}

/// A URL from `route()`: prints the URL, or fails the render with Laravel's message (see
/// [`last_error`]).
///
/// ```
/// use rustblade::{Routes, compiled::set_routes};
///
/// set_routes(Routes::new().add("home", "/"));
/// // A link only when the route exists, instead of failing the render.
/// let html = rustblade::view!(
///     source = r#"@if(let Ok(url) = route("admin", (), false).into_result())<a href="{{ url }}">Admin</a>@endif"#,
/// );
/// assert_eq!(html, "");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteUrl(Result<String, String>);

impl RouteUrl {
    /// The URL, or the error message.
    ///
    /// # Errors
    ///
    /// Laravel's message, such as `Route [x] not defined.`.
    ///
    /// ```
    /// use rustblade::{Routes, compiled::set_routes};
    ///
    /// set_routes(Routes::new().add("home", "/"));
    /// let html = rustblade::view!(
    ///     source = r#"@if(let Err(message) = route("missing").into_result())<!-- {{ message }} -->@endif"#,
    /// );
    /// assert_eq!(html, "<!-- Route [missing] not defined. -->");
    /// ```
    pub fn into_result(self) -> Result<String, String> {
        self.0
    }
}

impl Display for RouteUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Ok(url) => f.write_str(url),
            Err(message) => {
                LAST_ERROR.with(|error| *error.borrow_mut() = Some(message.clone()));
                Err(fmt::Error)
            }
        }
    }
}

/// `route(name, parameters, absolute)` in a compiled template. The template writes `route(…)`
/// with one to three arguments, as in Blade.
#[doc(hidden)]
#[must_use]
pub fn route(name: &str, parameters: crate::Value, absolute: bool) -> RouteUrl {
    let resolver = ROUTES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    RouteUrl(match resolver {
        Some(resolver) => resolver(name, &parameters, absolute),
        None => Err(format!(
            "Route [{name}] not defined: compiled templates' routes are registered with `rustblade::compiled::set_routes`"
        )),
    })
}

/// One route parameter in a compiled template: a string, a number, an `Option` (`None` leaves
/// an optional parameter out), or a model through [`model`].
///
/// ```
/// use rustblade::{Routes, Value, compiled::{RouteArg, set_routes}};
///
/// /// A slug, as a route parameter.
/// struct Slug(String);
///
/// impl RouteArg for Slug {
///     fn to_route_value(&self) -> Value {
///         Value::from(self.0.as_str())
///     }
/// }
///
/// set_routes(Routes::new().add("tags.show", "/tags/{tag}"));
/// let tag = Slug("rust".into());
/// let html = rustblade::view!(source = r#"{{ route("tags.show", &tag, false) }}"#, tag);
/// assert_eq!(html, "/tags/rust");
/// ```
pub trait RouteArg {
    /// The value, as runtime templates see it.
    ///
    /// ```
    /// use rustblade::{Value, compiled::RouteArg};
    ///
    /// assert_eq!(7.to_route_value(), Value::Int(7));
    /// assert_eq!(None::<i64>.to_route_value(), Value::Null);
    /// ```
    fn to_route_value(&self) -> crate::Value;
}

macro_rules! route_arg {
    ($($type:ty),*) => {
        $(impl RouteArg for $type {
            fn to_route_value(&self) -> crate::Value {
                crate::Value::from(self.clone())
            }
        })*
    };
}

route_arg!(String, bool, f64);

impl RouteArg for str {
    fn to_route_value(&self) -> crate::Value {
        crate::Value::from(self)
    }
}

macro_rules! route_arg_int {
    ($($type:ty),*) => {
        $(impl RouteArg for $type {
            fn to_route_value(&self) -> crate::Value {
                i64::try_from(*self).map_or_else(|_| crate::Value::from(self.to_string()), crate::Value::Int)
            }
        })*
    };
}

route_arg_int!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl<T: RouteArg + ?Sized> RouteArg for &T {
    fn to_route_value(&self) -> crate::Value {
        (**self).to_route_value()
    }
}

impl<T: RouteArg> RouteArg for Option<T> {
    fn to_route_value(&self) -> crate::Value {
        self.as_ref()
            .map_or(crate::Value::Null, RouteArg::to_route_value)
    }
}

impl RouteArg for crate::Value {
    fn to_route_value(&self) -> crate::Value {
        self.clone()
    }
}

/// A model as a route parameter: its `id`, or the field the placeholder names (`{post:slug}`).
///
/// ```
/// use rustblade::{Routes, compiled::set_routes};
///
/// #[derive(serde::Serialize)]
/// struct Post {
///     id: i64,
///     slug: String,
/// }
///
/// set_routes(Routes::new().add("posts.show", "/posts/{post:slug}").add("posts.edit", "/posts/{post}/edit"));
/// let post = Post { id: 3, slug: "hello".into() };
/// let html = rustblade::view!(
///     source = r#"{{ route("posts.show", rustblade::compiled::model(&post), false) }} {{ route("posts.edit", rustblade::compiled::model(&post), false) }}"#,
///     post,
/// );
/// assert_eq!(html, "/posts/hello /posts/3/edit");
/// ```
#[derive(Clone, Debug)]
pub struct Model(crate::Value);

/// `route("posts.show", model(&post))`: `post`, serialized, as a model.
///
/// ```
/// use rustblade::compiled::{RouteArg, model};
///
/// #[derive(serde::Serialize)]
/// struct Post {
///     id: i64,
/// }
///
/// let value = model(&Post { id: 3 }).to_route_value();
/// assert!(matches!(value, rustblade::Value::Map(_)));
/// ```
///
/// # Panics
///
/// Panics if `value` can't be serialized.
#[must_use]
pub fn model<T: Serialize + ?Sized>(value: &T) -> Model {
    Model(crate::to_value(value).expect("a model must serialize"))
}

impl RouteArg for Model {
    fn to_route_value(&self) -> crate::Value {
        self.0.clone()
    }
}

/// `route()`'s parameters in a compiled template, as Laravel Rust's `url::route` takes them:
/// `()`, one [`RouteArg`], a tuple of two to four in order, or `[("name", value)]` pairs.
///
/// ```
/// use rustblade::{Routes, compiled::set_routes};
///
/// set_routes(Routes::new().add("comments.show", "/posts/{post}/comments/{comment}"));
/// let html = rustblade::view!(source = r#"{{ route("comments.show", (3, 9), false) }} {{ route("comments.show", [("post", 3), ("comment", 9), ("page", 2)], false) }}"#);
/// assert_eq!(html, "/posts/3/comments/9 /posts/3/comments/9?page=2");
/// ```
pub trait RouteArgs {
    /// The parameters, as runtime templates pass them.
    ///
    /// ```
    /// use rustblade::{Value, compiled::RouteArgs};
    ///
    /// assert_eq!(().to_route_value(), Value::Null);
    /// // One parameter is a list of one, as Laravel's `[$id]`.
    /// assert!(matches!(5.to_route_value(), Value::List(_)));
    /// ```
    fn to_route_value(self) -> crate::Value;
}

impl RouteArgs for () {
    fn to_route_value(self) -> crate::Value {
        crate::Value::Null
    }
}

impl<T: RouteArg> RouteArgs for T {
    fn to_route_value(self) -> crate::Value {
        crate::Value::from(vec![RouteArg::to_route_value(&self)])
    }
}

macro_rules! route_args_tuple {
    ($($name:ident),+) => {
        impl<$($name: RouteArg),+> RouteArgs for ($($name,)+) {
            #[allow(non_snake_case)]
            fn to_route_value(self) -> crate::Value {
                let ($($name,)+) = self;
                crate::Value::from(vec![$(RouteArg::to_route_value(&$name)),+])
            }
        }
    };
}

route_args_tuple!(A, B);
route_args_tuple!(A, B, C);
route_args_tuple!(A, B, C, D);

impl<K: AsRef<str>, V: RouteArg, const N: usize> RouteArgs for [(K, V); N] {
    fn to_route_value(self) -> crate::Value {
        crate::Value::from(
            self.iter()
                .map(|(key, value)| (key.as_ref(), value.to_route_value()))
                .collect::<crate::Map>(),
        )
    }
}

impl<K: AsRef<str>, V: RouteArg> RouteArgs for Vec<(K, V)> {
    fn to_route_value(self) -> crate::Value {
        crate::Value::from(
            self.iter()
                .map(|(key, value)| (key.as_ref(), value.to_route_value()))
                .collect::<crate::Map>(),
        )
    }
}

// --- `@can` and `@auth` --------------------------------------------------------------------------

/// A value for `@can`'s arguments, as runtime templates see it.
///
/// # Errors
///
/// Fails if `value` can't be serialized.
#[doc(hidden)]
pub fn gate_value<T: Serialize + ?Sized>(value: &T) -> Result<crate::Value, fmt::Error> {
    value_of(value)
}

/// `@can`, `@cannot`, `@canany`, `@auth` and `@guest` in a compiled template: the same test as
/// at runtime, on the `__gate` passed to `view!`.
///
/// # Errors
///
/// Fails, with the message in [`last_error`], when the gate wasn't told the answer.
#[doc(hidden)]
pub fn gate_test(
    gate: &crate::Gate,
    kind: &str,
    args: &[crate::Value],
) -> Result<bool, fmt::Error> {
    let mut all = vec![crate::Value::from(kind), value_of(gate)?];
    all.extend_from_slice(args);
    match crate::gate::test(&all) {
        Ok(crate::Value::Bool(allowed)) => Ok(allowed),
        Ok(_) => Err(fmt::Error),
        Err(message) => {
            LAST_ERROR.with(|error| *error.borrow_mut() = Some(message));
            Err(fmt::Error)
        }
    }
}

// --- `@env` and `@each` ------------------------------------------------------------------------

static ENVIRONMENT: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Sets the environment that compiled templates' `@env` and `@production` test, as Laravel's
/// `app()->environment()`. Without it, it's the `APP_ENV` environment variable, or
/// `production` when that isn't set, as in Laravel's `config/app.php`. Runtime templates take
/// theirs from `Builder::environment`.
///
/// ```
/// use rustblade::compiled::set_environment;
///
/// set_environment("staging");
/// // Compiled templates' arguments are Rust, so the name is a `"string"`.
/// let html = rustblade::view!(source = r#"@env("stag*") staging @endenv @production live @endproduction"#);
/// assert_eq!(html, "staging  "); // and the space between the blocks
/// ```
pub fn set_environment(environment: impl Into<String>) {
    *ENVIRONMENT
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(environment.into());
}

/// The environment `@env` tests: see [`set_environment`].
///
/// ```
/// use rustblade::compiled::{environment, set_environment};
///
/// set_environment("local");
/// assert_eq!(environment(), "local");
/// ```
#[must_use]
pub fn environment() -> String {
    ENVIRONMENT
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_else(|| std::env::var("APP_ENV").unwrap_or_else(|_| "production".to_owned()))
}

/// `@env`'s arguments: an environment name (with Laravel's `*` wildcard), or a list of them.
///
/// ```
/// use rustblade::compiled::Environments;
///
/// assert!(Environments::matches("stag*", "staging"));
/// assert!(Environments::matches(&["local", "testing"], "testing"));
/// assert!(!Environments::matches(&vec!["production"], "local"));
/// ```
pub trait Environments {
    /// Whether `environment` matches.
    ///
    /// ```
    /// use rustblade::compiled::Environments;
    ///
    /// assert!(Environments::matches("local", "local"));
    /// assert!(!Environments::matches("local", "localhost"));
    /// ```
    fn matches(&self, environment: &str) -> bool;
}

impl Environments for str {
    fn matches(&self, environment: &str) -> bool {
        crate::helpers::str_is(self, environment)
    }
}

impl Environments for String {
    fn matches(&self, environment: &str) -> bool {
        crate::helpers::str_is(self, environment)
    }
}

impl<T: Environments + ?Sized> Environments for &T {
    fn matches(&self, environment: &str) -> bool {
        (**self).matches(environment)
    }
}

impl<T: AsRef<str>> Environments for [T] {
    fn matches(&self, environment: &str) -> bool {
        self.iter()
            .any(|pattern| crate::helpers::str_is(pattern.as_ref(), environment))
    }
}

impl<T: AsRef<str>, const N: usize> Environments for [T; N] {
    fn matches(&self, environment: &str) -> bool {
        self.as_slice().matches(environment)
    }
}

impl<T: AsRef<str>> Environments for Vec<T> {
    fn matches(&self, environment: &str) -> bool {
        self.as_slice().matches(environment)
    }
}

/// What `@each` loops over: `key` is a list's index or a map's key, as in Blade.
///
/// ```
/// use rustblade::compiled::EachItems;
///
/// let users = vec!["Ada", "Bob"];
/// assert_eq!(users.each_items(), vec![(0, &"Ada"), (1, &"Bob")]);
/// ```
pub trait EachItems {
    /// The `key` variable's type.
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use rustblade::compiled::EachItems;
    ///
    /// // A list's key is its index; a map's is its key.
    /// let list: <Vec<i32> as EachItems>::Key<'_> = 0_usize;
    /// let scores = BTreeMap::from([("ada".to_owned(), 3)]);
    /// let pairs = scores.each_items();
    /// let (key, _): &(<BTreeMap<String, i32> as EachItems>::Key<'_>, _) = &pairs[0];
    /// assert_eq!(*key, "ada");
    /// ```
    type Key<'a>
    where
        Self: 'a;
    /// The item's type.
    ///
    /// ```
    /// use rustblade::compiled::EachItems;
    ///
    /// let items = [10, 20];
    /// let pairs = items.each_items();
    /// let (_, item): &(_, <[i32; 2] as EachItems>::Item<'_>) = &pairs[1];
    /// assert_eq!(**item, 20);
    /// ```
    type Item<'a>
    where
        Self: 'a;
    /// The keys and items, in order.
    ///
    /// ```
    /// use rustblade::compiled::EachItems;
    ///
    /// let pairs = ["a", "b"].each_items();
    /// assert_eq!(pairs, vec![(0, &"a"), (1, &"b")]);
    /// ```
    fn each_items(&self) -> Vec<(Self::Key<'_>, Self::Item<'_>)>;
}

impl<T> EachItems for [T] {
    type Key<'a>
        = usize
    where
        Self: 'a;
    type Item<'a>
        = &'a T
    where
        Self: 'a;
    fn each_items(&self) -> Vec<(usize, &T)> {
        self.iter().enumerate().collect()
    }
}

impl<T> EachItems for Vec<T> {
    type Key<'a>
        = usize
    where
        Self: 'a;
    type Item<'a>
        = &'a T
    where
        Self: 'a;
    fn each_items(&self) -> Vec<(usize, &T)> {
        self.iter().enumerate().collect()
    }
}

impl<T, const N: usize> EachItems for [T; N] {
    type Key<'a>
        = usize
    where
        Self: 'a;
    type Item<'a>
        = &'a T
    where
        Self: 'a;
    fn each_items(&self) -> Vec<(usize, &T)> {
        self.iter().enumerate().collect()
    }
}

impl<K, V> EachItems for std::collections::BTreeMap<K, V> {
    type Key<'a>
        = &'a K
    where
        Self: 'a;
    type Item<'a>
        = &'a V
    where
        Self: 'a;
    fn each_items(&self) -> Vec<(&K, &V)> {
        self.iter().collect()
    }
}

impl<K, V, S> EachItems for HashMap<K, V, S> {
    type Key<'a>
        = &'a K
    where
        Self: 'a;
    type Item<'a>
        = &'a V
    where
        Self: 'a;
    fn each_items(&self) -> Vec<(&K, &V)> {
        self.iter().collect()
    }
}

impl<U: EachItems + ?Sized> EachItems for &U {
    type Key<'a>
        = U::Key<'a>
    where
        Self: 'a;
    type Item<'a>
        = U::Item<'a>
    where
        Self: 'a;
    fn each_items(&self) -> Vec<(U::Key<'_>, U::Item<'_>)> {
        (**self).each_items()
    }
}
