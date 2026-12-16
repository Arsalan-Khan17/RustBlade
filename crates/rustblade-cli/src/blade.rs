//! Scans Laravel `.blade.php` templates, following Blade's own rules rather than RustBlade's.

/// A byte range in a template.
pub(crate) type Range = std::ops::Range<usize>;

/// A piece of a Blade template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// Text, including `@@` and `@{{ }}` escapes, which RustBlade reads the same way.
    Text(Range),
    /// `{{ … }}` or `{!! … !!}`; `inner` is the PHP expression.
    Echo {
        raw: bool,
        inner: Range,
        span: Range,
    },
    /// `{{-- … --}}`.
    Comment(Range),
    /// `@name` or `@name(args)`.
    Directive {
        name: String,
        args: Option<Range>,
        span: Range,
    },
    /// `@php … @endphp`, `@php(…)` or `<?php … ?>`: PHP that RustBlade can't run.
    Php(Range),
    /// `@verbatim … @endverbatim`, copied as is.
    Verbatim(Range),
    /// A component or slot tag, `<x-…>` or `</x-…>`.
    Tag {
        name: String,
        closing: bool,
        span: Range,
    },
}

/// Blade's built-in directives, from the `compile…` methods of Laravel's `BladeCompiler` and its
/// concerns (`laravel/framework`, `src/Illuminate/View/Compilers`). Blade looks them up with
/// PHP's case-insensitive `method_exists`, so they are matched case-insensitively.
const BUILT_IN: &[&str] = &[
    "append",
    "auth",
    "aware",
    "break",
    "can",
    "canany",
    "cannot",
    "case",
    "checked",
    "choice",
    "class",
    "component",
    "componentfirst",
    "context",
    "continue",
    "csrf",
    "dd",
    "default",
    "disabled",
    "dump",
    "each",
    "else",
    "elseauth",
    "elseguest",
    "elsepush",
    "elsepushif",
    "elsecan",
    "elsecanany",
    "elsecannot",
    "elseif",
    "empty",
    "endauth",
    "endcomponent",
    "endcomponentfirst",
    "endempty",
    "endenv",
    "endguest",
    "endisset",
    "endproduction",
    "endpushif",
    "endslot",
    "endswitch",
    "endcan",
    "endcanany",
    "endcannot",
    "endcontext",
    "enderror",
    "endfor",
    "endforeach",
    "endforelse",
    "endfragment",
    "endif",
    "endlang",
    "endprepend",
    "endprependonce",
    "endpush",
    "endpushonce",
    "endsection",
    "endsession",
    "endunless",
    "endwhile",
    "env",
    "error",
    "extends",
    "extendsfirst",
    "fonts",
    "for",
    "foreach",
    "forelse",
    "fragment",
    "guest",
    "hassection",
    "hasstack",
    "if",
    "include",
    "includefirst",
    "includeif",
    "includeisolated",
    "includeunless",
    "includewhen",
    "inject",
    "isset",
    "js",
    "json",
    "lang",
    "method",
    "once",
    "overwrite",
    "parent",
    "php",
    "prepend",
    "prependonce",
    "production",
    "props",
    "push",
    "pushif",
    "pushonce",
    "readonly",
    "required",
    "section",
    "sectionmissing",
    "selected",
    "session",
    "show",
    "slot",
    "stack",
    "stop",
    "style",
    "switch",
    "unless",
    "unset",
    "use",
    "vite",
    "vitereactrefresh",
    "while",
    "yield",
    "endonce",
    "endphp",
    "verbatim",
    "endverbatim",
];

/// CSS and JavaScript-framework at-rules that look like directives but aren't.
const AT_RULES: &[&str] = &[
    "media",
    "supports",
    "import",
    "charset",
    "layer",
    "container",
    "page",
    "namespace",
    "property",
    "keyframes",
    "font",
    "counter",
    "document",
    "viewport",
    "apply",
    "tailwind",
    "screen",
    "theme",
    "plugin",
    "source",
    "utility",
    "variant",
    "custom",
    "config",
    "starting",
    "scope",
];

pub(crate) fn is_built_in(name: &str) -> bool {
    BUILT_IN.contains(&name.to_ascii_lowercase().as_str())
}

