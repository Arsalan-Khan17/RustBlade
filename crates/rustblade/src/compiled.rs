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
//! Compiled templates are opt-in: the runtime engine ([`RustBlade`](crate::RustBlade)) stays the
//! default, with hot reload and framework view loading. See `docs/COMPILED.md`.
//!
//! Items marked hidden are used by generated code and may change in any release.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display, Write as _};

use serde::Serialize;

use crate::Html;

/// A template compiled into Rust by `#[derive(Template)]`.
pub trait Template {
    #[doc(hidden)]
    fn __rustblade_render(&self, out: &mut Buffer, render: &mut Render) -> fmt::Result;

    /// Renders into `out`.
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
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't trusted HTML",
    label = "`{{!! … !!}}` prints only `rustblade::Html`",
    note = "mark markup as trusted in Rust with `rustblade::Html::trusted(..)`, or print it escaped with `{{{{ … }}}}`"
)]
pub trait IsHtml {
    /// Writes the markup.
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

/// Wraps an echoed value. Generated code calls `(&&Echo(&value)).__rustblade_echo(out)`, so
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

#[doc(hidden)]
pub trait EchoDisplay {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result;
}

impl<T: Display + ?Sized> EchoDisplay for Echo<'_, T> {
    fn __rustblade_echo(&self, out: &mut Buffer) -> fmt::Result {
        write!(Escaper(&mut out.text), "{}", self.0)
    }
}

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
            Self::Flag(flag) => write!(f, "{flag}"),
        }
    }
}

/// What a bound attribute (`:name="value"`) can be in an attribute bag.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be an HTML attribute value",
    note = "attribute values are strings, numbers, `bool`, `Html` or `Option`s of these; convert others with `.to_string()`"
)]
pub trait ToAttrValue {
    /// The bag value; `None` leaves the attribute out.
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
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64, char
);

/// A component's `attributes`: the attributes that aren't props, with Blade's merge rules and
/// Rust method names (`merge`, `class`, `only`, `except`, `get`, `has`).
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
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&AttrValue> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Whether the attribute `name` is present.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Whether the bag is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Only the named attributes.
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
    /// duplicates dropped, styles ending with `;`); other attributes replace their defaults. The
    /// defaults come first, in their order, then the remaining attributes.
    #[must_use]
    pub fn merge<I, V>(&self, defaults: I) -> Self
    where
        I: IntoIterator<Item = (&'static str, V)>,
        V: ToAttrValue,
    {
        let mut merged: Vec<(String, AttrValue)> = Vec::new();
        for (name, value) in defaults {
            if let Some(value) = value.to_attr_value() {
                merged.push((name.to_owned(), value));
            }
        }
        let mut rest = Vec::new();
        for (name, given) in &self.0 {
            match merged.iter_mut().find(|(n, _)| n == name) {
                Some((_, default)) if name == "class" || name == "style" => {
                    *default = join_css(default, given, name == "style");
                }
                Some((_, default)) => *default = given.clone(),
                None => rest.push((name.clone(), given.clone())),
            }
        }
        merged.extend(rest);
        Self(merged)
    }

    /// Blade's `class([...])`: merges the truthy classes as `class` defaults.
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

fn join_css(default: &AttrValue, given: &AttrValue, style: bool) -> AttrValue {
    let text = |v: &AttrValue| v.as_str().unwrap_or("").trim().to_owned();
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
    match (default, given) {
        (AttrValue::Markup(_), _) | (_, AttrValue::Markup(_)) => AttrValue::Markup(joined),
        _ => AttrValue::Text(joined),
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
pub fn set_routes(routes: crate::Routes) {
    set_route_resolver(move |name, parameters, absolute| routes.url(name, parameters, absolute));
}

/// Makes `route(name, parameters, absolute)` in compiled templates call `resolver`, which
/// returns the URL or Laravel's error message.
pub fn set_route_resolver(
    resolver: impl Fn(&str, &crate::Value, bool) -> Result<String, String> + Send + Sync + 'static,
) {
    *ROUTES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::sync::Arc::new(resolver));
}

/// The message of the last `route()` that failed on this thread: a failed `route()` makes the
/// render fail with `fmt::Error`, as compiled templates' other render errors do.
#[must_use]
pub fn last_error() -> Option<String> {
    LAST_ERROR.with(|error| error.borrow().clone())
}

/// A URL from `route()`: prints the URL, or fails the render with Laravel's message (see
/// [`last_error`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteUrl(Result<String, String>);

impl RouteUrl {
    /// The URL, or the error message.
    ///
    /// # Errors
    ///
    /// Laravel's message, such as `Route [x] not defined.`.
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
pub trait RouteArg {
    /// The value, as runtime templates see it.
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
#[derive(Clone, Debug)]
pub struct Model(crate::Value);

/// `route("posts.show", model(&post))`: `post`, serialized, as a model.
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
pub trait RouteArgs {
    /// The parameters, as runtime templates pass them.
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
pub fn set_environment(environment: impl Into<String>) {
    *ENVIRONMENT
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(environment.into());
}

/// The environment `@env` tests: see [`set_environment`].
#[must_use]
pub fn environment() -> String {
    ENVIRONMENT
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_else(|| std::env::var("APP_ENV").unwrap_or_else(|_| "production".to_owned()))
}

/// `@env`'s arguments: an environment name (with Laravel's `*` wildcard), or a list of them.
pub trait Environments {
    /// Whether `environment` matches.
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
pub trait EachItems {
    /// The `key` variable's type.
    type Key<'a>
    where
        Self: 'a;
    /// The item's type.
    type Item<'a>
    where
        Self: 'a;
    /// The keys and items, in order.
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
