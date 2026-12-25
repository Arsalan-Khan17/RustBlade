//! Converts one `.blade.php` template to `.blade.rs`, and records what needs manual work.
//!
//! The rule: convert only what has an exact RustBlade equivalent. Everything else is kept
//! verbatim, preceded by a `{{-- RUSTBLADE-TODO: … --}}` comment and reported, so nothing is
//! silently dropped. `rustblade check` then points at what is left.
//!
//! With [`Target::Compiled`] (decision R-9) the output is a compiled template for `view!` or
//! `#[derive(Template)]`, whose expressions are Rust: method calls on application data convert
//! (`$user->fullName()` → `user.full_name()`), and the compiler checks them.

use crate::blade::{Piece, Range, is_built_in, looks_like_custom, scan};
use crate::php::{
    php_for, php_statements, receiver, split_arguments, take_warnings, translate,
    translate_arguments, translate_css_for, translate_for, translate_include_data, translate_pairs,
    warn_compiled,
};

/// How to migrate.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// What to write.
    pub target: Target,
    /// The application's custom directives (`Blade::directive`), registered with RustBlade's
    /// `Builder::directive` or `Builder::assign_directive` (decision R-6): `@name(args)` keeps
    /// its name, and its arguments are translated.
    pub directives: Vec<String>,
}

impl From<Target> for Options {
    fn from(target: Target) -> Self {
        Self {
            target,
            directives: Vec::new(),
        }
    }
}

/// What `migrate` writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// Runtime templates, in RustBlade's expression language (the default).
    #[default]
    Runtime,
    /// Compiled templates (`view!`, `#[derive(Template)]`), whose expressions are Rust.
    Compiled,
}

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
        "endfor" => "endfor",
        "endwhile" => "endwhile",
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
        "endenv" => "endenv",
        "stop" => "stop",
        "auth" => "auth",
        "guest" => "guest",
        "elseauth" => "elseauth",
        "elseguest" => "elseguest",
        "endauth" => "endauth",
        "endguest" => "endguest",
        "endcan" => "endcan",
        "endcomponent" => "endcomponent",
        "endcomponentfirst" => "endComponentFirst",
        "endslot" => "endslot",
        "endcannot" => "endcannot",
        "endcanany" => "endcanany",
        "append" => "append",
        "overwrite" => "overwrite",
        "production" => "production",
        "endproduction" => "endproduction",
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
        "isset" => ("isset", 1, 32),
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
        "push" => ("push", 1, 2),
        "prepend" => ("prepend", 1, 2),
        "pushonce" => ("pushOnce", 1, 2),
        "prependonce" => ("prependOnce", 1, 2),
        "pushif" => ("pushIf", 2, 2),
        "hassection" => ("hasSection", 1, 1),
        "sectionmissing" => ("sectionMissing", 1, 1),
        "fragment" => ("fragment", 1, 1),
        "error" => ("error", 1, 2),
        "session" => ("session", 1, 1),
        "vite" => ("vite", 1, 8),
        "each" => ("each", 3, 4),
        "can" => ("can", 1, 2),
        "component" => ("component", 1, 2),
        "componentfirst" => ("componentFirst", 1, 2),
        "slot" => ("slot", 1, 3),
        "cannot" => ("cannot", 1, 2),
        "canany" => ("canany", 1, 2),
        "elsecan" => ("elsecan", 1, 2),
        "elsecannot" => ("elsecannot", 1, 2),
        "elsecanany" => ("elsecanany", 1, 2),
        "auth" => ("auth", 1, 1),
        "guest" => ("guest", 1, 1),
        "elseauth" => ("elseauth", 1, 1),
        "elseguest" => ("elseguest", 1, 1),
        "env" => ("env", 1, 8),
        _ => return None,
    })
}

