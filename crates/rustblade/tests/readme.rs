//! Renders every example in the README's "Examples" section and checks that the README shows
//! the real output.
//!
//! Each example starts at `<!-- example: id -->`. Its ```` ```blade ```` blocks are the
//! templates: a block preceded by a line such as `` `resources/views/partials/member.blade.rs` ``
//! is that view, and an unnamed block is the view `page`. The first template is the one
//! rendered. The ```` ```html ```` block is the expected output. The data and any engine setup
//! are below, keyed by the example's id.

use rustblade::{Builder, Component, Context, Html, Map, MemoryLoader, RustBlade, Value, context};

struct Block {
    lang: String,
    label: Option<String>,
    text: String,
}

/// The README's examples, by id, in order.
fn examples() -> Vec<(String, Vec<Block>)> {
    let readme =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md")).unwrap();
    let readme = readme.replace("\r\n", "\n");
    let mut examples: Vec<(String, Vec<Block>)> = Vec::new();
    let mut lines = readme.lines();
    let mut previous = "";
    while let Some(line) = lines.next() {
        if line == "<!-- /examples -->" {
            break;
        }
        if let Some(id) = line
            .strip_prefix("<!-- example: ")
            .and_then(|rest| rest.strip_suffix(" -->"))
        {
            examples.push((id.to_owned(), Vec::new()));
        } else if let Some(lang) = line.strip_prefix("```")
            && !lang.is_empty()
            && let Some((_, blocks)) = examples.last_mut()
        {
            let mut text = Vec::new();
            for line in lines.by_ref() {
                if line == "```" {
                    break;
                }
                text.push(line);
            }
            let label = previous
                .strip_prefix('`')
                .and_then(|rest| rest.strip_suffix('`'))
                .map(str::to_owned);
            blocks.push(Block {
                lang: lang.to_owned(),
                label,
                text: text.join("\n"),
            });
            previous = "";
            continue;
        }
        if !line.trim().is_empty() {
            previous = line;
        }
    }
    examples
}

/// `resources/views/partials/member.blade.rs` → `partials.member`.
fn view_name(label: Option<&str>) -> String {
    label.map_or_else(
        || "page".to_owned(),
        |path| {
            path.strip_prefix("resources/views/")
                .and_then(|path| path.strip_suffix(".blade.rs"))
                .unwrap_or_else(|| panic!("not a view path: {path}"))
                .replace('/', ".")
        },
    )
}

struct Avatar;

impl Component for Avatar {
    fn view(&self) -> &str {
        "components.avatar"
    }

    fn props(&self) -> &[&str] {
        &["name"]
    }

    fn data(&self, attributes: &Map) -> Result<Context, String> {
        let Some(Value::Str(name)) = attributes.get("name") else {
            return Err("`name` must be a string".to_owned());
        };
        let initials: String = name
            .split_whitespace()
            .filter_map(|word| word.chars().next())
            .collect();
        Ok(context! { initials })
    }
}

