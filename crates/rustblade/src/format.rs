//! The `format(spec, args…)` helper: Rust's `format!` at render time (decision D-10).
//!
//! It supports the format-spec grammar of `std::fmt`, except for named and inline arguments,
//! `width$`/`.*` parameters and `{:?}`:
//!
//! ```text
//! {[index][:[[fill]align][sign]['#']['0'][width]['.' precision][type]]}    type: x X o b e E
//! ```
//!
//! The value itself is always formatted by std (`format!` with the same flags and the
//! precision), so digits, rounding and prefixes are Rust's. Width, fill and alignment are then
//! applied as `std::fmt::Formatter` applies them. `tests/format.rs` compares the result with
//! `format!` for every supported form.

use rustblade_core::Value;

/// The widest width and largest precision accepted, so one call can't allocate without bound.
const MAX: usize = 1000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Display,
    LowerHex,
    UpperHex,
    Octal,
    Binary,
    LowerExp,
    UpperExp,
}

struct Spec {
    index: Option<usize>,
    fill: char,
    align: Option<Align>,
    plus: bool,
    alternate: bool,
    zero: bool,
    width: Option<usize>,
    precision: Option<usize>,
    kind: Kind,
}

enum Piece {
    Text(String),
    Arg(Spec),
}

fn number(chars: &[char], pos: &mut usize) -> Option<usize> {
    let start = *pos;
    while *pos < chars.len() && chars[*pos].is_ascii_digit() {
        *pos += 1;
    }
    if *pos == start {
        return None;
    }
    chars[start..*pos].iter().collect::<String>().parse().ok()
}

fn parse_spec(inner: &str) -> Result<Spec, String> {
    let (argument, spec) = inner.split_once(':').unwrap_or((inner, ""));
    let index = match argument {
        "" => None,
        digits if digits.bytes().all(|b| b.is_ascii_digit()) => Some(
            digits
                .parse()
                .map_err(|_| format!("`{{{inner}}}`: bad index"))?,
        ),
        name => {
            return Err(format!(
                "`{{{inner}}}`: named arguments aren't supported; pass the value positionally, as in `format(\"{{}}\", {name})`"
            ));
        }
    };
    let chars: Vec<char> = spec.chars().collect();
    let mut pos = 0;
    let align_of = |c: char| match c {
        '<' => Some(Align::Left),
        '^' => Some(Align::Center),
        '>' => Some(Align::Right),
        _ => None,
    };
    let (mut fill, mut align) = (' ', None);
    if chars.len() >= 2 && align_of(chars[1]).is_some() {
        fill = chars[0];
        align = align_of(chars[1]);
        pos = 2;
    } else if let Some(first) = chars.first().copied().and_then(align_of) {
        align = Some(first);
        pos = 1;
    }
    let mut plus = false;
    if chars.get(pos) == Some(&'+') {
        plus = true;
        pos += 1;
    } else if chars.get(pos) == Some(&'-') {
        pos += 1; // accepted and unused, as in std
    }
    let alternate = chars.get(pos) == Some(&'#');
    if alternate {
        pos += 1;
    }
    // `0` is the zero flag unless it starts a width such as `05`... which std also reads as the
    // flag followed by the width `5`.
    let zero = chars.get(pos) == Some(&'0');
    if zero {
        pos += 1;
    }
    let width = number(&chars, &mut pos);
    if chars.get(pos) == Some(&'$') {
        return Err(format!(
            "`{{{inner}}}`: `width$` parameters aren't supported"
        ));
    }
    let mut precision = None;
    if chars.get(pos) == Some(&'.') {
        pos += 1;
        if chars.get(pos) == Some(&'*') {
            return Err(format!("`{{{inner}}}`: `.*` precision isn't supported"));
        }
        precision = Some(
            number(&chars, &mut pos)
                .ok_or_else(|| format!("`{{{inner}}}`: expected a precision after `.`"))?,
        );
        if chars.get(pos) == Some(&'$') {
            return Err(format!("`{{{inner}}}`: `.N$` parameters aren't supported"));
        }
    }
    let rest: String = chars[pos..].iter().collect();
    let kind = match rest.as_str() {
        "" => Kind::Display,
        "x" => Kind::LowerHex,
        "X" => Kind::UpperHex,
        "o" => Kind::Octal,
        "b" => Kind::Binary,
        "e" => Kind::LowerExp,
        "E" => Kind::UpperExp,
        "?" | "x?" | "X?" | "#?" => {
            return Err(format!(
                "`{{{inner}}}`: `Debug` formatting (`?`) isn't supported"
            ));
        }
        other => return Err(format!("`{{{inner}}}`: unknown format type `{other}`")),
    };
    if width.is_some_and(|width| width > MAX) || precision.is_some_and(|p| p > MAX) {
        return Err(format!(
            "`{{{inner}}}`: width and precision are limited to {MAX}"
        ));
    }
    Ok(Spec {
        index,
        fill,
        align,
        plus,
        alternate,
        zero,
        width,
        precision,
        kind,
    })
}

