//! `rustblade check`: parses `.blade.rs` templates.

use std::io;
use std::path::Path;

use rustblade_core::ast::Node;
use rustblade_core::diagnostics::{Diagnostic, locate};
use rustblade_core::directives::CustomDirectives;
use rustblade_core::lexer::{TokenKind, tokenize_with};
use rustblade_core::parser::parse_recovering;

use crate::project::{display, find};

/// A problem in a `.blade.rs` template.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Finding {
    /// The file, relative to the checked directory, with `/` separators.
    pub file: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column, in characters.
    pub column: usize,
    /// `error` (the template won't render) or `warning`.
    pub severity: &'static str,
    /// What is wrong.
    pub message: String,
    /// How to fix it, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

fn finding(
    source: &str,
    offset: usize,
    severity: &'static str,
    message: String,
    help: Option<String>,
) -> Finding {
    let location = locate(source, offset);
    Finding {
        file: String::new(),
        line: location.line,
        column: location.column,
        severity,
        message,
        help,
    }
}

/// Unknown `@name(` in text that looks like a directive call rather than CSS (`@media (…)` has
/// a space, and at-rules are skipped) or an escape (`@@name(`).
fn directive_like(source: &str, start: usize, end: usize) -> Vec<(usize, &str)> {
    let bytes = source.as_bytes();
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut found = Vec::new();
    let mut pos = start;
    while pos < end {
        if bytes[pos] == b'@' && (pos == 0 || !(word(bytes[pos - 1]) || bytes[pos - 1] == b'@')) {
            let name_start = pos + 1;
            let mut name_end = name_start;
            while name_end < end && word(bytes[name_end]) {
                name_end += 1;
            }
            let name = &source[name_start..name_end];
            if !name.is_empty()
                && bytes.get(name_end) == Some(&b'(')
                && crate::blade::looks_like_custom(name, true, true)
            {
                found.push((pos, name));
            }
            pos = name_end.max(pos + 1);
        } else {
            pos += 1;
        }
    }
    found
}

/// Whether an echo that follows `before` is an unquoted attribute value, as in
/// `<a href={{ url }}>`: `before` ends with `name=` inside a tag (its last `<` comes after its
/// last `>`). Text such as `<p>{{ key }}={{ value }}</p>` doesn't count.
fn unquoted_attribute_value(before: &str) -> bool {
    let Some(rest) = before.trim_end_matches([' ', '\t']).strip_suffix('=') else {
        return false;
    };
    let names_an_attribute = rest
        .trim_end_matches([' ', '\t'])
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '@'));
    let in_tag = match (rest.rfind('<'), rest.rfind('>')) {
        (Some(open), Some(close)) => open > close,
        (Some(_), None) => true,
        (None, _) => false,
    };
    names_an_attribute && in_tag
}

/// Whether something that follows `before` is inside a single-quoted attribute value, as in
/// `<button onclick='go(@js(x))'>`: `before`'s last tag is still open (its last `<` comes after
/// its last `>`), and a `'` opened a value there that hasn't closed.
fn in_single_quoted_attribute_value(before: &str) -> bool {
    let tag = match (before.rfind('<'), before.rfind('>')) {
        (Some(open), Some(close)) if open > close => &before[open..],
        (Some(open), None) => &before[open..],
        _ => return false,
    };
    let mut quote = None;
    for c in tag.chars() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(open), _) if c == open => quote = None,
            _ => {}
        }
    }
    quote == Some('\'')
}

/// A syntax error as a finding.
fn error_finding(source: &str, error: Diagnostic) -> Finding {
    // A parse error on a line `rustblade migrate` marked is that TODO, not a new problem.
    let start = source[..error.span.start]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    let end = source[error.span.start..]
        .find('\n')
        .map_or(source.len(), |at| error.span.start + at);
    let help = if source[start..end].contains("RUSTBLADE-TODO") {
        Some("this line still has a `RUSTBLADE-TODO` from `rustblade migrate`; rewrite the PHP it kept, then remove the comment".to_owned())
    } else {
        error.help
    };
    finding(source, error.span.start, "error", error.message, help)
}

