//! `#[derive(Template)]`: compiles a `.blade.rs` template into Rust at build time (decision R-8).
//!
//! Use it through the `rustblade` crate (feature `derive`), which re-exports it next to the
//! `rustblade::compiled::Template` trait that the generated code implements. The template is
//! read with RustBlade's own lexer, so its syntax and the whitespace rule (D-8) are the same as
//! for runtime templates; what differs is that `{{ }}` and directive arguments are **Rust**.
//! `docs/COMPILED.md` describes what each directive compiles to.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use proc_macro::TokenStream;
use proc_macro2::{Group, Ident, Literal, Spacing, TokenStream as TokenStream2, TokenTree};
use quote::{format_ident, quote};
use rustblade_core::diagnostics::{Span, locate};
use rustblade_core::lexer::{Token, TokenKind, tokenize};
use syn::parse::{ParseStream, Parser as _};
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Fields, LitStr, parse_macro_input};

/// Compiles the template named by `#[template(path = "…")]` (a file under
/// `CARGO_MANIFEST_DIR/resources/views`, or under `root = "…"`), or given inline with
/// `#[template(source = "…")]`, into an implementation of `rustblade::compiled::Template`.
#[proc_macro_derive(Template, attributes(template))]
pub fn derive_template(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(&input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// A template file read during expansion.
struct File {
    /// How errors name it: `users/index.blade.rs`, or `<source>`.
    name: String,
    text: String,
}

/// A position in a template file, for error messages.
#[derive(Clone, Copy)]
struct Loc {
    file: usize,
    offset: usize,
}

#[derive(Clone)]
enum Test {
    If(String),
    Unless(String),
    Isset(String),
}

#[derive(Clone)]
struct Branch {
    test: Test,
    at: Loc,
    body: Vec<Node>,
}

#[derive(Clone)]
enum SectionBody {
    Block(Vec<Node>),
    Show(Vec<Node>),
    Inline(String, Loc),
}

#[derive(Clone)]
enum Node {
    Text(String),
    Echo {
        expr: String,
        raw: bool,
        at: Loc,
    },
    If {
        branches: Vec<Branch>,
        otherwise: Option<Vec<Node>>,
    },
    Foreach {
        subject: String,
        pattern: String,
        body: Vec<Node>,
        empty: Option<Vec<Node>>,
        at: Loc,
    },
    Break(Option<String>, Loc),
    Continue(Option<String>, Loc),
    Include {
        name: String,
        data: String,
        at: Loc,
    },
    Extends {
        name: String,
        at: Loc,
    },
    Section {
        name: String,
        body: SectionBody,
    },
    Yield {
        name: String,
        default: Option<(String, Loc)>,
    },
    Parent,
    HasSection {
        name: String,
        missing: bool,
        body: Vec<Node>,
        otherwise: Option<Vec<Node>>,
    },
    BoolAttr {
        attr: &'static str,
        cond: String,
        at: Loc,
    },
    Method(String, Loc),
}

/// The directive that ended a block, and its token.
type Ending = (String, Token);

/// Each section's definitions, most derived first: the body and the file it is in.
type Definitions = Vec<(String, Vec<(SectionBody, usize)>)>;

/// Directives that end a block, and are therefore only valid where the parser expects them.
const ENDINGS: &[&str] = &[
    "elseif",
    "else",
    "endif",
    "endunless",
    "endisset",
    "endforeach",
    "endforelse",
    "endsection",
    "show",
];

struct Expander {
    root: PathBuf,
    files: Vec<File>,
    /// Absolute paths of the files read, so cargo rebuilds when one changes.
    tracked: Vec<String>,
    fields: BTreeSet<String>,
}

fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let mut path = None;
    let mut source = None;
    let mut root = "resources/views".to_owned();
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("template")) {
        attr.parse_nested_meta(|meta| {
            let value = || -> syn::Result<String> { Ok(meta.value()?.parse::<LitStr>()?.value()) };
            if meta.path.is_ident("path") {
                path = Some(value()?);
            } else if meta.path.is_ident("source") {
                source = Some(value()?);
            } else if meta.path.is_ident("root") {
                root = value()?;
            } else {
                return Err(meta.error("expected `path`, `source` or `root`"));
            }
            Ok(())
        })?;
    }

    let fields: BTreeSet<String> = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(named) => named
                .named
                .iter()
                .filter_map(|f| f.ident.as_ref().map(ToString::to_string))
                .collect(),
            Fields::Unit => BTreeSet::new(),
            Fields::Unnamed(_) => {
                return Err(syn::Error::new_spanned(
                    &input.ident,
                    "`#[derive(Template)]` needs a struct with named fields (or no fields): templates refer to fields by name",
                ));
            }
        },
        _ => {
            return Err(syn::Error::new_spanned(
                &input.ident,
                "`#[derive(Template)]` works on structs",
            ));
        }
    };

    let manifest = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| {
        syn::Error::new_spanned(
            &input.ident,
            "CARGO_MANIFEST_DIR isn't set; build with cargo",
        )
    })?;
    let mut expander = Expander {
        root: PathBuf::from(manifest).join(root),
        files: Vec::new(),
        tracked: Vec::new(),
        fields,
    };
    let call = proc_macro2::Span::call_site();
    let file = match (path, source) {
        (Some(path), None) => expander
            .load_path(&path)
            .map_err(|m| syn::Error::new(call, m))?,
        (None, Some(source)) => expander.add("<source>".to_owned(), source),
        _ => {
            return Err(syn::Error::new_spanned(
                &input.ident,
                "add `#[template(path = \"users/index.blade.rs\")]` or `#[template(source = \"…\")]`",
            ));
        }
    };
    let body = expander
        .render_root(file)
        .map_err(|m| syn::Error::new(call, m))?;

    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let tracked = expander
        .tracked
        .iter()
        .map(|path| quote! { const _: &[u8] = include_bytes!(#path); });
    Ok(quote! {
        impl #impl_generics ::rustblade::compiled::Template for #name #ty_generics #where_clause {
            #[allow(unused_imports, unused_variables, unused_mut, unused_braces, clippy::all)]
            fn render_into(&self, __out: &mut ::std::string::String) -> ::std::fmt::Result {
                use ::rustblade::compiled::{EchoDisplay as _, EchoHtml as _};
                #(#tracked)*
                #body
                ::std::result::Result::Ok(())
            }
        }
    })
}

impl Expander {
    fn add(&mut self, name: String, text: String) -> usize {
        self.files.push(File { name, text });
        self.files.len() - 1
    }

    /// Reads `users/index.blade.rs` (a path) under the root.
    fn load_path(&mut self, path: &str) -> Result<usize, String> {
        let full = self.root.join(path);
        let text = std::fs::read_to_string(&full)
            .map_err(|error| format!("can't read the template `{}`: {error}", full.display()))?;
        self.tracked.push(full.display().to_string());
        Ok(self.add(path.to_owned(), text))
    }

    /// Reads the view `partials.member` (`partials/member.blade.rs`) under the root.
    fn load_view(&mut self, name: &str, at: Loc) -> Result<usize, String> {
        let valid = !name.is_empty()
            && name.split('.').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            });
        if !valid {
            return Err(self.error(at, &format!("`{name}` isn't a valid view name")));
        }
        let path = format!("{}.blade.rs", name.replace('.', "/"));
        self.load_path(&path)
            .map_err(|message| self.error(at, &message))
    }

    fn error(&self, at: Loc, message: &str) -> String {
        let file = &self.files[at.file];
        let location = locate(&file.text, at.offset.min(file.text.len()));
        format!(
            "{}:{}:{}: {message}",
            file.name, location.line, location.column
        )
    }

    // --- Parsing ---------------------------------------------------------------------------

    fn parse(&self, file: usize) -> Result<Vec<Node>, String> {
        let text = &self.files[file].text;
        let tokens = tokenize(text).map_err(|diagnostic| {
            self.error(
                Loc {
                    file,
                    offset: diagnostic.span.start,
                },
                &diagnostic.message,
            )
        })?;
        let mut parser = Parser {
            expander: self,
            file,
            text,
            tokens,
            pos: 0,
        };
        let (nodes, end) = parser.block(&[])?;
        if let Some((name, token)) = end {
            return Err(parser.error_at(
                token.span,
                &format!("`@{name}` without an opening directive"),
            ));
        }
        Ok(nodes)
    }

    // --- Code generation -------------------------------------------------------------------

    /// The whole template: resolves `@extends` chains, then generates the body.
    fn render_root(&mut self, file: usize) -> Result<TokenStream2, String> {
        let nodes = self.parse(file)?;
        let mut generator = Generator::new(self.fields.clone());
        let Some((layout, at)) = extends(&nodes) else {
            return generator.nodes(self, &nodes, file);
        };

        // Collect each section's definitions, most derived first, then follow the chain.
        let mut definitions: Definitions = Vec::new();
        collect_sections(nodes, file, &mut definitions);
        let mut chain = vec![self.files[file].name.clone()];
        let (mut layout, mut at) = (layout, at);
        let final_layout = loop {
            if chain.contains(&layout) {
                return Err(self.error(
                    at,
                    &format!("layout cycle: {} → {layout}", chain.join(" → ")),
                ));
            }
            let layout_file = self.load_view(&layout, at)?;
            chain.push(layout.clone());
            let layout_nodes = self.parse(layout_file)?;
            match extends(&layout_nodes) {
                Some((next, next_at)) => {
                    collect_sections(layout_nodes, layout_file, &mut definitions);
                    layout = next;
                    at = next_at;
                }
                None => break (layout_file, layout_nodes),
            }
        };
        let (layout_file, layout_nodes) = final_layout;
        // The final layout's own `@section … @show` blocks are the lowest definitions.
        let defaults = collect_show_sections(&layout_nodes, layout_file, &mut definitions);

        // `@hasSection` counts the definitions from extending templates, not the layout's default.
        generator.sections = definitions
            .iter()
            .enumerate()
            .map(|(index, (name, defs))| {
                let defined = defs.len() - usize::from(defaults.contains(name));
                (name.clone(), (format_ident!("__section_{index}"), defined))
            })
            .collect();
        let mut out = TokenStream2::new();
        // Sections render first, eagerly, in source order, as in Blade.
        for (index, (_, defs)) in definitions.iter().enumerate() {
            let var = format_ident!("__section_{index}");
            let content = generator.section(self, defs, 0)?;
            out.extend(quote! {
                let #var: ::std::string::String = {
                    let mut __buffer = ::std::string::String::new();
                    { let __out = &mut __buffer; #content }
                    __buffer
                };
            });
        }
        generator.in_layout = true;
        out.extend(generator.nodes(self, &layout_nodes, layout_file)?);
        Ok(out)
    }
}