fn parse(spec: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut chars = spec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                text.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                text.push('}');
            }
            '{' => {
                let mut inner = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => inner.push(c),
                        None => return Err("an unclosed `{` in the format string".to_owned()),
                    }
                }
                if !text.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(Piece::Arg(parse_spec(inner.trim_matches(' '))?));
            }
            '}' => {
                return Err(
                    "an unmatched `}` in the format string; write `}}` for a literal brace"
                        .to_owned(),
                );
            }
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    Ok(pieces)
}

/// The value formatted by std with the spec's flags and precision, before padding. Returns the
/// text and whether it is numeric (numbers align right and take the zero flag).
#[allow(clippy::too_many_lines)]
fn body(value: &Value, spec: &Spec) -> Result<(String, bool), String> {
    let (plus, alt, precision) = (spec.plus, spec.alternate, spec.precision);
    let no = |what: &str| -> Result<(String, bool), String> {
        Err(format!(
            "{} can't be formatted with `{what}`",
            match value {
                Value::Int(_) => "an i64",
                Value::Float(_) => "an f64",
                Value::Str(_) => "a str",
                Value::Bool(_) => "a bool",
                Value::Null => "null",
                _ => "this value",
            }
        ))
    };
    Ok(match (value, spec.kind) {
        // Integers: precision is ignored, as in std.
        (Value::Int(v), Kind::Display) => (
            if plus {
                format!("{v:+}")
            } else {
                format!("{v}")
            },
            true,
        ),
        (Value::Int(v), Kind::LowerHex) => (
            match (plus, alt) {
                (false, false) => format!("{v:x}"),
                (false, true) => format!("{v:#x}"),
                (true, false) => format!("{v:+x}"),
                (true, true) => format!("{v:+#x}"),
            },
            true,
        ),
        (Value::Int(v), Kind::UpperHex) => (
            match (plus, alt) {
                (false, false) => format!("{v:X}"),
                (false, true) => format!("{v:#X}"),
                (true, false) => format!("{v:+X}"),
                (true, true) => format!("{v:+#X}"),
            },
            true,
        ),
        (Value::Int(v), Kind::Octal) => (
            match (plus, alt) {
                (false, false) => format!("{v:o}"),
                (false, true) => format!("{v:#o}"),
                (true, false) => format!("{v:+o}"),
                (true, true) => format!("{v:+#o}"),
            },
            true,
        ),
        (Value::Int(v), Kind::Binary) => (
            match (plus, alt) {
                (false, false) => format!("{v:b}"),
                (false, true) => format!("{v:#b}"),
                (true, false) => format!("{v:+b}"),
                (true, true) => format!("{v:+#b}"),
            },
            true,
        ),
        (Value::Int(v), Kind::LowerExp) => (
            match (plus, precision) {
                (false, None) => format!("{v:e}"),
                (true, None) => format!("{v:+e}"),
                (false, Some(p)) => format!("{v:.p$e}"),
                (true, Some(p)) => format!("{v:+.p$e}"),
            },
            true,
        ),
        (Value::Int(v), Kind::UpperExp) => (
            match (plus, precision) {
                (false, None) => format!("{v:E}"),
                (true, None) => format!("{v:+E}"),
                (false, Some(p)) => format!("{v:.p$E}"),
                (true, Some(p)) => format!("{v:+.p$E}"),
            },
            true,
        ),
        (Value::Float(v), Kind::Display) => (
            match (plus, precision) {
                (false, None) => format!("{v}"),
                (true, None) => format!("{v:+}"),
                (false, Some(p)) => format!("{v:.p$}"),
                (true, Some(p)) => format!("{v:+.p$}"),
            },
            true,
        ),
        (Value::Float(v), Kind::LowerExp) => (
            match (plus, precision) {
                (false, None) => format!("{v:e}"),
                (true, None) => format!("{v:+e}"),
                (false, Some(p)) => format!("{v:.p$e}"),
                (true, Some(p)) => format!("{v:+.p$e}"),
            },
            true,
        ),
        (Value::Float(v), Kind::UpperExp) => (
            match (plus, precision) {
                (false, None) => format!("{v:E}"),
                (true, None) => format!("{v:+E}"),
                (false, Some(p)) => format!("{v:.p$E}"),
                (true, Some(p)) => format!("{v:+.p$E}"),
            },
            true,
        ),
        // `str` and `bool`: precision truncates to that many characters.
        (Value::Str(v), Kind::Display) => (
            match precision {
                None => v.to_string(),
                Some(p) => format!("{v:.p$}"),
            },
            false,
        ),
        (Value::Bool(v), Kind::Display) => (
            match precision {
                None => format!("{v}"),
                Some(p) => format!("{v:.p$}"),
            },
            false,
        ),
        (Value::Null, _) => {
            return Err(
                "null can't be formatted; Rust has no null (give a default with `??`)".to_owned(),
            );
        }
        (_, Kind::Display) => no("{}")?,
        (_, Kind::LowerHex) => no("{:x}")?,
        (_, Kind::UpperHex) => no("{:X}")?,
        (_, Kind::Octal) => no("{:o}")?,
        (_, Kind::Binary) => no("{:b}")?,
        (_, Kind::LowerExp) => no("{:e}")?,
        (_, Kind::UpperExp) => no("{:E}")?,
    })
}

