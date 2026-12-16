//! Component values: the attribute bag and slots, with Blade's methods (decision D-6), and
//! Blade's camelCase rule for prop names (decision D-9).

use std::sync::Arc;

use crate::{Html, Map, Value, escape_html, escape_html_into};

/// Converts an attribute name to a prop name the way Blade's `Str::camel` does: words separated
/// by `-`, `_` or spaces are joined, each after the first capitalised, and the first letter is
/// lower-cased. `user-id` becomes `userId`.
#[must_use]
pub fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper_next = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | ' ') {
            upper_next = !out.is_empty();
            continue;
        }
        if upper_next {
            out.extend(c.to_uppercase());
            upper_next = false;
        } else if out.is_empty() {
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A component's attributes: names and values, in order.
///
/// ```
/// use rustblade_core::{Value, component::AttributeBag};
///
/// let mut bag = AttributeBag::new();
/// bag.insert("class", Value::from("card"));
/// bag.insert("hidden", Value::Bool(true));
/// bag.insert("title", Value::Null);
/// assert_eq!(bag.to_html()?.as_str(), "class=\"card\" hidden=\"hidden\"");
/// # Ok::<(), String>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributeBag(Vec<(String, Value)>);

/// Whether `name` is a valid HTML attribute name: not empty, and without whitespace, quotes,
/// `<`, `>`, `/`, `=` or control characters (the HTML standard's rule, which also excludes
/// noncharacters; those are allowed here because they can't end a tag).
fn is_attribute_name(name: &str) -> bool {
    !name.is_empty()
        && !name.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '/' | '=')
        })
}

/// A value's text for an attribute's class or style list.
fn text(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Str(text) => text.to_string(),
        Value::Html(html) => html.as_str().to_owned(),
        Value::Slot(slot) => slot.html().as_str().to_owned(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) => crate::number::php_echo(*value),
        Value::Bool(true) => "1".to_owned(),
        Value::List(_) | Value::Map(_) | Value::Attributes(_) => String::new(),
    }
}

fn finish(text: &str, suffix: char) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.ends_with(suffix) {
        trimmed.to_owned()
    } else {
        format!("{trimmed}{suffix}")
    }
}

/// The names in an argument that is a name or a list of names.
fn names(method: &str, value: &Value) -> Result<Vec<String>, String> {
    match value {
        Value::Str(name) => Ok(vec![name.to_string()]),
        Value::List(items) => items
            .iter()
            .map(|item| match item {
                Value::Str(name) => Ok(name.to_string()),
                other => Err(format!(
                    "`{method}` expects attribute names, not {}",
                    other.type_name()
                )),
            })
            .collect(),
        other => Err(format!(
            "`{method}` expects a name or a list of names, not {}",
            other.type_name()
        )),
    }
}

/// Blade's `Arr::toCssClasses` (`class`) and `Arr::toCssStyles` (`style`): a string, a list
/// of entries that are always on, or a map of entries to conditions.
fn css_list(method: &str, value: &Value, style: bool) -> Result<String, String> {
    let entries: Vec<String> = match value {
        Value::Str(text) => vec![text.to_string()],
        Value::List(items) => items.iter().map(text).collect(),
        Value::Map(map) => map
            .iter()
            .filter(|(_, enabled)| enabled.is_truthy())
            .map(|(name, _)| name.to_string())
            .collect(),
        other => {
            return Err(format!(
                "`{method}` expects a string, a list or a map like `{{ 'active': condition }}`, not {}",
                other.type_name()
            ));
        }
    };
    Ok(entries
        .iter()
        .map(|entry| {
            if style {
                finish(entry, ';')
            } else {
                entry.trim().to_owned()
            }
        })
        .filter(|entry| !entry.is_empty())
        .collect::<Vec<_>>()
        .join(" "))
}

fn arity(method: &str, args: &[Value], min: usize, max: usize) -> Result<(), String> {
    if (min..=max).contains(&args.len()) {
        return Ok(());
    }
    let expected = if min == max {
        format!("{min}")
    } else {
        format!("{min} or {max}")
    };
    Err(format!(
        "`{method}` takes {expected} argument{}, not {}",
        if max == 1 { "" } else { "s" },
        args.len()
    ))
}

