//! Renders a parsed template against a context.

use std::fmt::Write as _;
use std::path::PathBuf;

use rustblade_core::ast::Node;
use rustblade_core::diagnostics::{Diagnostic, Span};
use rustblade_core::evaluator::evaluate;
use rustblade_core::{Map, Value, escape_html_into};

use crate::engine::{Escape, Options, RawOutput};
use crate::error::{Error, ErrorKind};

/// A parsed template and what's needed to report errors in it.
pub(crate) struct Compiled {
    pub(crate) name: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) source: String,
    pub(crate) nodes: Vec<Node>,
}

impl Compiled {
    pub(crate) fn parse(
        name: String,
        path: Option<PathBuf>,
        source: String,
    ) -> Result<Self, Error> {
        match rustblade_core::parser::parse(&source) {
            Ok(nodes) => Ok(Self {
                name,
                path,
                source,
                nodes,
            }),
            Err(diagnostic) => Err(Error::from_diagnostic(
                diagnostic,
                &name,
                path.as_deref(),
                &source,
            )),
        }
    }

    fn error(&self, diagnostic: Diagnostic) -> Error {
        Error::from_diagnostic(diagnostic, &self.name, self.path.as_deref(), &self.source)
    }
}

pub(crate) fn render(
    template: &Compiled,
    context: &Map,
    options: &Options,
) -> Result<String, Error> {
    let mut out = String::with_capacity(template.source.len());
    for node in &template.nodes {
        match node {
            Node::Text(span) => out.push_str(&template.source[span.start..span.end]),
            Node::Echo { expr, raw, .. } => {
                let value =
                    evaluate(expr, context).map_err(|diagnostic| template.error(diagnostic))?;
                write_value(
                    &mut out,
                    &value,
                    *raw,
                    expr.span(),
                    &expr.to_string(),
                    options,
                )
                .map_err(|diagnostic| template.error(diagnostic))?;
            }
            _ => {
                return Err(Error::new(ErrorKind::Render, "unsupported template node")
                    .with_template(template.name.clone(), template.path.as_deref()));
            }
        }
        if out.len() > options.max_output_bytes {
            return Err(Error::new(
                ErrorKind::Render,
                format!(
                    "the rendered output is larger than the {}-byte limit",
                    options.max_output_bytes
                ),
            )
            .with_template(template.name.clone(), template.path.as_deref()));
        }
    }
    Ok(out)
}

fn write_value(
    out: &mut String,
    value: &Value,
    raw: bool,
    span: Span,
    shown: &str,
    options: &Options,
) -> Result<(), Diagnostic> {
    match value {
        Value::Null => {}
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Int(value) => {
            let _ = write!(out, "{value}");
        }
        Value::Float(value) => {
            let _ = write!(out, "{value}");
        }
        Value::Html(html) => out.push_str(html.as_str()),
        Value::Str(text) => {
            if raw {
                if options.raw_output != RawOutput::AllowStrings {
                    return Err(Diagnostic::render(
                        format!("`{{!! {shown} !!}}` would print an untrusted string without escaping"),
                        span,
                    )
                    .with_help(
                        "mark trusted markup in Rust with `rustblade::Html::trusted(..)`, or print it escaped with `{{ }}`",
                    ));
                }
                out.push_str(text);
            } else if options.escape == Escape::None {
                out.push_str(text);
            } else {
                escape_html_into(out, text);
            }
        }
        Value::List(_) | Value::Map(_) => {
            return Err(Diagnostic::render(
                format!("can't print `{shown}`, which is a {}", value.type_name()),
                span,
            )
            .with_help("print one of its items instead, such as `{{ items[0] }}`"));
        }
        _ => {
            return Err(Diagnostic::render(
                format!("can't print `{shown}`, which is a {}", value.type_name()),
                span,
            ));
        }
    }
    Ok(())
}