/// Pads `body` to the spec's width, as `std::fmt::Formatter` does.
fn pad(body: String, numeric: bool, spec: &Spec) -> String {
    let Some(width) = spec.width else {
        return body;
    };
    let len = body.chars().count();
    if len >= width {
        return body;
    }
    let missing = width - len;
    // Sign-aware zero padding: zeros after the sign and any `0x` prefix; fill and alignment
    // are ignored. std zero-pads NaN and infinity too (`00000NaN`).
    if spec.zero && numeric {
        let mut split = 0;
        if body.starts_with(['+', '-']) {
            split = 1;
        }
        if spec.alternate && body[split..].starts_with(['0']) && body.len() > split + 1 {
            let marker = body.as_bytes()[split + 1];
            if matches!(marker, b'x' | b'X' | b'o' | b'b') {
                split += 2;
            }
        }
        let mut out = String::with_capacity(body.len() + missing);
        out.push_str(&body[..split]);
        out.extend(std::iter::repeat_n('0', missing));
        out.push_str(&body[split..]);
        return out;
    }
    let align = spec
        .align
        .unwrap_or(if numeric { Align::Right } else { Align::Left });
    let (before, after) = match align {
        Align::Left => (0, missing),
        Align::Right => (missing, 0),
        Align::Center => (missing / 2, missing - missing / 2),
    };
    let mut out = String::with_capacity(body.len() + missing * spec.fill.len_utf8());
    out.extend(std::iter::repeat_n(spec.fill, before));
    out.push_str(&body);
    out.extend(std::iter::repeat_n(spec.fill, after));
    out
}

/// `format(spec, args…)`.
pub(crate) fn helper(args: &[Value]) -> Result<Value, String> {
    let Some(Value::Str(spec)) = args.first() else {
        return Err(
            "`format` expects a format string first, as in `format(\"{:.2}\", price)`".to_owned(),
        );
    };
    let values = &args[1..];
    let pieces = parse(spec)?;
    let mut out = String::new();
    let mut next = 0;
    let mut used = vec![false; values.len()];
    for piece in &pieces {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Arg(spec) => {
                let index = spec.index.unwrap_or_else(|| {
                    next += 1;
                    next - 1
                });
                let value = values.get(index).ok_or_else(|| {
                    format!(
                        "the format string refers to argument {index}, but there {} {}",
                        if values.len() == 1 { "is" } else { "are" },
                        values.len()
                    )
                })?;
                used[index] = true;
                let (body, numeric) = body(value, spec)?;
                out.push_str(&pad(body, numeric, spec));
            }
        }
    }
    // As `format!` refuses to compile with an unused argument.
    if let Some(unused) = used.iter().position(|used| !used) {
        return Err(format!(
            "argument {unused} is never used in the format string"
        ));
    }
    Ok(Value::from(out))
}
