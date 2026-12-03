//! Converts one `.blade.php` template to `.blade.rs`, and records what needs manual work.
//!
//! The rule: convert only what has an exact RustBlade equivalent. Everything else is kept
//! verbatim, preceded by a `{{-- RUSTBLADE-TODO: … --}}` comment and reported, so nothing is
//! silently dropped. `rustblade check` then points at what is left.

use crate::blade::{Piece, Range, is_built_in, looks_like_custom, scan};
use crate::php::{split_arguments, take_warnings, translate, translate_arguments, translate_css};

/// How much attention an item needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Not converted: needs manual work.
    Manual,
    /// Converted, but check it: it behaves differently or may be a custom directive.
    Warning,
}

/// One finding in a template.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Issue {
    /// 1-based line.
    pub line: usize,
    /// 1-based column, in characters.
    pub column: usize,
    /// Manual work or a warning.
    pub severity: Severity,
    /// The construct as written, shortened.
    pub construct: String,
    /// What to do about it.
    pub message: String,
}

/// A view a template refers to by a literal name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// `view` for `@include`/`@extends`, `component` for `<x-…>`.
    pub kind: &'static str,
    /// The name as written.
    pub name: String,
    /// Where it is referenced.
    pub line: usize,
    /// The column.
    pub column: usize,
}

/// The result of migrating one template.
#[derive(Clone, Debug)]
pub struct Migration {
    /// The `.blade.rs` text.
    pub output: String,
    /// What needs attention.
    pub issues: Vec<Issue>,
    /// Constructs converted (echoes, directives, tags).
    pub converted: usize,
    /// Views and components referenced by literal name, for the missing-template check.
    pub references: Vec<Reference>,
}

/// RustBlade's (case-sensitive) spelling of directives that need no change but their case.
fn canonical(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "else" => "else",
        "endif" => "endif",
        "endunless" => "endunless",
        "endisset" => "endisset",
        "endempty" => "endempty",
        "endswitch" => "endswitch",
        "default" => "default",
        "endforeach" => "endforeach",
        "endforelse" => "endforelse",
        "empty" => "empty",
        "break" => "break",
        "continue" => "continue",
        "endsection" => "endsection",
        "show" => "show",
        "parent" => "parent",
        "endpush" => "endpush",
        "endprepend" => "endprepend",
        "endpushonce" => "endPushOnce",
        "endprependonce" => "endPrependOnce",
        "endpushif" => "endPushIf",
        "once" => "once",
        "endonce" => "endonce",
        "csrf" => "csrf",
        "endfragment" => "endfragment",
        "enderror" => "enderror",
        "endsession" => "endsession",
        _ => return None,
    })
}

/// RustBlade's spelling of directives whose arguments are translated.
fn with_arguments(lower: &str) -> Option<(&'static str, usize, usize)> {
    // (name, minimum arguments, maximum arguments)
    Some(match lower {
        "if" => ("if", 1, 1),
        "elseif" => ("elseif", 1, 1),
        "unless" => ("unless", 1, 1),
        "isset" => ("isset", 1, 1),
        "empty" => ("empty", 1, 1),
        "switch" => ("switch", 1, 1),
        "case" => ("case", 1, 1),
        "break" => ("break", 1, 1),
        "continue" => ("continue", 1, 1),
        "checked" => ("checked", 1, 1),
        "selected" => ("selected", 1, 1),
        "disabled" => ("disabled", 1, 1),
        "readonly" => ("readonly", 1, 1),
        "required" => ("required", 1, 1),
        "json" => ("json", 1, 1),
        "js" => ("js", 1, 1),
        "method" => ("method", 1, 1),
        "stack" => ("stack", 1, 1),
        "yield" => ("yield", 1, 2),
        "section" => ("section", 1, 2),
        "extends" => ("extends", 1, 2),
        "include" => ("include", 1, 2),
        "includeif" => ("includeIf", 1, 2),
        "includewhen" => ("includeWhen", 2, 3),
        "includeunless" => ("includeUnless", 2, 3),
        "includefirst" => ("includeFirst", 1, 2),
        "push" => ("push", 1, 1),
        "prepend" => ("prepend", 1, 1),
        "pushonce" => ("pushOnce", 1, 2),
        "prependonce" => ("prependOnce", 1, 2),
        "pushif" => ("pushIf", 2, 2),
        "hassection" => ("hasSection", 1, 1),
        "sectionmissing" => ("sectionMissing", 1, 1),
        "fragment" => ("fragment", 1, 1),
        "error" => ("error", 1, 2),
        "session" => ("session", 1, 1),
        "vite" => ("vite", 1, 8),
        _ => return None,
    })
}