/// Checks one template's source. `file` is left empty.
#[must_use]
pub fn check_source(source: &str) -> Vec<Finding> {
    check_source_with(source, &CustomDirectives::new())
}

/// [`check_source`] for a project that registers custom directives: they are directives,
/// not text that looks like one. Reports every syntax error the parser can find, not only
/// the first.
#[must_use]
pub fn check_source_with(source: &str, custom: &CustomDirectives) -> Vec<Finding> {
    let nodes = match parse_recovering(source, custom) {
        Ok(nodes) => nodes,
        Err(errors) => {
            return errors
                .into_iter()
                .map(|error| error_finding(source, error))
                .collect();
        }
    };
    let mut findings = Vec::new();

    // `<a href={{ url }}>`: escaping makes an echo safe only inside a quoted attribute value.
    if let Ok(tokens) = tokenize_with(source, custom) {
        for token in tokens {
            if matches!(token.kind, TokenKind::Echo | TokenKind::RawEcho)
                && unquoted_attribute_value(&source[..token.span.start])
            {
                findings.push(finding(
                    source,
                    token.span.start,
                    "warning",
                    "an echo as an unquoted attribute value".to_owned(),
                    Some("quote the value: `attr=\"{{ … }}\"`; unquoted, a space in the value starts a new attribute (docs/SECURITY.md)".to_owned()),
                ));
            }
            // `@js` writes a string as `'…'` (as Laravel's `Js::from` does): in a single-quoted
            // attribute its first quote ends the value, and data can add attributes.
            if token.kind == TokenKind::Directive
                && &source[token.inner.start..token.inner.end] == "js"
                && in_single_quoted_attribute_value(&source[..token.span.start])
            {
                findings.push(finding(
                    source,
                    token.span.start,
                    "warning",
                    "`@js` in a single-quoted attribute value".to_owned(),
                    Some("use double quotes: `onclick=\"go(@js(x))\"`; `@js` writes strings in single quotes, so here data can end the value and add attributes such as `onfocus` (docs/SECURITY.md)".to_owned()),
                ));
            }
            if token.kind == TokenKind::Text {
                for (offset, name) in directive_like(source, token.span.start, token.span.end) {
                    findings.push(finding(
                        source,
                        offset,
                        "warning",
                        format!("`@{name}(…)` isn't a RustBlade directive, so it is printed as text"),
                        Some("if it is a Blade custom directive, replace it with a helper or a component; `@@` prints a literal `@`".to_owned()),
                    ));
                }
            }
        }
    }

    // In a template that extends a layout, only sections and pushes are kept.
    if nodes
        .iter()
        .any(|node| matches!(node, Node::Extends { .. }))
    {
        for node in &nodes {
            let offset = match node {
                Node::Text(span) if !source[span.start..span.end].trim().is_empty() => {
                    span.start
                        + (source[span.start..span.end].len()
                            - source[span.start..span.end].trim_start().len())
                }
                Node::Echo { span, .. } => span.start,
                _ => continue,
            };
            findings.push(finding(
                source,
                offset,
                "warning",
                "output outside a section in a template that uses `@extends` is printed before the layout, as in Blade"
                    .to_owned(),
                Some("move it into a `@section`, or remove it".to_owned()),
            ));
        }
    }
    findings
}

/// Checks every `.blade.rs` file under `root`, in path order.
///
/// # Errors
///
/// Fails if the directory or a file can't be read.
pub fn check_dir(root: &Path) -> io::Result<(usize, Vec<Finding>)> {
    check_dir_with(root, &CustomDirectives::new())
}