fn extends(nodes: &[Node]) -> Option<(String, Loc)> {
    nodes.iter().find_map(|node| match node {
        Node::Extends { name, at } => Some((name.clone(), *at)),
        _ => None,
    })
}

/// Adds the sections defined at the top level of an extending template.
fn collect_sections(nodes: Vec<Node>, file: usize, definitions: &mut Definitions) {
    for node in nodes {
        if let Node::Section { name, body } = node {
            match definitions.iter_mut().find(|(n, _)| *n == name) {
                Some((_, defs)) => defs.push((body, file)),
                None => definitions.push((name, vec![(body, file)])),
            }
        }
    }
}

/// Adds the final layout's `@section … @show` defaults, which yield in place, as the lowest
/// definitions: what the section shows when no template defines it, and what `@parent` is.
/// Returns the names given a default this way.
fn collect_show_sections(
    nodes: &[Node],
    file: usize,
    definitions: &mut Definitions,
) -> BTreeSet<String> {
    let mut defaults = BTreeSet::new();
    for node in nodes {
        if let Node::Section {
            name,
            body: body @ SectionBody::Show(_),
        } = node
        {
            defaults.insert(name.clone());
            match definitions.iter_mut().find(|(n, _)| n == name) {
                Some((_, defs)) => defs.push((body.clone(), file)),
                None => definitions.push((name.clone(), vec![(body.clone(), file)])),
            }
        }
    }
    defaults
}