/// Why a Blade directive has no RustBlade equivalent.
fn unsupported(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "for" | "endfor" | "while" | "endwhile" => {
            "RustBlade has no `@for` or `@while` (templates can't loop without bound); loop over a list from Rust with `@foreach`"
        }
        "php" | "endphp" | "unset" | "inject" | "use" => {
            "this runs PHP, which RustBlade can't; move the logic to Rust and pass the result in the context"
        }
        "auth" | "endauth" | "guest" | "endguest" | "elseauth" | "elseguest" | "can" | "endcan"
        | "cannot" | "endcannot" | "canany" | "endcanany" | "elsecan" | "elsecannot"
        | "elsecanany" => {
            "authorization directives aren't supported; compute a boolean in Rust and use `@if`"
        }
        "env" | "endenv" | "production" | "endproduction" => {
            "environment directives aren't supported yet; pass a flag from Rust and use `@if`"
        }
        "lang" | "endlang" | "choice" => {
            "translation directives aren't supported yet; translate in Rust or register a helper"
        }
        "dd" | "dump" => "debugging directives aren't supported; remove them",
        "each" => "`@each` isn't supported yet; use `@foreach` with `@include`",
        "stop" | "append" | "overwrite" => {
            "this section form isn't supported yet; use `@section … @endsection` with `@parent`"
        }
        "component" | "endcomponent" | "componentfirst" | "endcomponentfirst" | "slot"
        | "endslot" => {
            "directive-style components aren't supported; use `<x-…>` components and `<x-slot>`"
        }
        "includeisolated" | "extendsfirst" | "context" | "endcontext" | "hasstack" | "elsepush"
        | "elsepushif" | "fonts" | "aware" | "props" | "class" | "style" | "foreach"
        | "forelse" | "verbatim" | "endverbatim" | "vitereactrefresh" => {
            // `aware`/`props`/`class`/`style`/`foreach`/`forelse`/`vitereactrefresh` are handled
            // before this table; the rest aren't supported.
            "this directive isn't supported in RustBlade yet"
        }
        _ => return None,
    })
}

struct Migrator<'a> {
    source: &'a str,
    output: String,
    issues: Vec<Issue>,
    converted: usize,
    references: Vec<Reference>,
}

fn shorten(text: &str) -> String {
    let single_line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.chars().count() > 60 {
        format!("{}…", single_line.chars().take(59).collect::<String>())
    } else {
        single_line
    }
}

/// `'literal'` → `literal`, for view names.
fn literal(text: &str) -> Option<String> {
    let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
    (!inner.contains(['\'', '\\'])).then(|| inner.to_owned())
}