impl AttributeBag {
    /// An empty bag.
    ///
    /// ```
    /// let bag = rustblade_core::component::AttributeBag::new();
    /// assert!(bag.is_empty());
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an attribute. An existing attribute keeps its position; a new one goes last.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("id", Value::from("a"));
    /// bag.insert("class", Value::from("x"));
    /// bag.insert("id", Value::from("b"));
    /// assert_eq!(bag.to_html()?.as_str(), "id=\"b\" class=\"x\"");
    /// # Ok::<(), String>(())
    /// ```
    pub fn insert(&mut self, name: impl Into<String>, value: Value) {
        let name = name.into();
        match self.0.iter_mut().find(|(existing, _)| *existing == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name, value)),
        }
    }

    /// The value of the attribute `name`.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("type", Value::from("submit"));
    /// assert_eq!(bag.get("type"), Some(&Value::from("submit")));
    /// assert_eq!(bag.get("name"), None);
    /// ```
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, value)| value)
    }

    /// Removes the attributes whose prop name (camelCase) is `prop`, returning the last value.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("user-id", Value::Int(7));
    /// bag.insert("class", Value::from("row"));
    /// // `@props(['userId'])` takes `user-id` out of the bag.
    /// assert_eq!(bag.remove_prop("userId"), Some(Value::Int(7)));
    /// assert_eq!(bag.to_html()?.as_str(), "class=\"row\"");
    /// # Ok::<(), String>(())
    /// ```
    pub fn remove_prop(&mut self, prop: &str) -> Option<Value> {
        let mut removed = None;
        self.0.retain(|(name, value)| {
            if camel(name) == prop {
                removed = Some(value.clone());
                false
            } else {
                true
            }
        });
        removed
    }

    /// Whether the bag has no attributes.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// assert!(bag.is_empty());
    /// bag.insert("id", Value::from("main"));
    /// assert!(!bag.is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The attributes in order.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("a", Value::Int(1));
    /// bag.insert("b", Value::Int(2));
    /// let names: Vec<&str> = bag.iter().map(|(name, _)| name).collect();
    /// assert_eq!(names, ["a", "b"]);
    /// ```
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }

    fn filtered(&self, keep: impl Fn(&str) -> bool) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(name, _)| keep(name))
                .cloned()
                .collect(),
        )
    }

    /// The attributes as HTML, as Blade prints `{{ $attributes }}`: `name="value"` with each
    /// value escaped (trusted HTML only has its `"` escaped) and, as in Blade, trimmed;
    /// `true` prints `name="name"` (`name=""` for `x-data` and `wire:` attributes); `false`
    /// and `null` are left out.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("title", Value::from("  \"Hi\" & bye  "));
    /// bag.insert("disabled", Value::Bool(false));
    /// assert_eq!(bag.to_html()?.as_str(), "title=\"&quot;Hi&quot; &amp; bye\"");
    ///
    /// bag.insert("data", Value::from(vec![Value::Int(1)]));
    /// assert!(bag.to_html().is_err());
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when a value is a list or a map, which has no attribute form.
    pub fn to_html(&self) -> Result<Html, String> {
        let mut out = String::new();
        for (name, value) in &self.0 {
            if !is_attribute_name(name) {
                // Blade prints names as they are. A name can come from data (a map given to
                // `merge`), and printed raw it could close the tag, so it is refused.
                return Err(format!(
                    "`{}` isn't a valid HTML attribute name",
                    name.escape_debug()
                ));
            }
            let rendered = match value {
                Value::Null | Value::Bool(false) => continue,
                Value::Bool(true) if name == "x-data" || name.starts_with("wire:") => String::new(),
                Value::Bool(true) => name.clone(),
                Value::Html(html) => html.as_str().replace('"', "&quot;"),
                Value::Slot(slot) => slot.html().as_str().replace('"', "&quot;"),
                Value::List(_) | Value::Map(_) | Value::Attributes(_) => {
                    return Err(format!(
                        "the attribute `{name}` is a {}, which has no HTML form",
                        value.type_name()
                    ));
                }
                other => {
                    let mut escaped = String::new();
                    escape_html_into(&mut escaped, &text(other));
                    escaped
                }
            };
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(name);
            out.push_str("=\"");
            // PHP's `trim`, which Blade applies to every value it prints.
            out.push_str(rendered.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']));
            out.push('"');
        }
        Ok(Html::trusted(out))
    }

    /// Blade's `merge`: `class` and `style` are appended to their defaults (defaults first,
    /// duplicates dropped, styles ending with `;`); other attributes replace their defaults.
    /// The defaults come first, in their order, then the remaining attributes.
    ///
    /// ```
    /// use rustblade_core::{Map, Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("class", Value::from("primary"));
    /// bag.insert("type", Value::from("submit"));
    ///
    /// let mut defaults = Map::new();
    /// defaults.insert("type", Value::from("button"));
    /// defaults.insert("class", Value::from("btn"));
    /// let merged = bag.merge(&defaults);
    /// assert_eq!(merged.to_html()?.as_str(), "type=\"submit\" class=\"btn primary\"");
    /// # Ok::<(), String>(())
    /// ```
    #[must_use]
    pub fn merge(&self, defaults: &Map) -> Self {
        self.merge_prepending(defaults, &[])
    }

    /// [`merge`](Self::merge), where the defaults named in `prepended` came from Blade's
    /// `$attributes->prepends(value)`: like `class`, the given value is appended to the
    /// default (`default given`, a repeated value once) instead of replacing it.
    pub(crate) fn merge_prepending(&self, defaults: &Map, prepended: &[String]) -> Self {
        let mut merged: Vec<(String, Value)> = defaults
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect();
        let mut appended = Vec::new();
        let mut others = Vec::new();

        for (name, given) in &self.0 {
            let value = if prepended.contains(name) {
                // Laravel: `implode(' ', array_unique(array_filter([e($default), $given])))`.
                let escaped = |value: &Value| match value {
                    Value::Html(html) => html.as_str().to_owned(),
                    other => escape_html(&text(other)),
                };
                let mut parts: Vec<String> = Vec::new();
                let default = defaults.get(name.as_str()).map(escaped).unwrap_or_default();
                for part in [default, escaped(given)] {
                    if !part.is_empty() && part != "0" && !parts.contains(&part) {
                        parts.push(part);
                    }
                }
                Value::Html(Html::escaped_text(parts.join(" ")))
            } else if name == "class" || name == "style" {
                let style = name == "style";
                // Joined as escaped text, as the bag prints it: a value from a quoted
                // attribute is already escaped (`Html::escaped_text`), a plain string isn't.
                let escaped = |value: &Value| match value {
                    Value::Html(html) => html.as_str().to_owned(),
                    other => escape_html(&text(other)),
                };
                let default = defaults.get(name.as_str()).map(escaped).unwrap_or_default();
                let (default, given) = if style {
                    (finish(&default, ';'), finish(&escaped(given), ';'))
                } else {
                    (default.trim().to_owned(), escaped(given).trim().to_owned())
                };
                let mut parts: Vec<String> = Vec::new();
                for part in [default, given] {
                    if !part.is_empty() && !parts.contains(&part) {
                        parts.push(part);
                    }
                }
                Value::Html(Html::escaped_text(parts.join(" ")))
            } else {
                given.clone()
            };
            match merged.iter_mut().find(|(existing, _)| existing == name) {
                Some(entry) => entry.1 = value,
                None if name == "class" || name == "style" => appended.push((name.clone(), value)),
                None => others.push((name.clone(), value)),
            }
        }
        merged.extend(appended);
        merged.extend(others);
        Self(merged)
    }

    fn as_map(&self) -> Map {
        self.0
            .iter()
            .map(|(name, value)| (Arc::from(name.as_str()), value.clone()))
            .collect()
    }

    /// Calls a Blade attribute-bag method.
    ///
    /// ```
    /// use rustblade_core::{Value, component::AttributeBag};
    ///
    /// let mut bag = AttributeBag::new();
    /// bag.insert("id", Value::from("x"));
    /// assert_eq!(bag.call("has", &[Value::from("id")])?, Value::Bool(true));
    /// assert!(bag.call("explode", &[]).is_err());
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Fails for an unknown method or wrong arguments.
    pub fn call(&self, method: &str, args: &[Value]) -> Result<Value, String> {
        let bag = |bag: Self| Value::Attributes(Arc::new(bag));
        match method {
            "merge" => {
                arity(method, args, 0, 1)?;
                match args.first() {
                    None => Ok(bag(self.clone())),
                    Some(Value::Map(defaults)) => Ok(bag(self.merge(defaults))),
                    Some(other) => Err(format!(
                        "`merge` expects a map of default attributes, not {}",
                        other.type_name()
                    )),
                }
            }
            "class" | "style" => {
                arity(method, args, 1, 1)?;
                let list = css_list(method, &args[0], method == "style")?;
                let mut defaults = Map::new();
                defaults.insert(Arc::from(method), Value::from(list));
                Ok(bag(self.merge(&defaults)))
            }
            "only" | "except" | "onlyProps" | "exceptProps" => {
                arity(method, args, 1, 1)?;
                let wanted = names(method, &args[0])?;
                let keep_listed = method.starts_with("only");
                let props = method.ends_with("Props");
                Ok(bag(self.filtered(|name| {
                    let listed = wanted
                        .iter()
                        .any(|wanted| name == wanted || (props && camel(name) == camel(wanted)));
                    listed == keep_listed
                })))
            }
            "whereStartsWith" | "thatStartWith" | "whereDoesntStartWith" => {
                arity(method, args, 1, 1)?;
                let prefixes = names(method, &args[0])?;
                let keep_matching = method != "whereDoesntStartWith";
                Ok(bag(self.filtered(|name| {
                    prefixes
                        .iter()
                        .any(|prefix| name.starts_with(prefix.as_str()))
                        == keep_matching
                })))
            }
            "get" => {
                arity(method, args, 1, 2)?;
                let Value::Str(name) = &args[0] else {
                    return Err("`get` expects an attribute name".to_owned());
                };
                Ok(self
                    .get(name)
                    .cloned()
                    .or_else(|| args.get(1).cloned())
                    .unwrap_or(Value::Null))
            }
            "has" | "hasAny" => {
                arity(method, args, 1, 1)?;
                let wanted = names(method, &args[0])?;
                let present = |name: &String| self.get(name).is_some();
                Ok(Value::Bool(if method == "has" {
                    wanted.iter().all(present)
                } else {
                    wanted.iter().any(present)
                }))
            }
            "missing" => {
                arity(method, args, 1, 1)?;
                let wanted = names(method, &args[0])?;
                Ok(Value::Bool(
                    !wanted.iter().all(|name| self.get(name).is_some()),
                ))
            }
            "first" => {
                arity(method, args, 0, 1)?;
                Ok(self
                    .0
                    .first()
                    .map(|(_, value)| value.clone())
                    .or_else(|| args.first().cloned())
                    .unwrap_or(Value::Null))
            }
            "isEmpty" => {
                arity(method, args, 0, 0)?;
                Ok(Value::Bool(self.is_empty()))
            }
            "isNotEmpty" => {
                arity(method, args, 0, 0)?;
                Ok(Value::Bool(!self.is_empty()))
            }
            "all" | "getAttributes" => {
                arity(method, args, 0, 0)?;
                Ok(Value::from(self.as_map()))
            }
            "toHtml" => {
                arity(method, args, 0, 0)?;
                self.to_html().map(Value::Html)
            }
            "prepends" => Err(
                "`prepends(value)` is only a default in `attributes.merge({ name: attributes.prepends(value) })`"
                    .to_owned(),
            ),
            "filter" | "setAttributes" => Err(format!(
                "`{method}` is not supported: it needs PHP closures or changes the bag"
            )),
            _ => Err(format!(
                "attributes have no method `{method}`; see docs/SYNTAX.md §3.8 for the list"
            )),
        }
    }
}