/// The data and engine setup for an example.
fn setup(id: &str, builder: Builder) -> (Builder, Context) {
    let none: Vec<String> = Vec::new();
    match id {
        "output" => (
            builder,
            context! {
                title => "Tom & Jerry <3",
                body => Html::trusted("<em>Trusted</em> markup"),
                count => 3,
                active => true,
                nothing => None::<String>,
            },
        ),
        "expressions" => (
            builder,
            context! {
                user => context! {
                    name => "Ada",
                    address => None::<String>,
                    posts => ["One", "Two", "Three"],
                    banned => false,
                    score => 4.567,
                },
            },
        ),
        "conditionals" => (
            builder,
            context! {
                user => context! { role => "editor", active => true, banned => false, verified => false },
            },
        ),
        "loops" => (
            builder,
            context! {
                users => [
                    context! { name => "Ada", hidden => false },
                    context! { name => "Bob", hidden => true },
                    context! { name => "Cy", hidden => false },
                ],
                settings => context! { theme => "dark", lang => "en" },
                posts => none,
            },
        ),
        "attributes" => (
            builder,
            context! {
                user => context! { active => true, enabled => false, subscribed => true },
                has_error => false,
            },
        ),
        "forms" | "escaping" | "aware" => (builder, context! {}),
        "json" => (
            builder,
            context! {
                user => context! { name => "Ada </script>", admin => false },
                settings => context! { theme => "dark" },
            },
        ),
        "includes" => (
            builder,
            context! { team => "Core", members => ["Ada", "Bob"], is_admin => true },
        ),
        "layouts" | "components" => (builder, context! { name => "Ada" }),
        "stacks" => (builder, context! { charts => [1, 2, 3] }),
        "fragments" => (builder, context! { users => ["Ada", "Bob"] }),
        "rust-component" => (
            builder.component("avatar", Avatar),
            context! { user => context! { name => "Ada Lovelace" } },
        ),
        "helpers" => (
            builder.helper("money", |args: &[Value]| match args {
                [Value::Int(cents)] => {
                    Ok(Value::from(format!("${}.{:02}", cents / 100, cents % 100)))
                }
                _ => Err("money(cents) expects an integer".to_owned()),
            }),
            context! { total => 123_456 },
        ),
        "conditional-operator" => (
            builder,
            context! { count => 3, nickname => "", user => context! { admin => false, name => "Ada" } },
        ),
        "routes" => (
            builder.routes(
                rustblade::Routes::new()
                    .root("https://example.com")
                    .add("articles", "/articles")
                    .add("articles.show", "/articles/{article:slug}"),
            ),
            context! { article => context! { id => 7, slug => "hello-world", title => "Hello" } },
        ),
        "custom-directives" => (
            builder
                .assign_directive("title", "title")
                .directive("shout", |args: &[Value]| match args {
                    [Value::Str(text)] => Ok(Value::from(text.to_uppercase())),
                    _ => Err("@shout(text)".to_owned()),
                }),
            context! { name => "ada <3" },
        ),
        "each" => (
            builder,
            context! { users => ["Ada", "Grace"], nobody => none },
        ),
        "environment" => (builder.environment("staging"), context! {}),
        "authorization" => {
            let post = context! { id => 7 };
            let gate = rustblade::Gate::new()
                .authenticated(true)
                .check("update", &post, true)
                .check("delete", &post, false);
            // As `RenderRequest::gate` does, in shared data: a `__gate` in the template's own
            // data is ignored, because data can come from users.
            (
                builder.share(rustblade::GATE_VARIABLE, &gate),
                context! { post => post },
            )
        }
        "directive-components" => (builder, context! {}),
        other => panic!("no setup for the README example `{other}`"),
    }
}

fn render(id: &str, blocks: &[Block]) -> String {
    let mut loader = MemoryLoader::new();
    let mut first = None;
    for block in blocks.iter().filter(|block| block.lang == "blade") {
        let name = view_name(block.label.as_deref());
        loader.insert(&name, block.text.as_str()).unwrap();
        first.get_or_insert(name);
    }
    let first = first.unwrap_or_else(|| panic!("`{id}` has no template"));
    let (builder, context) = setup(id, RustBlade::builder().loader(loader));
    let engine = builder.build();
    let result = if id == "fragments" {
        engine.render_fragment(&first, "results", &context)
    } else {
        engine.render(&first, &context)
    };
    result.unwrap_or_else(|error| panic!("`{id}`: {error}"))
}

#[test]
fn every_readme_example_renders_as_shown() {
    let examples = examples();
    let print = std::env::var_os("RUSTBLADE_README_PRINT").is_some();
    let mut rendered = 0;
    for (id, blocks) in &examples {
        if id == "migrate" {
            continue; // checked by the rustblade-cli tests
        }
        let actual = render(id, blocks);
        let expected = blocks
            .iter()
            .find(|block| block.lang == "html")
            .unwrap_or_else(|| panic!("`{id}` has no ```html output block"));
        if print {
            println!("=== {id}\n{actual}\n=== end");
        } else {
            assert_eq!(
                actual, expected.text,
                "README example `{id}`: the output block differs from the real output"
            );
        }
        rendered += 1;
    }
    assert!(rendered >= 15, "only {rendered} README examples found");
}