/// Whether an unknown `@word` looks like a custom directive (registered with
/// `Blade::directive`) rather than CSS or an Alpine attribute.
pub(crate) fn looks_like_custom(name: &str, has_args: bool, followed_by_paren: bool) -> bool {
    let lower = name.to_ascii_lowercase();
    if AT_RULES.iter().any(|rule| lower.starts_with(rule)) {
        return false;
    }
    has_args && followed_by_paren
}

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Finds `close` from `start`, skipping PHP strings and balancing brackets. Returns its offset.
fn find_close(source: &str, start: usize, close: &str) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut depth = 0i32;
    let mut pos = start;
    while pos < bytes.len() {
        if depth <= 0 && bytes[pos..].starts_with(close.as_bytes()) {
            return Some(pos);
        }
        match bytes[pos] {
            quote @ (b'\'' | b'"') => {
                pos += 1;
                while pos < bytes.len() && bytes[pos] != quote {
                    if bytes[pos] == b'\\' {
                        pos += 1;
                    }
                    pos += 1;
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ => {}
        }
        pos += 1;
    }
    None
}

/// Scans a template. Unclosed constructs become text, as Blade leaves them.
pub(crate) fn scan(source: &str) -> Vec<Piece> {
    let bytes = source.as_bytes();
    let mut pieces = Vec::new();
    let mut text_start = 0;
    let mut pos = 0;
    let flush = |pieces: &mut Vec<Piece>, from: usize, to: usize| {
        if from < to {
            pieces.push(Piece::Text(from..to));
        }
    };

    while pos < bytes.len() {
        let rest = &source[pos..];
        // Comments and echoes.
        if rest.starts_with("{{--") {
            if let Some(end) = source[pos + 4..].find("--}}") {
                flush(&mut pieces, text_start, pos);
                let end = pos + 4 + end + 4;
                pieces.push(Piece::Comment(pos..end));
                pos = end;
                text_start = pos;
                continue;
            }
        }
        if rest.starts_with("{!!") || rest.starts_with("{{") {
            let raw = rest.starts_with("{!!");
            let (open, close) = if raw { (3, "!!}") } else { (2, "}}") };
            let escaped = pos > 0 && bytes[pos - 1] == b'@';
            if !escaped {
                if let Some(inner_end) = find_close(source, pos + open, close) {
                    flush(&mut pieces, text_start, pos);
                    let end = inner_end + close.len();
                    pieces.push(Piece::Echo {
                        raw,
                        inner: pos + open..inner_end,
                        span: pos..end,
                    });
                    pos = end;
                    text_start = pos;
                    continue;
                }
            }
        }
        // `<?php … ?>`.
        if rest.starts_with("<?php") || rest.starts_with("<?=") {
            let end = source[pos..]
                .find("?>")
                .map_or(bytes.len(), |end| pos + end + 2);
            flush(&mut pieces, text_start, pos);
            pieces.push(Piece::Php(pos..end));
            pos = end;
            text_start = pos;
            continue;
        }
        // Component and slot tags.
        if (rest.starts_with("<x-")
            || rest.starts_with("</x-")
            || rest.starts_with("<x:")
            || rest.starts_with("</x:"))
            && bytes
                .get(pos + if rest.starts_with("</") { 4 } else { 3 })
                .is_some_and(u8::is_ascii_alphabetic)
        {
            let closing = rest.starts_with("</");
            let name_start = pos + if closing { 4 } else { 3 };
            let mut name_end = name_start;
            while name_end < bytes.len()
                && (word_byte(bytes[name_end]) || matches!(bytes[name_end], b'-' | b'.' | b':'))
            {
                name_end += 1;
            }
            if let Some(end) = find_close(source, name_end, ">") {
                flush(&mut pieces, text_start, pos);
                pieces.push(Piece::Tag {
                    name: source[name_start..name_end].to_owned(),
                    closing,
                    span: pos..end + 1,
                });
                pos = end + 1;
                text_start = pos;
                continue;
            }
        }
        // Directives: Blade's `\B@(@?\w+)` rule.
        if bytes[pos] == b'@' && (pos == 0 || !word_byte(bytes[pos - 1])) {
            // `@@name` and `@{{` are escapes: text.
            if bytes.get(pos + 1) == Some(&b'@') {
                let mut end = pos + 2;
                while end < bytes.len() && word_byte(bytes[end]) {
                    end += 1;
                }
                pos = end;
                continue;
            }
            let name_start = pos + 1;
            let mut name_end = name_start;
            while name_end < bytes.len() && word_byte(bytes[name_end]) {
                name_end += 1;
            }
            if name_end > name_start {
                let name = source[name_start..name_end].to_owned();
                let mut open = name_end;
                while open < bytes.len() && matches!(bytes[open], b' ' | b'\t') {
                    open += 1;
                }
                let args = if bytes.get(open) == Some(&b'(') {
                    find_close(source, open + 1, ")").map(|close| (open + 1..close, close + 1))
                } else {
                    None
                };
                let lower = name.to_ascii_lowercase();
                if lower == "verbatim" {
                    if let Some(end) = source[name_end..].find("@endverbatim") {
                        flush(&mut pieces, text_start, pos);
                        let end = name_end + end + "@endverbatim".len();
                        pieces.push(Piece::Verbatim(pos..end));
                        pos = end;
                        text_start = pos;
                        continue;
                    }
                }
                if lower == "php" && args.is_none() {
                    let end = source[name_end..]
                        .find("@endphp")
                        .map_or(bytes.len(), |end| name_end + end + "@endphp".len());
                    flush(&mut pieces, text_start, pos);
                    pieces.push(Piece::Php(pos..end));
                    pos = end;
                    text_start = pos;
                    continue;
                }
                flush(&mut pieces, text_start, pos);
                let (args, end) = match args {
                    Some((range, end)) => (Some(range), end),
                    None => (None, name_end),
                };
                pieces.push(Piece::Directive {
                    name,
                    args,
                    span: pos..end,
                });
                pos = end;
                text_start = pos;
                continue;
            }
        }
        pos += source[pos..].chars().next().map_or(1, char::len_utf8);
    }
    flush(&mut pieces, text_start, bytes.len());
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(source: &str) -> Vec<String> {
        scan(source)
            .into_iter()
            .map(|piece| match piece {
                Piece::Text(range) => format!("text:{}", &source[range]),
                Piece::Echo { raw, inner, .. } => format!(
                    "{}:{}",
                    if raw { "raw" } else { "echo" },
                    source[inner].trim()
                ),
                Piece::Comment(_) => "comment".to_owned(),
                Piece::Directive { name, args, .. } => {
                    format!(
                        "@{name}{}",
                        args.map(|args| format!("({})", &source[args]))
                            .unwrap_or_default()
                    )
                }
                Piece::Php(range) => format!("php:{}", &source[range]),
                Piece::Verbatim(_) => "verbatim".to_owned(),
                Piece::Tag { name, closing, .. } => {
                    format!("{}{name}", if closing { "/" } else { "<" })
                }
            })
            .collect()
    }

    #[test]
    fn scans_blade() {
        assert_eq!(
            shape(
                "<p>{{ $user->name }}</p>{!! $html !!}{{-- c --}}@if ($a && strlen(')') > 0) x @endif"
            ),
            [
                "text:<p>",
                "echo:$user->name",
                "text:</p>",
                "raw:$html",
                "comment",
                "@if($a && strlen(')') > 0)",
                "text: x ",
                "@endif",
            ]
        );
    }

    #[test]
    fn php_verbatim_escapes_and_tags() {
        assert_eq!(
            shape(
                "@php $x = 1; @endphp<?php echo 1 ?>@verbatim {{ x }} @endverbatim @@if @{{ y }} me@x.com <x-alert :type=\"$t\">s</x-alert>"
            ),
            [
                "php:@php $x = 1; @endphp",
                "php:<?php echo 1 ?>",
                "verbatim",
                "text: @@if @{{ y }} me@x.com ",
                "<alert",
                "text:s",
                "/alert",
            ]
        );
    }

    #[test]
    fn built_ins_and_custom_directives() {
        assert!(is_built_in("foreach") && is_built_in("endPushOnce") && is_built_in("IF"));
        assert!(!is_built_in("datetime"));
        assert!(looks_like_custom("datetime", true, true));
        assert!(!looks_like_custom("media", true, true));
        assert!(!looks_like_custom("click", false, false));
    }
}