/// Why a Blade directive has no RustBlade equivalent.
fn unsupported(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "unset" | "inject" | "use" => {
            "this runs PHP, which RustBlade can't; move the logic to Rust and pass the result in the context"
        }
        "lang" | "endlang" | "choice" => {
            "translations aren't in RustBlade 1.0: register a `__` helper with `Builder::helper` \
             and write `{{ __('messages.welcome') }}`, as the engine's error says"
        }
        "dd" | "dump" => "debugging directives aren't supported; remove them",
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
    target: Target,
    directives: &'a [String],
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
                Piece::Php(range) => {
                    // `@php … @endphp`: the code between them.
                    let text = &self.source[range.clone()];
                    let code = text
                        .strip_prefix("@php")
                        .map(|rest| rest.strip_suffix("@endphp").unwrap_or(rest))
                        .unwrap_or(text);
                    match self.php_code(code, true) {
                        Ok(text) => {
                            self.converted += 1;
                            self.output.push_str(&text);
                            self.translation_warnings(&range);
                        }
                        Err(reason) => {
                            take_warnings();
                            self.manual(&range, &reason);
                        }
                    }
                }
                Piece::Echo { raw, inner, span } => {
                    match translate_for(&self.source[inner], self.target) {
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
                    }
                }
                Piece::Tag {
                    name,
                    closing,
                    span,
                } => self.tag(&name, closing, &span),
                Piece::Directive { name, args, span } => self.directive(&name, args, &span),
            }
        }
    }

    /// `@php`'s code as `@code` (0.7): assignments, in RustBlade's expressions. Compiled
    /// templates take Rust statements, which have to be written.
    fn php_code(&self, code: &str, block: bool) -> Result<String, String> {
        if self.target == Target::Compiled {
            return Err(
                "`@php` runs PHP: in a compiled template, write the Rust statements in `@code … @endcode`"
                    .to_owned(),
            );
        }
        let statements = php_statements(code)?;
        Ok(if block {
            let lines: Vec<String> = statements.iter().map(|s| format!("    {s};")).collect();
            format!("@code\n{}\n@endcode", lines.join("\n"))
        } else {
            format!("@code({})", statements.join("; "))
        })
    }

    fn directive(&mut self, name: &str, args: Option<Range>, span: &Range) {
        let lower = name.to_ascii_lowercase();
        let args_text = args.clone().map(|range| &self.source[range]);

        if !is_built_in(&lower) && self.directives.iter().any(|d| d == name) {
            self.custom_directive(name, args_text, span);
            return;
        }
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

        let compiled = match self.target {
            Target::Compiled => self.compiled_directive(&lower, name, args_text, span),
            Target::Runtime => None,
        };
        let result: Result<String, String> = match (lower.as_str(), args_text) {
            // 0.7: Rust's `@for`, `@while`, and `@code` for `@php`.
            ("for", Some(args)) => php_for(args, self.target),
            ("while", Some(args)) => {
                translate_for(args, self.target).map(|condition| format!("@while({condition})"))
            }
            ("php", Some(args)) => self.php_code(args, false),
            _ if compiled.is_some() => compiled.expect("checked"),
            ("foreach" | "forelse", Some(args)) => {
                let canonical = if lower == "foreach" {
                    "foreach"
                } else {
                    "forelse"
                };
                foreach_head(args, self.target).map(|head| format!("@{canonical}({head})"))
            }
            ("class" | "style", Some(args)) => {
                translate_css_for(args, self.target).map(|map| format!("@{lower}({map})"))
            }
            ("props" | "aware", Some(args)) => {
                props(args, self.target).map(|list| format!("@{lower}({list})"))
            }
            ("vitereactrefresh", None) => Ok("{!! vite_react_refresh() !!}".to_owned()),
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

    /// A custom directive the application registers (decision R-6): kept, with its arguments
    /// translated.
    fn custom_directive(&mut self, name: &str, args: Option<&str>, span: &Range) {
        if self.target == Target::Compiled {
            self.manual(
                span,
                "custom directives aren't supported in compiled templates; call a Rust function in `{{ }}`, or pass the value in",
            );
            return;
        }
        let result = match args {
            None => Ok(format!("@{name}")),
            Some(args) => {
                translate_arguments(args).map(|args| format!("@{name}({})", args.join(", ")))
            }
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

    /// Directives that translate differently in a compiled template. `None`: as at runtime.
    fn compiled_directive(
        &mut self,
        lower: &str,
        name: &str,
        args: Option<&str>,
        span: &Range,
    ) -> Option<Result<String, String>> {
        let expr = |args: &str| -> Result<String, String> {
            match split_arguments(args)?.as_slice() {
                [one] => translate_for(one, Target::Compiled),
                parts => Err(format!("`@{name}` takes one argument, not {}", parts.len())),
            }
        };
        // A view, section or stack name: a literal, in Blade's quotes, as compiled templates
        // take it.
        let view_name = |arg: &str| -> Result<String, String> {
            let translated = translate(arg)?;
            if literal(&translated).is_some() {
                Ok(translated)
            } else {
                Err(format!(
                    "`@{name}` with a computed name: compiled templates resolve names at build time, so it must be a literal"
                ))
            }
        };
        Some(match (lower, args) {
            (
                "if" | "elseif" | "unless" | "checked" | "selected" | "disabled" | "readonly"
                | "required" | "json" | "js" | "method" | "switch" | "break" | "continue",
                Some(args),
            ) => {
                let canonical = with_arguments(lower).expect("listed").0;
                expr(args).map(|e| format!("@{canonical}({e})"))
            }
            ("case", Some(args)) => expr(args).and_then(|e| {
                let literal = e.starts_with('"')
                    || e.trim_start_matches('-').chars().all(|c| c.is_ascii_digit() || c == '.')
                    || matches!(e.as_str(), "true" | "false");
                if literal {
                    Ok(format!("@case({e})"))
                } else {
                    Err("a `@case` value that isn't a literal: in a compiled template a case is a Rust pattern, and a name there matches anything; use `@if`".to_owned())
                }
            }),
            ("isset", Some(args)) => split_arguments(args).and_then(|parts| {
                    let values = parts
                        .iter()
                        .map(|part| translate_for(part, Target::Compiled))
                        .collect::<Result<Vec<_>, _>>()?;
                    // Variables are unwrapped under their own names, so `{{ notice }}` inside
                    // prints the value, as in Blade; paths are tested.
                    let name = |e: &String| e.chars().all(|c| c.is_alphanumeric() || c == '_');
                    Ok(match values.as_slice() {
                        [e] if name(e) => format!("@if(let Some({e}) = {e})"),
                        _ if values.iter().all(name) => format!(
                            "@if(let ({}) = ({}))",
                            values
                                .iter()
                                .map(|e| format!("Some({e})"))
                                .collect::<Vec<_>>()
                                .join(", "),
                            values.join(", ")
                        ),
                        _ => format!(
                            "@if({})",
                            values
                                .iter()
                                .map(|e| format!("{}.is_some()", receiver(e)))
                                .collect::<Vec<_>>()
                                .join(" && ")
                        ),
                    })
                }),
            ("endisset", None) => Ok("@endif".to_owned()),
            ("empty", Some(args)) => expr(args).map(|e| {
                warn_compiled("`@empty(x)` became `@if(x.is_empty())`, which Rust has for text and collections; PHP's is also true for 0, \"0\", false and null");
                format!("@if({}.is_empty())", receiver(&e))
            }),
            ("endempty", None) => Ok("@endif".to_owned()),
            ("include", Some(args)) => match split_arguments(args).map(|p| p.into_iter()) {
                Err(reason) => Err(reason),
                Ok(mut parts) => {
                    let view = parts.next().map_or_else(|| Err("`@include` needs a view".to_owned()), |v| view_name(&v));
                    let data = parts.next().map(|data| translate_include_data(&data)).transpose();
                    match (view, data, parts.next()) {
                        (_, _, Some(_)) => Err("`@include` takes a view and its data".to_owned()),
                        (Err(reason), _, _) | (_, Err(reason), _) => Err(reason),
                        (Ok(view), Ok(data), None) => {
                            if let Some(name) = literal(&view) {
                                self.reference("view", name, span);
                            }
                            Ok(match data {
                                Some(data) => format!("@include({view}, {data})"),
                                None => format!("@include({view})"),
                            })
                        }
                    }
                }
            },
            ("extends", Some(args)) => match split_arguments(args) {
                Ok(parts) if parts.len() == 1 => view_name(&parts[0]).map(|view| {
                    if let Some(name) = literal(&view) {
                        self.reference("view", name, span);
                    }
                    format!("@extends({view})")
                }),
                Ok(_) => Err("`@extends` with data isn't supported in compiled templates: the layout already sees the template's variables; pass them to `view!`".to_owned()),
                Err(reason) => Err(reason),
            },
            ("section" | "yield", Some(args)) => match split_arguments(args) {
                Ok(parts) => match parts.as_slice() {
                    [section] => view_name(section).map(|n| format!("@{lower}({n})")),
                    [section, value] => view_name(section).and_then(|n| {
                        translate_for(value, Target::Compiled).map(|v| format!("@{lower}({n}, {v})"))
                    }),
                    _ => Err(format!("`@{lower}` takes a name and a value")),
                },
                Err(reason) => Err(reason),
            },
            ("pushif", Some(args)) => match split_arguments(args) {
                Ok(parts) => match parts.as_slice() {
                    [condition, stack] => translate_for(condition, Target::Compiled).and_then(|c| {
                        view_name(stack).map(|s| format!("@pushIf({c}, {s})"))
                    }),
                    _ => Err("`@pushIf` takes a condition and a stack".to_owned()),
                },
                Err(reason) => Err(reason),
            },
            (
                "stack" | "push" | "prepend" | "pushonce" | "prependonce" | "fragment"
                | "hassection" | "sectionmissing",
                Some(args),
            ) => {
                let canonical = with_arguments(lower).expect("listed").0;
                split_arguments(args).and_then(|parts| match parts.as_slice() {
                    // `@push('scripts', '<script …>')`, Blade's inline form: the content is
                    // an expression.
                    [stack, content] if matches!(lower, "push" | "prepend") => view_name(stack)
                        .and_then(|stack| {
                            translate_for(content, Target::Compiled)
                                .map(|content| format!("@{canonical}({stack}, {content})"))
                        }),
                    _ => parts
                        .iter()
                        .map(|part| view_name(part))
                        .collect::<Result<Vec<_>, _>>()
                        .map(|names| format!("@{canonical}({})", names.join(", "))),
                })
            }
            ("csrf", None) => {
                warn_compiled("`@csrf` became the hidden field Laravel prints, reading a `csrf_token` variable: pass the session's token to the template");
                Ok("<input type=\"hidden\" name=\"_token\" value=\"{{ csrf_token }}\" autocomplete=\"off\">".to_owned())
            }
            ("includeif" | "includewhen" | "includeunless" | "includefirst", _) => Err(
                "`@includeIf`, `@includeWhen`, `@includeUnless` and `@includeFirst` aren't supported in compiled templates; put an `@include` inside `@if`".to_owned(),
            ),
            (
                "error" | "enderror" | "session" | "endsession" | "vite" | "vitereactrefresh",
                _,
            ) => Err(format!(
                "Laravel's `@{name}` exists only in runtime templates (the Laravel Rust adapter); compute the value in Rust, pass it in, and write the HTML"
            )),
            (
                "can" | "cannot" | "canany" | "elsecan" | "elsecannot" | "elsecanany" | "auth"
                | "guest" | "elseauth" | "elseguest",
                Some(args),
            ) => {
                let canonical = with_arguments(lower).expect("listed").0;
                split_arguments(args).and_then(|parts| {
                    parts
                        .iter()
                        .map(|part| translate_for(part, Target::Compiled))
                        .collect::<Result<Vec<_>, _>>()
                        .map(|parts| format!("@{canonical}({})", parts.join(", ")))
                })
            }
            ("component" | "componentfirst", Some(args)) => {
                let canonical = with_arguments(lower).expect("listed").0;
                split_arguments(args).and_then(|parts| match parts.as_slice() {
                    [views] | [views, _] => {
                        let views = if lower == "componentfirst" {
                            let list = translate(views)?;
                            if !list.starts_with('[') {
                                return Err("`@componentFirst` needs a literal list of view names in compiled templates".to_owned());
                            }
                            list
                        } else {
                            view_name(views)?
                        };
                        match parts.get(1) {
                            Some(data) => Ok(format!(
                                "@{canonical}({views}, {})",
                                translate_include_data(data)?
                            )),
                            None => Ok(format!("@{canonical}({views})")),
                        }
                    }
                    _ => Err(format!("`@{canonical}` takes a view and its data")),
                })
            }
            ("slot", Some(args)) => split_arguments(args).and_then(|parts| {
                let Some(slot_name) = parts.first() else {
                    return Err("`@slot` needs a name".to_owned());
                };
                let mut out = vec![view_name(slot_name)?];
                if let Some(value) = parts.get(1) {
                    out.push(translate_for(value, Target::Compiled)?);
                }
                if let Some(attributes) = parts.get(2) {
                    out.push(translate_pairs(attributes)?);
                }
                Ok(format!("@slot({})", out.join(", ")))
            }),
            ("env", Some(args)) => split_arguments(args).and_then(|parts| {
                parts
                    .iter()
                    .map(|part| translate_for(part, Target::Compiled))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|parts| format!("@env({})", parts.join(", ")))
            }),
            ("each", Some(args)) => split_arguments(args).and_then(|parts| match parts.as_slice() {
                [view, data, iterator, rest @ ..] if rest.len() <= 1 => {
                    let mut out = vec![
                        view_name(view)?,
                        translate_for(data, Target::Compiled)?,
                        view_name(iterator)?,
                    ];
                    if let Some(empty) = rest.first() {
                        out.push(view_name(empty)?);
                    }
                    if let Some(name) = literal(&out[0]) {
                        self.reference("view", name, span);
                    }
                    Ok(format!("@each({})", out.join(", ")))
                }
                _ => Err("`@each` takes a view, the items, a variable name and an empty view".to_owned()),
            }),
            ("append" | "overwrite", None) => Err(format!(
                "`@{name}` isn't supported in compiled templates, whose sections are resolved at build time; end the section with `@endsection` and use `@parent`"
            )),
            _ => return None,
        })
    }

    fn tag(&mut self, name: &str, closing: bool, span: &Range) {
        if !closing && name != "slot" && !name.starts_with("slot:") && name != "dynamic-component" {
            self.reference("component", name.to_owned(), span);
        }
        let text = &self.source[span.clone()];
        let unsupported = match self.target {
            Target::Compiled if name == "dynamic-component" => Some(
                "`<x-dynamic-component>` isn't supported in compiled templates; choose the component with `@if` or `@switch`",
            ),
            Target::Compiled if name.contains("::") => Some(
                "a package's namespaced component isn't supported in compiled templates; copy it into `components/`",
            ),
            _ => None,
        };
        if let Some(reason) = unsupported {
            if closing {
                // The opening tag carries the TODO.
                self.output.push_str(text);
            } else {
                self.manual(span, reason);
            }
            return;
        }
        match rewrite_tag(text, self.target) {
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
fn foreach_head(args: &str, target: Target) -> Result<String, String> {
    let lower = args.to_ascii_lowercase();
    let Some(at) = lower.rfind(" as ") else {
        return Err("`@foreach` without `as`".to_owned());
    };
    let subject = translate_for(&args[..at], target)?;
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
fn props(args: &str, target: Target) -> Result<String, String> {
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
                defaults.push(match target {
                    Target::Runtime => format!("'{name}': {}", translate(value)?),
                    Target::Compiled => {
                        format!("'{name}' => {}", translate_for(value, Target::Compiled)?)
                    }
                });
            }
            [name] => {
                let name = translate(name)?;
                literal(&name).ok_or("prop names must be literal strings")?;
                required.push(name);
            }
            _ => return Err("an unexpected `@props` entry".to_owned()),
        }
    }
    if target == Target::Compiled {
        // Compiled templates take Blade's own form: `['user', 'type' => "info"]`.
        required.extend(defaults);
        return Ok(format!("[{}]", required.join(", ")));
    }
    Ok(match (required.is_empty(), defaults.is_empty()) {
        (false, true) => format!("[{}]", required.join(", ")),
        (true, _) => format!("{{ {} }}", defaults.join(", ")),
        (false, false) => format!("[{}], {{ {} }}", required.join(", "), defaults.join(", ")),
    })
}

/// Translates a component tag's PHP: `:prop="…"`, `:$var`, and `{{ … }}` in values or as
/// forwarding.
fn rewrite_tag(text: &str, target: Target) -> Result<String, String> {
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
            out.push_str(&format!(
                "{{{{ {} }}}}",
                translate_for(&text[pos + 2..end], target)?
            ));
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
            let (mut quote, value) = value.ok_or_else(|| format!("`{name}` needs a value"))?;
            let expr = translate_for(value, target)?;
            if expr.contains(quote) && quote == '"' && !expr.contains('\'') {
                // A Rust string in the value: quote the attribute with `'`.
                quote = '\'';
            }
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
                out.push_str(&rewrite_value(value, target)?);
                out.push(quote);
            }
        }
    }
    Ok(out)
}

