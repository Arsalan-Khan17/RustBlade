//! Renders a parsed template against a context.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use rustblade_core::ast::{AttributeKind, Node, Test};
use rustblade_core::diagnostics::{Diagnostic, Span};
use rustblade_core::evaluator::{Env, Scope, evaluate, evaluate_lenient};
use rustblade_core::expression::{Expr, ForeachHead};
use rustblade_core::json::{to_js, to_json};
use rustblade_core::{Map, Value, escape_html_into};

use crate::engine::{Escape, Options, RawOutput};
use crate::error::{Error, ErrorKind};
use crate::helpers::Helpers;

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
    helpers: &Helpers,
) -> Result<String, Error> {
    let mut renderer = Renderer {
        template,
        options,
        helpers,
        scopes: Scopes {
            globals: context,
            bindings: Vec::new(),
        },
        loops: Vec::new(),
        iterations: 0,
        out: String::with_capacity(template.source.len()),
    };
    // The parser only allows `@break` and `@continue` inside loops and switches, so no flow
    // escapes the template.
    renderer.nodes(&template.nodes)?;
    Ok(renderer.out)
}

/// How rendering continues after a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Normal,
    Break,
    Continue,
}

/// Variables: loop bindings, innermost last, over the template's context.
struct Scopes<'a> {
    globals: &'a Map,
    bindings: Vec<(Arc<str>, Value)>,
}

impl Scope for Scopes<'_> {
    fn lookup(&self, name: &str) -> Option<&Value> {
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| &**bound == name)
            .map(|(_, value)| value)
            .or_else(|| self.globals.get(name))
    }
}

struct Renderer<'a> {
    template: &'a Compiled,
    options: &'a Options,
    helpers: &'a Helpers,
    scopes: Scopes<'a>,
    /// The `loop` values of the enclosing loops, innermost last.
    loops: Vec<Value>,
    iterations: u64,
    out: String,
}

fn int(value: usize) -> Value {
    Value::Int(i64::try_from(value).unwrap_or(i64::MAX))
}

/// Blade's `$loop`: `index` counts from 0, `iteration` from 1, and `depth` is 1 for the
/// outermost loop.
fn loop_value(index: usize, count: usize, depth: usize, parent: Value) -> Value {
    let iteration = index + 1;
    let mut map = Map::with_capacity(10);
    map.insert("index".into(), int(index));
    map.insert("iteration".into(), int(iteration));
    map.insert("remaining".into(), int(count - iteration));
    map.insert("count".into(), int(count));
    map.insert("first".into(), Value::Bool(index == 0));
    map.insert("last".into(), Value::Bool(iteration == count));
    map.insert("even".into(), Value::Bool(iteration % 2 == 0));
    map.insert("odd".into(), Value::Bool(iteration % 2 == 1));
    map.insert("depth".into(), int(depth));
    map.insert("parent".into(), parent);
    Value::from(map)
}