impl Migrator<'_> {
    fn location(&self, offset: usize) -> (usize, usize) {
        let location = rustblade_core::diagnostics::locate(self.source, offset);
        (location.line, location.column)
    }

    fn issue(&mut self, at: &Range, severity: Severity, message: impl Into<String>) {
        let (line, column) = self.location(at.start);
        self.issues.push(Issue {
            line,
            column,
            severity,
            construct: shorten(&self.source[at.clone()]),
            message: message.into(),
        });
    }

    /// Keeps the original text, marked, and reports it.
    fn manual(&mut self, at: &Range, reason: &str) {
        self.issue(at, Severity::Manual, reason);
        self.output.push_str("{{-- RUSTBLADE-TODO: ");
        self.output.push_str(&reason.replace("--}}", "-- }}"));
        self.output.push_str(" --}}");
        self.output.push_str(&self.source[at.clone()]);
    }

    fn reference(&mut self, kind: &'static str, name: String, at: &Range) {
        let (line, column) = self.location(at.start);
        self.references.push(Reference {
            kind,
            name,
            line,
            column,
        });
    }

    fn run(&mut self, pieces: Vec<Piece>) {
        take_warnings();
        for piece in pieces {
            match piece {
                Piece::Text(range) | Piece::Comment(range) | Piece::Verbatim(range) => {
                    self.output.push_str(&self.source[range]);
                }
                Piece::Php(range) => self.manual(
                    &range,
                    "PHP code can't run in RustBlade; move the logic to Rust and pass the result in the context",
                ),
                Piece::Echo { raw, inner, span } => match translate(&self.source[inner]) {
                    Ok(expr) => {
                        self.converted += 1;
                        self.translation_warnings(&span);
                        if raw {
                            self.output.push_str(&format!("{{!! {expr} !!}}"));
                            self.issue(
                                &span,
                                Severity::Warning,
                                "raw output: RustBlade prints only trusted HTML here (`Html::trusted` in Rust); a plain string is an error (decision D-1)",
                            );
                        } else {
                            self.output.push_str(&format!("{{{{ {expr} }}}}"));
                        }
                    }
                    Err(reason) => {
                        take_warnings();
                        self.manual(&span, &reason);
                    }
                },
                Piece::Tag {
                    name,
                    closing,
                    span,
                } => self.tag(&name, closing, &span),
                Piece::Directive { name, args, span } => self.directive(&name, args, &span),
            }
        }
    }

    fn directive(&mut self, name: &str, args: Option<Range>, span: &Range) {
        let lower = name.to_ascii_lowercase();
        let args_text = args.clone().map(|range| &self.source[range]);

        if !is_built_in(&lower) {
            let followed_by_paren = self.source[span.start + 1 + name.len()..].starts_with('(');
            if looks_like_custom(name, args.is_some(), followed_by_paren) {
                self.issue(
                    span,
                    Severity::Warning,
                    format!(
                        "`@{name}` isn't a Blade directive: if it is a custom directive (`Blade::directive`), RustBlade will print it as text; replace it with a helper or a component"
                    ),
                );
            }
            self.output.push_str(&self.source[span.clone()]);
            return;
        }

        let result: Result<String, String> = match (lower.as_str(), args_text) {
            ("foreach" | "forelse", Some(args)) => {
                let canonical = if lower == "foreach" {
                    "foreach"
                } else {
                    "forelse"
                };
                foreach_head(args).map(|head| format!("@{canonical}({head})"))
            }
            ("class" | "style", Some(args)) => {
                translate_css(args).map(|map| format!("@{lower}({map})"))
            }
            ("props" | "aware", Some(args)) => props(args).map(|list| format!("@{lower}({list})")),
            ("vitereactrefresh", None) => Ok("{!! vite_react_refresh() !!}".to_owned()),
            ("isset", Some(args)) if split_arguments(args).is_ok_and(|parts| parts.len() > 1) => {
                Err("`@isset` with several values: RustBlade takes one; nest `@isset`s".to_owned())
            }
            ("json", Some(args)) if split_arguments(args).is_ok_and(|parts| parts.len() > 1) => {
                Err("`@json` options (flags, depth) aren't supported".to_owned())
            }
            (lower_name, Some(args)) if with_arguments(lower_name).is_some() => {
                let (canonical, min, max) = with_arguments(lower_name).expect("checked");
                translate_arguments(args).and_then(|translated| {
                    if !(min..=max).contains(&translated.len()) {
                        return Err(format!(
                            "`@{canonical}` takes {min} to {max} arguments in RustBlade, not {}",
                            translated.len()
                        ));
                    }
                    if matches!(canonical, "extends" | "include" | "includeIf") {
                        if let Some(view) = literal(&translated[0]) {
                            self.reference("view", view, span);
                        }
                    }
                    Ok(format!("@{canonical}({})", translated.join(", ")))
                })
            }
            (lower_name, None) if canonical(lower_name).is_some() => {
                Ok(format!("@{}", canonical(lower_name).expect("checked")))
            }
            (lower_name, _) => Err(unsupported(lower_name).map_or_else(
                || format!("`@{name}` isn't supported in this form"),
                str::to_owned,
            )),
        };

        match result {
            Ok(text) => {
                self.converted += 1;
                self.output.push_str(&text);
                self.translation_warnings(span);
            }
            Err(reason) => {
                take_warnings();
                self.manual(span, &reason);
            }
        }
    }

    fn tag(&mut self, name: &str, closing: bool, span: &Range) {
        if !closing && name != "slot" && !name.starts_with("slot:") && name != "dynamic-component" {
            self.reference("component", name.to_owned(), span);
        }
        let text = &self.source[span.clone()];
        match rewrite_tag(text) {
            Ok(rewritten) => {
                self.converted += 1;
                self.output.push_str(&rewritten);
                self.translation_warnings(span);
            }
            Err(reason) => {
                take_warnings();
                self.manual(span, &reason);
            }
        }
    }

    /// Reports where a converted construct uses a Rust method that differs from the PHP
    /// function on some inputs.
    fn translation_warnings(&mut self, span: &Range) {
        for warning in take_warnings() {
            self.issue(span, Severity::Warning, warning);
        }
    }
}

