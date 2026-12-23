//! JSON output for `@json`, `@js` and the `json(..)` helper.

use std::fmt::Write as _;

use crate::Value;
use crate::number::php_json;

/// Writes `value` as JSON, as PHP's `json_encode` does, so `@json` output matches Laravel's
/// byte for byte: `/` is written `\/`, characters outside ASCII as `\u00e9`-style escapes, and
/// floats as [`php_json`] writes them.
///
/// With `script_safe`, the characters `<`, `>`, `&`, `'` and, inside strings, `"` are written as
/// `\u003C`-style escapes, as Blade's `@json` does (PHP's `JSON_HEX_TAG | JSON_HEX_AMP |
/// JSON_HEX_APOS | JSON_HEX_QUOT`). The result can't close a `<script>` element or start an
/// HTML entity. Structural quotes stay `"`, so it is **not** safe inside a double-quoted
/// attribute; use `@js` there.
///
/// Non-finite floats become `null`, as JSON has no NaN or infinity. Trusted HTML becomes a JSON
/// string of its markup.
///
/// ```
/// use rustblade_core::{Value, json::to_json};
///
/// assert_eq!(to_json(&Value::from("a/b é"), false), r#""a\/b \u00e9""#);
/// assert_eq!(to_json(&Value::from("<b>"), true), r#""\u003Cb\u003E""#);
/// ```
#[must_use]
pub fn to_json(value: &Value, script_safe: bool) -> String {
    let mut out = String::new();
    let flags = Flags {
        hex: script_safe,
        unescaped_unicode: false,
    };
    write_value(&mut out, value, flags);
    out
}

/// PHP's `json_encode` flags that change the output here.
#[derive(Clone, Copy)]
struct Flags {
    /// `JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT`.
    hex: bool,
    /// `JSON_UNESCAPED_UNICODE`: characters outside ASCII as they are, except U+2028 and
    /// U+2029, which PHP still escapes.
    unescaped_unicode: bool,
}

fn write_value(out: &mut String, value: &Value, flags: Flags) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Int(value) => {
            let _ = write!(out, "{value}");
        }
        Value::Float(value) => out.push_str(&php_json(*value)),
        Value::Str(text) => write_string(out, text, flags),
        Value::Html(html) => write_string(out, html.as_str(), flags),
        Value::Slot(slot) => write_string(out, slot.html().as_str(), flags),
        Value::Attributes(bag) => {
            out.push('{');
            for (index, (name, item)) in bag.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(out, name, flags);
                out.push(':');
                write_value(out, item, flags);
            }
            out.push('}');
        }
        Value::List(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(out, item, flags);
            }
            out.push(']');
        }
        Value::Map(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(out, key, flags);
                out.push(':');
                write_value(out, item, flags);
            }
            out.push('}');
        }
    }
}

