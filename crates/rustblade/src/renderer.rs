//! Renders parsed templates: echoes, directives, includes, layouts, sections and stacks.
//!
//! Output is built from [`Piece`]s rather than one string, so that `@parent` and `@stack` are
//! markers no template data can forge (Blade uses placeholder strings). Stacks are resolved
//! after the whole render, so a `@push` from anywhere appears in its `@stack`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use rustblade_core::ast::{
    Attr, AttributeKind, ComponentName, IncludeKind, Interp, Node, SectionBody, SectionClose, Test,
};
use rustblade_core::component::{AttributeBag, Slot, camel};
use rustblade_core::diagnostics::{Diagnostic, Span, locate};
use rustblade_core::evaluator::{Env, Scope, arithmetic, evaluate, evaluate_lenient};
use rustblade_core::expression::{
    Expr, ForHead, ForSource, ForeachHead, Literal, RangeAdapter, Statement,
};
use rustblade_core::json::{to_js, to_json};
use rustblade_core::number::php_echo;
use rustblade_core::{Html, Map, Value, escape_html, escape_html_into};

use crate::engine::{Escape, RawOutput, RustBlade};
use crate::error::{Error, ErrorKind};
use crate::helpers::{Helpers, Layered};
use crate::loader::ViewName;

/// A parsed template and what's needed to report errors in it.
pub(crate) struct Compiled {
    pub(crate) name: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) source: String,
    pub(crate) nodes: Vec<Node>,
    /// Whether the source ends exactly at a directive, for the line break Blade puts before
    /// a layout's render (see [`rustblade_core::lexer::ends_with_directive`]).
    ends_with_directive: bool,
}

impl Compiled {
    pub(crate) fn parse(
        name: String,
        path: Option<PathBuf>,
        source: String,
        directives: &rustblade_core::directives::CustomDirectives,
    ) -> Result<Self, Error> {
        match rustblade_core::parser::parse_with(&source, directives) {
            Ok(nodes) => Ok(Self {
                ends_with_directive: rustblade_core::lexer::ends_with_directive(
                    &source, directives,
                ),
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

    /// The layout this template extends, if any, and the data passed to it.
    fn extends(&self) -> Option<(&Expr, Option<&Expr>, Span)> {
        self.nodes.iter().find_map(|node| match node {
            Node::Extends { name, data, span } => Some((name, data.as_ref(), *span)),
            _ => None,
        })
    }

    fn line(&self, span: Span) -> usize {
        locate(&self.source, span.start).line
    }
}

/// Per-render settings from a [`RenderRequest`](crate::RenderRequest).
pub(crate) struct Params {
    pub(crate) shared: Map,
    pub(crate) escape: Option<Escape>,
    pub(crate) fragment: Option<String>,
    pub(crate) helpers: Helpers,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            shared: Map::new(),
            escape: None,
            fragment: None,
            helpers: Helpers::empty(),
        }
    }
}

/// Renders `template` with `context`.
pub(crate) fn render(
    engine: &RustBlade,
    template: Arc<Compiled>,
    context: Map,
    params: Params,
) -> Result<String, Error> {
    let shared = if params.shared.is_empty() {
        Arc::clone(&engine.shared)
    } else {
        let mut shared = (*engine.shared).clone();
        shared.extend(params.shared);
        Arc::new(shared)
    };
    let mut renderer = Renderer {
        engine,
        functions: Layered {
            render: params.helpers,
            engine: &engine.helpers,
            environment: &engine.options.environment,
            conditions: &engine.directives.condition,
            gate: shared
                .get(crate::gate::GATE_VARIABLE)
                .cloned()
                .unwrap_or(Value::Null),
        },
        escape: params.escape.unwrap_or(engine.options.escape),
        fragment: params.fragment,
        fragment_result: None,
        template: Arc::clone(&template),
        scopes: Scopes {
            data: Arc::new(context),
            shared,
            bindings: Vec::new(),
        },
        slot_collectors: Vec::new(),
        ancestors: Vec::new(),
        component: None,
        loops: Vec::new(),
        reads_loop: HashMap::new(),
        includes: HashMap::new(),
        component_views: HashMap::new(),
        pinned: Vec::new(),
        iterations: 0,
        depth: 0,
        views: Vec::new(),
        out: Out::new(),
        sections: HashMap::new(),
        stacks: HashMap::new(),
        once: HashSet::new(),
    };
    renderer.view(template)?;
    renderer.finish()
}

/// How rendering continues after a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Normal,
    Break,
    Continue,
}

/// Whether `expr`'s value is a string written in the template itself: a literal, or a
/// conditional choosing between such strings. `{!! '<b>x</b>' !!}` prints it as it is, as Blade
/// does: it is as trusted as the template's own text. A string from data still needs
/// `Html::trusted` (D-1).
fn written_in_template(expr: &Expr) -> bool {
    match expr {
        Expr::Literal {
            value: Literal::Str(_),
            ..
        } => true,
        Expr::Conditional {
            then: Some(then),
            otherwise,
            ..
        } => written_in_template(then) && written_in_template(otherwise),
        _ => false,
    }
}

/// The characters PHP's `trim` removes by default.
const PHP_TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

/// A piece of output.
#[derive(Clone, Debug)]
enum Piece {
    Text(String),
    /// Where a section's `@parent` content goes.
    Parent,
}

/// The output: a stack of buffers, so that sections and pushes can be captured.
struct Out {
    buffers: Vec<Vec<Piece>>,
    /// Every byte written, including captured and discarded output: the work done.
    bytes: usize,
}

impl Out {
    fn new() -> Self {
        Self {
            buffers: vec![Vec::new()],
            bytes: 0,
        }
    }

    fn buffer(&mut self) -> &mut Vec<Piece> {
        self.buffers.last_mut().expect("there is always a buffer")
    }

    fn text(&mut self) -> &mut String {
        let buffer = self.buffer();
        if !matches!(buffer.last(), Some(Piece::Text(_))) {
            buffer.push(Piece::Text(String::new()));
        }
        match buffer.last_mut() {
            Some(Piece::Text(text)) => text,
            _ => unreachable!("a text piece was just ensured"),
        }
    }

    fn push_str(&mut self, text: &str) {
        self.bytes += text.len();
        self.text().push_str(text);
    }

    fn push_escaped(&mut self, text: &str) {
        let added = {
            let out = self.text();
            let before = out.len();
            escape_html_into(out, text);
            out.len() - before
        };
        self.bytes += added;
    }

    fn piece(&mut self, piece: Piece) {
        match piece {
            Piece::Text(text) => self.push_str(&text),
            other => self.buffer().push(other),
        }
    }

    fn begin(&mut self) {
        self.buffers.push(Vec::new());
    }

    /// Where the next output goes in the current buffer: a piece, and a byte offset in it.
    fn mark(&mut self) -> (usize, usize) {
        let buffer = self.buffer();
        match buffer.last() {
            Some(Piece::Text(text)) => (buffer.len() - 1, text.len()),
            _ => (buffer.len(), 0),
        }
    }

    /// PHP's `ltrim` on the output written since `mark`.
    fn trim_start_from(&mut self, (mut index, mut offset): (usize, usize)) {
        let buffer = self.buffer();
        while let Some(Piece::Text(text)) = buffer.get_mut(index) {
            let rest = &text[offset..];
            let cut = rest.len() - rest.trim_start_matches(PHP_TRIM).len();
            text.replace_range(offset..offset + cut, "");
            if text.len() > offset {
                return;
            }
            index += 1;
            offset = 0;
        }
    }

    fn end(&mut self) -> Vec<Piece> {
        self.buffers.pop().expect("begin and end are paired")
    }
}

#[derive(Default)]
struct StackContent {
    pushes: Vec<Vec<Piece>>,
    prepends: Vec<Vec<Piece>>,
}

/// Variables: loop and include bindings (innermost last), over the view's data (the render's
/// context, or a component's props, attributes and slots), over data shared engine-wide.
struct Scopes {
    data: Arc<Map>,
    shared: Arc<Map>,
    bindings: Vec<(Arc<str>, Value)>,
}

impl Scope for Scopes {
    fn lookup(&self, name: &str) -> Option<&Value> {
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| &**bound == name)
            .map(|(_, value)| value)
            .or_else(|| self.data.get(name))
            .or_else(|| self.shared.get(name))
    }
}