/// `$items as $item` or `$items as $key => $value`.
fn foreach_head(args: &str) -> Result<String, String> {
    let lower = args.to_ascii_lowercase();
    let Some(at) = lower.rfind(" as ") else {
        return Err("`@foreach` without `as`".to_owned());
    };
    let subject = translate(&args[..at])?;
    let bindings = args[at + 4..].trim();
    let variable = |text: &str| -> Result<String, String> {
        let text = text.trim();
        let name = text.strip_prefix('$').unwrap_or(text);
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!(
                "the loop variable `{text}` (destructuring isn't supported)"
            ));
        }
        if name == "loop" {
            return Err("a loop variable named `$loop` is reserved in RustBlade".to_owned());
        }
        Ok(name.to_owned())
    };
    match bindings.split_once("=>") {
        Some((key, value)) => Ok(format!(
            "{subject} as {} => {}",
            variable(key)?,
            variable(value)?
        )),
        None => Ok(format!("{subject} as {}", variable(bindings)?)),
    }
}

/// `['user', 'type' => 'info']` → `['user'], { type: 'info' }`.
fn props(args: &str) -> Result<String, String> {
    let inner = args
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or("`@props` and `@aware` need a literal array")?;
    let mut required = Vec::new();
    let mut defaults = Vec::new();
    for entry in split_arguments(inner)? {
        match split_arguments(&entry.replacen("=>", ",", 1))?.as_slice() {
            [key, value] if entry.contains("=>") => {
                let key = translate(key)?;
                let name = literal(&key).ok_or("prop names must be literal strings")?;
                defaults.push(format!("'{name}': {}", translate(value)?));
            }
            [name] => {
                let name = translate(name)?;
                literal(&name).ok_or("prop names must be literal strings")?;
                required.push(name);
            }
            _ => return Err("an unexpected `@props` entry".to_owned()),
        }
    }
    Ok(match (required.is_empty(), defaults.is_empty()) {
        (false, true) => format!("[{}]", required.join(", ")),
        (true, _) => format!("{{ {} }}", defaults.join(", ")),
        (false, false) => format!("[{}], {{ {} }}", required.join(", "), defaults.join(", ")),
    })
}