/// A component slot: rendered markup and the slot tag's own attributes.
///
/// ```
/// use rustblade_core::{Html, Value, component::{AttributeBag, Slot}};
///
/// let mut attributes = AttributeBag::new();
/// attributes.insert("class", Value::from("big"));
/// let title = Slot::new(Html::trusted("<em>Settings</em>"), attributes);
/// assert_eq!(title.html().as_str(), "<em>Settings</em>");
/// assert!(!title.attributes().is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    html: Html,
    attributes: AttributeBag,
}

impl Slot {
    /// A slot with its markup and attributes.
    ///
    /// ```
    /// use rustblade_core::{Html, component::{AttributeBag, Slot}};
    ///
    /// let slot = Slot::new(Html::trusted("Body"), AttributeBag::new());
    /// assert_eq!(slot.html().as_str(), "Body");
    /// ```
    #[must_use]
    pub const fn new(html: Html, attributes: AttributeBag) -> Self {
        Self { html, attributes }
    }

    /// The slot's markup.
    ///
    /// ```
    /// use rustblade_core::{Html, component::{AttributeBag, Slot}};
    ///
    /// let slot = Slot::new(Html::trusted("<p>Hi</p>"), AttributeBag::new());
    /// assert_eq!(slot.html().as_str(), "<p>Hi</p>");
    /// ```
    #[must_use]
    pub const fn html(&self) -> &Html {
        &self.html
    }

