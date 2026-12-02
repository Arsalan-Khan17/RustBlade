//! `rustblade check`: parses `.blade.rs` templates.

use std::io;
use std::path::Path;

use rustblade_core::ast::Node;
use rustblade_core::diagnostics::locate;
use rustblade_core::lexer::{TokenKind, tokenize};
use rustblade_core::parser::parse;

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

/// Checks one template's source. `file` is left empty.
#[must_use]
pub fn check_source(source: &str) -> Vec<Finding> {
    let nodes = match parse(source) {
        Ok(nodes) => nodes,
        Err(error) => {
            return vec![finding(
                source,
                error.span.start,
                "error",
                error.message,
                error.help,
            )];
        }
    };
    let mut findings = Vec::new();

    // `<a href={{ url }}>`: escaping makes an echo safe only inside a quoted attribute value.
    if let Ok(tokens) = tokenize(source) {
        for token in tokens {
            if matches!(token.kind, TokenKind::Echo | TokenKind::RawEcho)
                && source[..token.span.start]
                    .trim_end_matches([' ', '\t'])
                    .ends_with('=')
            {
                findings.push(finding(
                    source,
                    token.span.start,
                    "warning",
                    "an echo as an unquoted attribute value".to_owned(),
                    Some("quote the value: `attr=\"{{ … }}\"`; unquoted, a space in the value starts a new attribute (docs/SECURITY.md)".to_owned()),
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
                "output outside a section in a template that uses `@extends` is discarded"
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
    let files = find(root, ".blade.rs")?;
    let mut findings = Vec::new();
    for path in &files {
        let source = std::fs::read_to_string(path)?;
        for mut item in check_source(&source) {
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
    }

    #[test]
    fn warns_on_unquoted_echoes_and_discarded_output() {
        let findings =
            check_source("@datetime(at) <style>@media (x) {}</style> @@escaped(x) a@b(c)");
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("`@datetime(…)`"));

        let findings = check_source("<a href={{ url }}>x</a> <b class=\"{{ c }}\">");
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("unquoted"));

        let findings =
            check_source("@extends('app')\nlost {{ x }}\n@section('a') kept @endsection\n");
        let lines: Vec<usize> = findings.iter().map(|f| f.line).collect();
        assert_eq!(lines, [2, 2]);
    }
}