/// Translates a component tag's PHP: `:prop="…"`, `:$var`, and `{{ … }}` in values or as
/// forwarding.
fn rewrite_tag(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let name_end = text
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .map_or(text.len(), |end| {
            if text.starts_with("</") && end < 2 {
                text.len()
            } else {
                end
            }
        });
    let mut out = String::from(&text[..name_end]);
    let mut pos = name_end;
    while pos < bytes.len() {
        // The same separator test as the name search below (`char::is_whitespace`, which
        // includes the vertical tab), so every pass of the loop makes progress.
        let c = text[pos..].chars().next().expect("pos is inside the text");
        if c.is_whitespace() || c == '/' || c == '>' {
            out.push(c);
            pos += c.len_utf8();
            continue;
        }
        if text[pos..].starts_with("{{") {
            let end = text[pos..].find("}}").ok_or("an unclosed `{{` in a tag")? + pos;
            out.push_str(&format!("{{{{ {} }}}}", translate(&text[pos + 2..end])?));
            pos = end + 2;
            continue;
        }
        let name_end = text[pos..]
            .find(|c: char| c.is_whitespace() || c == '=' || c == '>' || c == '/')
            .map_or(text.len(), |end| pos + end);
        let name = &text[pos..name_end];
        if name.is_empty() && !text[name_end..].starts_with('=') {
            return Err("an unexpected character in a component tag".to_owned());
        }
        pos = name_end;
        let value = if text[pos..].starts_with('=') {
            let quote = bytes
                .get(pos + 1)
                .copied()
                .filter(|b| matches!(b, b'"' | b'\''))
                .ok_or_else(|| format!("the value of `{name}` must be quoted"))?;
            let close = text[pos + 2..]
                .find(quote as char)
                .ok_or_else(|| format!("the value of `{name}` is never closed"))?
                + pos
                + 2;
            let value = &text[pos + 2..close];
            pos = close + 1;
            Some((quote as char, value))
        } else {
            None
        };

        if let Some(variable) = name.strip_prefix(":$") {
            // `:$user` is Blade's shorthand for `:user="$user"`.
            out.push_str(&format!(":{variable}=\"{variable}\""));
        } else if name.starts_with(':') && !name.starts_with("::") {
            let (quote, value) = value.ok_or_else(|| format!("`{name}` needs a value"))?;
            let expr = translate(value)?;
            if expr.contains(quote) {
                return Err(format!(
                    "`{name}`: the translation contains the attribute's quote"
                ));
            }
            out.push_str(&format!("{name}={quote}{expr}{quote}"));
        } else {
            out.push_str(name);
            if let Some((quote, value)) = value {
                out.push('=');
                out.push(quote);
                out.push_str(&rewrite_value(value)?);
                out.push(quote);
            }
        }
    }
    Ok(out)
}

