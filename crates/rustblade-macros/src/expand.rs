//! The translation of a template into Rust, for `view!` and `#[derive(Template)]`.
//!
//! It uses `proc_macro2`, not `proc_macro`, so it also runs outside the compiler: the
//! `compiled` fuzz target includes this file with `#[path]` and calls [`expand_source`].

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use proc_macro2::{
    Delimiter, Group, Ident, Literal, Spacing, TokenStream as TokenStream2, TokenTree,
};
use quote::{format_ident, quote};
use rustblade_core::diagnostics::{Span, locate};
use rustblade_core::lexer::{Token, TokenKind, tokenize};
use syn::parse::{Parse, ParseStream, Parser as _};
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Fields, LitStr};

// --- Arguments ------------------------------------------------------------------------------

pub(crate) struct ViewArgs {
    view: Option<String>,
    source: Option<String>,
    root: Option<String>,
    fragment: Option<String>,
    variables: Vec<(Ident, syn::Expr)>,
}

impl Parse for ViewArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut args = Self {
            view: None,
            source: None,
            root: None,
            fragment: None,
            variables: Vec::new(),
        };
        if input.peek(LitStr) {
            args.view = Some(input.parse::<LitStr>()?.value());
            if !input.is_empty() {
                input.parse::<syn::Token![,]>()?;
            }
        }
        while !input.is_empty() {
            let name: Ident = input.parse()?;
            if input.peek(syn::Token![=]) {
                input.parse::<syn::Token![=]>()?;
                match name.to_string().as_str() {
                    "source" => args.source = Some(input.parse::<LitStr>()?.value()),
                    "root" => args.root = Some(input.parse::<LitStr>()?.value()),
                    "fragment" => args.fragment = Some(input.parse::<LitStr>()?.value()),
                    _ => {
                        let expr: syn::Expr = input.parse()?;
                        args.variables.push((name, expr));
                    }
                }
            } else {
                let expr = syn::Expr::Path(syn::ExprPath {
                    attrs: Vec::new(),
                    qself: None,
                    path: name.clone().into(),
                });
                args.variables.push((name, expr));
            }
            if !input.is_empty() {
                input.parse::<syn::Token![,]>()?;
            }
        }
        Ok(args)
    }
}

fn manifest_root(root: Option<String>, span: proc_macro2::Span) -> syn::Result<PathBuf> {
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| syn::Error::new(span, "CARGO_MANIFEST_DIR isn't set; build with cargo"))?;
    Ok(PathBuf::from(manifest).join(root.unwrap_or_else(|| "resources/views".to_owned())))
}

pub(crate) fn expand_view(args: ViewArgs) -> syn::Result<TokenStream2> {
    let call = proc_macro2::Span::call_site();
    let root = manifest_root(args.root.clone(), call)?;
    expand_view_in(args, root)
}