    /// The attributes written on the `<x-slot>` tag.
    ///
    /// ```
    /// use rustblade_core::{Html, Value, component::{AttributeBag, Slot}};
    ///
    /// let mut attributes = AttributeBag::new();
    /// attributes.insert("class", Value::from("footer"));
    /// let footer = Slot::new(Html::trusted("Updated today"), attributes);
    /// assert_eq!(footer.attributes().get("class"), Some(&Value::from("footer")));
    /// ```
    #[must_use]
    pub const fn attributes(&self) -> &AttributeBag {
        &self.attributes
    }

    /// Whether the slot has no content at all.
    ///
    /// ```
    /// use rustblade_core::{Html, component::{AttributeBag, Slot}};
    ///
    /// assert!(Slot::new(Html::trusted(""), AttributeBag::new()).is_empty());
    /// assert!(!Slot::new(Html::trusted(" "), AttributeBag::new()).is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.html.is_empty()
    }

    /// Blade's `hasActualContent`: content other than whitespace and HTML comments.
    ///
    /// ```
    /// use rustblade_core::{Html, component::{AttributeBag, Slot}};
    ///
    /// let comment_only = Slot::new(Html::trusted("  <!-- nothing -->\n"), AttributeBag::new());
    /// assert!(!comment_only.is_empty());
    /// assert!(!comment_only.has_actual_content());
    /// ```
    #[must_use]
    pub fn has_actual_content(&self) -> bool {
        let mut rest = self.html.as_str();
        let mut visible = String::new();
        while let Some(start) = rest.find("<!--") {
            visible.push_str(&rest[..start]);
            match rest[start..].find("-->") {
                Some(end) => rest = &rest[start + end + 3..],
                None => {
                    rest = "";
                    break;
                }
            }
        }
        visible.push_str(rest);
        !visible.trim().is_empty()
    }

    /// Calls a Blade slot method.
    ///
    /// ```
    /// use rustblade_core::{Html, Value, component::{AttributeBag, Slot}};
    ///
    /// let slot = Slot::new(Html::trusted("Body"), AttributeBag::new());
    /// assert_eq!(slot.call("isNotEmpty", &[])?, Value::Bool(true));
    /// assert!(slot.call("toUpper", &[]).is_err());
    /// # Ok::<(), String>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Fails for an unknown method or wrong arguments.
    pub fn call(&self, method: &str, args: &[Value]) -> Result<Value, String> {
        arity(method, args, 0, 0)?;
        match method {
            "isEmpty" => Ok(Value::Bool(self.is_empty())),
            "isNotEmpty" => Ok(Value::Bool(!self.is_empty())),
            "hasActualContent" => Ok(Value::Bool(self.has_actual_content())),
            "toHtml" => Ok(Value::Html(self.html.clone())),
            _ => Err(format!(
                "slots have no method `{method}`; they have isEmpty, isNotEmpty, hasActualContent and toHtml"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bag(entries: &[(&str, Value)]) -> AttributeBag {
        let mut bag = AttributeBag::new();
        for (name, value) in entries {
            bag.insert(*name, value.clone());
        }
        bag
    }

    fn html(bag: &AttributeBag) -> String {
        bag.to_html().unwrap().as_str().to_owned()
    }

    fn map(entries: &[(&str, Value)]) -> Map {
        entries
            .iter()
            .map(|(name, value)| (Arc::from(*name), value.clone()))
            .collect()
    }

    #[test]
    fn camel_case_follows_blade() {
        assert_eq!(camel("user-id"), "userId");
        assert_eq!(camel("user_id"), "userId");
        assert_eq!(camel("title"), "title");
        assert_eq!(camel("Title"), "title");
        assert_eq!(camel("data-user-id"), "dataUserId");
        assert_eq!(camel("-x"), "x");
    }

    #[test]
    fn prints_like_blades_bag() {
        let bag = bag(&[
            ("type", Value::from("submit")),
            ("title", Value::from("\"><script>")),
            ("disabled", Value::Bool(true)),
            ("hidden", Value::Bool(false)),
            ("data-n", Value::Int(3)),
            ("x-data", Value::Bool(true)),
            ("nothing", Value::Null),
            ("markup", Value::Html(Html::trusted("<b class=\"x\">"))),
        ]);
        assert_eq!(
            html(&bag),
            r#"type="submit" title="&quot;&gt;&lt;script&gt;" disabled="disabled" data-n="3" x-data="" markup="<b class=&quot;x&quot;>""#
        );
        assert!(AttributeBag::new().to_html().unwrap().is_empty());
        assert!(
            super::AttributeBag(vec![("x".into(), Value::from(vec![Value::Int(1)]))])
                .to_html()
                .is_err()
        );
    }

    #[test]
    fn merge_follows_blade() {
        let given = bag(&[
            ("class", Value::from("mr-2")),
            ("type", Value::from("submit")),
            ("style", Value::from("color: red")),
            ("id", Value::from("save")),
        ]);
        let defaults = map(&[
            ("type", Value::from("button")),
            ("class", Value::from("btn")),
        ]);
        assert_eq!(
            html(&given.merge(&defaults)),
            r#"type="submit" class="btn mr-2" style="color: red;" id="save""#
        );
        // Duplicates are dropped as whole strings, as Blade's array_unique does.
        let given = bag(&[("class", Value::from("btn"))]);
        assert_eq!(
            html(&given.merge(&map(&[("class", Value::from("btn"))]))),
            r#"class="btn""#
        );
        let given = bag(&[("style", Value::from("a: b;"))]);
        assert_eq!(
            html(&given.merge(&map(&[("style", Value::from("c: d"))]))),
            r#"style="c: d; a: b;""#
        );
    }

    #[test]
    fn methods() {
        let attributes = bag(&[
            ("class", Value::from("a")),
            ("wire:model", Value::from("name")),
            ("wire:click", Value::from("save")),
            ("user-id", Value::Int(4)),
        ]);
        let call = |method: &str, args: &[Value]| attributes.call(method, args).unwrap();
        let as_html = |value: Value| match value {
            Value::Attributes(bag) => html(&bag),
            other => panic!("{other:?}"),
        };
        let mut classes = Map::new();
        classes.insert("p-4", Value::Bool(true));
        classes.insert("hidden", Value::Bool(false));
        assert_eq!(
            as_html(call("class", &[Value::from(classes)])),
            r#"class="p-4 a" wire:model="name" wire:click="save" user-id="4""#
        );
        assert_eq!(
            as_html(call("only", &[Value::from("class")])),
            r#"class="a""#
        );
        assert_eq!(
            as_html(call(
                "except",
                &[Value::from(vec![
                    Value::from("class"),
                    Value::from("user-id")
                ])]
            )),
            r#"wire:model="name" wire:click="save""#
        );
        assert_eq!(
            as_html(call("whereStartsWith", &[Value::from("wire:")])),
            r#"wire:model="name" wire:click="save""#
        );
        assert_eq!(
            as_html(call("whereDoesntStartWith", &[Value::from("wire:")])),
            r#"class="a" user-id="4""#
        );
        assert_eq!(
            as_html(call("exceptProps", &[Value::from("userId")])),
            r#"class="a" wire:model="name" wire:click="save""#
        );
        assert_eq!(call("get", &[Value::from("class")]), Value::from("a"));
        assert_eq!(
            call("get", &[Value::from("nope"), Value::from("x")]),
            Value::from("x")
        );
        assert_eq!(call("has", &[Value::from("class")]), Value::Bool(true));
        assert_eq!(
            call(
                "has",
                &[Value::from(vec![Value::from("class"), Value::from("nope")])]
            ),
            Value::Bool(false)
        );
        assert_eq!(
            call(
                "hasAny",
                &[Value::from(vec![Value::from("class"), Value::from("nope")])]
            ),
            Value::Bool(true)
        );
        assert_eq!(call("missing", &[Value::from("nope")]), Value::Bool(true));
        assert_eq!(call("first", &[]), Value::from("a"));
        assert_eq!(call("isEmpty", &[]), Value::Bool(false));
        assert!(matches!(call("toHtml", &[]), Value::Html(_)));
        assert!(
            attributes
                .call("filter", &[])
                .unwrap_err()
                .contains("not supported")
        );
        assert!(
            attributes
                .call("nope", &[])
                .unwrap_err()
                .contains("no method `nope`")
        );
        assert_eq!(
            attributes.call("only", &[]).unwrap_err(),
            "`only` takes 1 argument, not 0"
        );
    }

    #[test]
    fn slots() {
        let slot = Slot::new(Html::trusted("  <!-- note -->  "), AttributeBag::new());
        assert!(!slot.is_empty());
        assert!(!slot.has_actual_content());
        assert_eq!(slot.call("isEmpty", &[]).unwrap(), Value::Bool(false));
        let slot = Slot::new(Html::trusted("<!-- a --> text"), AttributeBag::new());
        assert!(slot.has_actual_content());
        assert!(Slot::default().is_empty());
        assert!(slot.call("nope", &[]).is_err());
    }
}