struct Renderer<'a> {
    engine: &'a RustBlade,
    functions: Layered<'a>,
    escape: Escape,
    /// The fragment a host asked for, and its content once rendered.
    fragment: Option<String>,
    fragment_result: Option<Vec<Piece>>,
    /// The template whose nodes are rendering, for source text and error locations.
    template: Arc<Compiled>,
    scopes: Scopes,
    /// The named slots of the components whose content is rendering, innermost last.
    slot_collectors: Vec<Vec<(String, Value)>>,
    /// The attributes passed to the components that have started, nearest last, for `@aware`.
    ancestors: Vec<Arc<Map>>,
    /// The component whose view is rendering, if any.
    component: Option<String>,
    /// The `loop` values of the enclosing loops, innermost last.
    loops: Vec<Value>,
    /// For each loop body (by address), whether it may read `loop`: see [`may_read_loop`].
    reads_loop: HashMap<usize, bool>,
    /// The view of each `@include` with a literal name (by the address of its arguments),
    /// once loaded: an include in a loop is looked up once per render, not per iteration.
    includes: HashMap<usize, Arc<Compiled>>,
    /// Each component's view by component name, once found: a component used in a loop
    /// resolves its view once per render.
    component_views: HashMap<String, Arc<Compiled>>,
    /// The templates whose node addresses key `reads_loop` and `includes`, kept alive for the
    /// render so that no other template can take an address over.
    pinned: Vec<Arc<Compiled>>,
    iterations: u64,
    /// Blocks, includes and layouts currently open: one budget for all nesting.
    depth: usize,
    /// The views being rendered, outermost first, for messages.
    views: Vec<Arc<Compiled>>,
    out: Out,
    sections: HashMap<String, Vec<Piece>>,
    stacks: HashMap<String, StackContent>,
    once: HashSet<String>,
}

fn int(value: usize) -> Value {
    Value::Int(i64::try_from(value).unwrap_or(i64::MAX))
}

fn article(type_name: &str) -> String {
    match type_name {
        "null" => "null".to_owned(),
        "int" | "html" => format!("an {type_name}"),
        name => format!("a {name}"),
    }
}

/// The names of a component view's `attributes` and `slot` variables, allocated once.
static ATTRIBUTES: std::sync::LazyLock<Arc<str>> =
    std::sync::LazyLock::new(|| Arc::from("attributes"));
static SLOT: std::sync::LazyLock<Arc<str>> = std::sync::LazyLock::new(|| Arc::from("slot"));

/// The `loop` variable's field names, allocated once per process rather than per iteration.
static LOOP_FIELDS: std::sync::LazyLock<[Arc<str>; 10]> = std::sync::LazyLock::new(|| {
    [
        "index",
        "iteration",
        "remaining",
        "count",
        "first",
        "last",
        "even",
        "odd",
        "depth",
        "parent",
    ]
    .map(Arc::from)
});

/// Whether `nodes` may read the `loop` variable. Building `loop` for every iteration is most of
/// a simple loop's cost, so a body that can't see it skips it. This errs towards `true`: a node
/// or expression kind not handled here counts as reading it, and so does an include, whose view
/// sees the caller's variables, `loop` included, as in Blade. Components, `@each` and directive
/// components render their views in scopes of their own, but their attributes, data and slot
/// content are in the loop's scope, so those are checked.
fn may_read_loop(nodes: &[Node]) -> bool {
    nodes.iter().any(node_may_read_loop)
}

fn node_may_read_loop(node: &Node) -> bool {
    match node {
        Node::Text(_) => false,
        Node::Echo { expr, .. }
        | Node::Attribute { expr, .. }
        | Node::Json { expr, .. }
        | Node::Js { expr, .. }
        | Node::Method { expr, .. } => expr_reads_loop(expr),
        Node::Break { when, .. } | Node::Continue { when, .. } => {
            when.as_ref().is_some_and(expr_reads_loop)
        }
        Node::If {
            branches,
            otherwise,
            ..
        } => {
            branches.iter().any(|branch| {
                let reads_loop = match &branch.test {
                    Test::Truthy(expr)
                    | Test::Falsy(expr)
                    | Test::Empty(expr)
                    | Test::HasSection(expr)
                    | Test::SectionMissing(expr) => expr_reads_loop(expr),
                    Test::Isset(exprs) => exprs.iter().any(expr_reads_loop),
                };
                reads_loop || may_read_loop(&branch.body)
            }) || otherwise.as_deref().is_some_and(may_read_loop)
        }
        Node::Switch {
            subject,
            cases,
            default,
            ..
        } => {
            expr_reads_loop(subject)
                || cases.iter().any(|case| {
                    case.values.iter().any(expr_reads_loop) || may_read_loop(&case.body)
                })
                || default.as_deref().is_some_and(may_read_loop)
        }
        // An inner loop's own `loop` has this one as its `parent`.
        Node::Foreach {
            head, body, empty, ..
        } => {
            expr_reads_loop(&head.subject)
                || may_read_loop(body)
                || empty.as_deref().is_some_and(may_read_loop)
        }
        Node::Component {
            name, attrs, body, ..
        } => {
            matches!(name, ComponentName::Dynamic(expr) if expr_reads_loop(expr))
                || attrs.iter().any(attr_reads_loop)
                || body.as_deref().is_some_and(may_read_loop)
        }
        Node::Slot { attrs, body, .. } => attrs.iter().any(attr_reads_loop) || may_read_loop(body),
        _ => true,
    }
}

fn attr_reads_loop(attr: &Attr) -> bool {
    match attr {
        Attr::Literal { value, .. } => value.as_deref().is_some_and(|parts| {
            parts
                .iter()
                .any(|part| matches!(part, Interp::Echo(expr) if expr_reads_loop(expr)))
        }),
        Attr::Bound { expr, .. } | Attr::Forward { expr, .. } => expr_reads_loop(expr),
    }
}

fn expr_reads_loop(expr: &Expr) -> bool {
    match expr {
        Expr::Literal { .. } => false,
        Expr::Var { name, .. } => name == "loop",
        Expr::Get { object, .. } => expr_reads_loop(object),
        Expr::Index { object, index, .. } => expr_reads_loop(object) || expr_reads_loop(index),
        Expr::Call { args, .. } => args.iter().any(expr_reads_loop),
        Expr::Method { object, args, .. } => {
            expr_reads_loop(object) || args.iter().any(expr_reads_loop)
        }
        Expr::Unary { expr, .. } => expr_reads_loop(expr),
        Expr::Binary { lhs, rhs, .. } => expr_reads_loop(lhs) || expr_reads_loop(rhs),
        Expr::Conditional {
            condition,
            then,
            otherwise,
            ..
        } => {
            expr_reads_loop(condition)
                || then.as_deref().is_some_and(expr_reads_loop)
                || expr_reads_loop(otherwise)
        }
        Expr::List { items, .. } => items.iter().any(expr_reads_loop),
        Expr::Map { entries, .. } => entries.iter().any(|(_, value)| expr_reads_loop(value)),
        _ => true,
    }
}

/// `loop` with its fields in place and null values, for [`loop_value`] to fill in.
static LOOP_TEMPLATE: std::sync::LazyLock<Map> = std::sync::LazyLock::new(|| {
    LOOP_FIELDS
        .iter()
        .cloned()
        .zip(std::iter::repeat(Value::Null))
        .collect()
});

/// Blade's `$loop`: `index` counts from 0, `iteration` from 1, and `depth` is 1 for the
/// outermost loop.
fn loop_value(index: usize, count: usize, depth: usize, parent: Value) -> Value {
    let iteration = index + 1;
    let values = [
        int(index),
        int(iteration),
        int(count - iteration),
        int(count),
        Value::Bool(index == 0),
        Value::Bool(iteration == count),
        Value::Bool(iteration % 2 == 0),
        Value::Bool(iteration % 2 == 1),
        int(depth),
        parent,
    ];
    // Cloning a map keeps its keys' hashes, so this skips hashing the ten names again.
    let mut map = LOOP_TEMPLATE.clone();
    for (slot, value) in map.values_mut().zip(values) {
        *slot = value;
    }
    Value::from(map)
}