struct Parser<'a> {
    expander: &'a Expander,
    file: usize,
    text: &'a str,
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser<'_> {
    fn error_at(&self, span: Span, message: &str) -> String {
        self.expander.error(
            Loc {
                file: self.file,
                offset: span.start,
            },
            message,
        )
    }

    fn loc(&self, span: Span) -> Loc {
        Loc {
            file: self.file,
            offset: span.start,
        }
    }

    fn slice(&self, span: Span) -> &str {
        &self.text[span.start..span.end]
    }

    fn args(&self, token: &Token) -> Option<String> {
        token.args.map(|span| self.slice(span).to_owned())
    }

    fn need_args(&self, token: &Token, name: &str) -> Result<String, String> {
        self.args(token)
            .filter(|args| !args.trim().is_empty())
            .ok_or_else(|| self.error_at(token.span, &format!("`@{name}` needs arguments")))
    }

    /// Nodes until one of `ends`; returns the nodes and the ending directive found.
    #[allow(clippy::too_many_lines)]
    fn block(&mut self, ends: &[&str]) -> Result<(Vec<Node>, Option<Ending>), String> {
        let mut nodes = Vec::new();
        while self.pos < self.tokens.len() {
            let token = self.tokens[self.pos];
            self.pos += 1;
            match token.kind {
                TokenKind::Text => nodes.push(Node::Text(self.slice(token.span).to_owned())),
                TokenKind::Comment => {}
                TokenKind::Echo | TokenKind::RawEcho => nodes.push(Node::Echo {
                    expr: self.slice(token.inner).to_owned(),
                    raw: token.kind == TokenKind::RawEcho,
                    at: self.loc(token.inner),
                }),
                TokenKind::Tag => {
                    return Err(self.error_at(
                        token.span,
                        "components (`<x-…>`) aren't supported in compiled templates yet (docs/COMPILED.md)",
                    ));
                }
                TokenKind::Directive => {
                    let name = self.slice(token.inner).to_owned();
                    // `@empty` ends a `@forelse` block only without arguments; `@empty(x)` is
                    // Blade's conditional, as in the runtime engine.
                    let separator = name != "empty" || token.args.is_none();
                    if separator && ends.contains(&name.as_str()) {
                        return Ok((nodes, Some((name, token))));
                    }
                    if ENDINGS.contains(&name.as_str()) || (name == "empty" && token.args.is_none())
                    {
                        return Err(self.error_at(
                            token.span,
                            &format!("`@{name}` without an opening directive"),
                        ));
                    }
                    nodes.push(self.directive(&name, token)?);
                }
            }
        }
        Ok((nodes, None))
    }

    fn expect_end(
        &self,
        found: Option<Ending>,
        opener: &Token,
        name: &str,
        expected: &str,
    ) -> Result<(String, Token), String> {
        found.ok_or_else(|| {
            self.error_at(
                opener.span,
                &format!("`@{name}` is never closed: expected `{expected}`"),
            )
        })
    }

    #[allow(clippy::too_many_lines)]
    fn directive(&mut self, name: &str, token: Token) -> Result<Node, String> {
        let at = self.loc(token.span);
        Ok(match name {
            "if" | "unless" | "isset" => {
                let cond = self.need_args(&token, name)?;
                let first = match name {
                    "if" => Test::If(cond),
                    "unless" => Test::Unless(cond),
                    _ => Test::Isset(cond),
                };
                let end = match name {
                    "if" => "endif",
                    "unless" => "endunless",
                    _ => "endisset",
                };
                let mut branches = Vec::new();
                let mut test = first;
                let mut test_at = at;
                let mut otherwise = None;
                loop {
                    let ends: &[&str] = if name == "if" {
                        &["elseif", "else", "endif"]
                    } else {
                        &["else", end]
                    };
                    let (body, found) = self.block(ends)?;
                    let (found, found_token) =
                        self.expect_end(found, &token, name, &format!("@{end}"))?;
                    branches.push(Branch {
                        test,
                        at: test_at,
                        body,
                    });
                    match found.as_str() {
                        "elseif" => {
                            test = Test::If(self.need_args(&found_token, "elseif")?);
                            test_at = self.loc(found_token.span);
                        }
                        "else" => {
                            let (body, found) = self.block(&[end])?;
                            self.expect_end(found, &token, name, &format!("@{end}"))?;
                            otherwise = Some(body);
                            break;
                        }
                        _ => break,
                    }
                }
                Node::If {
                    branches,
                    otherwise,
                }
            }
            "hasSection" | "sectionMissing" => {
                let name_arg = self.need_args(&token, name)?;
                let section = view_name_arg(&name_arg)
                    .ok_or_else(|| {
                        self.error_at(
                            token.span,
                            &format!("`@{name}` needs a section name in quotes"),
                        )
                    })?
                    .0;
                let (body, found) = self.block(&["else", "endif"])?;
                let (found, _) = self.expect_end(found, &token, name, "@endif")?;
                let otherwise = if found == "else" {
                    let (body, found) = self.block(&["endif"])?;
                    self.expect_end(found, &token, name, "@endif")?;
                    Some(body)
                } else {
                    None
                };
                Node::HasSection {
                    name: section,
                    missing: name == "sectionMissing",
                    body,
                    otherwise,
                }
            }
            "foreach" | "forelse" => {
                let head = self.need_args(&token, name)?;
                let (subject, pattern) = foreach_head(&head).ok_or_else(|| {
                    self.error_at(token.span, &format!("`@{name}` expects `items as item`"))
                })?;
                let end = if name == "foreach" {
                    "endforeach"
                } else {
                    "endforelse"
                };
                let ends: &[&str] = if name == "foreach" {
                    &["endforeach"]
                } else {
                    &["empty", "endforelse"]
                };
                let (body, found) = self.block(ends)?;
                let (found, _) = self.expect_end(found, &token, name, &format!("@{end}"))?;
                let empty = if found == "empty" {
                    let (body, found) = self.block(&["endforelse"])?;
                    self.expect_end(found, &token, name, "@endforelse")?;
                    Some(body)
                } else {
                    None
                };
                Node::Foreach {
                    subject,
                    pattern,
                    body,
                    empty,
                    at,
                }
            }
            "break" => Node::Break(self.args(&token), at),
            "continue" => Node::Continue(self.args(&token), at),
            "include" => {
                let args = self.need_args(&token, name)?;
                let (view, rest) = view_name_arg(&args).ok_or_else(|| {
                    self.error_at(token.span, "`@include` needs a view name in quotes, such as `@include('partials.nav')`")
                })?;
                Node::Include {
                    name: view,
                    data: rest,
                    at,
                }
            }
            "extends" => {
                let args = self.need_args(&token, name)?;
                let (view, rest) = view_name_arg(&args).ok_or_else(|| {
                    self.error_at(token.span, "`@extends` needs a layout name in quotes")
                })?;
                if !rest.trim().is_empty() {
                    return Err(self.error_at(
                        token.span,
                        "`@extends` with data isn't supported in compiled templates: the layout already sees the template's fields",
                    ));
                }
                Node::Extends { name: view, at }
            }
            "section" => {
                let args = self.need_args(&token, name)?;
                let (section, rest) = view_name_arg(&args).ok_or_else(|| {
                    self.error_at(token.span, "`@section` needs a name in quotes")
                })?;
                if rest.trim().is_empty() {
                    let (body, found) = self.block(&["endsection", "show"])?;
                    let (found, _) =
                        self.expect_end(found, &token, name, "@endsection` or `@show")?;
                    Node::Section {
                        name: section,
                        body: if found == "show" {
                            SectionBody::Show(body)
                        } else {
                            SectionBody::Block(body)
                        },
                    }
                } else {
                    Node::Section {
                        name: section,
                        body: SectionBody::Inline(rest, at),
                    }
                }
            }
            "yield" => {
                let args = self.need_args(&token, name)?;
                let (section, rest) = view_name_arg(&args).ok_or_else(|| {
                    self.error_at(token.span, "`@yield` needs a section name in quotes")
                })?;
                Node::Yield {
                    name: section,
                    default: (!rest.trim().is_empty()).then_some((rest, at)),
                }
            }
            "parent" => Node::Parent,
            "checked" | "selected" | "disabled" | "readonly" | "required" => Node::BoolAttr {
                attr: match name {
                    "checked" => "checked",
                    "selected" => "selected",
                    "disabled" => "disabled",
                    "readonly" => "readonly",
                    _ => "required",
                },
                cond: self.need_args(&token, name)?,
                at,
            },
            "method" => Node::Method(self.need_args(&token, name)?, at),
            "empty" => {
                return Err(self.error_at(
                    token.span,
                    "`@empty(…)` isn't supported in compiled templates: write the Rust test, such as `@if(items.is_empty())`",
                ));
            }
            other => {
                return Err(self.error_at(
                    token.span,
                    &format!("`@{other}` isn't supported in compiled templates yet (docs/COMPILED.md lists what is)"),
                ));
            }
        })
    }
}