/// `view!(source = "…", variables…)` with views read from `root`: the translation the fuzz
/// target checks. The macro itself doesn't call it.
#[allow(dead_code)]
pub(crate) fn expand_source(
    source: &str,
    variables: &[&str],
    root: PathBuf,
) -> syn::Result<TokenStream2> {
    let variables = variables
        .iter()
        .map(|name| {
            let ident = Ident::new(name, proc_macro2::Span::call_site());
            let expr: syn::Expr = syn::parse_quote!(#ident);
            (ident, expr)
        })
        .collect();
    expand_view_in(
        ViewArgs {
            view: None,
            source: Some(source.to_owned()),
            root: None,
            fragment: None,
            variables,
        },
        root,
    )
}

fn expand_view_in(args: ViewArgs, root: PathBuf) -> syn::Result<TokenStream2> {
    let call = proc_macro2::Span::call_site();
    let names: BTreeSet<String> = args.variables.iter().map(|(n, _)| n.to_string()).collect();
    let mut expander = Expander {
        root,
        files: Vec::new(),
        tracked: Vec::new(),
    };
    let file = match (args.view, args.source) {
        (Some(view), None) => expander
            .load_view(&view, None)
            .map_err(|m| syn::Error::new(call, m))?,
        (None, Some(source)) => expander.add("<source>".to_owned(), source),
        _ => {
            return Err(syn::Error::new(
                call,
                "give a view name, `view!(\"users.index\", …)`, or a template, `view!(source = \"…\", …)`",
            ));
        }
    };
    let mut generator = Generator::new(BTreeSet::new());
    generator.locals.push(names);
    let body = expander
        .render_root(file, &mut generator)
        .map_err(|m| syn::Error::new(call, m))?;
    if let Some(fragment) = &args.fragment {
        if !generator.fragments.contains(fragment) {
            return Err(syn::Error::new(
                call,
                format!("the template has no `@fragment('{fragment}')`"),
            ));
        }
    }
    // Only the arguments' expressions keep call-site hygiene: they're the caller's code. The
    // rest, template code included, gets mixed-site hygiene (`hide_call_site_locals`), so a
    // template, component or `@each` view can't name a local of the calling function that
    // wasn't passed. Each expression is evaluated once, in order, before the template runs.
    let slots: Vec<Ident> = (0..args.variables.len())
        .map(|i| format_ident!("__rb_arg{}", i))
        .collect();
    let arguments = args.variables.iter().zip(&slots).map(|((_, expr), slot)| {
        let slot = hide_call_site_locals(quote! { #slot });
        quote! { let #slot = #expr; }
    });
    let lets = args
        .variables
        .iter()
        .zip(&slots)
        .map(|((name, _), slot)| quote! { let #name = #slot; });
    let tracked = expander.tracked_tokens();
    let fragment = match &args.fragment {
        Some(name) => quote! { ::std::option::Option::Some(#name) },
        None => quote! { ::std::option::Option::None },
    };
    let finish = if args.fragment.is_some() {
        quote! { __rb.take_fragment().unwrap_or_default() }
    } else {
        quote! { __buffer.finish(&__rb) }
    };
    let template = hide_call_site_locals(quote! {
        {
            #[allow(unused_imports)]
            use ::rustblade::compiled::{EchoDisplay as _, EchoEscaped as _, EchoFallback as _, EchoHtml as _, EchoPhp as _};
            #tracked
            #(#lets)*
            let mut __rb = ::rustblade::compiled::Render::new(#fragment);
            let mut __buffer = ::rustblade::compiled::Buffer::new();
            #[allow(unused_variables, unused_mut, unused_braces, non_snake_case, clippy::all)]
            let __result = (|| -> ::std::fmt::Result {
                let __out = &mut __buffer;
                let __rb = &mut __rb;
                #body
                ::std::result::Result::Ok(())
            })();
            // As `ToString` does: `Display` implementations aren't expected to fail.
            __result.expect("a Display implementation, or @json/@js serialization, returned an error");
            #finish
        }
    });
    Ok(quote! {
        {
            #(#arguments)*
            #template
        }
    })
}

/// Gives every token mixed-site hygiene, keeping its location: local variables in it resolve
/// only among the macro's own bindings, as in a `macro_rules!` macro, while items, types,
/// methods and paths still resolve at the call site. So the code can't read a local of the
/// function that calls `view!` unless it was passed as an argument.
fn hide_call_site_locals(tokens: TokenStream2) -> TokenStream2 {
    let site = proc_macro2::Span::mixed_site();
    tokens
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(group) => {
                let mut hidden =
                    Group::new(group.delimiter(), hide_call_site_locals(group.stream()));
                hidden.set_span(group.span().resolved_at(site));
                TokenTree::Group(hidden)
            }
            mut other => {
                other.set_span(other.span().resolved_at(site));
                other
            }
        })
        .collect()
}

pub(crate) fn expand_derive(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let mut path = None;
    let mut source = None;
    let mut root = None;
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("template")) {
        attr.parse_nested_meta(|meta| {
            let value = || -> syn::Result<String> { Ok(meta.value()?.parse::<LitStr>()?.value()) };
            if meta.path.is_ident("path") {
                path = Some(value()?);
            } else if meta.path.is_ident("source") {
                source = Some(value()?);
            } else if meta.path.is_ident("root") {
                root = Some(value()?);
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
    let call = proc_macro2::Span::call_site();
    let mut expander = Expander {
        root: manifest_root(root, call)?,
        files: Vec::new(),
        tracked: Vec::new(),
    };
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
    let mut generator = Generator::new(fields);
    let body = expander
        .render_root(file, &mut generator)
        .map_err(|m| syn::Error::new(call, m))?;
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let tracked = expander.tracked_tokens();
    Ok(quote! {
        impl #impl_generics ::rustblade::compiled::Template for #name #ty_generics #where_clause {
            #[allow(unused_imports, unused_variables, unused_mut, unused_braces, non_snake_case, clippy::all)]
            fn __rustblade_render(
                &self,
                __out: &mut ::rustblade::compiled::Buffer,
                __rb: &mut ::rustblade::compiled::Render,
            ) -> ::std::fmt::Result {
                use ::rustblade::compiled::{EchoDisplay as _, EchoEscaped as _, EchoFallback as _, EchoHtml as _, EchoPhp as _};
                #tracked
                #body
                ::std::result::Result::Ok(())
            }
        }
    })
}

// --- Templates ------------------------------------------------------------------------------

struct File {
    name: String,
    text: String,
}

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
    /// `@env(patterns…)` and `@production`: the arguments, as written.
    Env(String),
    /// `@can`, `@cannot`, `@canany`, `@auth`, `@guest` (the kind) and the arguments.
    Gate(&'static str, String),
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum PushKind {
    Push,
    Prepend,
}

#[derive(Clone)]
enum AttrPart {
    Text(String),
    Echo(String),
}

#[derive(Clone)]
enum TagAttr {
    Literal(String, Vec<AttrPart>),
    Bound(String, String),
    Bare(String),
    Forward(String),
}

#[derive(Clone)]
struct Slot {
    name: String,
    body: Vec<Node>,
    /// The `<x-slot>` tag's attributes other than its name: the slot's `attributes`.
    attrs: Vec<TagAttr>,
}

/// `@slot('name') … @endslot`, `@slot('name', None, attributes)` with a body, or
/// `@slot('name', value)`.
#[derive(Clone)]
struct DirectiveSlot {
    name: String,
    value: Option<String>,
    attributes: Option<String>,
    body: Vec<Node>,
    at: Loc,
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
    Switch {
        subject: String,
        cases: Vec<(Vec<String>, Vec<Node>)>,
        default: Option<Vec<Node>>,
        at: Loc,
    },
    Foreach {
        subject: String,
        pattern: String,
        body: Vec<Node>,
        empty: Option<Vec<Node>>,
        at: Loc,
    },
    /// `@code`: Rust statements (0.7).
    Code(String, Loc),
    /// `@for(pattern in iterable)`: Rust's `for` (0.7).
    For {
        head: String,
        body: Vec<Node>,
        at: Loc,
    },
    /// `@while(condition)` (0.7).
    While {
        condition: String,
        body: Vec<Node>,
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
    Css {
        style: bool,
        expr: String,
        at: Loc,
    },
    Json {
        js: bool,
        expr: String,
        at: Loc,
    },
    Push {
        kind: PushKind,
        stack: String,
        /// `@pushOnce`'s key expression (empty: keyed by location).
        once: Option<String>,
        condition: Option<String>,
        body: Vec<Node>,
        at: Loc,
    },
    Stack(String),
    Once(Vec<Node>, Loc),
    Fragment {
        name: String,
        body: Vec<Node>,
    },
    Props(Vec<(String, Option<String>)>, Loc),
    /// `@component('view', { data }) … @endcomponent` (or `@componentFirst`), with its
    /// `@slot`s taken out of the content.
    DirectiveComponent {
        view: String,
        data: String,
        slots: Vec<DirectiveSlot>,
        body: Vec<Node>,
        at: Loc,
    },
    /// `@slot(…)`, while parsing: moved into its `@component`.
    DirectiveSlot(DirectiveSlot),
    /// `@aware(['name' => default])`, at the top of a component.
    Aware(Vec<(String, Option<String>)>, Loc),
    /// `@each('view', data, 'item', 'empty')`.
    Each {
        view: String,
        data: String,
        iterator: String,
        empty: Option<String>,
        at: Loc,
    },
    /// A component, or (named `__slot`) a slot tag inside one.
    Component {
        name: String,
        attrs: Vec<TagAttr>,
        slots: Vec<Slot>,
        body: Vec<Node>,
        at: Loc,
    },
}

/// Each section's definitions, most derived first: the body and the file it is in.
type Definitions = Vec<(String, Vec<(SectionBody, usize)>)>;

/// The directive that ended a block, and its token.
type Ending = (String, Token);

/// Directives that end a block, and are only valid where a parser expects them.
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
    "stop",
    "append",
    "overwrite",
    "endenv",
    "endproduction",
    "endcomponent",
    "endComponentFirst",
    "endslot",
    "elsecan",
    "elsecannot",
    "elsecanany",
    "elseauth",
    "elseguest",
    "endcan",
    "endcannot",
    "endcanany",
    "endauth",
    "endguest",
    "endswitch",
    "case",
    "default",
    "endpush",
    "endprepend",
    "endPushOnce",
    "endPrependOnce",
    "endPushIf",
    "endonce",
    "endfragment",
];

/// Rust keywords that can be written as raw identifiers (`r#type`).
/// A Rust pattern written in a template (`@foreach(items as PATTERN)`, `@if(let PATTERN =
/// …)`, `@case(PATTERN)`), checked as a pattern, so the generated code always parses. Before,
/// it was only split into tokens: `@foreach(items as c-hart/)` became `for c - hart / in`
/// (found by the `compiled` fuzz target).
fn rust_pattern(text: &str) -> Result<TokenStream2, String> {
    let tokens: TokenStream2 = text
        .parse()
        .map_err(|error| format!("`{}` isn't a Rust pattern: {error}", text.trim()))?;
    syn::Pat::parse_multi_with_leading_vert
        .parse2(tokens.clone())
        .map_err(|error| format!("`{}` isn't a Rust pattern: {error}", text.trim()))?;
    Ok(tokens)
}

/// A template name (a slot, prop, `@aware` or `@each` variable) as a Rust identifier: a raw
/// one for a keyword, as Blade's usual `type`. An error, not a panic, for a name that can't be
/// one, such as `t\0tle` (found by the `compiled` fuzz target).
fn name_ident(name: &str) -> Result<Ident, String> {
    if KEYWORDS.contains(&name) {
        return Ok(Ident::new_raw(name, proc_macro2::Span::call_site()));
    }
    syn::parse_str::<Ident>(name)
        .map(|ident| Ident::new(&ident.to_string(), proc_macro2::Span::call_site()))
        .map_err(|_| format!("`{}` isn't a valid name", name.escape_debug()))
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "fn",
    "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "static", "struct", "trait", "type", "unsafe", "use", "where", "while", "abstract",
    "become", "box", "do", "final", "gen", "macro", "override", "priv", "try", "typeof", "unsized",
    "virtual", "yield",
];

struct Expander {
    root: PathBuf,
    files: Vec<File>,
    tracked: Vec<String>,
}

impl Expander {
    fn add(&mut self, name: String, text: String) -> usize {
        self.files.push(File { name, text });
        self.files.len() - 1
    }

    fn tracked_tokens(&self) -> TokenStream2 {
        let paths = &self.tracked;
        quote! { #(const _: &[u8] = include_bytes!(#paths);)* }
    }

    fn load_path(&mut self, path: &str) -> Result<usize, String> {
        let full = self.root.join(path);
        let text = std::fs::read_to_string(&full)
            .map_err(|error| format!("can't read the template `{}`: {error}", full.display()))?;
        self.tracked.push(full.display().to_string());
        Ok(self.add(path.to_owned(), text))
    }

    fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.split(['.', '/']).all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            })
    }

    /// Reads the view `partials.member` (`partials/member.blade.rs`) under the root.
    /// Whether the view `name` exists, for `@componentFirst`.
    fn view_exists(&self, name: &str) -> bool {
        Self::valid_name(name)
            && self
                .root
                .join(format!("{}.blade.rs", name.replace('.', "/")))
                .is_file()
    }

    fn load_view(&mut self, name: &str, at: Option<Loc>) -> Result<usize, String> {
        let fail = |this: &Self, message: &str| match at {
            Some(at) => this.error(at, message),
            None => message.to_owned(),
        };
        if !Self::valid_name(name) {
            return Err(fail(self, &format!("`{name}` isn't a valid view name")));
        }
        let path = format!("{}.blade.rs", name.replace('.', "/"));
        self.load_path(&path)
            .map_err(|message| fail(self, &message))
    }

    /// `components/alert.blade.rs`, then `components/alert/index.blade.rs`.
    fn load_component(&mut self, name: &str, at: Loc) -> Result<usize, String> {
        if name.contains("::") {
            return Err(self.error(
                at,
                "namespaced components aren't supported in compiled templates yet",
            ));
        }
        if !Self::valid_name(name) {
            return Err(self.error(at, &format!("`<x-{name}>` isn't a valid component name")));
        }
        let base = name.replace('.', "/");
        for path in [
            format!("components/{base}.blade.rs"),
            format!("components/{base}/index.blade.rs"),
        ] {
            if self.root.join(&path).is_file() {
                return self.load_path(&path).map_err(|m| self.error(at, &m));
            }
        }
        Err(self.error(
            at,
            &format!("no template for `<x-{name}>`: expected components/{base}.blade.rs or components/{base}/index.blade.rs"),
        ))
    }

    fn error(&self, at: Loc, message: &str) -> String {
        let file = &self.files[at.file];
        let location = locate(&file.text, at.offset.min(file.text.len()));
        format!(
            "{}:{}:{}: {message}",
            file.name, location.line, location.column
        )
    }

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
        let (nodes, end) = parser.block(&[], None)?;
        match end {
            Some(Stop::Directive(name, token)) => Err(parser.error_at(
                token.span,
                &format!("`@{name}` without an opening directive"),
            )),
            Some(Stop::Tag(_, token)) => {
                Err(parser.error_at(token.span, "a closing tag without an opening one"))
            }
            None => Ok(nodes),
        }
    }

    /// The whole template: resolves an `@extends` chain, then generates the body.
    fn render_root(
        &mut self,
        file: usize,
        generator: &mut Generator,
    ) -> Result<TokenStream2, String> {
        let nodes = self.parse(file)?;
        let Some((layout, at)) = extends(&nodes) else {
            return Ok(trimmed_view(generator.nodes(self, &nodes, file)?));
        };
        let mut definitions: Definitions = Vec::new();
        collect_sections(nodes.clone(), file, &mut definitions);
        // The templates that extend a layout, child first.
        let mut extending = vec![(file, nodes)];
        let mut chain = vec![self.files[file].name.clone()];
        let (mut layout, mut at) = (layout, at);
        let (layout_file, layout_nodes) = loop {
            if chain.contains(&layout) {
                return Err(self.error(
                    at,
                    &format!("layout cycle: {} → {layout}", chain.join(" → ")),
                ));
            }
            let layout_file = self.load_view(&layout, Some(at))?;
            chain.push(layout.clone());
            let layout_nodes = self.parse(layout_file)?;
            match extends(&layout_nodes) {
                Some((next, next_at)) => {
                    collect_sections(layout_nodes.clone(), layout_file, &mut definitions);
                    extending.push((layout_file, layout_nodes));
                    layout = next;
                    at = next_at;
                }
                None => break (layout_file, layout_nodes),
            }
        };
        let defaults = collect_show_sections(&layout_nodes, layout_file, &mut definitions);
        generator.sections = definitions
            .iter()
            .enumerate()
            .map(|(index, (name, defs))| {
                let defined = defs.len() - usize::from(defaults.contains(name));
                (name.clone(), (format_ident!("__section_{index}"), defined))
            })
            .collect();
        let mut out = TokenStream2::new();
        let mut rendered = BTreeSet::new();
        // Each extending template runs in source order, as in Blade: a section renders where
        // it is first defined, and everything else runs and prints before the layout, as
        // Blade's compiled `@extends` does (checked in tests/laravel-conformance). Each is a
        // view of its own, trimmed at the start as Laravel trims a view's output, and is
        // followed by the line break Blade puts before its layout's render.
        let mut marks = Vec::new();
        for (depth, (extending_file, extending_nodes)) in extending.iter().enumerate() {
            let mark = format_ident!("__view_{depth}");
            out.extend(quote! { let #mark = __out.mark(); });
            marks.push(mark);
            for node in extending_nodes {
                match node {
                    Node::Extends { .. } => {}
                    Node::Section { name, .. } => {
                        let index = definitions
                            .iter()
                            .position(|(n, _)| n == name)
                            .expect("collected");
                        if rendered.insert(index) {
                            out.extend(self.section_buffer(generator, &definitions, index)?);
                        }
                    }
                    other => out.extend(generator.node(self, other, *extending_file)?),
                }
            }
            let source = &self.files[*extending_file].text;
            if !rustblade_core::lexer::ends_with_directive(
                source,
                &rustblade_core::directives::CustomDirectives::new(),
            ) {
                out.extend(quote! { __out.push_str("\n"); });
            }
        }
        // Sections only the layout defines (`@section … @show`).
        for index in 0..definitions.len() {
            if rendered.insert(index) {
                out.extend(self.section_buffer(generator, &definitions, index)?);
            }
        }
        out.extend(trimmed_view(generator.nodes(
            self,
            &layout_nodes,
            layout_file,
        )?));
        for mark in marks.iter().rev() {
            out.extend(quote! { __out.trim_start_from(#mark); });
        }
        Ok(out)
    }

    /// `let __section_N = …;`: a section's content, with `@parent` resolved.
    fn section_buffer(
        &mut self,
        generator: &mut Generator,
        definitions: &Definitions,
        index: usize,
    ) -> Result<TokenStream2, String> {
        let var = format_ident!("__section_{index}");
        let content = generator.section(self, &definitions[index].1, 0)?;
        Ok(quote! {
            let #var: ::rustblade::compiled::Buffer = {
                let mut __buffer = ::rustblade::compiled::Buffer::new();
                { let __out = &mut __buffer; #content }
                __buffer
            };
        })
    }
}

/// A view's code, with its output trimmed at the start as Laravel's PHP engine trims it
/// (`ltrim(ob_get_clean())`).
fn trimmed_view(body: TokenStream2) -> TokenStream2 {
    quote! {
        {
            let __view = __out.mark();
            #body
            __out.trim_start_from(__view);
        }
    }
}

fn extends(nodes: &[Node]) -> Option<(String, Loc)> {
    nodes.iter().find_map(|node| match node {
        Node::Extends { name, at } => Some((name.clone(), *at)),
        _ => None,
    })
}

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

/// The final layout's `@section … @show` blocks are the lowest definitions: what shows when no
/// template defines the section, and what `@parent` is. Returns their names.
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

// --- Parsing --------------------------------------------------------------------------------

/// What ended a block.
enum Stop {
    Directive(String, Token),
    /// A closing tag `</x-name>`, with its name.
    Tag(String, Token),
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
        self.expander.error(self.loc(span), message)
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

    fn name_arg(&self, token: &Token, directive: &str) -> Result<(String, String), String> {
        let args = self.need_args(token, directive)?;
        view_name_arg(&args).ok_or_else(|| {
            self.error_at(
                token.span,
                &format!("`@{directive}` needs a name in quotes first"),
            )
        })
    }

    /// Nodes until one of `ends`, or until a closing tag when inside a component.
    fn block(
        &mut self,
        ends: &[&str],
        component: Option<&str>,
    ) -> Result<(Vec<Node>, Option<Stop>), String> {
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
                    let text = self.slice(token.span);
                    let name = self.slice(token.inner).to_owned();
                    if text.starts_with("</") {
                        if component.is_some() {
                            return Ok((nodes, Some(Stop::Tag(name, token))));
                        }
                        return Err(self.error_at(
                            token.span,
                            &format!("`</x-{name}>` without an opening tag"),
                        ));
                    }
                    if name == "slot" || name.starts_with("slot:") {
                        if component.is_none() {
                            return Err(self.error_at(
                                token.span,
                                "`<x-slot>` is only valid directly inside a component",
                            ));
                        }
                        nodes.push(self.slot(token)?);
                    } else {
                        nodes.push(self.component(&name, token)?);
                    }
                }
                TokenKind::Directive => {
                    let name = self.slice(token.inner).to_owned();
                    // `@empty` ends a `@forelse` only without arguments; `@empty(x)` is the
                    // conditional, as in the runtime engine.
                    let separator = name != "empty" || token.args.is_none();
                    if separator && ends.contains(&name.as_str()) {
                        return Ok((nodes, Some(Stop::Directive(name, token))));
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

    /// A block that must end with one of `ends`; returns its nodes and the ending.
    fn until(
        &mut self,
        opener: &Token,
        name: &str,
        ends: &[&str],
    ) -> Result<(Vec<Node>, Ending), String> {
        let (nodes, stop) = self.block(ends, None)?;
        match stop {
            Some(Stop::Directive(found, token)) => Ok((nodes, (found, token))),
            _ => Err(self.error_at(
                opener.span,
                &format!(
                    "`@{name}` is never closed: expected `@{}`",
                    ends[ends.len() - 1]
                ),
            )),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn directive(&mut self, name: &str, token: Token) -> Result<Node, String> {
        let at = self.loc(token.span);
        Ok(match name {
            "if" | "unless" | "isset" | "env" | "production" | "can" | "cannot" | "canany"
            | "auth" | "guest" => {
                let end = match name {
                    "if" => "endif",
                    "unless" => "endunless",
                    "env" => "endenv",
                    "production" => "endproduction",
                    "can" => "endcan",
                    "cannot" => "endcannot",
                    "canany" => "endcanany",
                    "auth" => "endauth",
                    "guest" => "endguest",
                    _ => "endisset",
                };
                let gate_kind: Option<&'static str> = match name {
                    "can" => Some("can"),
                    "cannot" => Some("cannot"),
                    "canany" => Some("canany"),
                    "auth" => Some("auth"),
                    "guest" => Some("guest"),
                    _ => None,
                };
                // Blade's `@elsecan`, `@elseauth` …: an `@elseif` with the same kind of test.
                let alternative = gate_kind.map(|kind| format!("else{kind}"));
                let cond = if name == "production" {
                    "\"production\"".to_owned()
                } else if matches!(name, "auth" | "guest") {
                    self.args(&token).unwrap_or_default()
                } else {
                    self.need_args(&token, name)?
                };
                let mut test = match name {
                    "if" => Test::If(cond),
                    "unless" => Test::Unless(cond),
                    "env" | "production" => Test::Env(cond),
                    _ if gate_kind.is_some() => Test::Gate(gate_kind.expect("checked"), cond),
                    _ => Test::Isset(cond),
                };
                let mut test_at = at;
                let mut branches = Vec::new();
                let mut otherwise = None;
                loop {
                    let mut ends: Vec<&str> =
                        if matches!(name, "if" | "env" | "production") || gate_kind.is_some() {
                            vec!["elseif", "else", end]
                        } else {
                            vec!["else", end]
                        };
                    if let Some(alternative) = &alternative {
                        ends.insert(1, alternative);
                    }
                    let ends = ends.as_slice();
                    let (body, (found, found_token)) = self.until(&token, name, ends)?;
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
                        other if alternative.as_deref() == Some(other) => {
                            let kind = gate_kind.expect("an alternative is a gate's");
                            test = Test::Gate(kind, self.args(&found_token).unwrap_or_default());
                            test_at = self.loc(found_token.span);
                        }
                        "else" => {
                            otherwise = Some(self.until(&token, name, &[end])?.0);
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
            "switch" => {
                let subject = self.need_args(&token, name)?;
                let mut cases: Vec<(Vec<String>, Vec<Node>)> = Vec::new();
                let mut default = None;
                let (lead, (mut found, mut found_token)) =
                    self.until(&token, name, &["case", "default", "endswitch"])?;
                if lead
                    .iter()
                    .any(|n| !matches!(n, Node::Text(t) if t.trim().is_empty()))
                {
                    return Err(self.error_at(
                        token.span,
                        "only `@case` and `@default` may follow `@switch`",
                    ));
                }
                if found == "default" {
                    return Err(self.error_at(
                        found_token.span,
                        "a `@switch` must start with a `@case`: Blade's compiled PHP fails when `@default` comes first",
                    ));
                }
                // Each case in source order, with whether its body ends with `@break`.
                let mut written: Vec<(String, Vec<Node>, bool)> = Vec::new();
                loop {
                    match found.as_str() {
                        "case" => {
                            let pattern = self.need_args(&found_token, "case")?;
                            let (body, next) =
                                self.until(&token, name, &["case", "default", "endswitch"])?;
                            let (body, breaks) = strip_case_break(body);
                            written.push((pattern, body, breaks));
                            (found, found_token) = next;
                        }
                        "default" => {
                            let (body, next) = self.until(&token, name, &["endswitch"])?;
                            default = Some(strip_case_break(body).0);
                            (found, found_token) = next;
                        }
                        _ => break,
                    }
                }
                // As in PHP, a case without a final `@break` goes on into the next case's
                // body, and the last one into `@default`'s.
                let mut following = default.clone().unwrap_or_default();
                for (pattern, mut body, breaks) in written.into_iter().rev() {
                    if !breaks {
                        body.extend(following.iter().cloned());
                    }
                    following.clone_from(&body);
                    cases.push((vec![pattern], body));
                }
                cases.reverse();
                Node::Switch {
                    subject,
                    cases,
                    default,
                    at,
                }
            }
            "hasSection" | "sectionMissing" => {
                let (section, _) = self.name_arg(&token, name)?;
                let (body, (found, _)) = self.until(&token, name, &["else", "endif"])?;
                let otherwise = if found == "else" {
                    Some(self.until(&token, name, &["endif"])?.0)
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
                let (body, empty) = if name == "foreach" {
                    (self.until(&token, name, &["endforeach"])?.0, None)
                } else {
                    let (body, (found, _)) = self.until(&token, name, &["empty", "endforelse"])?;
                    let empty = if found == "empty" {
                        Some(self.until(&token, name, &["endforelse"])?.0)
                    } else {
                        None
                    };
                    (body, empty)
                };
                Node::Foreach {
                    subject,
                    pattern,
                    body,
                    empty,
                    at,
                }
            }
            "code" => Node::Code(
                token
                    .args
                    .map(|args| self.slice(args).to_owned())
                    .unwrap_or_default(),
                at,
            ),
            "for" => {
                let head = self.need_args(&token, name)?;
                let body = self.until(&token, name, &["endfor"])?.0;
                Node::For { head, body, at }
            }
            "while" => {
                let condition = self.need_args(&token, name)?;
                let body = self.until(&token, name, &["endwhile"])?.0;
                Node::While {
                    condition,
                    body,
                    at,
                }
            }
            "break" => Node::Break(self.args(&token), at),
            "continue" => Node::Continue(self.args(&token), at),
            "include" => {
                let (view, data) = self.name_arg(&token, name)?;
                Node::Include {
                    name: view,
                    data,
                    at,
                }
            }
            "extends" => {
                let (view, rest) = self.name_arg(&token, name)?;
                if !rest.trim().is_empty() {
                    return Err(self.error_at(
                        token.span,
                        "`@extends` with data isn't supported in compiled templates: the layout already sees the template's variables",
                    ));
                }
                Node::Extends { name: view, at }
            }
            "section" => {
                let (section, rest) = self.name_arg(&token, name)?;
                if rest.trim().is_empty() {
                    let (body, (found, found_token)) = self.until(
                        &token,
                        name,
                        &["show", "endsection", "stop", "append", "overwrite"],
                    )?;
                    if found == "append" || found == "overwrite" {
                        return Err(self.error_at(
                            found_token.span,
                            &format!("`@{found}` isn't supported in compiled templates: their sections are resolved at build time; end the section with `@endsection` and use `@parent`"),
                        ));
                    }
                    // `@stop` is `@endsection`.
                    let body = if found == "show" {
                        SectionBody::Show(body)
                    } else {
                        SectionBody::Block(body)
                    };
                    Node::Section {
                        name: section,
                        body,
                    }
                } else {
                    Node::Section {
                        name: section,
                        body: SectionBody::Inline(rest, at),
                    }
                }
            }
            "yield" => {
                let (section, rest) = self.name_arg(&token, name)?;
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
            "class" | "style" => Node::Css {
                style: name == "style",
                expr: self.need_args(&token, name)?,
                at,
            },
            "json" | "js" => Node::Json {
                js: name == "js",
                expr: self.need_args(&token, name)?,
                at,
            },
            "push" | "prepend" | "pushOnce" | "prependOnce" => {
                let (stack, key) = self.name_arg(&token, name)?;
                let end = match name {
                    "push" => "endpush",
                    "prepend" => "endprepend",
                    "pushOnce" => "endPushOnce",
                    _ => "endPrependOnce",
                };
                // `@push('scripts', '<script …>')`: Blade's inline form, with no closing
                // directive; the content prints as `{!! !!}` prints it. An empty string is
                // the block form, as in Blade.
                let inline = matches!(name, "push" | "prepend")
                    && !matches!(key.as_str(), "" | "\"\"" | "''");
                let body = if inline {
                    vec![Node::Echo {
                        expr: key.clone(),
                        raw: true,
                        at,
                    }]
                } else {
                    self.until(&token, name, &[end])?.0
                };
                let once = name.ends_with("Once").then_some(key);
                Node::Push {
                    kind: if name.starts_with("prepend") {
                        PushKind::Prepend
                    } else {
                        PushKind::Push
                    },
                    stack,
                    once,
                    condition: None,
                    body,
                    at,
                }
            }
            "pushIf" => {
                let args = self.need_args(&token, name)?;
                let (condition, stack) = split_last_name(&args).ok_or_else(|| {
                    self.error_at(token.span, "`@pushIf` expects `condition, 'stack'`")
                })?;
                let body = self.until(&token, name, &["endPushIf"])?.0;
                Node::Push {
                    kind: PushKind::Push,
                    stack,
                    once: None,
                    condition: Some(condition),
                    body,
                    at,
                }
            }
            "stack" => Node::Stack(self.name_arg(&token, name)?.0),
            "once" => Node::Once(self.until(&token, name, &["endonce"])?.0, at),
            "fragment" => {
                let (fragment, _) = self.name_arg(&token, name)?;
                Node::Fragment {
                    name: fragment,
                    body: self.until(&token, name, &["endfragment"])?.0,
                }
            }
            "component" | "componentFirst" => {
                let args = self.need_args(&token, name)?;
                let parts: Vec<String> = split_top_level(&args)
                    .into_iter()
                    .map(|part| part.trim().to_owned())
                    .collect();
                let invalid = || {
                    self.error_at(
                        token.span,
                        &format!("`@{name}` expects a view name in quotes (a list of them for `@componentFirst`) and, optionally, data as `{{ name: value }}`"),
                    )
                };
                let names: Vec<String> = if name == "componentFirst" {
                    let list = parts.first().ok_or_else(invalid)?;
                    let inner = list
                        .strip_prefix('[')
                        .and_then(|l| l.strip_suffix(']'))
                        .ok_or_else(invalid)?;
                    split_top_level(inner)
                        .iter()
                        .filter(|n| !n.trim().is_empty())
                        .map(|n| {
                            view_name_arg(n.trim())
                                .filter(|(_, rest)| rest.is_empty())
                                .map(|(n, _)| n)
                                .ok_or_else(invalid)
                        })
                        .collect::<Result<_, _>>()?
                } else {
                    let (view, rest) =
                        view_name_arg(parts.first().ok_or_else(invalid)?).ok_or_else(invalid)?;
                    if !rest.is_empty() {
                        return Err(invalid());
                    }
                    vec![view]
                };
                if parts.len() > 2 {
                    return Err(invalid());
                }
                // `@componentFirst`: the first view that exists, chosen at build time.
                let view = names
                    .iter()
                    .find(|n| self.expander.view_exists(n))
                    .cloned()
                    .ok_or_else(|| {
                        self.error_at(
                            token.span,
                            &format!("none of `@{name}`'s views exist: {}", names.join(", ")),
                        )
                    })?;
                let end = if name == "componentFirst" {
                    "endComponentFirst"
                } else {
                    "endcomponent"
                };
                let (content, _) = self.until(&token, name, &[end])?;
                let mut slots = Vec::new();
                let mut body = Vec::new();
                for node in content {
                    match node {
                        Node::DirectiveSlot(slot) => slots.push(slot),
                        other => body.push(other),
                    }
                }
                Node::DirectiveComponent {
                    view,
                    data: parts.get(1).cloned().unwrap_or_default(),
                    slots,
                    body,
                    at,
                }
            }
            "slot" => {
                let args = self.need_args(&token, name)?;
                let parts: Vec<String> = split_top_level(&args)
                    .into_iter()
                    .map(|part| part.trim().to_owned())
                    .collect();
                let (slot_name, _) = view_name_arg(parts.first().map_or("", String::as_str))
                    .filter(|(_, rest)| rest.is_empty())
                    .ok_or_else(|| {
                        self.error_at(token.span, "`@slot` expects a slot name in quotes")
                    })?;
                // As Laravel's `slot()`: two arguments, or a value other than `None`, set the
                // slot to that value; otherwise the slot is the content up to `@endslot`.
                let inline = parts.len() == 2 || (parts.len() == 3 && parts[1] != "None");
                let (value, body) = if inline {
                    (Some(parts[1].clone()), Vec::new())
                } else {
                    (None, self.until(&token, name, &["endslot"])?.0)
                };
                Node::DirectiveSlot(DirectiveSlot {
                    name: slot_name,
                    value,
                    attributes: if inline { None } else { parts.get(2).cloned() },
                    body,
                    at,
                })
            }
            "each" => {
                let args = self.need_args(&token, name)?;
                let parts: Vec<String> = split_top_level(&args)
                    .into_iter()
                    .map(|part| part.trim().to_owned())
                    .collect();
                let quoted = |text: &str| -> Option<String> {
                    let (name, rest) = view_name_arg(text)?;
                    rest.is_empty().then_some(name)
                };
                let invalid = || {
                    self.error_at(
                        token.span,
                        "`@each` expects `'view', items, 'name'` and, optionally, `'empty view'` or `'raw|text'`, with names in quotes",
                    )
                };
                match parts.as_slice() {
                    [view, data, iterator, rest @ ..] if rest.len() <= 1 => Node::Each {
                        view: quoted(view).ok_or_else(invalid)?,
                        data: data.clone(),
                        iterator: quoted(iterator)
                            .filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_'))
                            .ok_or_else(invalid)?,
                        empty: match rest.first() {
                            Some(empty) => Some(quoted(empty).ok_or_else(invalid)?),
                            None => None,
                        },
                        at,
                    },
                    _ => return Err(invalid()),
                }
            }
            "aware" => Node::Aware(
                parse_props(&self.need_args(&token, name)?).ok_or_else(|| {
                    self.error_at(
                        token.span,
                        "`@aware` expects `['name', 'other' => default]`, with names in quotes",
                    )
                })?,
                at,
            ),
            "props" => Node::Props(
                parse_props(&self.need_args(&token, name)?).ok_or_else(|| {
                    self.error_at(
                        token.span,
                        "`@props` expects `['name', 'other' => default]`, with names in quotes",
                    )
                })?,
                at,
            ),
            "empty" => {
                return Err(self.error_at(
                    token.span,
                    "`@empty(…)` isn't supported in compiled templates: write the Rust test, such as `@if(items.is_empty())`",
                ));
            }
            other => {
                return Err(self.error_at(
                    token.span,
                    &format!("`@{other}` isn't supported in compiled templates (docs/COMPILED.md lists what is)"),
                ));
            }
        })
    }

    /// `<x-slot:title>…</x-slot>` or `<x-slot name="title">…</x-slot:title>` inside a component.
    fn slot(&mut self, token: Token) -> Result<Node, String> {
        let at = self.loc(token.span);
        let text = self.slice(token.span).to_owned();
        let attrs = parse_tag_attrs(&text).map_err(|m| self.error_at(token.span, &m))?;
        let (body, stop) = self.block(&[], Some("slot"))?;
        match stop {
            Some(Stop::Tag(closing, _)) if closing == "slot" || closing.starts_with("slot:") => {}
            _ => return Err(self.error_at(token.span, "`<x-slot>` is never closed")),
        }
        Ok(Node::Component {
            name: "__slot".to_owned(),
            attrs,
            slots: Vec::new(),
            body,
            at,
        })
    }

    /// `<x-name …>…</x-name>` or `<x-name … />`.
    fn component(&mut self, name: &str, token: Token) -> Result<Node, String> {
        let at = self.loc(token.span);
        let text = self.slice(token.span).to_owned();
        if name == "dynamic-component" {
            return Err(self.error_at(
                token.span,
                "`<x-dynamic-component>` isn't supported in compiled templates",
            ));
        }
        let attrs = parse_tag_attrs(&text).map_err(|m| self.error_at(token.span, &m))?;
        if text.ends_with("/>") {
            return Ok(Node::Component {
                name: name.to_owned(),
                attrs,
                slots: Vec::new(),
                body: Vec::new(),
                at,
            });
        }
        let (body, stop) = self.block(&[], Some(name))?;
        match stop {
            Some(Stop::Tag(closing, _)) if closing == name => {}
            Some(Stop::Tag(closing, close_token)) => {
                return Err(self.error_at(
                    close_token.span,
                    &format!("`</x-{closing}>` doesn't match `<x-{name}>`"),
                ));
            }
            _ => return Err(self.error_at(token.span, &format!("`<x-{name}>` is never closed"))),
        }
        // Named slots come out of the content.
        let mut slots = Vec::new();
        let mut content = Vec::new();
        for node in body {
            match node {
                Node::Component {
                    name: slot_name,
                    attrs,
                    body,
                    at: slot_at,
                    ..
                } if slot_name == "__slot" => {
                    let named = attrs.iter().find_map(|a| match a {
                        TagAttr::Literal(n, parts) if n == "name" => match parts.as_slice() {
                            [AttrPart::Text(t)] => Some(t.clone()),
                            _ => None,
                        },
                        TagAttr::Bare(n) => n.strip_prefix("__name:").map(str::to_owned),
                        _ => None,
                    });
                    let Some(slot) = named else {
                        return Err(self.expander.error(slot_at, "a `<x-slot>` needs a name: `<x-slot:title>` or `<x-slot name=\"title\">`"));
                    };
                    let attrs = attrs
                        .into_iter()
                        .filter(|a| match a {
                            TagAttr::Literal(n, _) => n != "name",
                            TagAttr::Bare(n) => !n.starts_with("__name:"),
                            _ => true,
                        })
                        .collect();
                    slots.push(Slot {
                        name: slot.replace('-', "_"),
                        body,
                        attrs,
                    });
                }
                other => content.push(other),
            }
        }
        Ok(Node::Component {
            name: name.to_owned(),
            attrs,
            slots,
            body: content,
            at,
        })
    }
}

/// Removes a trailing `@break` from a `@case` body: a match arm ends by itself, and a `break`
/// there would leave an enclosing loop.
/// Removes a case's final `@break`, and says whether there was one.
fn strip_case_break(mut body: Vec<Node>) -> (Vec<Node>, bool) {
    let mut end = body.len();
    while matches!(body[..end].last(), Some(Node::Text(t)) if t.trim().is_empty()) {
        end -= 1;
    }
    if matches!(body[..end].last(), Some(Node::Break(None, _))) {
        body.truncate(end - 1);
        return (body, true);
    }
    (body, false)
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

/// `condition, 'stack'`: the condition, and the quoted name at the end.
fn split_last_name(args: &str) -> Option<(String, String)> {
    let args = args.trim();
    let quote = args.chars().last().filter(|c| matches!(c, '\'' | '"'))?;
    let open = args[..args.len() - 1].rfind(quote)?;
    let name = args[open + 1..args.len() - 1].to_owned();
    let condition = args[..open].trim_end().strip_suffix(',')?.trim().to_owned();
    Some((condition, name))
}

/// `['user', 'type' => "info"]` → names (snake_case) and default expressions.
fn parse_props(args: &str) -> Option<Vec<(String, Option<String>)>> {
    let inner = args.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut props = Vec::new();
    for entry in split_top_level(inner) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (name, default) = match entry.split_once("=>") {
            Some((name, default)) => (name.trim(), Some(default.trim().to_owned())),
            None => (entry, None),
        };
        let (name, rest) = view_name_arg(name)?;
        if !rest.is_empty() {
            return None;
        }
        props.push((name.replace('-', "_"), default));
    }
    Some(props)
}

/// Splits at top-level commas, respecting brackets and quoted strings.
fn split_top_level(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut previous = ' ';
    for c in text.chars() {
        if let Some(q) = quote {
            current.push(c);
            if c == q && previous != '\\' {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => {
                    quote = Some(c);
                    current.push(c);
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    current.push(c);
                }
                ')' | ']' | '}' => {
                    depth -= 1;
                    current.push(c);
                }
                ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
                c => current.push(c),
            }
        }
        previous = c;
    }
    parts.push(current);
    parts
}

/// `items as item`, or `map as key => value` (`(key, value)` in Rust).
fn foreach_head(head: &str) -> Option<(String, String)> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut split = None;
    let chars: Vec<(usize, char)> = head.char_indices().collect();
    for (i, &(at, c)) in chars.iter().enumerate() {
        if let Some(q) = quote {
            if c == q && (i == 0 || chars[i - 1].1 != '\\') {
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

/// The attributes of `<x-name …>`: `name="text {{ expr }}"`, `:name="expr"`, `::name="text"`,
/// bare `name`, and `{{ attributes }}` forwarding. Values must be quoted. A slot tag
/// `<x-slot:title>` gets its name as a bare `__name:title` attribute.
fn parse_tag_attrs(tag: &str) -> Result<Vec<TagAttr>, String> {
    let chars: Vec<char> = tag.chars().collect();
    let mut i = 1; // after `<`
    while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' && chars[i] != '/' {
        i += 1;
    }
    let tag_name: String = chars[1..i].iter().collect();
    let mut attrs = Vec::new();
    if let Some(slot) = tag_name
        .strip_prefix("x-slot:")
        .or_else(|| tag_name.strip_prefix("x:slot:"))
    {
        attrs.push(TagAttr::Bare(format!("__name:{slot}")));
    }
    let text = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '/' || c == '>' {
            i += 1;
            continue;
        }
        if c == '{' && chars.get(i + 1) == Some(&'{') {
            let start = i + 2;
            let mut j = start;
            while j + 1 < chars.len() && !(chars[j] == '}' && chars[j + 1] == '}') {
                j += 1;
            }
            if j + 1 >= chars.len() {
                return Err("an unclosed `{{` in a component tag".to_owned());
            }
            attrs.push(TagAttr::Forward(text(start, j).trim().to_owned()));
            i = j + 2;
            continue;
        }
        let start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '='
            && chars[i] != '>'
            && !(chars[i] == '/' && chars.get(i + 1) == Some(&'>'))
        {
            i += 1;
        }
        let name = text(start, i);
        if chars.get(i) != Some(&'=') {
            attrs.push(TagAttr::Bare(name));
            continue;
        }
        i += 1;
        let quote = *chars
            .get(i)
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or_else(|| format!("the value of `{name}` must be quoted"))?;
        i += 1;
        let value_start = i;
        // The closing quote, skipping `{{ … }}`, which may contain quotes.
        while i < chars.len() && chars[i] != quote {
            if chars[i] == '{' && chars.get(i + 1) == Some(&'{') {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '}' && chars[i + 1] == '}') {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
        }
        if i >= chars.len() {
            return Err(format!("the value of `{name}` is never closed"));
        }
        let value = text(value_start, i);
        i += 1;
        if let Some(literal) = name.strip_prefix("::") {
            attrs.push(TagAttr::Literal(
                format!(":{literal}"),
                vec![AttrPart::Text(value)],
            ));
        } else if let Some(bound) = name.strip_prefix(':') {
            attrs.push(TagAttr::Bound(bound.to_owned(), value));
        } else {
            attrs.push(TagAttr::Literal(name, interpolation(&value)?));
        }
    }
    Ok(attrs)
}

fn interpolation(value: &str) -> Result<Vec<AttrPart>, String> {
    let mut parts = Vec::new();
    let mut rest = value;
    while let Some(open) = rest.find("{{") {
        if open > 0 {
            parts.push(AttrPart::Text(rest[..open].to_owned()));
        }
        let close = rest[open..]
            .find("}}")
            .ok_or("an unclosed `{{` in an attribute")?
            + open;
        parts.push(AttrPart::Echo(rest[open + 2..close].trim().to_owned()));
        rest = &rest[close + 2..];
    }
    if !rest.is_empty() {
        parts.push(AttrPart::Text(rest.to_owned()));
    }
    Ok(parts)
}

// --- Code generation ------------------------------------------------------------------------

struct Generator {
    /// `#[derive(Template)]`'s fields: a bare name becomes `self.name`.
    fields: BTreeSet<String>,
    /// Names bound by `view!`, loops, `if let`, include data and components; innermost last.
    locals: Vec<BTreeSet<String>>,
    /// Names a component can't see: the caller's variables.
    hidden: BTreeSet<String>,
    /// What isolates the current scope, for the error when it reads a hidden name.
    isolation: &'static str,
    /// How many isolated scopes (components, `@each` views) enclose the code being generated.
    isolated: usize,
    /// For `@aware`: the attributes passed to each component being inlined, outermost first,
    /// as variables holding their values (Blade's component data stack).
    aware: Vec<Vec<(String, Ident)>>,
    /// For each enclosing `@foreach`: whether it binds `loop`.
    loops: Vec<bool>,
    sections: HashMap<String, (Ident, usize)>,
    /// Views and components being inlined, to stop recursion.
    including: Vec<String>,
    fragments: BTreeSet<String>,
    counter: usize,
}

fn is_punct(tree: Option<&TokenTree>, c: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(p)) if p.as_char() == c)
}

impl Generator {
    fn new(fields: BTreeSet<String>) -> Self {
        Self {
            fields,
            locals: Vec::new(),
            hidden: BTreeSet::new(),
            isolation: "component",
            isolated: 0,
            aware: Vec::new(),
            loops: Vec::new(),
            sections: HashMap::new(),
            including: Vec::new(),
            fragments: BTreeSet::new(),
            counter: 0,
        }
    }

    /// `let name = HiddenCallerVariable;` for each name the isolated scope can't see. The
    /// caller's variables are still in Rust's scope, because components and `@each` views are
    /// inlined; the token check in `rewrite` gives the clear message, and these make every
    /// other way of reaching them (indexing, calling, `format!("{name}")`) a type error.
    fn shadows(&self) -> TokenStream2 {
        let mut out = TokenStream2::new();
        for name in &self.hidden {
            if matches!(name.as_str(), "self" | "Self" | "super" | "crate" | "_") {
                continue;
            }
            let Ok(ident) = name_ident(name) else {
                continue;
            };
            out.extend(quote! {
                #[allow(unused_variables)]
                let #ident = ::rustblade::compiled::HiddenCallerVariable;
            });
        }
        out
    }

    fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|scope| scope.contains(name))
    }

    fn next_id(&mut self) -> usize {
        self.counter += 1;
        self.counter
    }

    /// Rust code from template text, with names resolved: fields become `self.field`, keywords
    /// bound as variables (`type`, `loop`) become raw identifiers, and a component's reference
    /// to a caller variable is an error.
    fn rust(&self, expander: &Expander, code: &str, at: Loc) -> Result<TokenStream2, String> {
        let tokens: TokenStream2 = code
            .parse()
            .map_err(|error| expander.error(at, &format!("this isn't valid Rust: {error}")))?;
        self.rewrite(tokens)
            .map_err(|message| expander.error(at, &message))
    }

    fn rewrite(&self, tokens: TokenStream2) -> Result<TokenStream2, String> {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let mut out = TokenStream2::new();
        for (i, tree) in trees.iter().enumerate() {
            let prev = i.checked_sub(1).map(|p| &trees[p]);
            let next = trees.get(i + 1);
            let next2 = trees.get(i + 2);
            match tree {
                TokenTree::Group(group) => {
                    let mut new = Group::new(group.delimiter(), self.rewrite(group.stream())?);
                    new.set_span(group.span());
                    out.extend([TokenTree::Group(new)]);
                }
                TokenTree::Ident(ident) => {
                    let name = ident.to_string();
                    let after_dot = is_punct(prev, '.');
                    let after_path = matches!(prev, Some(TokenTree::Punct(p)) if p.as_char() == ':' && p.spacing() == Spacing::Alone)
                        && i >= 2
                        && is_punct(trees.get(i - 2), ':');
                    let before_path = is_punct(next, ':') && is_punct(next2, ':');
                    let before_colon = is_punct(next, ':') && !is_punct(next2, ':');
                    let a_name = !after_dot
                        && !after_path
                        && !before_path
                        && !before_colon
                        && !is_punct(next, '!');
                    if name == "self" && self.isolated > 0 {
                        return Err(format!(
                            "a {} can't use `self`: it would reach the caller's fields",
                            if self.isolation == "each" {
                                "view rendered by `@each`"
                            } else if self.isolation == "directive component" {
                                "view rendered by `@component`"
                            } else {
                                "component"
                            }
                        ));
                    }
                    if name == "route"
                        && a_name
                        && !self.is_local(&name)
                        && matches!(next, Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis)
                    {
                        // Blade's `route(…)` helper (decision R-7).
                        out.extend(quote! { ::rustblade::__route! });
                    } else if name == "loop" && is_punct(next, '.') && !after_dot {
                        if self.loops.is_empty() {
                            return Err("`loop` is only defined inside `@foreach`".to_owned());
                        }
                        out.extend([TokenTree::Ident(Ident::new_raw("loop", ident.span()))]);
                    } else if a_name && self.is_local(&name) {
                        if KEYWORDS.contains(&name.as_str()) {
                            out.extend([TokenTree::Ident(Ident::new_raw(&name, ident.span()))]);
                        } else {
                            out.extend([tree.clone()]);
                        }
                    } else if a_name
                        && self.hidden.contains(&name)
                        && !matches!(next, Some(TokenTree::Group(_)))
                    {
                        return Err(if self.isolation == "each" {
                            format!(
                                "a view rendered by `@each` can't see the caller's variable `{name}`: as in Blade, it sees only `key` and the item"
                            )
                        } else if self.isolation == "directive component" {
                            format!(
                                "a view rendered by `@component` can't see the caller's variable `{name}`: as in Blade, pass it in the component's data"
                            )
                        } else {
                            format!(
                                "a component can't see the caller's variable `{name}`: pass it as an attribute, such as `:{name}=\"{name}\"`"
                            )
                        });
                    } else if a_name && self.fields.contains(&name) {
                        let field = ident.clone();
                        out.extend(quote! { self.#field });
                    } else {
                        out.extend([tree.clone()]);
                    }
                }
                other => out.extend([other.clone()]),
            }
        }
        Ok(out)
    }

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
        Ok(quote! { (&&&::rustblade::compiled::Echo(&(#expr))).__rustblade_echo(__out)?; })
    }

    /// A condition: a Rust `bool` expression, or `let PATTERN = value` (a place is borrowed).
    fn condition(
        &self,
        expander: &Expander,
        code: &str,
        at: Loc,
    ) -> Result<(TokenStream2, BTreeSet<String>), String> {
        let trimmed = code.trim();
        if let Some(rest) = trimmed.strip_prefix("let ") {
            let (pattern_text, value) = rest
                .split_once('=')
                .ok_or_else(|| expander.error(at, "`let` needs `= value`"))?;
            let bound = idents(pattern_text);
            let pattern =
                rust_pattern(pattern_text).map_err(|message| expander.error(at, &message))?;
            let value = self.expr(expander, value, at)?;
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

    /// Renders `nodes` into a new buffer named `var`.
    fn buffer_of(
        &mut self,
        expander: &mut Expander,
        nodes: &[Node],
        file: usize,
        var: &Ident,
    ) -> Result<TokenStream2, String> {
        let body = self.nodes(expander, nodes, file)?;
        Ok(quote! {
            let mut #var = ::rustblade::compiled::Buffer::new();
            { let __out = &mut #var; #body }
        })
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
                // `{!! "<b>x</b>" !!}`: a string written in the template prints as it is, as
                // in Blade and runtime templates; it is as trusted as the template's text.
                if let Ok(text) = syn::parse_str::<LitStr>(expr.trim()) {
                    let text = text.value();
                    return Ok(quote! { __out.push_str(#text); });
                }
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
                            // `@isset(a, b)`: every value is `Some`, as PHP's `isset(a, b)`.
                            let mut tests = Vec::new();
                            for part in split_top_level(code) {
                                let value = self.expr(expander, &part, branch.at)?;
                                tests.push(quote! { ::std::option::Option::is_some(&(#value)) });
                            }
                            (quote! { #(#tests)&&* }, BTreeSet::new())
                        }
                        Test::Gate(kind, code) => {
                            if !self.is_local("__gate") {
                                return Err(expander.error(branch.at, &format!("`@{kind}` needs the request's gate: pass `__gate = &gate` (a `rustblade::Gate`) to `view!`")));
                            }
                            let mut values = Vec::new();
                            for part in split_top_level(code) {
                                if part.trim().is_empty() {
                                    continue;
                                }
                                let arg = self.expr(expander, &part, branch.at)?;
                                values.push(quote! { ::rustblade::compiled::gate_value(&(#arg))? });
                            }
                            (
                                quote! { ::rustblade::compiled::gate_test(&__gate, #kind, &[#(#values),*])? },
                                BTreeSet::new(),
                            )
                        }
                        Test::Env(code) => {
                            let mut tests = Vec::new();
                            for part in split_top_level(code) {
                                let pattern = self.expr(expander, &part, branch.at)?;
                                tests.push(quote! { ::rustblade::compiled::Environments::matches(&(#pattern), &__env) });
                            }
                            (
                                quote! { { let __env = ::rustblade::compiled::environment(); false #(|| #tests)* } },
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
            Node::Switch {
                subject,
                cases,
                default,
                at,
            } => {
                let subject = self.expr(expander, subject, *at)?;
                let mut arms = TokenStream2::new();
                for (patterns, body) in cases {
                    let mut pats = Vec::new();
                    for pattern in patterns {
                        let tokens = rust_pattern(pattern)
                            .map_err(|message| expander.error(*at, &message))?;
                        pats.push(tokens);
                    }
                    let body = self.nodes(expander, body, file)?;
                    arms.extend(quote! { #(#pats)|* => { #body } });
                }
                let default = match default {
                    Some(body) => self.nodes(expander, body, file)?,
                    None => TokenStream2::new(),
                };
                quote! { match #subject { #arms _ => { #default } } }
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
            Node::Code(code, at) => self.code(expander, code, *at)?,
            Node::For { head, body, at } => self.for_loop(expander, head, body, *at, file)?,
            Node::While {
                condition,
                body,
                at,
            } => {
                let condition = self.expr(expander, condition, *at)?;
                self.loops.push(false);
                let body = self.nodes(expander, body, file);
                self.loops.pop();
                let body = body?;
                quote! { while #condition { #body } }
            }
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
                    return Err(expander.error(*at, &format!("`{name}` includes itself; recursive includes aren't supported in compiled templates")));
                }
                let included = expander.load_view(name, Some(*at))?;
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
                let body = trimmed_view(body?);
                quote! { { #lets #body } }
            }
            Node::Extends { at, .. } => {
                return Err(
                    expander.error(*at, "`@extends` must be at the top level of the template")
                );
            }
            Node::DirectiveSlot(slot) => {
                return Err(expander.error(
                    slot.at,
                    "in compiled templates, `@slot` must be directly inside `@component`",
                ));
            }
            Node::DirectiveComponent {
                view,
                data,
                slots,
                body,
                at,
            } => {
                let id = self.next_id();
                // In the caller's scope: the data, the content and the slots.
                let (data_lets, mut scope) = self.include_data(expander, data, *at)?;
                let content = format_ident!("__component_{id}");
                let mut caller = self.buffer_of(expander, body, file, &content)?;
                let mut slot_lets = TokenStream2::new();
                for (index, slot) in slots.iter().enumerate() {
                    let ident = name_ident(&slot.name).map_err(|m| expander.error(slot.at, &m))?;
                    scope.insert(slot.name.clone());
                    match &slot.value {
                        Some(code) => {
                            let var = format_ident!("__slot_value_{id}_{index}");
                            let value = self.expr(expander, code, slot.at)?;
                            caller.extend(quote! { let #var = #value; });
                            slot_lets.extend(quote! { let #ident = #var; });
                        }
                        None => {
                            let buffer = format_ident!("__slot_{id}_{index}");
                            caller.extend(self.buffer_of(expander, &slot.body, file, &buffer)?);
                            let attributes = match &slot.attributes {
                                Some(code) => {
                                    let pairs = self.expr(expander, code, slot.at)?;
                                    quote! { ::rustblade::compiled::Attributes::default().merge(#pairs) }
                                }
                                None => quote! { ::rustblade::compiled::Attributes::default() },
                            };
                            let attrs_var = format_ident!("__slot_attrs_{id}_{index}");
                            caller.extend(quote! { let #attrs_var = #attributes; });
                            slot_lets.extend(quote! { let #ident = ::rustblade::compiled::Slot::new(&#buffer, #attrs_var); });
                        }
                    }
                }
                scope.insert("slot".to_owned());
                let view_body =
                    self.isolated_view_as(expander, view, scope, *at, "directive component")?;
                quote! {
                    {
                        #data_lets
                        #caller
                        {
                            #[allow(unused_variables)]
                            let slot = ::rustblade::compiled::Slot::new(&#content, ::rustblade::compiled::Attributes::default());
                            #slot_lets
                            #view_body
                        }
                    }
                }
            }
            Node::Each {
                view,
                data,
                iterator,
                empty,
                at,
            } => {
                let data = self.expr(expander, data, *at)?;
                let item = name_ident(iterator).map_err(|m| expander.error(*at, &m))?;
                let scope: BTreeSet<String> = ["key".to_owned(), iterator.clone()].into();
                let body = self.isolated_view(expander, view, scope, *at)?;
                let otherwise = match empty.as_deref() {
                    None => None,
                    Some(text) if text.starts_with("raw|") => {
                        let text = &text[4..];
                        Some(quote! { __out.push_str(#text); })
                    }
                    Some(empty_view) => {
                        Some(self.isolated_view(expander, empty_view, BTreeSet::new(), *at)?)
                    }
                };
                match otherwise {
                    None => quote! {
                        for (__key, __item) in ::rustblade::compiled::EachItems::each_items(&(#data)) {
                            #[allow(unused_variables)]
                            let key = __key;
                            #[allow(unused_variables)]
                            let #item = __item;
                            #body
                        }
                    },
                    Some(otherwise) => quote! {
                        {
                            let mut __each_any = false;
                            for (__key, __item) in ::rustblade::compiled::EachItems::each_items(&(#data)) {
                                __each_any = true;
                                #[allow(unused_variables)]
                                let key = __key;
                                #[allow(unused_variables)]
                                let #item = __item;
                                #body
                            }
                            if !__each_any {
                                #otherwise
                            }
                        }
                    },
                }
            }
            Node::Section { name, body } => match body {
                SectionBody::Show(nodes) => match self.sections.get(name) {
                    Some((var, _)) => quote! { __out.append(&#var); },
                    None => self.nodes(expander, nodes, file)?,
                },
                SectionBody::Block(_) | SectionBody::Inline(..) => TokenStream2::new(),
            },
            Node::Yield { name, default } => match (self.sections.get(name), default) {
                (Some((var, _)), _) => quote! { __out.append(&#var); },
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
            Node::Css { style, expr, at } => {
                let expr = self.expr(expander, expr, *at)?;
                if *style {
                    quote! { ::rustblade::compiled::style_attribute(__out, #expr); }
                } else {
                    quote! { ::rustblade::compiled::class_attribute(__out, #expr); }
                }
            }
            Node::Json { js, expr, at } => {
                let expr = self.expr(expander, expr, *at)?;
                if *js {
                    quote! { ::rustblade::compiled::js(__out, &(#expr))?; }
                } else {
                    quote! { ::rustblade::compiled::json(__out, &(#expr))?; }
                }
            }
            Node::Push {
                kind,
                stack,
                once,
                condition,
                body,
                at,
            } => {
                let content = format_ident!("__push_{}", self.next_id());
                let fill = self.buffer_of(expander, body, file, &content)?;
                let push = match kind {
                    PushKind::Push => quote! { __rb.push(#stack, &#content); },
                    PushKind::Prepend => quote! { __rb.prepend(#stack, &#content); },
                };
                let mut code = quote! { { #fill #push } };
                if let Some(key) = once {
                    let key = if key.trim().is_empty() {
                        let id = format!("{stack}@{}:{}", at.file, at.offset);
                        quote! { #id }
                    } else {
                        let expr = self.expr(expander, key, *at)?;
                        quote! { &::std::format!("{}:{}", #stack, #expr) }
                    };
                    code = quote! { if __rb.once(#key) { #code } };
                }
                if let Some(cond) = condition {
                    let cond = self.expr(expander, cond, *at)?;
                    code = quote! { if #cond { #code } };
                }
                code
            }
            // What has been pushed so far, as in Blade.
            Node::Stack(name) => quote! { __rb.stack_into(__out, #name); },
            Node::Once(body, at) => {
                let id = format!("@once@{}:{}", at.file, at.offset);
                let body = self.nodes(expander, body, file)?;
                quote! { if __rb.once(#id) { #body } }
            }
            Node::Fragment { name, body } => {
                self.fragments.insert(name.clone());
                let start = format_ident!("__fragment_{}", self.next_id());
                let body = self.nodes(expander, body, file)?;
                quote! {
                    let #start = __out.len();
                    #body
                    if __rb.wants_fragment(#name) {
                        let __captured = __out.text()[#start..].to_owned();
                        __rb.capture_fragment(&__captured);
                    }
                }
            }
            Node::Props(_, at) => {
                return Err(expander.error(
                    *at,
                    "`@props` is only valid at the top of a component's template",
                ));
            }
            Node::Aware(_, at) => {
                return Err(expander.error(
                    *at,
                    "`@aware` is only valid at the top of a component's template",
                ));
            }
            Node::Component {
                name,
                attrs,
                slots,
                body,
                at,
            } => {
                if name == "__slot" {
                    return Err(
                        expander.error(*at, "`<x-slot>` is only valid directly inside a component")
                    );
                }
                self.component(expander, name, attrs, slots, body, *at, file)?
            }
        })
    }

    /// A view rendered by `@each`, inlined in a scope of its own holding only `scope`, as
    /// Laravel's `view()->make($view, $data)`.
    fn isolated_view(
        &mut self,
        expander: &mut Expander,
        name: &str,
        scope: BTreeSet<String>,
        at: Loc,
    ) -> Result<TokenStream2, String> {
        self.isolated_view_as(expander, name, scope, at, "each")
    }

    fn isolated_view_as(
        &mut self,
        expander: &mut Expander,
        name: &str,
        scope: BTreeSet<String>,
        at: Loc,
        isolation: &'static str,
    ) -> Result<TokenStream2, String> {
        if self.including.iter().any(|n| n == name) {
            return Err(expander.error(at, &format!("`{name}` renders itself; recursive views aren't supported in compiled templates")));
        }
        let file = expander.load_view(name, Some(at))?;
        let nodes = expander.parse(file)?;
        if extends(&nodes).is_some() || nodes.iter().any(|n| matches!(n, Node::Section { .. })) {
            return Err(expander.error(at, &format!("`{name}` uses a layout or sections, which views rendered by `@each` can't in compiled templates")));
        }
        let saved_locals = std::mem::take(&mut self.locals);
        let saved_loops = std::mem::take(&mut self.loops);
        let saved_fields = std::mem::take(&mut self.fields);
        let saved_hidden = self.hidden.clone();
        let saved_isolation = self.isolation;
        self.hidden.extend(saved_locals.iter().flatten().cloned());
        self.hidden.extend(saved_fields.iter().cloned());
        for visible in &scope {
            self.hidden.remove(visible);
        }
        self.isolation = isolation;
        let shadows = self.shadows();
        self.isolated += 1;
        self.locals.push(scope);
        self.including.push(name.to_owned());
        let body = self
            .nodes(expander, &nodes, file)
            .map(|body| trimmed_view(quote! { #shadows #body }));
        self.including.pop();
        self.isolated -= 1;
        self.locals = saved_locals;
        self.loops = saved_loops;
        self.fields = saved_fields;
        self.hidden = saved_hidden;
        self.isolation = saved_isolation;
        body
    }

    fn include_data(
        &self,
        expander: &Expander,
        data: &str,
        at: Loc,
    ) -> Result<(TokenStream2, BTreeSet<String>), String> {
        if data.trim().is_empty() {
            return Ok((TokenStream2::new(), BTreeSet::new()));
        }
        let tokens = raw_keyword_keys(self.rust(expander, data, at)?);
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
            bound.insert(name.to_string().trim_start_matches("r#").to_owned());
            let value = &entry.expr;
            lets.extend(quote! { let #name = #value; });
        }
        Ok((lets, bound))
    }

    /// `@code`: Rust statements, as written. A name a `let` binds is a variable for the rest
    /// of the block it is in, as in Rust.
    fn code(&mut self, expander: &Expander, code: &str, at: Loc) -> Result<TokenStream2, String> {
        let text = code.trim();
        if text.is_empty() {
            return Ok(TokenStream2::new());
        }
        let text = if text.ends_with(';') || text.ends_with('}') {
            text.to_owned()
        } else {
            format!("{text};")
        };
        let block: syn::Block = syn::parse_str(&format!("{{{text}}}")).map_err(|error| {
            expander.error(at, &format!("`@code` holds Rust statements: {error}"))
        })?;
        for statement in &block.stmts {
            if let syn::Stmt::Local(local) = statement {
                let pattern = &local.pat;
                let names = idents(&quote! { #pattern }.to_string());
                if let Some(locals) = self.locals.last_mut() {
                    locals.extend(names.into_iter().filter(|name| name != "mut"));
                }
            }
        }
        self.rust(expander, &text, at)
    }

    /// `@for(pattern in iterable)`: Rust's `for`. A place (`items`) is borrowed, as
    /// `@foreach` borrows it; a range or another computed value is consumed.
    fn for_loop(
        &mut self,
        expander: &mut Expander,
        head: &str,
        body: &[Node],
        at: Loc,
        file: usize,
    ) -> Result<TokenStream2, String> {
        let (pattern, iterable) = head.split_once(" in ").ok_or_else(|| {
            expander.error(at, "`@for` expects `pattern in iterable`, as Rust's `for`")
        })?;
        let iterable = self.expr(expander, iterable, at)?;
        let iter = if is_place(&iterable) {
            quote! { &(#iterable) }
        } else {
            quote! { #iterable }
        };
        let pattern_tokens =
            rust_pattern(pattern).map_err(|message| expander.error(at, &message))?;
        self.locals.push(idents(pattern));
        self.loops.push(false);
        let body = self.nodes(expander, body, file);
        self.loops.pop();
        self.locals.pop();
        let body = body?;
        Ok(quote! { for #pattern_tokens in #iter { #body } })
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
        let subject = self.expr(expander, subject, at)?;
        // A place (`users`, `user.posts`) is borrowed, as `for x in &items` is; a computed value
        // (`0..n`, `items.iter().rev()`) is consumed.
        let iter = if is_place(&subject) {
            quote! { (&(#subject)).into_iter() }
        } else {
            quote! { (#subject).into_iter() }
        };
        let pattern_tokens =
            rust_pattern(pattern).map_err(|message| expander.error(at, &message))?;
        let uses_loop = mentions_loop(body);
        let depth = self.loops.len() + 1;
        let parent_var = format_ident!("__parent_loop_{}", self.next_id());
        let (bind_parent, parent) = if uses_loop && self.loops.last() == Some(&true) {
            (
                quote! { let #parent_var = &r#loop; },
                quote! { ::std::option::Option::Some(#parent_var) },
            )
        } else {
            (TokenStream2::new(), quote! { ::std::option::Option::None })
        };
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

    /// A quoted attribute's value, as Blade compiles it: the text as written, with each echo
    /// escaped by `e()`, as [`EscapedText`](rustblade::compiled::EscapedText) (a string in
    /// Blade: `{{ }}` escapes it again). Returns the value as a prop, and as an attribute-bag
    /// entry, which prints it as it is.
    fn literal_attr(
        &self,
        expander: &Expander,
        parts: &[AttrPart],
        at: Loc,
    ) -> Result<(TokenStream2, TokenStream2), String> {
        let mut pushes = TokenStream2::new();
        for part in parts {
            pushes.extend(match part {
                AttrPart::Text(text) => quote! { __value.push_str(#text); },
                AttrPart::Echo(code) => {
                    let expr = self.expr(expander, code, at)?;
                    // `{{ }}`'s own escaping: `e()` in Blade.
                    quote! {
                        {
                            let mut __b = ::rustblade::compiled::Buffer::new();
                            (&&&::rustblade::compiled::Echo(&(#expr))).__rustblade_echo(&mut __b)?;
                            __value.push_str(__b.text());
                        }
                    }
                }
            });
        }
        let build = quote! { { let mut __value = ::std::string::String::new(); #pushes __value } };
        Ok((
            quote! { ::rustblade::compiled::EscapedText::new(#build) },
            quote! { ::std::option::Option::Some(::rustblade::compiled::AttrValue::Markup(#build)) },
        ))
    }

    /// `<x-name …>`: the component's template inlined in its own scope. Attribute values and
    /// slot content are evaluated first, in the caller's scope; the component's template sees
    /// only its props, `attributes`, `slot` and named slots (as at runtime).
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn component(
        &mut self,
        expander: &mut Expander,
        name: &str,
        attrs: &[TagAttr],
        slots: &[Slot],
        content: &[Node],
        at: Loc,
        file: usize,
    ) -> Result<TokenStream2, String> {
        let key = format!("<x-{name}>");
        if self.including.contains(&key) {
            return Err(expander.error(at, &format!("`<x-{name}>` uses itself; recursive components aren't supported in compiled templates")));
        }
        let component_file = expander.load_component(name, at)?;
        let mut nodes = expander.parse(component_file)?;
        let mut props: Vec<(String, Option<String>, Loc)> = Vec::new();
        let mut aware: Vec<(String, Option<String>, Loc)> = Vec::new();
        nodes.retain(|node| match node {
            Node::Props(list, props_at) => {
                props.extend(list.iter().map(|(n, d)| (n.clone(), d.clone(), *props_at)));
                false
            }
            Node::Aware(list, aware_at) => {
                aware.extend(list.iter().map(|(n, d)| (n.clone(), d.clone(), *aware_at)));
                false
            }
            _ => true,
        });
        let aware_names: BTreeSet<String> = aware.iter().map(|(n, _, _)| n.clone()).collect();
        let prop_names: BTreeSet<String> = props.iter().map(|(n, _, _)| n.clone()).collect();
        // `@aware` names come out of the attribute bag, as props do.
        let consumed: BTreeSet<String> = prop_names.union(&aware_names).cloned().collect();
        // Named slots the component tests with `@isset(name)` are optional: `Option<Html>`.
        let optional = isset_names(&nodes);

        // In the caller's scope: attribute values and slot content.
        let id = self.next_id();
        let mut caller = TokenStream2::new();
        let mut bag = Vec::new();
        let mut prop_values: HashMap<String, Ident> = HashMap::new();
        // The value each passed attribute has as a prop, for `@aware` in nested components.
        let mut passed: Vec<(String, Ident)> = Vec::new();
        for (index, attr) in attrs.iter().enumerate() {
            let var = format_ident!("__attr_{id}_{index}");
            let aware_var = format_ident!("__aware_{id}_{index}");
            match attr {
                TagAttr::Forward(code) => {
                    let expr = self.expr(expander, code, at)?;
                    caller.extend(quote! { let #var = &(#expr); });
                    bag.push(quote! { __forwarded.forward(#var); });
                }
                TagAttr::Bare(attr_name) if attr_name.starts_with("__name:") => {}
                TagAttr::Bare(attr_name) => {
                    let snake = attr_name.replace('-', "_");
                    caller.extend(quote! { #[allow(unused_variables)] let #aware_var = true; });
                    passed.push((snake.clone(), aware_var));
                    if consumed.contains(&snake) {
                        caller.extend(quote! { let #var = true; });
                        prop_values.insert(snake, var);
                    } else {
                        bag.push(quote! { __entries.push((::std::string::String::from(#attr_name), ::std::option::Option::Some(::rustblade::compiled::AttrValue::Flag(true)))); });
                    }
                }
                TagAttr::Literal(attr_name, parts) => {
                    let snake = attr_name.replace('-', "_");
                    let (as_prop, as_attr) = self.literal_attr(expander, parts, at)?;
                    if consumed.contains(&snake) {
                        caller.extend(quote! { let #var = #as_prop; });
                        prop_values.insert(snake.clone(), var.clone());
                        passed.push((snake, var));
                    } else {
                        caller.extend(quote! { let #var = #as_attr; });
                        caller.extend(
                            quote! { #[allow(unused_variables)] let #aware_var = #as_prop; },
                        );
                        passed.push((snake, aware_var));
                        bag.push(quote! { __entries.push((::std::string::String::from(#attr_name), #var)); });
                    }
                }
                TagAttr::Bound(attr_name, code) => {
                    let snake = attr_name.replace('-', "_");
                    let expr = self.expr(expander, code, at)?;
                    caller.extend(quote! { let #var = #expr; });
                    passed.push((snake.clone(), var.clone()));
                    if consumed.contains(&snake) {
                        prop_values.insert(snake, var);
                    } else {
                        bag.push(quote! { __entries.push((::std::string::String::from(#attr_name), ::rustblade::compiled::ToAttrValue::to_attr_value(&#var))); });
                    }
                }
            }
        }
        // Like Blade's component stack: from here on, `@aware` in components nested in this
        // one's content or view sees these.
        self.aware.push(passed);
        let slot_var = format_ident!("__slot_{id}");
        caller.extend(self.buffer_of(expander, content, file, &slot_var)?);
        let mut slot_bindings = TokenStream2::new();
        let mut slot_names = BTreeSet::new();
        for (index, slot) in slots.iter().enumerate() {
            let var = format_ident!("__slot_{id}_{index}");
            caller.extend(self.buffer_of(expander, &slot.body, file, &var)?);
            // The slot tag's attributes, evaluated in the caller's scope.
            let slot_attrs = format_ident!("__slot_attrs_{id}_{index}");
            let mut entries = Vec::new();
            for attr in &slot.attrs {
                entries.push(match attr {
                    TagAttr::Bare(attr_name) => quote! { __entries.push((::std::string::String::from(#attr_name), ::std::option::Option::Some(::rustblade::compiled::AttrValue::Flag(true)))); },
                    TagAttr::Literal(attr_name, parts) => {
                        let (_, as_attr) = self.literal_attr(expander, parts, at)?;
                        quote! { __entries.push((::std::string::String::from(#attr_name), #as_attr)); }
                    }
                    TagAttr::Bound(attr_name, code) => {
                        let expr = self.expr(expander, code, at)?;
                        quote! { __entries.push((::std::string::String::from(#attr_name), ::rustblade::compiled::ToAttrValue::to_attr_value(&(#expr)))); }
                    }
                    TagAttr::Forward(code) => {
                        let expr = self.expr(expander, code, at)?;
                        quote! { __forwarded.forward(&(#expr)); }
                    }
                });
            }
            caller.extend(quote! {
                let #slot_attrs = {
                    let mut __entries: ::std::vec::Vec<(::std::string::String, ::std::option::Option<::rustblade::compiled::AttrValue>)> = ::std::vec::Vec::new();
                    let mut __forwarded = ::rustblade::compiled::Attributes::default();
                    #(#entries)*
                    let mut __attributes = ::rustblade::compiled::Attributes::from_entries(__entries);
                    __attributes.forward(&__forwarded);
                    __attributes
                };
            });
            let slot_ident = name_ident(&slot.name).map_err(|m| expander.error(at, &m))?;
            slot_names.insert(slot.name.clone());
            if optional.contains(&slot.name) {
                slot_bindings.extend(quote! { let #slot_ident = ::std::option::Option::Some(::rustblade::compiled::Slot::new(&#var, #slot_attrs)); });
            } else {
                slot_bindings.extend(
                    quote! { let #slot_ident = ::rustblade::compiled::Slot::new(&#var, #slot_attrs); },
                );
            }
        }
        let missing: Vec<String> = optional
            .iter()
            .filter(|n| !slot_names.contains(*n) && !prop_names.contains(*n))
            .cloned()
            .collect();
        for slot_name in &missing {
            let slot_ident = name_ident(slot_name).map_err(|m| expander.error(at, &m))?;
            slot_bindings.extend(quote! { let #slot_ident: ::std::option::Option<::rustblade::compiled::Slot> = ::std::option::Option::None; });
            slot_names.insert(slot_name.clone());
        }

        // In the component's scope.
        let saved_locals = std::mem::take(&mut self.locals);
        let saved_loops = std::mem::take(&mut self.loops);
        let saved_fields = std::mem::take(&mut self.fields);
        let saved_hidden = self.hidden.clone();
        let saved_isolation = std::mem::replace(&mut self.isolation, "component");
        self.hidden.extend(saved_locals.iter().flatten().cloned());
        self.hidden.extend(saved_fields.iter().cloned());
        let mut scope: BTreeSet<String> = slot_names;
        scope.insert("attributes".to_owned());
        scope.insert("slot".to_owned());
        for visible in scope
            .iter()
            .chain(prop_names.iter())
            .chain(aware_names.iter())
        {
            self.hidden.remove(visible);
        }
        let shadows = self.shadows();
        self.isolated += 1;
        self.locals.push(scope);
        let mut prop_lets = TokenStream2::new();
        let mut result = Ok(());
        for (prop, default, props_at) in &props {
            let ident = match name_ident(prop) {
                Ok(ident) => ident,
                Err(message) => {
                    result = Err(expander.error(*props_at, &message));
                    break;
                }
            };
            let value = match (prop_values.get(prop), default) {
                (Some(var), _) => quote! { #var },
                (None, Some(code)) => match self.expr(expander, code, *props_at) {
                    Ok(expr) => expr,
                    Err(e) => {
                        result = Err(e);
                        break;
                    }
                },
                (None, None) => {
                    result =
                        Err(expander
                            .error(at, &format!("`<x-{name}>` needs the attribute `{prop}`")));
                    break;
                }
            };
            prop_lets.extend(quote! { let #ident = #value; });
            // Later defaults may use earlier props.
            self.locals.last_mut().expect("pushed").insert(prop.clone());
        }
        // `@aware`: this component's own attribute, else the nearest enclosing component's,
        // else the default, as Blade's `getConsumableComponentData`.
        if result.is_ok() {
            let enclosing = &self.aware[..self.aware.len() - 1];
            for (name_, default, aware_at) in &aware {
                let ident = match name_ident(name_) {
                    Ok(ident) => ident,
                    Err(message) => {
                        result = Err(expander.error(*aware_at, &message));
                        break;
                    }
                };
                let inherited = enclosing.iter().rev().find_map(|passed| {
                    passed
                        .iter()
                        .find(|(n, _)| n == name_)
                        .map(|(_, v)| v.clone())
                });
                let value = match (prop_values.get(name_), inherited, default) {
                    (Some(own), _, _) => quote! { #own },
                    (None, Some(var), _) => quote! { ::core::clone::Clone::clone(&#var) },
                    (None, None, Some(code)) => match self.expr(expander, code, *aware_at) {
                        Ok(expr) => expr,
                        Err(e) => {
                            result = Err(e);
                            break;
                        }
                    },
                    (None, None, None) => {
                        result = Err(expander.error(at, &format!("`<x-{name}>` needs `{name_}`: no enclosing component passes it, and `@aware` gives no default")));
                        break;
                    }
                };
                prop_lets.extend(quote! { let #ident = #value; });
                self.locals
                    .last_mut()
                    .expect("pushed")
                    .insert(name_.clone());
            }
        }
        self.including.push(key);
        let body = match result {
            Ok(()) => self
                .nodes(expander, &nodes, component_file)
                .map(trimmed_view),
            Err(e) => Err(e),
        };
        self.including.pop();
        self.isolated -= 1;
        self.locals = saved_locals;
        self.loops = saved_loops;
        self.fields = saved_fields;
        self.hidden = saved_hidden;
        self.isolation = saved_isolation;
        self.aware.pop();
        let body = body?;
        Ok(quote! {
            {
                #caller
                {
                    let mut __entries: ::std::vec::Vec<(::std::string::String, ::std::option::Option<::rustblade::compiled::AttrValue>)> = ::std::vec::Vec::new();
                    let mut __forwarded = ::rustblade::compiled::Attributes::default();
                    #(#bag)*
                    let mut attributes = ::rustblade::compiled::Attributes::from_entries(__entries);
                    attributes.forward(&__forwarded);
                    let slot = ::rustblade::compiled::Slot::new(&#slot_var, ::rustblade::compiled::Attributes::default());
                    #slot_bindings
                    #shadows
                    #prop_lets
                    #body
                }
            }
        })
    }
}

/// Whether `tokens` is a place expression (`users`, `self.user.posts`, `items[0]`), which loops
/// and `if let` borrow instead of moving.
fn is_place(tokens: &TokenStream2) -> bool {
    matches!(
        syn::parse2::<syn::Expr>(tokens.clone()),
        Ok(syn::Expr::Path(_) | syn::Expr::Field(_) | syn::Expr::Index(_))
    )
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

/// Names a component tests with `@isset(name)`: its optional named slots.
fn isset_names(nodes: &[Node]) -> BTreeSet<String> {
    fn walk(nodes: &[Node], out: &mut BTreeSet<String>) {
        for node in nodes {
            match node {
                Node::If {
                    branches,
                    otherwise,
                } => {
                    for branch in branches {
                        if let Test::Isset(code) = &branch.test {
                            for part in split_top_level(code) {
                                let name = part.trim();
                                if !name.is_empty()
                                    && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                                {
                                    out.insert(name.to_owned());
                                }
                            }
                        }
                        walk(&branch.body, out);
                    }
                    if let Some(body) = otherwise {
                        walk(body, out);
                    }
                }
                Node::Foreach { body, empty, .. } => {
                    walk(body, out);
                    if let Some(body) = empty {
                        walk(body, out);
                    }
                }
                Node::For { body, .. } | Node::While { body, .. } => walk(body, out),
                _ => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(nodes, &mut out);
    out
}

/// Whether any expression in `nodes` uses `loop`. Includes and components are assumed to.
fn mentions_loop(nodes: &[Node]) -> bool {
    let uses = |code: &str| {
        code.parse::<TokenStream2>()
            .is_ok_and(|t| contains_ident(t, "loop"))
    };
    nodes.iter().any(|node| match node {
        Node::Echo { expr, .. } => uses(expr),
        Node::If {
            branches,
            otherwise,
        } => {
            branches.iter().any(|b| {
                let code = match &b.test {
                    Test::If(c)
                    | Test::Unless(c)
                    | Test::Isset(c)
                    | Test::Env(c)
                    | Test::Gate(_, c) => c,
                };
                uses(code) || mentions_loop(&b.body)
            }) || otherwise.as_deref().is_some_and(mentions_loop)
        }
        Node::Switch {
            subject,
            cases,
            default,
            ..
        } => {
            uses(subject)
                || cases.iter().any(|(_, body)| mentions_loop(body))
                || default.as_deref().is_some_and(mentions_loop)
        }
        Node::Foreach {
            subject,
            body,
            empty,
            ..
        } => uses(subject) || mentions_loop(body) || empty.as_deref().is_some_and(mentions_loop),
        Node::For { head, body, .. } => uses(head) || mentions_loop(body),
        Node::While {
            condition, body, ..
        } => uses(condition) || mentions_loop(body),
        Node::Code(code, _) => uses(code),
        Node::Break(Some(c), _) | Node::Continue(Some(c), _) => uses(c),
        Node::Include { .. } | Node::Component { .. } => true,
        Node::Each { data, .. } => uses(data),
        Node::BoolAttr { cond, .. } => uses(cond),
        Node::Method(code, _) => uses(code),
        Node::Css { expr, .. } | Node::Json { expr, .. } => uses(expr),
        Node::Push {
            body, condition, ..
        } => mentions_loop(body) || condition.as_deref().is_some_and(uses),
        Node::Once(body, _) | Node::Fragment { body, .. } => mentions_loop(body),
        Node::HasSection {
            body, otherwise, ..
        } => mentions_loop(body) || otherwise.as_deref().is_some_and(mentions_loop),
        _ => false,
    })
}

/// In `{ type: "error" }`, a Rust keyword used as a key is written raw (`r#type`), so data can
/// use Blade's names; templates still write `{{ type }}`.
fn raw_keyword_keys(tokens: TokenStream2) -> TokenStream2 {
    tokens
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                let inner: Vec<TokenTree> = group.stream().into_iter().collect();
                let mut out = Vec::with_capacity(inner.len());
                for (i, tree) in inner.iter().enumerate() {
                    let at_key = i == 0 || is_punct(inner.get(i - 1), ',');
                    match tree {
                        TokenTree::Ident(ident)
                            if at_key
                                && KEYWORDS.contains(&ident.to_string().as_str())
                                && is_punct(inner.get(i + 1), ':') =>
                        {
                            out.push(TokenTree::Ident(Ident::new_raw(
                                &ident.to_string(),
                                ident.span(),
                            )));
                        }
                        other => out.push(other.clone()),
                    }
                }
                let mut new = Group::new(Delimiter::Brace, out.into_iter().collect());
                new.set_span(group.span());
                TokenTree::Group(new)
            }
            other => other,
        })
        .collect()
}

fn contains_ident(tokens: TokenStream2, name: &str) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == name,
        TokenTree::Group(group) => contains_ident(group.stream(), name),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../rustblade/tests/compiled"
        ))
    }

    /// Inputs the `compiled` fuzz target found panicking; each must be an error instead.
    #[test]
    fn fuzz_findings_are_errors() {
        for source in [
            // A slot name with a NUL byte panicked in `Ident::new`.
            "@component('alerts.box', { type: \"error\" })\n@slot('t\0tle', None, [(\"class\", \"big\")])\n@endslot\n@endcomponent",
            // A loop pattern that isn't one was emitted as tokens: `for c - hart / in`.
            "@foreach(charts as c-hart/)\n{{ chart }}\n@endforeach",
            "@if(let Some(x y) = user) yes @endif",
            "@switch(user) @case(1 +) one @break @endswitch",
        ] {
            let result = expand_source(source, &[], root());
            assert!(result.is_err(), "{source:?}");
        }
    }

    #[test]
    fn names_become_identifiers_or_errors() {
        assert_eq!(name_ident("title").unwrap().to_string(), "title");
        assert_eq!(name_ident("type").unwrap().to_string(), "r#type");
        for bad in ["", "t\0tle", "a b", "1x", "_", "self"] {
            assert!(name_ident(bad).is_err(), "{bad:?}");
        }
    }
}
