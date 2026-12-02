//! Source spans, line/column lookup and diagnostics.

use std::fmt;

/// A byte range `start..end` in a template's source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    /// Offset of the first byte.
    pub start: usize,
    /// Offset one past the last byte.
    pub end: usize,
}

impl Span {
    /// Creates a span from `start` to `end`.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// The span covering both `self` and `other`.
    #[must_use]
    pub fn join(self, other: Self) -> Self {
        Self::new(self.start.min(other.start), self.end.max(other.end))
    }

    /// The number of bytes covered.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Whether the span covers no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A 1-based line and column. Columns count Unicode scalar values, not bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Location {
    /// The line, counting from 1.
    pub line: usize,
    /// The column, counting from 1, in characters.
    pub column: usize,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// Finds the line and column of a byte offset. Offsets past the end, or inside a multi-byte
/// character, are moved back to the nearest character boundary.
#[must_use]
pub fn locate(source: &str, offset: usize) -> Location {
    let mut offset = offset.min(source.len());
    while !source.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &source[..offset];
    let line = before.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    let column = source[line_start..offset].chars().count() + 1;
    Location { line, column }
}

/// The text of a 1-based line, without its line ending. Returns `""` for a line that doesn't
/// exist.
#[must_use]
pub fn line_text(source: &str, line: usize) -> &str {
    source
        .split('\n')
        .nth(line.saturating_sub(1))
        .map_or("", |text| text.strip_suffix('\r').unwrap_or(text))
}

/// Which stage produced a diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DiagnosticKind {
    /// The template isn't valid syntax.
    Syntax,
    /// The template is valid but failed while rendering, such as an undefined variable.
    Render,
}

/// An error at a position in a template's source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// The stage that failed.
    pub kind: DiagnosticKind,
    /// What went wrong, as one sentence without a trailing period.
    pub message: String,
    /// Where in the source.
    pub span: Span,
    /// An optional suggestion for fixing the error.
    pub help: Option<String>,
}

impl Diagnostic {
    /// A syntax error.
    #[must_use]
    pub fn syntax(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: DiagnosticKind::Syntax,
            message: message.into(),
            span,
            help: None,
        }
    }

    /// A render-time error.
    #[must_use]
    pub fn render(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: DiagnosticKind::Render,
            message: message.into(),
            span,
            help: None,
        }
    }

    /// Adds a suggestion.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locates_lines_and_character_columns() {
        let source = "ab\ncé{{ x }}\n";
        assert_eq!(locate(source, 0), Location { line: 1, column: 1 });
        assert_eq!(locate(source, 3), Location { line: 2, column: 1 });
        // `é` is two bytes but one column.
        let brace = source.find("{{").unwrap();
        assert_eq!(locate(source, brace), Location { line: 2, column: 3 });
    }

    #[test]
    fn offsets_past_the_end_or_inside_characters_are_clamped() {
        let source = "é";
        assert_eq!(locate(source, 1), Location { line: 1, column: 1 });
        assert_eq!(locate(source, 99), Location { line: 1, column: 2 });
    }

    #[test]
    fn line_text_strips_carriage_returns() {
        let source = "one\r\ntwo";
        assert_eq!(line_text(source, 1), "one");
        assert_eq!(line_text(source, 2), "two");
        assert_eq!(line_text(source, 3), "");
    }
}