/// [`check_dir`] with the project's custom directives, as [`check_source_with`].
///
/// # Errors
///
/// Fails if the directory or a file can't be read.
pub fn check_dir_with(root: &Path, custom: &CustomDirectives) -> io::Result<(usize, Vec<Finding>)> {
    let files = find(root, ".blade.rs")?;
    let mut findings = Vec::new();
    for path in &files {
        let source = std::fs::read_to_string(path)?;
        for mut item in check_source_with(&source, custom) {
            item.file = display(root, path);
            findings.push(item);
        }
    }
    Ok((files.len(), findings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_syntax_errors_with_locations() {
        let findings = check_source("<p>\n  @if(user.active)\n</p>");
        assert_eq!(findings.len(), 1);
        assert_eq!(
            (findings[0].line, findings[0].column, findings[0].severity),
            (2, 3, "error")
        );
        assert!(check_source("@if(a) x @endif").is_empty());

        let findings =
            check_source("<p>\n{{-- RUSTBLADE-TODO: arithmetic --}}{{ $total + 1 }}\n</p>");
        assert_eq!(findings.len(), 1);
        assert!(
            findings[0]
                .help
                .as_deref()
                .unwrap()
                .contains("RUSTBLADE-TODO"),
            "{findings:?}"
        );
    }

    #[test]
    fn warns_on_unquoted_echoes_and_output_outside_sections() {
        let findings =
            check_source("@datetime(at) <style>@media (x) {}</style> @@escaped(x) a@b(c)");
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("`@datetime(…)`"));

        let findings = check_source("<a href={{ url }}>x</a> <b class=\"{{ c }}\">");
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("unquoted"));

        // Text between tags is not an attribute (a false warning found on real views).
        assert!(check_source("<p>{{ key }}={{ value }}</p> a = {{ b }}").is_empty());
        let findings = check_source("<input\n    value = {!! v !!}>");
        assert_eq!(findings.len(), 1, "{findings:?}");

        let findings =
            check_source("@extends('app')\nlost {{ x }}\n@section('a') kept @endsection\n");
        let lines: Vec<usize> = findings.iter().map(|f| f.line).collect();
        assert_eq!(lines, [2, 2]);
    }

    #[test]
    fn warns_on_js_in_single_quoted_attributes() {
        let source =
            "<button onclick='go(@js(x))'>\n<div x-data='{ v: @js(x) }'>\n<i a='b' c=\"@js(x)\">";
        let lines: Vec<usize> = check_source(source).iter().map(|f| f.line).collect();
        assert_eq!(lines, [1, 2]);
        assert!(check_source(source)[0].message.contains("`@js`"));

        // Double quotes, a closed value, text, `<script>` and `@json` are fine.
        let fine = "<b onclick=\"go(@js(x))\"> <i title='a' x=\"@js(x)\"> it's @js(x) <script>let v = @js(x);</script> <p data-v='@json(x)'>";
        assert!(check_source(fine).is_empty(), "{:?}", check_source(fine));
    }

    #[test]
    fn reports_every_error_and_knows_the_projects_directives() {
        let source = "{{ }}\n@if(a +)\nx\n@endif\n@endforeach\n";
        let lines: Vec<usize> = check_source(source).iter().map(|f| f.line).collect();
        assert_eq!(lines, [1, 2, 5]);

        // Unregistered, `@title(…)` looks like a custom directive printed as text, and
        // `@disk(…)` … `@enddisk` too; registered, they are directives.
        let source = "@title('News')\n@disk('local')\nyes\n@enddisk\n";
        assert_eq!(check_source(source).len(), 2);
        let mut custom = CustomDirectives::new();
        custom
            .insert("title", rustblade_core::directives::CustomKind::Output)
            .unwrap();
        custom
            .insert("disk", rustblade_core::directives::CustomKind::Condition)
            .unwrap();
        assert!(check_source_with(source, &custom).is_empty());
        // A condition's block must close.
        let findings = check_source_with("@disk('local')\nyes\n", &custom);
        assert_eq!(
            findings[0].message,
            "`@disk` is never closed: expected `@enddisk`"
        );
    }
}