/// Translates `{{ … }}` echoes inside a literal attribute value.
fn rewrite_value(value: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = value;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let close = rest[open..]
            .find("}}")
            .ok_or("an unclosed `{{` in an attribute")?
            + open;
        out.push_str(&format!("{{{{ {} }}}}", translate(&rest[open + 2..close])?));
        rest = &rest[close + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Migrates one template.
#[must_use]
pub fn migrate(source: &str) -> Migration {
    let mut migrator = Migrator {
        source,
        output: String::with_capacity(source.len()),
        issues: Vec::new(),
        converted: 0,
        references: Vec::new(),
    };
    migrator.run(scan(source));
    migrator
        .issues
        .sort_by_key(|issue| (issue.line, issue.column));
    Migration {
        output: migrator.output,
        issues: migrator.issues,
        converted: migrator.converted,
        references: migrator.references,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(source: &str) -> String {
        migrate(source).output
    }

    #[test]
    fn converts_echoes_and_directives() {
        assert_eq!(
            output(
                "<h1>{{ $user->name }}</h1>@if($user->active && $user->role === 'admin') A @elseif (count($items) > 0) B @else C @endif"
            ),
            "<h1>{{ user.name }}</h1>@if(user.active && user.role == 'admin') A @elseif(items.len() > 0) B @else C @endif"
        );
        assert_eq!(
            output(
                "@foreach($users as $user){{ $loop->iteration }}@endforeach @forelse($m as $k => $v)x@empty y@endforelse"
            ),
            "@foreach(users as user){{ loop.iteration }}@endforeach @forelse(m as k => v)x@empty y@endforelse"
        );
        assert_eq!(
            output(
                "@extends('layouts.app') @section('title', 'Home') @include('nav', ['user' => $user]) @endPushOnce @ENDIF"
            ),
            "@extends('layouts.app') @section('title', 'Home') @include('nav', { 'user': user }) @endPushOnce @endif"
        );
        assert_eq!(
            output("<div @class(['p-4', 'active' => $on])>"),
            "<div @class({ 'p-4': true, 'active': on })>"
        );
        assert_eq!(
            output("@props(['user', 'type' => 'info'])"),
            "@props(['user'], { 'type': 'info' })"
        );
        assert_eq!(
            output("@props(['type' => 'info'])"),
            "@props({ 'type': 'info' })"
        );
        assert_eq!(
            output("@viteReactRefresh @csrf"),
            "{!! vite_react_refresh() !!} @csrf"
        );
    }

    #[test]
    fn converts_component_tags() {
        assert_eq!(
            output(
                "<x-alert type=\"error\" :message=\"$msg\" :$user class=\"m-{{ $size }}\" {{ $attributes }} @click=\"go()\">x</x-alert>"
            ),
            "<x-alert type=\"error\" :message=\"msg\" :user=\"user\" class=\"m-{{ size }}\" {{ attributes }} @click=\"go()\">x</x-alert>"
        );
    }

    #[test]
    fn keeps_and_reports_what_it_cannot_convert() {
        let migration = migrate(
            "a\n{{ $user->fullName() }} @php $x = 1; @endphp\n@for($i = 0; $i < 3; $i++) @endfor {!! $html !!}",
        );
        assert!(
            migration
                .output
                .contains("{{-- RUSTBLADE-TODO: the method call `user->fullName()`"),
            "{}",
            migration.output
        );
        assert!(
            migration.output.contains("{{ $user->fullName() }}"),
            "the original is kept"
        );
        assert!(migration.output.contains("@php $x = 1; @endphp"));
        let kinds: Vec<(usize, Severity)> = migration
            .issues
            .iter()
            .map(|issue| (issue.line, issue.severity))
            .collect();
        assert_eq!(
            kinds,
            [
                (2, Severity::Manual),
                (2, Severity::Manual),
                (3, Severity::Manual),
                (3, Severity::Manual),
                (3, Severity::Warning)
            ]
        );
    }

    #[test]
    fn flags_possible_custom_directives_only() {
        let migration =
            migrate("@datetime($at) <style>@media (max-width: 1px) {}</style> <b @click=\"x\">");
        assert_eq!(migration.issues.len(), 1);
        assert!(migration.issues[0].message.contains("custom directive"));
        assert!(
            migration.output.contains("@datetime($at)"),
            "kept as written"
        );
    }

    /// Regression test (found by the `migrate` fuzz target): a vertical tab in a component tag
    /// counted as a separator in one check and not in the other, and the loop never advanced.
    #[test]
    fn converts_what_laravel_io_uses() {
        // Found by running `rustblade report` on laravel.io's views.
        assert_eq!(
            output("@props([\n    'article',\n    'mode' => null,\n])"),
            "@props(['article'], { 'mode': null })"
        );
        assert_eq!(
            output("@extends('layouts.default', ['hasShadow' => true])"),
            "@extends('layouts.default', { 'hasShadow': true })"
        );
        assert_eq!(
            output("@if (isset($mode) && $mode == 'edit') E @endif"),
            "@if(((mode ?? null) != null) && mode == 'edit') E @endif"
        );
        assert_eq!(
            output("<div {{ $attributes->class(['a'])->merge(['role' => 'alert']) }}>"),
            "<div {{ attributes.class({ 'a': true }).merge({ 'role': 'alert' }) }}>"
        );
    }

    #[test]
    fn tags_with_unusual_whitespace_terminate() {
        let tab = char::from(11u8);
        let nul = char::from(0u8);
        let migration = migrate(&format!("<x-j{nul}{tab}{nul}>{nul}@>Qd%{{l{nul}"));
        assert!(migration.output.contains("<x-j"));
        let tag = format!("<x-card{tab}title=\"a\"{tab}/>");
        assert_eq!(migrate(&tag).output, tag);
    }

    #[test]
    fn records_references() {
        let migration = migrate(
            "@extends('layouts.app') @include($dynamic) <x-card /> <x-slot:title> <x-forms.input />",
        );
        let names: Vec<(&str, &str)> = migration
            .references
            .iter()
            .map(|r| (r.kind, r.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("view", "layouts.app"),
                ("component", "card"),
                ("component", "forms.input")
            ]
        );
    }
}