/// `'partials.nav', rest`: the quoted name (either quote style) and the text after its comma.
fn view_name_arg(args: &str) -> Option<(String, String)> {
    let args = args.trim();
    let quote = args.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let close = args[1..].find(quote)? + 1;
    let name = args[1..close].to_owned();
    let rest = args[close + 1..].trim_start();
    let rest = match rest.strip_prefix(',') {
        Some(rest) => rest.trim().to_owned(),
        None if rest.is_empty() => String::new(),
        None => return None,
    };
    Some((name, rest))
}

/// `items as item`, or `map as key => value` (`(key, value)` in Rust).
fn foreach_head(head: &str) -> Option<(String, String)> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut split = None;
    let bytes: Vec<(usize, char)> = head.char_indices().collect();
    for (i, &(at, c)) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if c == q && (i == 0 || bytes[i - 1].1 != '\\') {
                quote = None;
            }
            continue;
        }
        match c {
            '"' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ' ' if depth == 0 && head[at..].starts_with(" as ") => split = Some(at),
            _ => {}
        }
    }
    let at = split?;
    let subject = head[..at].trim().to_owned();
    let pattern = head[at + 4..].trim();
    let pattern = match pattern.split_once("=>") {
        Some((key, value)) => format!("({}, {})", key.trim(), value.trim()),
        None => pattern.to_owned(),
    };
    (!subject.is_empty() && !pattern.is_empty()).then_some((subject, pattern))
}

