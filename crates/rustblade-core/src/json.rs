//! JSON output for `@json`, `@js` and the `json(..)` helper.

use std::fmt::Write as _;

use crate::Value;

/// Writes `value` as JSON.
///
/// With `script_safe`, the characters `<`, `>`, `&`, `'` and, inside strings, `"` are written as
/// `<`-style escapes, as Blade's `@json` does (PHP's `JSON_HEX_TAG | JSON_HEX_AMP |
/// JSON_HEX_APOS | JSON_HEX_QUOT`). The result can't close a `<script>` element or start an
/// HTML entity. Structural quotes stay `"`, so it is **not** safe inside a double-quoted
/// attribute; use `@js` there.
///
/// Non-finite floats become `null`, as JSON has no NaN or infinity. Trusted HTML becomes a JSON
/// string of its markup.
#[must_use]
pub fn to_json(value: &Value, script_safe: bool) -> String {
    let mut out = String::new();
    write_value(&mut out, value, script_safe);
    out
}

fn write_value(out: &mut String, value: &Value, script_safe: bool) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Int(value) => {
            let _ = write!(out, "{value}");
        }
        Value::Float(value) if value.is_finite() => {
            let _ = write!(out, "{value}");
        }
        Value::Float(_) => out.push_str("null"),
        Value::Str(text) => write_string(out, text, script_safe),
        Value::Html(html) => write_string(out, html.as_str(), script_safe),
        Value::Slot(slot) => write_string(out, slot.html().as_str(), script_safe),
        Value::Attributes(bag) => {
            out.push('{');
            for (index, (name, item)) in bag.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(out, name, script_safe);
                out.push(':');
                write_value(out, item, script_safe);
            }
            out.push('}');
        }
        Value::List(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(out, item, script_safe);
            }
            out.push(']');
        }
        Value::Map(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(out, key, script_safe);
                out.push(':');
                write_value(out, item, script_safe);
            }
            out.push('}');
        }
    }
}

fn write_string(out: &mut String, text: &str, script_safe: bool) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' if script_safe => out.push_str("\\u0022"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' if script_safe => out.push_str("\\u003C"),
            '>' if script_safe => out.push_str("\\u003E"),
            '&' if script_safe => out.push_str("\\u0026"),
            '\'' if script_safe => out.push_str("\\u0027"),
            // Line and paragraph separators end lines in older JavaScript engines.
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Writes `value` as a JavaScript expression that is safe in a `<script>` element **and** in an
/// HTML attribute with either quote style, in the same form as Laravel Rust's
/// `laravel::view::js`: `` JSON.parse(`…`) ``.
#[must_use]
pub fn to_js(value: &Value) -> String {
    let json = to_json(value, false);
    let mut script = String::with_capacity(json.len() + 16);
    script.push_str("JSON.parse(`");
    for c in json.chars() {
        match c {
            '\\' => script.push_str("\\\\"),
            '"' => script.push_str("\\u0022"),
            '\'' => script.push_str("\\u0027"),
            '`' => script.push_str("\\u0060"),
            '$' => script.push_str("\\u0024"),
            '<' => script.push_str("\\u003C"),
            '>' => script.push_str("\\u003E"),
            '&' => script.push_str("\\u0026"),
            '\u{2028}' => script.push_str("\\u2028"),
            '\u{2029}' => script.push_str("\\u2029"),
            c => script.push(c),
        }
    }
    script.push_str("`)");
    script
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
        map.insert("name".into(), Value::from("</script><b>\"Tom\" & 'Jerry'"));
        map.insert(
            "n".into(),
            Value::from(vec![Value::Int(1), Value::Float(1.5), Value::Null]),
        );
        map.insert("ok".into(), Value::Bool(true));
        Value::from(map)
    }

    #[test]
    fn plain_json() {
        assert_eq!(
            to_json(&sample(), false),
            r#"{"name":"</script><b>\"Tom\" & 'Jerry'","n":[1,1.5,null],"ok":true}"#
        );
    }

    #[test]
    fn script_safe_json_escapes_markup_characters() {
        let json = to_json(&sample(), true);
        let (lt, gt, quote, amp, apos) = (u("003C"), u("003E"), u("0022"), u("0026"), u("0027"));
        let expected = format!(
            r#"{{"name":"{lt}/script{gt}{lt}b{gt}{quote}Tom{quote} {amp} {apos}Jerry{apos}","n":[1,1.5,null],"ok":true}}"#
        );
        assert_eq!(json, expected);
        assert!(!json.contains(['<', '>', '&', '\'']));
    }

    #[test]
    fn control_characters_and_separators_are_escaped() {
        let input = format!("a\nb{}{}", '\u{1}', '\u{2028}');
        let expected = format!(r#""a\nb{}{}""#, u("0001"), u("2028"));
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
    fn js_matches_laravel_rusts_format() {
        // The expected string is the example in laravel::view::js's documentation.
        let value = Value::from(vec![Value::from("Taylor"), Value::from("<b>")]);
        let (quote, lt, gt) = (u("0022"), u("003C"), u("003E"));
        assert_eq!(
            to_js(&value),
            format!("JSON.parse(`[{quote}Taylor{quote},{quote}{lt}b{gt}{quote}]`)")
        );
    }

    #[test]
    fn js_output_has_no_quotes_or_markup() {
        let js = to_js(&sample());
        assert!(!js[12..js.len() - 2].contains(['"', '\'', '<', '>', '&', '`', '$']));
    }
}