/// The text of `pieces`, without markers: a slot is plain markup.
fn text_of(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Replaces each `@parent` marker in `child` with `parent`.
fn fill_parent(child: &[Piece], parent: &[Piece]) -> Vec<Piece> {
    let mut filled = Vec::with_capacity(child.len() + parent.len());
    for piece in child {
        match piece {
            Piece::Parent => filled.extend(parent.iter().cloned()),
            other => filled.push(other.clone()),
        }
    }
    filled
}

impl Renderer<'_> {
    fn env(&self) -> Env<'_> {
        Env {
            scope: &self.scopes,
            functions: &self.functions,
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

    /// Evaluates `expr`, which must be a string, such as a section's name.
    fn string(&self, expr: &Expr, what: &str) -> Result<String, Error> {
        match self.eval(expr)? {
            value if value.as_text().is_some() => {
                Ok(value.as_text().unwrap_or_default().to_owned())
            }
            other => Err(self.error(
                format!(
                    "{what} must be a string, but `{expr}` is {}",
                    article(other.type_name())
                ),
                expr.span(),
            )),
        }
    }

    fn view_name(&self, expr: &Expr) -> Result<ViewName, Error> {
        let name = self.string(expr, "a view name")?;
        ViewName::parse(&name).map_err(|error| {
            self.error(error.to_string(), expr.span())
                .with_kind(ErrorKind::InvalidName)
        })
    }

    /// Loads a view for a directive at `span`. A load failure is reported at the directive.
    fn load(&self, name: &ViewName, span: Span) -> Result<Arc<Compiled>, Error> {
        self.engine.compiled(name).map_err(|error| {
            if error.line().is_some() {
                // A syntax error inside the loaded template: it points at that template.
                let note = format!(
                    "loaded from {}:{}",
                    self.template.name,
                    self.template.line(span)
                );
                return error.with_note(note);
            }
            self.error(error.message().to_owned(), span)
                .with_kind(error.kind())
        })
    }

    fn finish(mut self) -> Result<String, Error> {
        let mut pieces = self.out.end();
        if let Some(fragment) = &self.fragment {
            match self.fragment_result.take() {
                Some(captured) => pieces = captured,
                None => {
                    return Err(Error::new(
                        ErrorKind::Render,
                        format!("the view has no fragment `{fragment}`"),
                    )
                    .with_template(self.template.name.clone(), self.template.path.as_deref()));
                }
            }
        }
        let mut html = String::with_capacity(self.out.bytes);
        self.flatten(&pieces, &mut html)?;
        Ok(html)
    }

    /// Writes the output. Stacks can repeat content, so the output limit is checked here too,
    /// not only while rendering.
    fn flatten(&self, pieces: &[Piece], html: &mut String) -> Result<(), Error> {
        for piece in pieces {
            match piece {
                Piece::Text(text) => {
                    if html.len() + text.len() > self.engine.options.max_output_bytes {
                        return Err(Error::new(
                            ErrorKind::Render,
                            format!(
                                "the rendered output is larger than the {}-byte limit",
                                self.engine.options.max_output_bytes
                            ),
                        )
                        .with_template(self.template.name.clone(), self.template.path.as_deref()));
                    }
                    html.push_str(text);
                }
                Piece::Parent => {}
            }
        }
        Ok(())
    }

    /// The views being rendered, outermost first, for error notes.
    fn view_chain(&self) -> String {
        let names: Vec<&str> = self.views.iter().map(|view| view.name.as_str()).collect();
        names.join(" → ")
    }

    /// Renders a whole view: its own nodes, then its layout if it `@extends` one.
    fn view(&mut self, template: Arc<Compiled>) -> Result<(), Error> {
        self.views.push(Arc::clone(&template));
        let previous = std::mem::replace(&mut self.template, Arc::clone(&template));
        // Laravel's PHP engine returns `ltrim(ob_get_clean())`: every view's output, a page,
        // layout, include or component, starts without white space.
        let start = self.out.mark();
        let result = self.view_body(&template);
        self.out.trim_start_from(start);
        self.template = previous;
        self.views.pop();
        result
    }

    fn view_body(&mut self, template: &Arc<Compiled>) -> Result<(), Error> {
        let Some((layout, data, span)) = template.extends() else {
            self.nodes(&template.nodes)?;
            return Ok(());
        };

        // A child renders first: its sections and pushes are recorded, and any other output is
        // printed before the layout, as in Blade, which compiles `@extends` to a render of the
        // layout at the end of the child (checked in tests/laravel-conformance).
        self.nodes(&template.nodes)?;
        // Blade appends the layout's render after a line break, which PHP drops when the
        // template ends with a directive's `?>`.
        if !template.ends_with_directive {
            self.out.push_str("\n");
        }

        let name = self.view_name(layout)?;
        let name_text = name.to_string();
        if self.views.iter().any(|view| view.name == name_text) {
            return Err(self.error(
                format!("layout cycle: {} → {name}", self.view_chain()),
                span,
            ));
        }
        let layout = self.load(&name, span)?;
        let child = template.name.clone();

        // `@extends('layout', { … })`: the data is evaluated after the child, in its scope,
        // and sits over the child's variables in the layout, as in Blade.
        let base = self.scopes.bindings.len();
        if let Some(expr) = data {
            let Value::Map(map) = self.eval(expr)? else {
                return Err(self.error(
                    format!(
                        "a layout's data must be a map like `{{ title: title }}`, but `{expr}` isn't"
                    ),
                    expr.span(),
                ));
            };
            for (key, value) in map.iter() {
                self.scopes.bindings.push((Arc::clone(key), value.clone()));
            }
        }
        let result = self
            .view(layout)
            .map_err(|error| error.with_note(format!("the layout of `{child}`")));
        self.scopes.bindings.truncate(base);
        result
    }

    fn nodes(&mut self, nodes: &[Node]) -> Result<Flow, Error> {
        self.depth += 1;
        let result = if self.depth > self.engine.options.max_depth {
            Err(Error::new(
                ErrorKind::Render,
                format!(
                    "templates are nested more than {} levels deep (blocks, includes and layouts together)",
                    self.engine.options.max_depth
                ),
            )
            .with_template(self.template.name.clone(), self.template.path.as_deref())
            .with_note(format!("views: {}", self.view_chain())))
        } else {
            self.nodes_inner(nodes)
        };
        self.depth -= 1;
        result
    }

    fn nodes_inner(&mut self, nodes: &[Node]) -> Result<Flow, Error> {
        for node in nodes {
            let flow = self.node(node)?;
            if self.out.bytes > self.engine.options.max_output_bytes {
                return Err(Error::new(
                    ErrorKind::Render,
                    format!(
                        "the rendered output is larger than the {}-byte limit",
                        self.engine.options.max_output_bytes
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
            Test::Isset(exprs) => {
                // PHP's `isset(a, b)`: stops at the first value that isn't set.
                for expr in exprs {
                    if self.eval_lenient(expr)?.is_null() {
                        return Ok(false);
                    }
                }
                true
            }
            Test::Empty(expr) => !self.eval_lenient(expr)?.is_truthy(),
            Test::HasSection(expr) => {
                self.section_has_content(&self.string(expr, "a section name")?)
            }
            Test::SectionMissing(expr) => {
                !self.section_has_content(&self.string(expr, "a section name")?)
            }
        })
    }

    /// `@hasSection`'s test. Blade compiles it to `! empty(trim($__env->yieldContent(…)))`,
    /// so a section that is empty or only white space counts as missing, and so does one
    /// whose text is `0` (PHP's `empty`).
    fn section_has_content(&self, name: &str) -> bool {
        let Some(pieces) = self.sections.get(name) else {
            return false;
        };
        let mut text = String::new();
        for piece in pieces {
            match piece {
                Piece::Text(part) => text.push_str(part),
                Piece::Parent => {}
            }
        }
        !matches!(text.trim_matches(PHP_TRIM), "" | "0")
    }

    #[allow(clippy::too_many_lines)]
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
                self.out.push_escaped(&method);
                self.out.push_str(r#"">"#);
            }
            Node::Include { kind, args, span } => self.include(*kind, args, *span)?,
            Node::Extends { .. } => {}
            Node::Section {
                name, body, show, ..
            } => return self.section(name, body, *show),
            Node::Yield { name, default, .. } => {
                let name = self.string(name, "a section name")?;
                if let Some(pieces) = self.sections.get(&name).cloned() {
                    for piece in pieces {
                        if !matches!(piece, Piece::Parent) {
                            self.out.piece(piece);
                        }
                    }
                } else if let Some(default) = default {
                    let value = self.eval(default)?;
                    self.write_value(&value, false, default)
                        .map_err(|diagnostic| self.template.error(diagnostic))?;
                }
            }
            Node::Parent { .. } => self.out.piece(Piece::Parent),
            Node::Push {
                stack,
                prepend,
                once,
                when,
                body,
                span,
            } => {
                if let Some(when) = when {
                    if !self.eval(when)?.is_truthy() {
                        return Ok(Flow::Normal);
                    }
                }
                let stack = self.string(stack, "a stack name")?;
                if let Some(key) = once {
                    let key = match key {
                        Some(key) => {
                            format!("push:{stack}:{}", self.string(key, "a `@pushOnce` key")?)
                        }
                        None => format!("at:{}:{}", self.template.name, span.start),
                    };
                    if !self.once.insert(key) {
                        return Ok(Flow::Normal);
                    }
                }
                self.out.begin();
                let flow = self.nodes(body);
                let pieces = self.out.end();
                let content = self.stacks.entry(stack).or_default();
                if *prepend {
                    content.prepends.push(pieces);
                } else {
                    content.pushes.push(pieces);
                }
                return flow;
            }
            // What has been pushed so far, as in Blade: a push after the `@stack` doesn't
            // show (a child view's pushes come before its layout's stacks, as it renders
            // first).
            Node::Stack { name, .. } => {
                let name = self.string(name, "a stack name")?;
                if let Some(stack) = self.stacks.get(&name) {
                    let pieces: Vec<Piece> = stack
                        .prepends
                        .iter()
                        .rev()
                        .chain(&stack.pushes)
                        .flatten()
                        .cloned()
                        .collect();
                    for piece in pieces {
                        self.out.piece(piece);
                    }
                }
            }
            Node::Component {
                name,
                attrs,
                body,
                span,
            } => self.component(name, attrs, body.as_deref(), *span)?,
            Node::Slot {
                name, attrs, body, ..
            } => {
                let (attributes, _) = self.attribute_bag(attrs)?;
                self.out.begin();
                let flow = self.nodes(body);
                let pieces = self.out.end();
                flow?;
                let slot = Slot::new(Html::trusted(text_of(&pieces).trim()), attributes);
                match self.slot_collectors.last_mut() {
                    Some(slots) => slots.push((name.clone(), Value::Slot(Arc::new(slot)))),
                    None => unreachable!("the parser only allows slots inside components"),
                }
            }
            Node::Props {
                required,
                defaults,
                span,
            } => self.props(required, defaults, *span)?,
            Node::Aware { entries, span } => self.aware(entries, *span)?,
            Node::Fragment { name, body, .. } => {
                let name = self.string(name, "a fragment name")?;
                let capture = self.fragment.as_deref() == Some(name.as_str())
                    && self.fragment_result.is_none();
                if !capture {
                    return self.nodes(body);
                }
                self.out.begin();
                let flow = self.nodes(body);
                let pieces = self.out.end();
                for piece in &pieces {
                    self.out.piece(piece.clone());
                }
                self.fragment_result = Some(pieces);
                return flow;
            }
            Node::Bind {
                helper,
                args,
                var,
                body,
                otherwise,
                span,
            } => {
                let values = args
                    .iter()
                    .map(|arg| self.eval(arg))
                    .collect::<Result<Vec<_>, _>>()?;
                let value = match rustblade_core::evaluator::Functions::call(
                    &self.functions,
                    helper,
                    &values,
                ) {
                    Some(Ok(value)) => value,
                    Some(Err(message)) => {
                        return Err(self.error(format!("`{helper}(…)` failed: {message}"), *span));
                    }
                    None => {
                        return Err(self.error(
                            format!("`@{helper}` needs the `{helper}` helper, which isn't registered"),
                            *span,
                        )
                        .with_note("the Laravel Rust adapter registers it; standalone, register it with `Builder::helper`"));
                    }
                };
                if value.is_null() {
                    if let Some(otherwise) = otherwise {
                        return self.nodes(otherwise);
                    }
                    return Ok(Flow::Normal);
                }
                let base = self.scopes.bindings.len();
                self.scopes.bindings.push((Arc::from(var.as_str()), value));
                let flow = self.nodes(body);
                self.scopes.bindings.truncate(base);
                return flow;
            }
            Node::Once { body, span } => {
                let key = format!("at:{}:{}", self.template.name, span.start);
                if self.once.insert(key) {
                    return self.nodes(body);
                }
            }
            Node::Custom {
                name, args, span, ..
            } => self.custom_directive(name, args, *span)?,
            Node::Code { statements, .. } => self.code(statements)?,
            Node::For { head, body, span } => return self.for_loop(head, body, *span),
            Node::While {
                condition,
                body,
                span,
            } => return self.while_loop(condition, body, *span),
            Node::Each { args, span } => self.each(args, *span)?,
            Node::DirectiveComponent {
                first,
                args,
                body,
                span,
            } => self.directive_component(*first, args, body, *span)?,
            Node::DirectiveSlot { args, body, .. } => {
                let name = self.string(&args[0], "a slot name")?;
                let value = match body {
                    // `@slot('name', value)`: the value itself, as Laravel stores it.
                    None => self.eval(&args[1])?,
                    Some(body) => {
                        let mut attributes = AttributeBag::new();
                        if let Some(expr) = args.get(2) {
                            match self.eval(expr)? {
                                Value::Map(map) => {
                                    for (key, value) in map.iter() {
                                        attributes.insert(key.to_string(), value.clone());
                                    }
                                }
                                Value::Null => {}
                                other => {
                                    return Err(self.error(
                                        format!(
                                            "a slot's attributes must be a map, but `{expr}` is {}",
                                            article(other.type_name())
                                        ),
                                        expr.span(),
                                    ));
                                }
                            }
                        }
                        self.out.begin();
                        let flow = self.nodes(body);
                        let pieces = self.out.end();
                        flow?;
                        Value::Slot(Arc::new(Slot::new(
                            Html::trusted(text_of(&pieces).trim()),
                            attributes,
                        )))
                    }
                };
                match self.slot_collectors.last_mut() {
                    Some(slots) => slots.push((name, value)),
                    None => unreachable!("the parser only allows `@slot` inside `@component`"),
                }
            }
            Node::SectionClosedBy {
                name, body, close, ..
            } => {
                let name = self.string(name, "a section name")?;
                self.out.begin();
                let flow = self.nodes(body);
                let pieces = self.out.end();
                let flow = flow?;
                let combined = match (close, self.sections.remove(&name)) {
                    (SectionClose::Append, Some(mut existing)) => {
                        existing.extend(pieces);
                        existing
                    }
                    _ => pieces,
                };
                self.sections.insert(name, combined);
                return Ok(flow);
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

    /// Records a section, Blade-style: content defined earlier (by a child) wins, with its
    /// `@parent` replaced by this content.
    fn section(&mut self, name: &Expr, body: &SectionBody, show: bool) -> Result<Flow, Error> {
        let name = self.string(name, "a section name")?;
        self.out.begin();
        let flow = match body {
            SectionBody::Block(nodes) => self.nodes(nodes),
            SectionBody::Inline(expr) => match self.eval(expr) {
                Ok(value) => match self.write_value(&value, false, expr) {
                    Ok(()) => Ok(Flow::Normal),
                    Err(diagnostic) => Err(self.template.error(diagnostic)),
                },
                Err(error) => Err(error),
            },
        };
        let pieces = self.out.end();
        let flow = flow?;

        let combined = match self.sections.get(&name) {
            Some(child) => fill_parent(child, &pieces),
            None => pieces,
        };
        if show {
            for piece in &combined {
                if !matches!(piece, Piece::Parent) {
                    self.out.piece(piece.clone());
                }
            }
        }
        self.sections.insert(name, combined);
        Ok(flow)
    }

    /// Keeps the current template alive until the render ends: see `pinned`.
    fn pin_template(&mut self) {
        if !self
            .pinned
            .iter()
            .any(|template| Arc::ptr_eq(template, &self.template))
        {
            self.pinned.push(Arc::clone(&self.template));
        }
    }

    fn include(&mut self, kind: IncludeKind, args: &[Expr], span: Span) -> Result<(), Error> {
        // `@include('literal')` seen before in this render: its view is already loaded.
        let key = args.as_ptr() as usize;
        let literal = kind == IncludeKind::Include && matches!(args[0], Expr::Literal { .. });
        let cached = if literal {
            self.includes.get(&key).cloned()
        } else {
            None
        };
        if let Some(template) = cached {
            let data = self.include_data(args.get(1))?;
            return self.include_view(template, data, span);
        }

        let (names, data) = match kind {
            IncludeKind::IncludeWhen | IncludeKind::IncludeUnless => {
                let condition = self.eval(&args[0])?.is_truthy();
                if condition != (kind == IncludeKind::IncludeWhen) {
                    return Ok(());
                }
                (vec![self.view_name(&args[1])?], args.get(2))
            }
            IncludeKind::IncludeFirst => {
                let Value::List(items) = self.eval(&args[0])? else {
                    return Err(self.error(
                        "`@includeFirst` expects a list of view names",
                        args[0].span(),
                    ));
                };
                let mut names = Vec::with_capacity(items.len());
                for item in items.iter() {
                    let Value::Str(name) = item else {
                        return Err(self.error(
                            "`@includeFirst` expects a list of view names",
                            args[0].span(),
                        ));
                    };
                    names.push(ViewName::parse(name).map_err(|error| {
                        self.error(error.to_string(), args[0].span())
                            .with_kind(ErrorKind::InvalidName)
                    })?);
                }
                (names, args.get(1))
            }
            _ => (vec![self.view_name(&args[0])?], args.get(1)),
        };

        let data = self.include_data(data)?;

        let mut found = None;
        for name in &names {
            match self.load(name, span) {
                Ok(template) => {
                    found = Some(template);
                    break;
                }
                Err(error)
                    if error.kind() == ErrorKind::NotFound
                        && matches!(kind, IncludeKind::IncludeIf | IncludeKind::IncludeFirst) => {}
                Err(error) => return Err(error),
            }
        }
        let Some(template) = found else {
            if kind == IncludeKind::IncludeIf {
                return Ok(());
            }
            let names: Vec<String> = names.iter().map(ToString::to_string).collect();
            return Err(self
                .error(
                    format!("none of the views exist: {}", names.join(", ")),
                    span,
                )
                .with_kind(ErrorKind::NotFound));
        };

        if let Some((_, _, extends)) = template.extends() {
            return Err(template
                .error(Diagnostic::render(
                    format!(
                        "`{}` extends a layout, so it can't be included",
                        template.name
                    ),
                    extends,
                ))
                .with_note(format!(
                    "included from {}:{}",
                    self.template.name,
                    self.template.line(span)
                )));
        }
        if literal {
            self.includes.insert(key, Arc::clone(&template));
            self.pin_template();
        }
        self.include_view(template, data, span)
    }

    /// An include's data, evaluated in the caller's scope.
    fn include_data(&self, data: Option<&Expr>) -> Result<Option<Arc<Map>>, Error> {
        match data {
            Some(expr) => match self.eval(expr)? {
                Value::Map(map) => Ok(Some(map)),
                other => Err(self.error(
                    format!(
                        "an include's data must be a map like `{{ user: user }}`, but `{expr}` is {}",
                        article(other.type_name())
                    ),
                    expr.span(),
                )),
            },
            None => Ok(None),
        }
    }

    /// Renders an included view (already checked not to extend a layout) with `data`.
    fn include_view(
        &mut self,
        template: Arc<Compiled>,
        data: Option<Arc<Map>>,
        span: Span,
    ) -> Result<(), Error> {
        // The included view sees the caller's variables, with the include's data on top. It
        // gets a copy, as PHP's `include` does: what it assigns (`@code`) stays inside it.
        let base = self.scopes.bindings.len();
        let caller_data = Arc::clone(&self.scopes.data);
        if let Some(data) = data {
            for (key, value) in data.iter() {
                self.scopes.bindings.push((Arc::clone(key), value.clone()));
            }
        }
        let result = self.view(template);
        self.scopes.bindings.truncate(base);
        self.scopes.data = caller_data;
        // `view` has put back the caller's template, so the note is built only on failure.
        result.map_err(|error| {
            error.with_note(format!(
                "included from {}:{}",
                self.template.name,
                self.template.line(span)
            ))
        })
    }

    /// A quoted attribute value on a component tag: literal text and `{{ }}` echoes.
    ///
    /// As in Blade, the literal text is template markup and only the echoes are escaped, so
    /// `title="Tom &amp; Jerry"` prints as written and a trusted-HTML echo isn't escaped. A value
    /// whose literal text has no `&` and whose echoes are all plain values prints the same
    /// either way, so it stays a string (escaped when the bag prints); any other value becomes
    /// trusted HTML.
    /// A quoted component or slot attribute, as Blade compiles it: the text as written, with
    /// each echo escaped by `e()`. The result is [escaped text](Html::escaped_text), a string
    /// in Blade: `{{ }}` escapes it again, as on a Laravel page.
    fn interpolate(&self, parts: &[Interp]) -> Result<Value, Error> {
        let mut markup = String::new();
        for part in parts {
            match part {
                Interp::Text(span) => {
                    markup.push_str(&self.template.source[span.start..span.end]);
                }
                Interp::Echo(expr) => match self.eval(expr)? {
                    Value::Null => {}
                    // `e()` leaves `Htmlable` values alone.
                    Value::Html(html) if !html.is_escaped_text() => markup.push_str(html.as_str()),
                    Value::Slot(slot) => markup.push_str(slot.html().as_str()),
                    Value::Bool(flag) => markup.push_str(if flag { "1" } else { "" }),
                    Value::Int(number) => markup.push_str(&number.to_string()),
                    Value::Float(number) => markup.push_str(&php_echo(number)),
                    value if value.as_text().is_some() => {
                        escape_html_into(&mut markup, value.as_text().unwrap_or_default());
                    }
                    other => {
                        return Err(self.error(
                            format!(
                                "can't print `{expr}` in an attribute, which is {}",
                                article(other.type_name())
                            ),
                            expr.span(),
                        ));
                    }
                },
            }
        }
        Ok(Value::Html(Html::escaped_text(markup)))
    }

    /// Evaluates a tag's attributes, in the caller's scope: the attribute bag, and the values
    /// the component's view gets as variables. As in Blade, a bound string (`:title="$t"`) is
    /// the raw value in the variable and is escaped once in the bag
    /// (`sanitizeComponentAttribute`), so `{{ attributes.get('title') }}` escapes it again.
    fn attribute_bag(&self, attrs: &[Attr]) -> Result<(AttributeBag, Vec<(String, Value)>), Error> {
        let mut bag = AttributeBag::new();
        let mut raw = Vec::new();
        for attr in attrs {
            match attr {
                Attr::Literal { name, value, .. } => {
                    let value = match value {
                        None => Value::Bool(true),
                        Some(parts) => self.interpolate(parts)?,
                    };
                    raw.push((name.clone(), value.clone()));
                    bag.insert(name.clone(), value);
                }
                Attr::Bound { name, expr, .. } => {
                    let value = self.eval(expr)?;
                    let sanitized = match value.as_text() {
                        Some(text) => Value::Html(Html::escaped_text(escape_html(text))),
                        None => value.clone(),
                    };
                    raw.push((name.clone(), value));
                    bag.insert(name.clone(), sanitized);
                }
                Attr::Forward { expr, span } => match self.eval(expr)? {
                    Value::Attributes(forwarded) => {
                        for (name, value) in forwarded.iter() {
                            raw.push((name.to_owned(), value.clone()));
                            bag.insert(name, value.clone());
                        }
                    }
                    other => {
                        return Err(self.error(
                            format!(
                                "only an attribute bag can be forwarded into a tag, but `{expr}` is {}",
                                article(other.type_name())
                            ),
                            *span,
                        ));
                    }
                },
            }
        }
        Ok((bag, raw))
    }

    /// Finds an anonymous component's view: `components/name.blade.rs`, then
    /// `components/name/index.blade.rs`, then `components/name/name.blade.rs`.
    fn component_view(&self, name: &str, span: Span) -> Result<Arc<Compiled>, Error> {
        let (namespace, rest) = match name.split_once("::") {
            Some((namespace, rest)) => (format!("{namespace}::"), rest),
            None => (String::new(), name),
        };
        let base = format!("{namespace}components.{rest}");
        let last = rest.rsplit('.').next().unwrap_or(rest);
        let candidate = |index: usize| match index {
            0 => base.clone(),
            1 => format!("{base}.index"),
            _ => format!("{base}.{last}"),
        };
        // Built one at a time: the first usually exists.
        for index in 0..3 {
            let view = ViewName::parse(&candidate(index)).map_err(|error| {
                self.error(format!("`<x-{name}>`: {error}"), span)
                    .with_kind(ErrorKind::InvalidName)
            })?;
            match self.load(&view, span) {
                Ok(template) => return Ok(template),
                // `load` loads only this view, so `NotFound` means: try the next candidate.
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Err(self
            .error(
                format!(
                    "unknown component `<x-{name}>`: no Rust component has that name, and none of these views exist: {}",
                    (0..3).map(candidate).collect::<Vec<_>>().join(", ")
                ),
                span,
            )
            .with_kind(ErrorKind::NotFound))
    }

    fn component(
        &mut self,
        name: &ComponentName,
        attrs: &[Attr],
        body: Option<&[Node]>,
        span: Span,
    ) -> Result<(), Error> {
        let name = match name {
            ComponentName::Static(name) => name.clone(),
            ComponentName::Dynamic(expr) => self.string(expr, "a component name")?,
        };
        let (bag, raw) = self.attribute_bag(attrs)?;

        // Like Blade's component stack: the attributes passed to this component are visible to
        // `@aware` in components nested in its content and in its view, from the moment the
        // component starts. They are the raw values, as Blade's component data holds them.
        let mut passed = Map::with_capacity(raw.len());
        for (attribute, value) in raw {
            passed.insert(Arc::from(camel(&attribute)), value);
        }
        let passed = Arc::new(passed);
        self.ancestors.push(Arc::clone(&passed));
        let result = self.component_body(&name, bag, &passed, body, span);
        self.ancestors.pop();
        result
    }

    fn component_body(
        &mut self,
        name: &str,
        mut bag: AttributeBag,
        passed: &Map,
        body: Option<&[Node]>,
        span: Span,
    ) -> Result<(), Error> {
        // The content renders first, in the caller's scope: the default slot, and named slots
        // collected from `<x-slot>` nodes. Like Blade, slot content is trimmed.
        let (default, named) = match body {
            None => (Slot::default(), Vec::new()),
            Some(body) => {
                self.slot_collectors.push(Vec::new());
                self.out.begin();
                let flow = self.nodes(body);
                let pieces = self.out.end();
                let named = self.slot_collectors.pop().unwrap_or_default();
                flow?;
                (
                    Slot::new(Html::trusted(text_of(&pieces).trim()), AttributeBag::new()),
                    named,
                )
            }
        };

        let rust = self.engine.components.get(name).cloned();
        let template = match self.component_views.get(name) {
            Some(template) => Arc::clone(template),
            None => {
                let template = match &rust {
                    Some(component) => {
                        let view = ViewName::parse(component.view()).map_err(|error| {
                            self.error(format!("`<x-{name}>`: {error}"), span)
                                .with_kind(ErrorKind::InvalidName)
                        })?;
                        self.load(&view, span)?
                    }
                    None => self.component_view(name, span)?,
                };
                self.component_views
                    .insert(name.to_owned(), Arc::clone(&template));
                template
            }
        };
        if let Some((_, _, extends)) = template.extends() {
            return Err(template.error(Diagnostic::render(
                format!(
                    "the component view `{}` extends a layout, which components can't",
                    template.name
                ),
                extends,
            )));
        }

        // The view's variables: every attribute under its camelCase name (`passed`), then the
        // component's own data, the attribute bag and the slots. A clone keeps the hashes.
        let mut data = passed.clone();
        data.reserve(2 + named.len());
        if let Some(component) = &rust {
            for prop in component.props() {
                bag.remove_prop(prop);
            }
            // A class component's constructor gets each quoted attribute as a string, escaped
            // once, as in Blade: a Rust component gets the same, as `Value::Str`.
            let strings: Map = data
                .iter()
                .map(|(key, value)| {
                    let value = match value {
                        Value::Html(html) if html.is_escaped_text() => Value::from(html.as_str()),
                        value => value.clone(),
                    };
                    (Arc::clone(key), value)
                })
                .collect();
            let extra = component
                .data(&strings)
                .and_then(crate::Context::into_map)
                .map_err(|message| self.error(format!("`<x-{name}>`: {message}"), span))?;
            data.extend(extra);
        }
        data.insert(Arc::clone(&ATTRIBUTES), Value::Attributes(Arc::new(bag)));
        data.insert(Arc::clone(&SLOT), Value::Slot(Arc::new(default)));
        for (slot_name, slot) in named {
            data.insert(Arc::from(slot_name.as_str()), slot);
        }

        // Render the view in an isolated scope: it sees its own data and shared data only.
        let scopes = Scopes {
            data: Arc::new(data),
            shared: Arc::clone(&self.scopes.shared),
            bindings: Vec::new(),
        };
        let outer_scopes = std::mem::replace(&mut self.scopes, scopes);
        let outer_component = self.component.replace(name.to_owned());
        let outer_loops = std::mem::take(&mut self.loops);

        let result = self.view(template);

        self.loops = outer_loops;
        self.component = outer_component;
        self.scopes = outer_scopes;
        // The caller's template is back in place, so the note is built only on failure.
        result.map_err(|error| {
            error.with_note(format!(
                "in `<x-{name}>` at {}:{}",
                self.template.name,
                self.template.line(span)
            ))
        })
    }

    fn bag(&self) -> AttributeBag {
        match self.scopes.data.get("attributes") {
            Some(Value::Attributes(bag)) => (**bag).clone(),
            _ => AttributeBag::new(),
        }
    }

    fn component_name(&self, directive: &str, span: Span) -> Result<String, Error> {
        self.component.clone().ok_or_else(|| {
            self.error(
                format!("`@{directive}` can only be used in a component's view"),
                span,
            )
        })
    }

    /// `@props`: declared props leave the attribute bag; missing ones take their defaults.
    fn props(
        &mut self,
        required: &[String],
        defaults: &[(String, Expr)],
        span: Span,
    ) -> Result<(), Error> {
        let component = self.component_name("props", span)?;
        let mut bag = self.bag();
        for prop in required {
            if bag.remove_prop(prop).is_none() {
                return Err(self.error(
                    format!("`<x-{component}>` requires the prop `{prop}`, which wasn't passed"),
                    span,
                ));
            }
        }
        let mut set = Vec::new();
        for (prop, default) in defaults {
            if bag.remove_prop(prop).is_none() {
                set.push((prop.clone(), self.eval(default)?));
            }
        }
        let data = Arc::make_mut(&mut self.scopes.data);
        for (prop, value) in set {
            data.insert(Arc::from(prop.as_str()), value);
        }
        data.insert(Arc::clone(&ATTRIBUTES), Value::Attributes(Arc::new(bag)));
        Ok(())
    }

    /// `@aware`: a prop passed to this component wins; otherwise the nearest enclosing
    /// component's value; otherwise the default.
    fn aware(&mut self, entries: &[(String, Option<Expr>)], span: Span) -> Result<(), Error> {
        self.component_name("aware", span)?;
        let mut bag = self.bag();
        let mut set = Vec::new();
        for (prop, default) in entries {
            if bag.remove_prop(prop).is_some() {
                continue;
            }
            // The innermost entry is this component's own; look in its parents.
            let inherited = self
                .ancestors
                .iter()
                .rev()
                .skip(1)
                .find_map(|data| data.get(prop.as_str()).cloned());
            let value = match (inherited, default) {
                (Some(value), _) => value,
                (None, Some(default)) => self.eval(default)?,
                (None, None) => Value::Null,
            };
            set.push((prop.clone(), value));
        }
        let data = Arc::make_mut(&mut self.scopes.data);
        for (prop, value) in set {
            data.insert(Arc::from(prop.as_str()), value);
        }
        data.insert(Arc::clone(&ATTRIBUTES), Value::Attributes(Arc::new(bag)));
        Ok(())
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
                        article(other.type_name())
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
        let key = body.as_ptr() as usize;
        let reads_loop = match self.reads_loop.get(&key) {
            Some(&reads) => reads,
            None => {
                let reads = may_read_loop(body);
                self.reads_loop.insert(key, reads);
                self.pin_template();
                reads
            }
        };
        let depth = self.loops.len() + 1;
        let parent = self.loops.last().cloned().unwrap_or(Value::Null);
        let base = self.scopes.bindings.len();
        let value_name: Arc<str> = Arc::from(head.value.as_str());
        let key_name: Option<Arc<str>> = head.key.as_deref().map(Arc::from);
        let loop_name: Arc<str> = Arc::from("loop");
        let mut last = None;

        for (index, (key, item)) in items.into_iter().enumerate() {
            self.iterations += 1;
            if self.iterations > self.engine.options.max_loop_iterations {
                return Err(self.error(
                    format!(
                        "this render looped more than {} times in total",
                        self.engine.options.max_loop_iterations
                    ),
                    head.subject.span(),
                ));
            }
            // Without `loop`, a placeholder keeps the depth of nested loops right.
            let current = if reads_loop {
                loop_value(index, count, depth, parent.clone())
            } else {
                Value::Null
            };
            self.scopes.bindings.truncate(base);
            if reads_loop {
                self.scopes
                    .bindings
                    .push((Arc::clone(&loop_name), current.clone()));
            }
            if let Some(key_name) = &key_name {
                self.scopes
                    .bindings
                    .push((Arc::clone(key_name), key.clone()));
            }
            self.scopes
                .bindings
                .push((Arc::clone(&value_name), item.clone()));
            last = Some((key, item));

            self.loops.push(current);
            let flow = self.nodes(body);
            self.loops.pop();
            if flow? == Flow::Break {
                break;
            }
        }
        self.scopes.bindings.truncate(base);
        // As in PHP, the loop's variables keep their last values after the loop.
        if let Some((key, item)) = last {
            if let Some(key_name) = key_name {
                self.scopes.bindings.push((key_name, key));
            }
            self.scopes.bindings.push((value_name, item));
        }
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
                        let part = name.trim();
                        if kind == AttributeKind::Style && !part.ends_with(';') {
                            format!("{part};")
                        } else {
                            part.to_owned()
                        }
                    })
                    .filter(|part| !part.is_empty())
                    .collect();
                self.out.push_str(kind.name());
                self.out.push_str("=\"");
                self.out.push_escaped(&parts.join(" "));
                self.out.push_str("\"");
            }
            _ => {
                if value.is_truthy() {
                    self.out.push_str(kind.name());
                }
            }
        }
        Ok(())
    }

    /// `@each(view, data, iterator, empty?)`, as Laravel's `Factory::renderEach`.
    fn each(&mut self, args: &[Expr], span: Span) -> Result<(), Error> {
        let view = self.view_name(&args[0])?;
        let items: Vec<(Value, Value)> = match self.eval(&args[1])? {
            Value::List(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| (Value::Int(index as i64), item.clone()))
                .collect(),
            Value::Map(map) => map
                .iter()
                .map(|(key, value)| (Value::from(&**key), value.clone()))
                .collect(),
            other => {
                return Err(self.error(
                    format!(
                        "`@each` loops over a list or a map, but `{}` is {}",
                        args[1],
                        article(other.type_name())
                    ),
                    args[1].span(),
                ));
            }
        };
        let iterator: Arc<str> = Arc::from(self.string(&args[2], "a variable name")?.as_str());

        if !items.is_empty() {
            let template = self.load(&view, span)?;
            for (key, value) in items {
                let mut data = Map::new();
                data.insert(Arc::from("key"), key);
                data.insert(Arc::clone(&iterator), value);
                self.isolated(Arc::clone(&template), data, span)?;
            }
            return Ok(());
        }
        let Some(empty) = args.get(3) else {
            return Ok(());
        };
        let empty_name = self.string(empty, "a view name")?;
        if let Some(text) = empty_name.strip_prefix("raw|") {
            // Printed as is, as in Blade; so it must be written in the template, not data.
            if !matches!(empty, Expr::Literal { .. }) {
                return Err(self.error(
                    "`@each`'s `raw|` text prints without escaping, so it must be a string written in the template",
                    empty.span(),
                ));
            }
            self.out.push_str(text);
            return Ok(());
        }
        let empty_view = self.view_name(empty)?;
        let template = self.load(&empty_view, span)?;
        self.isolated(template, Map::new(), span)
    }

    /// `@component(view, data?) … @endcomponent`, as Laravel's `startComponent` and
    /// `renderComponent`: the content renders first, in the caller's scope; the view then
    /// renders in a scope of its own with the data, `slot` and the named slots.
    fn directive_component(
        &mut self,
        first: bool,
        args: &[Expr],
        body: &[Node],
        span: Span,
    ) -> Result<(), Error> {
        let template = if first {
            let Value::List(items) = self.eval(&args[0])? else {
                return Err(self.error(
                    "`@componentFirst` expects a list of view names",
                    args[0].span(),
                ));
            };
            let mut found = None;
            for item in items.iter() {
                let Value::Str(name) = item else {
                    return Err(self.error(
                        "`@componentFirst` expects a list of view names",
                        args[0].span(),
                    ));
                };
                let view = ViewName::parse(name).map_err(|error| {
                    self.error(error.to_string(), args[0].span())
                        .with_kind(ErrorKind::InvalidName)
                })?;
                match self.load(&view, span) {
                    Ok(template) => {
                        found = Some(template);
                        break;
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            }
            found.ok_or_else(|| {
                self.error("none of `@componentFirst`'s views exist", span)
                    .with_kind(ErrorKind::NotFound)
            })?
        } else {
            let view = self.view_name(&args[0])?;
            self.load(&view, span)?
        };
        let mut data = match args.get(1) {
            None => Map::new(),
            Some(expr) => match self.eval(expr)? {
                Value::Map(map) => (*map).clone(),
                other => {
                    return Err(self.error(
                        format!(
                            "a component's data must be a map like `{{ type: 'error' }}`, but `{expr}` is {}",
                            article(other.type_name())
                        ),
                        expr.span(),
                    ));
                }
            },
        };
        self.slot_collectors.push(Vec::new());
        self.out.begin();
        let flow = self.nodes(body);
        let pieces = self.out.end();
        let named = self.slot_collectors.pop().unwrap_or_default();
        flow?;
        let default = Slot::new(Html::trusted(text_of(&pieces).trim()), AttributeBag::new());
        data.insert(Arc::from("slot"), Value::Slot(Arc::new(default)));
        for (name, value) in named {
            data.insert(Arc::from(name.as_str()), value);
        }
        self.isolated(template, data, span)
    }

    /// Renders `template` in a scope of its own: `data` and shared data only, as Laravel's
    /// `view()->make($view, $data)` does.
    fn isolated(&mut self, template: Arc<Compiled>, data: Map, span: Span) -> Result<(), Error> {
        let caller = format!("{}:{}", self.template.name, self.template.line(span));
        let scopes = Scopes {
            data: Arc::new(data),
            shared: Arc::clone(&self.scopes.shared),
            bindings: Vec::new(),
        };
        let outer_scopes = std::mem::replace(&mut self.scopes, scopes);
        let outer_component = self.component.take();
        let outer_loops = std::mem::take(&mut self.loops);
        let result = self.view(template);
        self.loops = outer_loops;
        self.component = outer_component;
        self.scopes = outer_scopes;
        result.map_err(|error| error.with_note(format!("rendered from {caller}")))
    }

    /// A directive the application registered (decision R-6).
    /// `@code`: each assignment in turn. A loop variable of that name is updated; any other
    /// name is set in the view's data, so the rest of the view, its layout and the views it
    /// includes afterwards see it, as a PHP variable set in `@php`.
    fn code(&mut self, statements: &[Statement]) -> Result<(), Error> {
        for statement in statements {
            let name = statement.name.as_str();
            if matches!(name, "loop" | "attributes" | "slot") || name == crate::gate::GATE_VARIABLE
            {
                return Err(self.error(
                    format!("`{name}` can't be assigned: RustBlade sets it"),
                    statement.span,
                ));
            }
            let mut value = self.eval(&statement.value)?;
            if let Some(op) = statement.op {
                let current = self.eval(&Expr::Var {
                    name: name.to_owned(),
                    span: statement.span,
                })?;
                value = arithmetic(op, &current, &value).map_err(|message| {
                    self.error(
                        format!("`{name} {}= …`: {message}", op.symbol()),
                        statement.span,
                    )
                })?;
            }
            match self
                .scopes
                .bindings
                .iter_mut()
                .rev()
                .find(|(bound, _)| &**bound == name)
            {
                Some(binding) => binding.1 = value,
                None => {
                    Arc::make_mut(&mut self.scopes.data).insert(Arc::from(name), value);
                }
            }
        }
        Ok(())
    }

    /// Counts one loop iteration against the render's budget.
    fn count_iteration(&mut self, span: Span) -> Result<(), Error> {
        self.iterations += 1;
        if self.iterations > self.engine.options.max_loop_iterations {
            return Err(self.error(
                format!(
                    "this render looped more than {} times in total",
                    self.engine.options.max_loop_iterations
                ),
                span,
            ));
        }
        Ok(())
    }

    /// Runs a loop body once. `Some(flow)` ends the loop: `@break`, or a flow that leaves it.
    fn loop_body(&mut self, body: &[Node]) -> Result<Option<Flow>, Error> {
        Ok(match self.nodes(body)? {
            Flow::Break => Some(Flow::Normal),
            _ => None,
        })
    }

    /// `@for(name in source)`, as Rust's `for`: a range is counted, not built, so a huge
    /// range stops at the iteration budget. The variable ends with the loop, as in Rust.
    fn for_loop(&mut self, head: &ForHead, body: &[Node], span: Span) -> Result<Flow, Error> {
        let base = self.scopes.bindings.len();
        let name: Option<Arc<str>> = (head.name != "_").then(|| Arc::from(head.name.as_str()));
        let bind = |this: &mut Self, value: Value| {
            this.scopes.bindings.truncate(base);
            if let Some(name) = &name {
                this.scopes.bindings.push((Arc::clone(name), value));
            }
        };
        let result = (|| -> Result<(), Error> {
            match &head.source {
                ForSource::Items(expr) => {
                    let items = match self.eval(expr)? {
                        Value::List(items) => items,
                        other => {
                            return Err(self.error(
                                format!(
                                    "`@for` loops over a range or a list, but `{expr}` is {} (for a map, write `@foreach(map as key => value)`)",
                                    article(other.type_name())
                                ),
                                expr.span(),
                            ));
                        }
                    };
                    for item in items.iter() {
                        self.count_iteration(span)?;
                        bind(self, item.clone());
                        if self.loop_body(body)?.is_some() {
                            break;
                        }
                    }
                }
                ForSource::Range {
                    start,
                    end,
                    inclusive,
                    adapters,
                } => {
                    let (mut first, mut step, mut count) = self.range(start, end, *inclusive)?;
                    for adapter in adapters {
                        match adapter {
                            RangeAdapter::Rev => {
                                if count > 0 {
                                    first += step * (count - 1);
                                }
                                step = -step;
                            }
                            RangeAdapter::StepBy(expr) => {
                                let by = match self.eval(expr)? {
                                    Value::Int(by) if by > 0 => i128::from(by),
                                    other => {
                                        let what = match other {
                                            Value::Int(by) => by.to_string(),
                                            other => article(other.type_name()),
                                        };
                                        return Err(self.error(
                                            format!(
                                                "`step_by` needs a positive integer, as in Rust, but `{expr}` is {what}"
                                            ),
                                            expr.span(),
                                        ));
                                    }
                                };
                                step *= by;
                                count = (count + by - 1) / by;
                            }
                            _ => {
                                return Err(self.error(
                                    "this `@for` range adapter isn't supported by this version",
                                    span,
                                ));
                            }
                        }
                    }
                    let mut index = 0;
                    while index < count {
                        self.count_iteration(span)?;
                        let value = i64::try_from(first + step * index).unwrap_or(i64::MAX);
                        bind(self, Value::Int(value));
                        if self.loop_body(body)?.is_some() {
                            break;
                        }
                        index += 1;
                    }
                }
                _ => {
                    return Err(
                        self.error("this `@for` source isn't supported by this version", span)
                    );
                }
            }
            Ok(())
        })();
        self.scopes.bindings.truncate(base);
        result.map(|()| Flow::Normal)
    }

    /// A range's first value, step and length, as i128 so that no bound overflows.
    fn range(
        &self,
        start: &Expr,
        end: &Expr,
        inclusive: bool,
    ) -> Result<(i128, i128, i128), Error> {
        let bound = |expr: &Expr| match self.eval(expr)? {
            Value::Int(value) => Ok(i128::from(value)),
            other => Err(self.error(
                format!(
                    "a `@for` range's bounds are integers, but `{expr}` is {}",
                    article(other.type_name())
                ),
                expr.span(),
            )),
        };
        let (first, last) = (bound(start)?, bound(end)?);
        let count = (last - first + i128::from(inclusive)).max(0);
        Ok((first, 1, count))
    }

    /// `@while(condition)`: the condition is tested before each iteration.
    fn while_loop(&mut self, condition: &Expr, body: &[Node], span: Span) -> Result<Flow, Error> {
        while self.eval(condition)?.is_truthy() {
            self.count_iteration(span)?;
            if self.loop_body(body)?.is_some() {
                break;
            }
        }
        Ok(Flow::Normal)
    }

    fn custom_directive(&mut self, name: &str, args: &[Expr], span: Span) -> Result<(), Error> {
        let directives = &self.engine.directives;
        if let Some(variable) = directives.assign.get(name) {
            let variable = Arc::clone(variable);
            let value = self.eval(&args[0])?;
            self.scopes.bindings.push((variable, value));
            return Ok(());
        }
        let Some(directive) = directives.output.get(name).map(Arc::clone) else {
            return Err(self.template.error(Diagnostic::render(
                format!("`@{name}` isn't registered with this engine"),
                span,
            )));
        };
        let values = args
            .iter()
            .map(|arg| self.eval(arg))
            .collect::<Result<Vec<_>, _>>()?;
        let value = directive(&values).map_err(|message| {
            self.template.error(Diagnostic::render(
                format!("`@{name}` failed: {message}"),
                span,
            ))
        })?;
        let expr = Expr::Call {
            name: format!("@{name}"),
            args: args.to_vec(),
            span,
        };
        self.write_value(&value, false, &expr)
            .map_err(|diagnostic| self.template.error(diagnostic))
    }

    fn write_value(&mut self, value: &Value, raw: bool, expr: &Expr) -> Result<(), Diagnostic> {
        let span = expr.span();
        match value {
            Value::Null => {}
            // As PHP prints them: `true` is `1`, `false` nothing, floats with 14 digits.
            Value::Bool(value) => self.out.push_str(if *value { "1" } else { "" }),
            Value::Int(value) => self.out.push_str(&value.to_string()),
            Value::Float(value) => self.out.push_str(&php_echo(*value)),
            // A quoted component attribute is an escaped string in Blade: `{{ }}` escapes it
            // again, as `e()` does; `{!! !!}` prints it as it is.
            Value::Html(html) if html.is_escaped_text() && !raw => {
                self.out.push_escaped(html.as_str());
            }
            Value::Html(html) => self.out.push_str(html.as_str()),
            Value::Slot(slot) => self.out.push_str(slot.html().as_str()),
            Value::Attributes(bag) => {
                let html = bag.to_html().map_err(|message| {
                    Diagnostic::render(format!("can't print `{expr}`: {message}"), span)
                })?;
                self.out.push_str(html.as_str());
            }
            Value::Str(text) => {
                if raw {
                    if self.engine.options.raw_output != RawOutput::AllowStrings
                        && !written_in_template(expr)
                    {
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
                } else if self.escape == Escape::None {
                    self.out.push_str(text);
                } else {
                    self.out.push_escaped(text);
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