struct Generator {
    fields: BTreeSet<String>,
    /// Names bound by loops, `if let` and include data, innermost last.
    locals: Vec<BTreeSet<String>>,
    /// For each enclosing `@foreach`: whether it binds `loop`.
    loops: Vec<bool>,
    /// Section name → (variable, number of definitions), when rendering an `@extends` chain.
    sections: HashMap<String, (Ident, usize)>,
    in_layout: bool,
    /// Views being inlined, to stop recursive includes.
    including: Vec<String>,
    counter: usize,
}

impl Generator {
    fn new(fields: BTreeSet<String>) -> Self {
        Self {
            fields,
            locals: Vec::new(),
            loops: Vec::new(),
            sections: HashMap::new(),
            in_layout: false,
            including: Vec::new(),
            counter: 0,
        }
    }

    fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|scope| scope.contains(name))
    }

    /// Rust code from template text: a bare field name becomes `self.field`, and `loop.x`
    /// becomes `r#loop.x` (`loop` is a keyword).
    fn rust(&self, expander: &Expander, code: &str, at: Loc) -> Result<TokenStream2, String> {
        let tokens: TokenStream2 = code
            .parse()
            .map_err(|error| expander.error(at, &format!("this isn't valid Rust: {error}")))?;
        Ok(self.rewrite(tokens))
    }

    fn rewrite(&self, tokens: TokenStream2) -> TokenStream2 {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let mut out = TokenStream2::new();
        for (i, tree) in trees.iter().enumerate() {
            let prev = i.checked_sub(1).map(|p| &trees[p]);
            let next = trees.get(i + 1);
            let next2 = trees.get(i + 2);
            match tree {
                TokenTree::Group(group) => {
                    let mut new = Group::new(group.delimiter(), self.rewrite(group.stream()));
                    new.set_span(group.span());
                    out.extend([TokenTree::Group(new)]);
                }
                TokenTree::Ident(ident) => {
                    let name = ident.to_string();
                    let is_punct = |t: Option<&TokenTree>, c: char| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == c);
                    let after_dot = is_punct(prev, '.');
                    let after_path = matches!(prev, Some(TokenTree::Punct(p)) if p.as_char() == ':' && p.spacing() == Spacing::Alone)
                        && i >= 2
                        && is_punct(trees.get(i - 2), ':');
                    let before_path = is_punct(next, ':') && is_punct(next2, ':');
                    let before_colon = is_punct(next, ':') && !is_punct(next2, ':');
                    if name == "loop" && is_punct(next, '.') && !after_dot {
                        out.extend([TokenTree::Ident(Ident::new_raw("loop", ident.span()))]);
                    } else if self.fields.contains(&name)
                        && !self.is_local(&name)
                        && !after_dot
                        && !after_path
                        && !before_path
                        && !before_colon
                        && !is_punct(next, '!')
                    {
                        let field = ident.clone();
                        out.extend(quote! { self.#field });
                    } else {
                        out.extend([tree.clone()]);
                    }
                }
                other => out.extend([other.clone()]),
            }
        }
        out
    }

    /// Checks that `code` parses as a Rust expression, for errors that name the template line.
    fn expr(&self, expander: &Expander, code: &str, at: Loc) -> Result<TokenStream2, String> {
        let tokens = self.rust(expander, code, at)?;
        syn::parse2::<syn::Expr>(tokens.clone()).map_err(|error| {
            expander.error(
                at,
                &format!("`{}` isn't a Rust expression: {error}", code.trim()),
            )
        })?;
        Ok(tokens)
    }

    fn escaped(&self, expander: &Expander, code: &str, at: Loc) -> Result<TokenStream2, String> {
        let expr = self.expr(expander, code, at)?;
        Ok(quote! { (&&::rustblade::compiled::Echo(&(#expr))).__rustblade_echo(__out)?; })
    }

    /// A condition: any Rust boolean expression, or `let PATTERN = EXPR`. Returns the tokens and
    /// the names an `if let` binds.
    fn condition(
        &self,
        expander: &Expander,
        code: &str,
        at: Loc,
    ) -> Result<(TokenStream2, BTreeSet<String>), String> {
        let trimmed = code.trim();
        if let Some(rest) = trimmed.strip_prefix("let ") {
            let pattern = rest.split_once('=').map_or("", |(p, _)| p);
            let bound = idents(pattern);
            // The pattern's names are new bindings: rewrite only the right-hand side.
            let (pattern_text, value) = rest
                .split_once('=')
                .ok_or_else(|| expander.error(at, "`let` needs `= value`"))?;
            let pattern: TokenStream2 = pattern_text
                .parse()
                .map_err(|error| expander.error(at, &format!("this isn't valid Rust: {error}")))?;
            let value = self.expr(expander, value, at)?;
            let pattern = rewrite_loop_only(pattern);
            // A place such as `nickname` is borrowed, as `if let Some(n) = &self.nickname` would be,
            // so matching doesn't move out of the template's fields.
            let value = if is_place(&value) {
                quote! { &(#value) }
            } else {
                value
            };
            return Ok((quote! { let #pattern = #value }, bound));
        }
        Ok((self.expr(expander, code, at)?, BTreeSet::new()))
    }

    fn nodes(
        &mut self,
        expander: &mut Expander,
        nodes: &[Node],
        file: usize,
    ) -> Result<TokenStream2, String> {
        let mut out = TokenStream2::new();
        for node in nodes {
            out.extend(self.node(expander, node, file)?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_lines)]
    fn node(
        &mut self,
        expander: &mut Expander,
        node: &Node,
        file: usize,
    ) -> Result<TokenStream2, String> {
        Ok(match node {
            Node::Text(text) => {
                let literal = Literal::string(text);
                quote! { __out.push_str(#literal); }
            }
            Node::Echo {
                expr,
                raw: false,
                at,
            } => self.escaped(expander, expr, *at)?,
            Node::Echo {
                expr,
                raw: true,
                at,
            } => {
                let expr = self.expr(expander, expr, *at)?;
                quote! { ::rustblade::compiled::raw(__out, &(#expr)); }
            }
            Node::If {
                branches,
                otherwise,
            } => {
                let mut out = TokenStream2::new();
                for (index, branch) in branches.iter().enumerate() {
                    let (cond, bound) = match &branch.test {
                        Test::If(code) => self.condition(expander, code, branch.at)?,
                        Test::Unless(code) => {
                            let cond = self.expr(expander, code, branch.at)?;
                            (quote! { !(#cond) }, BTreeSet::new())
                        }
                        Test::Isset(code) => {
                            let value = self.expr(expander, code, branch.at)?;
                            (
                                quote! { ::std::option::Option::is_some(&(#value)) },
                                BTreeSet::new(),
                            )
                        }
                    };
                    self.locals.push(bound);
                    let body = self.nodes(expander, &branch.body, file);
                    self.locals.pop();
                    let body = body?;
                    if index == 0 {
                        out.extend(quote! { if #cond { #body } });
                    } else {
                        out.extend(quote! { else if #cond { #body } });
                    }
                }
                if let Some(otherwise) = otherwise {
                    let body = self.nodes(expander, otherwise, file)?;
                    out.extend(quote! { else { #body } });
                }
                out
            }
            Node::Foreach {
                subject,
                pattern,
                body,
                empty,
                at,
            } => self.foreach(
                expander,
                subject,
                pattern,
                body,
                empty.as_deref(),
                *at,
                file,
            )?,
            Node::Break(cond, at) | Node::Continue(cond, at) => {
                if self.loops.is_empty() {
                    return Err(
                        expander.error(*at, "`@break` and `@continue` only work inside `@foreach`")
                    );
                }
                let jump = if matches!(node, Node::Break(..)) {
                    quote! { break; }
                } else {
                    quote! { continue; }
                };
                match cond {
                    Some(code) if !code.trim().is_empty() => {
                        let (cond, _) = self.condition(expander, code, *at)?;
                        quote! { if #cond { #jump } }
                    }
                    _ => jump,
                }
            }
            Node::Include { name, data, at } => {
                if self.including.contains(name) {
                    return Err(expander.error(
                        *at,
                        &format!("`{name}` includes itself; recursive includes aren't supported in compiled templates"),
                    ));
                }
                let included = expander.load_view(name, *at)?;
                let nodes = expander.parse(included)?;
                if extends(&nodes).is_some() {
                    return Err(expander.error(
                        *at,
                        &format!("`{name}` extends a layout, so it can't be included"),
                    ));
                }
                if nodes.iter().any(|n| matches!(n, Node::Section { .. })) {
                    return Err(expander.error(*at, &format!("`{name}` defines sections; sections in included views aren't supported in compiled templates")));
                }
                let (lets, bound) = self.include_data(expander, data, *at)?;
                self.locals.push(bound);
                self.including.push(name.clone());
                let body = self.nodes(expander, &nodes, included);
                self.including.pop();
                self.locals.pop();
                let body = body?;
                quote! { { #lets #body } }
            }
            Node::Extends { at, .. } => {
                return Err(
                    expander.error(*at, "`@extends` must be at the top level of the template")
                );
            }
            Node::Section { name, body } => match body {
                // In the final layout, `@section … @show` yields the section in place.
                SectionBody::Show(nodes) => {
                    if let Some((var, _)) = self.sections.get(name) {
                        quote! { ::rustblade::compiled::section(__out, &#var); }
                    } else {
                        self.nodes(expander, nodes, file)?
                    }
                }
                // Outside an `@extends` chain, a section block has nowhere to go (as in Blade).
                SectionBody::Block(_) | SectionBody::Inline(..) => TokenStream2::new(),
            },
            Node::Yield { name, default } => match (self.sections.get(name), default) {
                (Some((var, _)), _) => quote! { ::rustblade::compiled::section(__out, &#var); },
                (None, Some((code, at))) => self.escaped(expander, code, *at)?,
                (None, None) => TokenStream2::new(),
            },
            Node::Parent => TokenStream2::new(),
            Node::HasSection {
                name,
                missing,
                body,
                otherwise,
            } => {
                let has = self.sections.get(name).is_some_and(|(_, defs)| *defs > 0);
                let chosen = if has == *missing {
                    otherwise.as_deref().unwrap_or(&[])
                } else {
                    body
                };
                self.nodes(expander, chosen, file)?
            }
            Node::BoolAttr { attr, cond, at } => {
                let cond = self.expr(expander, cond, *at)?;
                quote! { if #cond { __out.push_str(#attr); } }
            }
            Node::Method(code, at) => {
                let value = self.escaped(expander, code, *at)?;
                quote! {
                    __out.push_str("<input type=\"hidden\" name=\"_method\" value=\"");
                    #value
                    __out.push_str("\">");
                }
            }
        })
    }

    /// `{ key: expr, … }` → `let key = expr;`, and the names bound.
    fn include_data(
        &self,
        expander: &Expander,
        data: &str,
        at: Loc,
    ) -> Result<(TokenStream2, BTreeSet<String>), String> {
        if data.trim().is_empty() {
            return Ok((TokenStream2::new(), BTreeSet::new()));
        }
        let tokens = self.rust(expander, data, at)?;
        let parser = |input: ParseStream| {
            let content;
            syn::braced!(content in input);
            Punctuated::<syn::FieldValue, syn::Token![,]>::parse_terminated(&content)
        };
        let entries = parser.parse2(tokens).map_err(|error| {
            expander.error(
                at,
                &format!("an include's data must be `{{ name: value, … }}`: {error}"),
            )
        })?;
        let mut lets = TokenStream2::new();
        let mut bound = BTreeSet::new();
        for entry in entries {
            let syn::Member::Named(name) = &entry.member else {
                return Err(expander.error(
                    at,
                    "an include's data needs names, such as `{ user: user }`",
                ));
            };
            bound.insert(name.to_string());
            let value = &entry.expr;
            lets.extend(quote! { let #name = #value; });
        }
        Ok((lets, bound))
    }

    #[allow(clippy::too_many_arguments)]
    fn foreach(
        &mut self,
        expander: &mut Expander,
        subject: &str,
        pattern: &str,
        body: &[Node],
        empty: Option<&[Node]>,
        at: Loc,
        file: usize,
    ) -> Result<TokenStream2, String> {
        let subject_tokens = self.expr(expander, subject, at)?;
        // A place such as `users` or `user.posts` is borrowed, as `for x in &items` is; a computed
        // value such as `0..n` or `items.iter().rev()` is consumed.
        let place = is_place(&subject_tokens);
        let iter = if place {
            quote! { (&(#subject_tokens)).into_iter() }
        } else {
            quote! { (#subject_tokens).into_iter() }
        };
        let pattern_tokens: TokenStream2 = pattern.parse().map_err(|error| {
            expander.error(at, &format!("`{pattern}` isn't a Rust pattern: {error}"))
        })?;
        let uses_loop = mentions_loop(body);
        let depth = self.loops.len() + 1;
        let parent_var = format_ident!("__parent_loop_{}", self.counter);
        self.counter += 1;
        let parent_binding = if uses_loop && self.loops.last() == Some(&true) {
            (
                quote! { let #parent_var = &r#loop; },
                quote! { ::std::option::Option::Some(#parent_var) },
            )
        } else {
            (TokenStream2::new(), quote! { ::std::option::Option::None })
        };
        let (bind_parent, parent) = parent_binding;

        self.locals.push(idents(pattern));
        self.loops.push(uses_loop);
        let body_tokens = self.nodes(expander, body, file);
        self.loops.pop();
        self.locals.pop();
        let body_tokens = body_tokens?;
        let empty_tokens = match empty {
            Some(nodes) => Some(self.nodes(expander, nodes, file)?),
            None => None,
        };

        Ok(if uses_loop {
            let otherwise = empty_tokens.map(|e| quote! { if __count == 0 { #e } });
            quote! {
                {
                    #bind_parent
                    let __items: ::std::vec::Vec<_> = #iter.collect();
                    let __count = __items.len();
                    #otherwise
                    for (__index, #pattern_tokens) in __items.into_iter().enumerate() {
                        let r#loop = ::rustblade::compiled::Loop::new(__index, __count, #depth, #parent);
                        #body_tokens
                    }
                }
            }
        } else if let Some(empty) = empty_tokens {
            quote! {
                {
                    let mut __empty = true;
                    for #pattern_tokens in #iter {
                        __empty = false;
                        #body_tokens
                    }
                    if __empty { #empty }
                }
            }
        } else {
            quote! { for #pattern_tokens in #iter { #body_tokens } }
        })
    }

    /// The content of a section: definition `index`, with `@parent` as the next one.
    fn section(
        &mut self,
        expander: &mut Expander,
        defs: &[(SectionBody, usize)],
        index: usize,
    ) -> Result<TokenStream2, String> {
        let Some((body, file)) = defs.get(index) else {
            return Ok(TokenStream2::new());
        };
        match body {
            SectionBody::Inline(code, at) => self.escaped(expander, code, *at),
            SectionBody::Block(nodes) | SectionBody::Show(nodes) => {
                let mut out = TokenStream2::new();
                for node in nodes {
                    if matches!(node, Node::Parent) {
                        out.extend(self.section(expander, defs, index + 1)?);
                    } else {
                        out.extend(self.node(expander, node, *file)?);
                    }
                }
                Ok(out)
            }
        }
    }
}

/// Whether `tokens` is a place expression (`users`, `self.user.posts`, `items[0]`), which
/// loops and `if let` borrow instead of moving.
fn is_place(tokens: &TokenStream2) -> bool {
    matches!(
        syn::parse2::<syn::Expr>(tokens.clone()),
        Ok(syn::Expr::Path(_) | syn::Expr::Field(_) | syn::Expr::Index(_))
    )
}

/// `loop.x` → `r#loop.x`, for patterns that aren't otherwise rewritten.
fn rewrite_loop_only(tokens: TokenStream2) -> TokenStream2 {
    Generator::new(BTreeSet::new()).rewrite(tokens)
}

/// The identifiers in a pattern, as the names it may bind.
fn idents(pattern: &str) -> BTreeSet<String> {
    fn walk(tokens: TokenStream2, out: &mut BTreeSet<String>) {
        for tree in tokens {
            match tree {
                TokenTree::Ident(ident) => {
                    out.insert(ident.to_string());
                }
                TokenTree::Group(group) => walk(group.stream(), out),
                _ => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    if let Ok(tokens) = pattern.parse::<TokenStream2>() {
        walk(tokens, &mut out);
    }
    out
}

/// Whether any expression in `nodes` uses `loop`.
fn mentions_loop(nodes: &[Node]) -> bool {
    let uses = |code: &str| {
        code.parse::<TokenStream2>()
            .is_ok_and(|tokens| contains_ident(tokens, "loop"))
    };
    nodes.iter().any(|node| match node {
        Node::Echo { expr, .. } => uses(expr),
        Node::If {
            branches,
            otherwise,
        } => {
            branches.iter().any(|b| {
                let code = match &b.test {
                    Test::If(c) | Test::Unless(c) | Test::Isset(c) => c,
                };
                uses(code) || mentions_loop(&b.body)
            }) || otherwise.as_deref().is_some_and(mentions_loop)
        }
        Node::Foreach {
            subject,
            body,
            empty,
            ..
        } => uses(subject) || mentions_loop(body) || empty.as_deref().is_some_and(mentions_loop),
        Node::Break(Some(c), _) | Node::Continue(Some(c), _) => uses(c),
        // The included view isn't read yet: assume it may use `loop`.
        Node::Include { .. } => true,
        Node::BoolAttr { cond, .. } => uses(cond),
        Node::Method(code, _) => uses(code),
        Node::HasSection {
            body, otherwise, ..
        } => mentions_loop(body) || otherwise.as_deref().is_some_and(mentions_loop),
        _ => false,
    })
}

fn contains_ident(tokens: TokenStream2, name: &str) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == name,
        TokenTree::Group(group) => contains_ident(group.stream(), name),
        _ => false,
    })
}