impl Renderer<'_> {
    fn env(&self) -> Env<'_> {
        Env {
            scope: &self.scopes,
            functions: self.helpers,
        }
    }

    fn eval(&self, expr: &Expr) -> Result<Value, Error> {
        evaluate(expr, self.env()).map_err(|diagnostic| self.template.error(diagnostic))
    }

    fn eval_lenient(&self, expr: &Expr) -> Result<Value, Error> {
        evaluate_lenient(expr, self.env()).map_err(|diagnostic| self.template.error(diagnostic))
    }

    fn error(&self, message: impl Into<String>, span: Span) -> Error {
        self.template.error(Diagnostic::render(message, span))
    }

    fn nodes(&mut self, nodes: &[Node]) -> Result<Flow, Error> {
        for node in nodes {
            let flow = self.node(node)?;
            if self.out.len() > self.options.max_output_bytes {
                return Err(Error::new(
                    ErrorKind::Render,
                    format!(
                        "the rendered output is larger than the {}-byte limit",
                        self.options.max_output_bytes
                    ),
                )
                .with_template(self.template.name.clone(), self.template.path.as_deref()));
            }
            if flow != Flow::Normal {
                return Ok(flow);
            }
        }
        Ok(Flow::Normal)
    }

    fn passes(&self, test: &Test) -> Result<bool, Error> {
        Ok(match test {
            Test::Truthy(expr) => self.eval(expr)?.is_truthy(),
            Test::Falsy(expr) => !self.eval(expr)?.is_truthy(),
            Test::Isset(expr) => !self.eval_lenient(expr)?.is_null(),
            Test::Empty(expr) => !self.eval_lenient(expr)?.is_truthy(),
        })
    }

    fn node(&mut self, node: &Node) -> Result<Flow, Error> {
        match node {
            Node::Text(span) => self
                .out
                .push_str(&self.template.source[span.start..span.end]),
            Node::Echo { expr, raw, .. } => {
                let value = self.eval(expr)?;
                self.write_value(&value, *raw, expr)
                    .map_err(|diagnostic| self.template.error(diagnostic))?;
            }
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    if self.passes(&branch.test)? {
                        return self.nodes(&branch.body);
                    }
                }
                if let Some(otherwise) = otherwise {
                    return self.nodes(otherwise);
                }
            }
            Node::Switch {
                subject,
                cases,
                default,
                ..
            } => {
                let subject = self.eval(subject)?;
                let mut chosen = default.as_deref();
                'cases: for case in cases {
                    for value in &case.values {
                        if self.eval(value)?.equals(&subject) {
                            chosen = Some(case.body.as_slice());
                            break 'cases;
                        }
                    }
                }
                if let Some(body) = chosen {
                    return Ok(match self.nodes(body)? {
                        Flow::Break => Flow::Normal,
                        flow => flow,
                    });
                }
            }
            Node::Foreach {
                head, body, empty, ..
            } => self.foreach(head, body, empty.as_deref())?,
            Node::Break { when, .. } => {
                if self.condition(when.as_ref())? {
                    return Ok(Flow::Break);
                }
            }
            Node::Continue { when, .. } => {
                if self.condition(when.as_ref())? {
                    return Ok(Flow::Continue);
                }
            }
            Node::Attribute { kind, expr, span } => self.attribute(*kind, expr, *span)?,
            Node::Json { expr, .. } => {
                let value = self.eval(expr)?;
                self.out.push_str(&to_json(&value, true));
            }
            Node::Js { expr, .. } => {
                let value = self.eval(expr)?;
                self.out.push_str(&to_js(&value));
            }
            Node::Method { expr, span } => {
                let Value::Str(method) = self.eval(expr)? else {
                    return Err(self.error("`@method` expects a string such as 'PUT'", *span));
                };
                self.out
                    .push_str(r#"<input type="hidden" name="_method" value=""#);
                escape_html_into(&mut self.out, &method);
                self.out.push_str(r#"">"#);
            }
            _ => {
                return Err(Error::new(ErrorKind::Render, "unsupported template node")
                    .with_template(self.template.name.clone(), self.template.path.as_deref()));
            }
        }
        Ok(Flow::Normal)
    }

    fn condition(&self, when: Option<&Expr>) -> Result<bool, Error> {
        match when {
            Some(expr) => Ok(self.eval(expr)?.is_truthy()),
            None => Ok(true),
        }
    }

    fn foreach(
        &mut self,
        head: &ForeachHead,
        body: &[Node],
        empty: Option<&[Node]>,
    ) -> Result<(), Error> {
        let subject = self.eval(&head.subject)?;
        let items: Vec<(Value, Value)> = match &subject {
            Value::List(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| (int(index), item.clone()))
                .collect(),
            Value::Map(map) => map
                .iter()
                .map(|(key, item)| (Value::Str(key.clone()), item.clone()))
                .collect(),
            other => {
                return Err(self.error(
                    format!(
                        "can't loop over `{}`, which is {}",
                        head.subject,
                        match other.type_name() {
                            "null" => "null".to_owned(),
                            "int" | "html" => format!("an {}", other.type_name()),
                            name => format!("a {name}"),
                        }
                    ),
                    head.subject.span(),
                ));
            }
        };

        if items.is_empty() {
            if let Some(empty) = empty {
                self.nodes(empty)?;
            }
            return Ok(());
        }

        let count = items.len();
        let depth = self.loops.len() + 1;
        let parent = self.loops.last().cloned().unwrap_or(Value::Null);
        let base = self.scopes.bindings.len();
        let value_name: Arc<str> = Arc::from(head.value.as_str());
        let key_name: Option<Arc<str>> = head.key.as_deref().map(Arc::from);
        let loop_name: Arc<str> = Arc::from("loop");

        for (index, (key, item)) in items.into_iter().enumerate() {
            self.iterations += 1;
            if self.iterations > self.options.max_loop_iterations {
                return Err(self.error(
                    format!(
                        "this render looped more than {} times in total",
                        self.options.max_loop_iterations
                    ),
                    head.subject.span(),
                ));
            }
            let current = loop_value(index, count, depth, parent.clone());
            self.scopes.bindings.truncate(base);
            self.scopes
                .bindings
                .push((loop_name.clone(), current.clone()));
            if let Some(key_name) = &key_name {
                self.scopes.bindings.push((key_name.clone(), key));
            }
            self.scopes.bindings.push((value_name.clone(), item));

            self.loops.push(current);
            let flow = self.nodes(body);
            self.loops.pop();
            if flow? == Flow::Break {
                break;
            }
        }
        self.scopes.bindings.truncate(base);
        Ok(())
    }

    fn attribute(&mut self, kind: AttributeKind, expr: &Expr, span: Span) -> Result<(), Error> {
        let value = self.eval(expr)?;
        match kind {
            AttributeKind::Class | AttributeKind::Style => {
                let Value::Map(entries) = &value else {
                    let example = if kind == AttributeKind::Class {
                        "{ 'active': condition }"
                    } else {
                        "{ 'color: red': condition }"
                    };
                    return Err(self.error(
                        format!(
                            "`@{}` expects a map like `{example}`, but `{expr}` is {}",
                            kind.name(),
                            value.type_name()
                        ),
                        span,
                    ));
                };
                let parts: Vec<String> = entries
                    .iter()
                    .filter(|(_, enabled)| enabled.is_truthy())
                    .map(|(name, _)| {
                        if kind == AttributeKind::Style {
                            let style = name.trim();
                            if style.ends_with(';') {
                                style.to_owned()
                            } else {
                                format!("{style};")
                            }
                        } else {
                            name.trim().to_owned()
                        }
                    })
                    .filter(|part| !part.is_empty())
                    .collect();
                let _ = write!(self.out, "{}=\"", kind.name());
                escape_html_into(&mut self.out, &parts.join(" "));
                self.out.push('"');
            }
            _ => {
                if value.is_truthy() {
                    self.out.push_str(kind.name());
                }
            }
        }
        Ok(())
    }

    fn write_value(&mut self, value: &Value, raw: bool, expr: &Expr) -> Result<(), Diagnostic> {
        let span = expr.span();
        match value {
            Value::Null => {}
            Value::Bool(value) => self.out.push_str(if *value { "true" } else { "false" }),
            Value::Int(value) => {
                let _ = write!(self.out, "{value}");
            }
            Value::Float(value) => {
                let _ = write!(self.out, "{value}");
            }
            Value::Html(html) => self.out.push_str(html.as_str()),
            Value::Str(text) => {
                if raw {
                    if self.options.raw_output != RawOutput::AllowStrings {
                        return Err(Diagnostic::render(
                            format!(
                                "`{{!! {expr} !!}}` would print an untrusted string without escaping"
                            ),
                            span,
                        )
                        .with_help(
                            "mark trusted markup in Rust with `rustblade::Html::trusted(..)`, or print it escaped with `{{ }}`",
                        ));
                    }
                    self.out.push_str(text);
                } else if self.options.escape == Escape::None {
                    self.out.push_str(text);
                } else {
                    escape_html_into(&mut self.out, text);
                }
            }
            Value::List(_) | Value::Map(_) => {
                return Err(Diagnostic::render(
                    format!("can't print `{expr}`, which is a {}", value.type_name()),
                    span,
                )
                .with_help(
                    "print one of its items, loop over it with `@foreach`, or use `@json(…)`",
                ));
            }
            _ => {
                return Err(Diagnostic::render(
                    format!("can't print `{expr}`, which is a {}", value.type_name()),
                    span,
                ));
            }
        }
        Ok(())
    }
}