/// A JSON string as PHP's `json_encode` writes it (PHP's own escapes are lowercase; the
/// `JSON_HEX_*` ones uppercase).
fn write_string(out: &mut String, text: &str, flags: Flags) {
    let script_safe = flags.hex;
    out.push('"');
    for c in text.chars() {
        match c {
            '"' if script_safe => out.push_str("\\u0022"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' if script_safe => out.push_str("\\u003C"),
            '>' if script_safe => out.push_str("\\u003E"),
            '&' if script_safe => out.push_str("\\u0026"),
            '\'' if script_safe => out.push_str("\\u0027"),
            c if u32::from(c) < 0x20
                || (!c.is_ascii()
                    && (!flags.unescaped_unicode || matches!(c, '\u{2028}' | '\u{2029}'))) =>
            {
                let mut units = [0; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Writes `value` as a JavaScript expression, as Laravel's `Js::from` (`@js`) does: a string as
/// `'…'`; a list or map as `JSON.parse('…')`, or `[]`/`{}` when empty; numbers, booleans and
/// `null` as they are. Every `<`, `>`, `&`, `'` and `"` inside is a `\u003C`-style escape, so
/// the result is safe in a `<script>` element and in a **double-quoted** HTML attribute. It is
/// **not** safe in a single-quoted attribute: the `'` that starts a string or `JSON.parse('`
/// ends the attribute value, and data can then add attributes. Laravel's output does the same.
///
/// ```
/// use rustblade_core::{Value, json::to_js};
///
/// assert_eq!(to_js(&Value::from("it's")), r"'it\u0027s'");
/// assert_eq!(to_js(&Value::Int(5)), "5");
/// assert_eq!(to_js(&Value::from(vec![Value::Int(1)])), "JSON.parse('[1]')");
/// ```
#[must_use]
pub fn to_js(value: &Value) -> String {
    // Laravel's `Js::REQUIRED_FLAGS`: the `JSON_HEX_*` flags and `JSON_UNESCAPED_UNICODE`.
    let flags = Flags {
        hex: true,
        unescaped_unicode: true,
    };
    let mut json = String::new();
    write_value(&mut json, value, flags);
    if matches!(value, Value::Str(_) | Value::Html(_) | Value::Slot(_)) {
        return format!("'{}'", &json[1..json.len() - 1]);
    }
    if json == "[]" || json == "{}" || !json.starts_with(['"', '{', '[']) {
        return json;
    }
    let mut quoted = String::with_capacity(json.len() + 16);
    write_string(&mut quoted, &json, flags);
    format!("JSON.parse('{}')", &quoted[1..quoted.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Html, Map};

    /// `\u` followed by `hex`, built at runtime so that no tool or editor can turn the escape
    /// into the character it names.
    fn u(hex: &str) -> String {
        format!("{}u{hex}", '\\')
    }

    fn sample() -> Value {
        let mut map = Map::new();
        map.insert("name", Value::from("</script><b>\"Tom\" & 'Jerry'"));
        map.insert(
            "n",
            Value::from(vec![Value::Int(1), Value::Float(1.5), Value::Null]),
        );
        map.insert("ok", Value::Bool(true));
        Value::from(map)
    }

    #[test]
    fn plain_json() {
        assert_eq!(
            to_json(&sample(), false),
            r#"{"name":"<\/script><b>\"Tom\" & 'Jerry'","n":[1,1.5,null],"ok":true}"#
        );
    }

    #[test]
    fn script_safe_json_escapes_markup_characters() {
        let json = to_json(&sample(), true);
        let (lt, gt, quote, amp, apos) = (u("003C"), u("003E"), u("0022"), u("0026"), u("0027"));
        let expected = format!(
            r#"{{"name":"{lt}\/script{gt}{lt}b{gt}{quote}Tom{quote} {amp} {apos}Jerry{apos}","n":[1,1.5,null],"ok":true}}"#
        );
        assert_eq!(json, expected);
        assert!(!json.contains(['<', '>', '&', '\'']));
    }

    #[test]
    fn non_ascii_and_control_characters_are_escaped_as_php_does() {
        // PHP 8.5: json_encode("a\nb\x01\u{2028}Ü😀/") (lowercase hex; UTF-16 pairs).
        let input = format!("a\nb{}{}Ü😀/", '\u{1}', '\u{2028}');
        let expected = format!(
            r#""a\nb{}{}{}{}{}\/""#,
            u("0001"),
            u("2028"),
            u("00dc"),
            u("d83d"),
            u("de00")
        );
        assert_eq!(to_json(&Value::from(input), false), expected);
    }

    #[test]
    fn non_finite_floats_become_null_and_html_becomes_a_string() {
        assert_eq!(to_json(&Value::Float(f64::NAN), false), "null");
        assert_eq!(
            to_json(&Value::Html(Html::trusted("<i>")), false),
            r#""<i>""#
        );
    }

    #[test]
    fn js_matches_laravels_js_from() {
        // Each expected string is Laravel 13.46's `Js::from` of the same value.
        let (quote, lt, gt, apos) = (u("0022"), u("003C"), u("003E"), u("0027"));
        let list = Value::from(vec![Value::from("Taylor"), Value::from("<b>")]);
        assert_eq!(
            to_js(&list),
            // The inner JSON is encoded again, so its own escapes get a second backslash.
            format!(r"JSON.parse('[{quote}Taylor{quote},{quote}\{lt}b\{gt}{quote}]')")
        );
        assert_eq!(
            to_js(&Value::from("it's <b>")),
            format!("'it{apos}s {lt}b{gt}'")
        );
        assert_eq!(to_js(&Value::Bool(false)), "false");
        assert_eq!(to_js(&Value::Null), "null");
        assert_eq!(to_js(&Value::Float(2.5)), "2.5");
        assert_eq!(to_js(&Value::from(Vec::<Value>::new())), "[]");
        assert_eq!(to_js(&Value::from(Map::new())), "{}");
        // `@js` keeps characters outside ASCII (JSON_UNESCAPED_UNICODE), but not U+2028.
        assert_eq!(
            to_js(&Value::from(format!("Ünï{}", '\u{2028}'))),
            format!("'Ünï{}'", u("2028"))
        );
    }

    #[test]
    fn js_output_has_no_quotes_or_markup() {
        let js = to_js(&sample());
        let inner = &js["JSON.parse('".len()..js.len() - 2];
        assert!(!inner.contains(['"', '\'', '<', '>', '&']), "{js}");
        let js = to_js(&Value::from("</script>'\"&"));
        assert!(
            !js[1..js.len() - 1].contains(['"', '\'', '<', '>', '&']),
            "{js}"
        );
    }
}
