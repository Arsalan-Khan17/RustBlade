use std::fmt;
use std::sync::Arc;

/// Trusted HTML markup, displayed without escaping.
///
/// Ordinary strings are never trusted: `{{ }}` escapes them and `{!! !!}` refuses them. Wrap
/// markup in `Html` only when it is safe, such as markup your own code produced or sanitised.
/// Wrapping user input in `Html` allows cross-site scripting.
///
/// ```
/// use rustblade_core::{Html, escape_html};
///
/// // Markup your own code builds, with untrusted parts escaped.
/// let name = "<script>";
/// let badge = Html::trusted(format!("<b>{}</b>", escape_html(name)));
/// assert_eq!(badge.as_str(), "<b>&lt;script&gt;</b>");
/// ```
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Html(Arc<str>);

impl Html {
    /// Marks `markup` as trusted HTML.
    ///
    /// ```
    /// use rustblade_core::Html;
    ///
    /// let icon = Html::trusted("<svg aria-hidden=\"true\"></svg>");
    /// assert_eq!(icon.to_string(), "<svg aria-hidden=\"true\"></svg>");
    /// ```
    pub fn trusted(markup: impl Into<String>) -> Self {
        Self(Arc::from(markup.into()))
    }

    /// The markup.
    ///
    /// ```
    /// use rustblade_core::Html;
    ///
    /// assert_eq!(Html::trusted("<br>").as_str(), "<br>");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the markup is empty.
    ///
    /// ```
    /// use rustblade_core::Html;
    ///
    /// assert!(Html::trusted("").is_empty());
    /// assert!(!Html::trusted(" ").is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Html {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Html {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Html").field(&&*self.0).finish()
    }
}

/// Escapes `&`, `<`, `>`, `"` and `'` so that `text` is safe in HTML element content and in
/// quoted attribute values.
///
/// This is **not** enough for unquoted attributes, `<script>`, `<style>` or URL values; see
/// `docs/SECURITY.md`.
///
/// ```
/// use rustblade_core::escape_html;
///
/// assert_eq!(escape_html("Tom & \"Jerry\" <3"), "Tom &amp; &quot;Jerry&quot; &lt;3");
/// ```
#[must_use]
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    escape_html_into(&mut out, text);
    out
}

/// Appends `text` to `out`, escaped as [`escape_html`] does.
pub fn escape_html_into(out: &mut String, text: &str) {
    let mut last = 0;
    for (index, byte) in text.bytes().enumerate() {
        let replacement = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            b'\'' => "&#039;",
            _ => continue,
        };
        out.push_str(&text[last..index]);
        out.push_str(replacement);
        last = index + 1;
    }
    out.push_str(&text[last..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_the_five_special_characters() {
        assert_eq!(
            escape_html(r#"<a href="x">Tom & 'Jerry'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;Tom &amp; &#039;Jerry&#039;&lt;/a&gt;"
        );
    }

    #[test]
    fn leaves_other_text_including_multibyte_characters_alone() {
        assert_eq!(escape_html("héllo wörld ✓"), "héllo wörld ✓");
        assert_eq!(escape_html(""), "");
    }
}