/// Translates `{{ … }}` echoes inside a literal attribute value.
fn rewrite_value(value: &str, target: Target) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = value;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let close = rest[open..]
            .find("}}")
            .ok_or("an unclosed `{{` in an attribute")?
            + open;
        out.push_str(&format!(
            "{{{{ {} }}}}",
            translate_for(&rest[open + 2..close], target)?
        ));
        rest = &rest[close + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Migrates one template to a runtime template.
#[must_use]
pub fn migrate(source: &str) -> Migration {
    migrate_with(source, &Options::default())
}

/// Migrates one template with `options`.
#[must_use]
pub fn migrate_with(source: &str, options: &Options) -> Migration {
    let mut migrator = Migrator {
        source,
        target: options.target,
        directives: &options.directives,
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
    fn php_for_and_while_become_code_and_rusts_loops() {
        // 0.7: `@php` is `@code`, Blade's `@for` is Rust's, `@while` keeps its condition.
        for (blade, rustblade) in [
            ("@php($total = 0)", "@code(total = 0)"),
            (
                "@php\n    $n = 1;\n    $n += $step * 2;\n    $i++;\n@endphp",
                "@code\n    n = 1;\n    n += step * 2;\n    i += 1;\n@endcode",
            ),
            ("@for($i = 0; $i < 3; $i++)", "@for(i in 0..3)"),
            ("@for($i = 1; $i <= $n; $i++)", "@for(i in 1..=n)"),
            (
                "@for($i = 0; $i < 10; $i += 2)",
                "@for(i in (0..10).step_by(2))",
            ),
            ("@for($i = 10; $i > 0; $i--)", "@for(i in (1..=10).rev())"),
            ("@for($i = $n; $i >= 1; --$i)", "@for(i in (1..=n).rev())"),
            (
                "@for($i = 0; $i < count($items); $i++)",
                "@for(i in 0..items.len())",
            ),
            ("@while($n > 0)", "@while(n > 0)"),
            ("@endfor @endwhile", "@endfor @endwhile"),
        ] {
            let migration = migrate(blade);
            assert_eq!(
                migration.output, rustblade,
                "{blade}: {:?}",
                migration.issues
            );
        }
        // Compiled templates take Rust statements, which have to be written.
        let compiled = migrate_with("@php($x = 1)", &Options::from(Target::Compiled));
        assert!(
            compiled.output.contains("RUSTBLADE-TODO"),
            "{}",
            compiled.output
        );
    }

    #[test]
    fn keeps_and_reports_what_it_cannot_convert() {
        let migration = migrate(
            "a\n{{ $user->fullName() }} @php $x = now(); @endphp\n@for($i = 0; $i != 3; $i++) @endfor {!! $html !!}",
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
        assert!(migration.output.contains("@php $x = now(); @endphp"));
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
                (3, Severity::Warning)
            ]
        );
    }

    #[test]
    fn lang_points_at_the_underscore_helper() {
        // The message matches the engine's parse error, not "aren't supported yet".
        let migration = migrate("@lang('messages.welcome')");
        assert_eq!(migration.issues.len(), 1);
        let message = &migration.issues[0].message;
        assert!(message.contains("__"), "{message}");
        assert!(message.contains("__('messages.welcome')"), "{message}");
        assert!(!message.contains("aren't supported yet"), "{message}");
        // The directive is kept verbatim behind a TODO comment.
        assert!(
            migration.output.contains("@lang('messages.welcome')"),
            "{}",
            migration.output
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

#[cfg(test)]
mod compiled_tests {
    use super::*;

    fn compiled(source: &str) -> Migration {
        migrate_with(source, &Target::Compiled.into())
    }

    fn output(source: &str) -> String {
        let migration = compiled(source);
        assert!(
            migration
                .issues
                .iter()
                .all(|i| i.severity != Severity::Manual),
            "{source}: {:?}",
            migration.issues
        );
        migration.output
    }

    #[test]
    fn converts_directives_to_compiled_forms() {
        for (php, rust) in [
            (
                "@if ($user->isAdmin()) A @endif",
                "@if(user.is_admin()) A @endif",
            ),
            (
                "@isset($nick) {{ $nick }} @endisset",
                "@if(let Some(nick) = nick) {{ nick }} @endif",
            ),
            (
                "@isset($user->nick) x @endisset",
                "@if(user.nick.is_some()) x @endif",
            ),
            (
                "@isset($nick, $mail) x @endisset",
                "@if(let (Some(nick), Some(mail)) = (nick, mail)) x @endif",
            ),
            (
                "@isset($user->nick, $mail) x @endisset",
                "@if(user.nick.is_some() && mail.is_some()) x @endif",
            ),
            (
                "@empty($items) none @endempty",
                "@if(items.is_empty()) none @endif",
            ),
            (
                "@foreach ($user->posts() as $post) x @endforeach",
                "@foreach(user.posts() as post) x @endforeach",
            ),
            (
                "@forelse ($a as $k => $v) x @empty y @endforelse",
                "@forelse(a as k => v) x @empty y @endforelse",
            ),
            (
                "@switch($role) @case('admin') A @break @endswitch",
                r#"@switch(role) @case("admin") A @break @endswitch"#,
            ),
            (
                "@include('rows.user', ['user' => $u])",
                "@include('rows.user', { user: u })",
            ),
            ("@extends('layouts.app')", "@extends('layouts.app')"),
            (
                "@section('title', 'Hi ' . $name)",
                r#"@section('title', format!("Hi {}", name))"#,
            ),
            ("@yield('title', 'Site')", r#"@yield('title', "Site")"#),
            (
                "@push('scripts') x @endpush @stack('scripts')",
                "@push('scripts') x @endpush @stack('scripts')",
            ),
            (
                "@pushIf($admin, 'scripts') x @endPushIf",
                "@pushIf(admin, 'scripts') x @endPushIf",
            ),
            (
                "<div @class(['p-4', 'on' => $on])>",
                r#"<div @class([("p-4", true), ("on", on)])>"#,
            ),
            (
                "@props(['user', 'type' => 'info'])",
                r#"@props(['user', 'type' => "info"])"#,
            ),
            (
                "@aware(['color' => 'gray'])",
                r#"@aware(['color' => "gray"])"#,
            ),
            (
                r#"<x-card><x-slot:title class="b">T</x-slot></x-card>"#,
                r#"<x-card><x-slot:title class="b">T</x-slot></x-card>"#,
            ),
            (
                "@method('PUT') @json($data)",
                r#"@method("PUT") @json(data)"#,
            ),
            (
                "<input @checked($user->active())>",
                "<input @checked(user.active())>",
            ),
            (
                "@csrf",
                r#"<input type="hidden" name="_token" value="{{ csrf_token }}" autocomplete="off">"#,
            ),
        ] {
            assert_eq!(output(php), rust, "{php}");
        }
    }

    #[test]
    fn converts_component_tags() {
        assert_eq!(
            output(
                r#"<x-alert type="error" :message="'Saved: ' . $name" :$user class="m-{{ $size }}" {{ $attributes }}>x</x-alert>"#
            ),
            r#"<x-alert type="error" :message='format!("Saved: {}", name)' :user="user" class="m-{{ size }}" {{ attributes }}>x</x-alert>"#
        );
    }

    #[test]
    fn marks_what_compiled_templates_lack() {
        for (php, reason) in [
            ("@case($other)", "isn't a literal"),
            (
                "@extends('layouts.app', ['a' => 1])",
                "`@extends` with data",
            ),
            ("@include($view)", "computed name"),
            ("@includeIf('x')", "`@includeIf`"),
            (
                "@error('email') x @enderror",
                "exists only in runtime templates",
            ),
            (
                r#"<x-dynamic-component :component="$c" />"#,
                "`<x-dynamic-component>`",
            ),
            ("<x-pkg::alert />", "namespaced component"),
            ("{{ $a ?? 'b' }}", "`??`"),
        ] {
            let migration = compiled(php);
            assert!(
                migration
                    .issues
                    .iter()
                    .any(|i| i.severity == Severity::Manual && i.message.contains(reason)),
                "{php}: {:?}",
                migration.issues
            );
            assert!(migration.output.contains("RUSTBLADE-TODO"), "{php}");
        }
    }

    #[test]
    fn runtime_output_is_unchanged() {
        let source = "{{ $user->fullName() }} {{ 'a' . $b }}";
        assert_eq!(
            migrate(source).output,
            migrate_with(source, &Target::Runtime.into()).output
        );
        assert!(migrate(source).output.contains("RUSTBLADE-TODO"));
    }
}

#[cfg(test)]
mod directive_tests {
    use super::*;

    fn with_directives(source: &str, target: Target) -> Migration {
        migrate_with(
            source,
            &Options {
                target,
                directives: vec!["title".to_owned(), "svg".to_owned()],
            },
        )
    }

    #[test]
    fn registered_custom_directives_keep_their_names() {
        let migration = with_directives(
            "@title('Edit ' . $x) @title('Articles') @svg('logo', 'w-4') @svg @datetime($at)",
            Target::Runtime,
        );
        assert_eq!(
            migration.output,
            "{{-- RUSTBLADE-TODO: string concatenation (`.`) has no RustBlade equivalent (decision D-2) --}}@title('Edit ' . $x) @title('Articles') @svg('logo', 'w-4') @svg @datetime($at)"
        );
        assert_eq!(migration.converted, 3);
        // `@datetime` isn't registered: still the warning.
        assert!(
            migration
                .issues
                .iter()
                .any(|i| i.message.contains("`@datetime` isn't a Blade directive"))
        );
        let compiled = with_directives("@title('Articles')", Target::Compiled);
        assert!(compiled.output.contains("RUSTBLADE-TODO"));
    }
}

#[cfg(test)]
mod blade_coverage_tests {
    use super::*;

    #[test]
    fn each_env_and_section_endings_convert() {
        let source = "@each('rows.user', $users, 'user', 'rows.none') @env('local', 'staging') L @endenv @production P @endproduction @section('a') x @stop @section('b') y @append";
        let runtime = migrate(source);
        assert_eq!(runtime.output, source.replace('$', ""));
        assert!(
            runtime
                .issues
                .iter()
                .all(|i| i.severity != Severity::Manual)
        );

        let compiled = migrate_with(source, &Target::Compiled.into());
        assert!(
            compiled.output.starts_with(
                "@each('rows.user', users, 'user', 'rows.none') @env(\"local\", \"staging\") L @endenv @production P @endproduction @section('a') x @stop"
            ),
            "{}",
            compiled.output
        );
        // `@append` stays a TODO in compiled templates.
        assert_eq!(
            compiled
                .issues
                .iter()
                .filter(|i| i.severity == Severity::Manual)
                .count(),
            1
        );
    }
}

#[cfg(test)]
mod component_directive_tests {
    use super::*;

    #[test]
    fn directive_components_convert_in_both_modes() {
        let source = "@component('alerts.box', ['type' => 'error']) @slot('title', null, ['class' => 'big']) T @endslot @slot('footer', 'F') Body @endcomponent";
        let runtime = migrate(source);
        assert_eq!(
            runtime.output,
            "@component('alerts.box', { 'type': 'error' }) @slot('title', null, { 'class': 'big' }) T @endslot @slot('footer', 'F') Body @endcomponent"
        );
        let compiled = migrate_with(source, &Target::Compiled.into());
        assert_eq!(
            compiled.output,
            r#"@component('alerts.box', { type: "error" }) @slot('title', None, [("class", "big")]) T @endslot @slot('footer', "F") Body @endcomponent"#
        );
    }
}
