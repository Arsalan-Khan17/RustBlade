//! The benchmark setup, shared by `benches/engines.rs` and the equivalence tests.
//!
//! Each scenario is written once per engine in `templates/<engine>/`, with the same structure
//! and the same output once whitespace and entity spelling are normalised ([`normalize`]).
//! The tests in this file check that, so the benchmarks compare equal work.
//!
//! All three engines get their data converted in advance and cache parsed templates, so the
//! warm benchmarks measure rendering only, not serde conversion or parsing.

pub mod report;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rustblade::{Map, RenderRequest, RustBlade, Value};

/// The scenarios, in report order. rustlavel-view has no components, so it skips that one.
pub const SCENARIOS: &[&str] = &[
    "plain",
    "interpolation",
    "conditionals",
    "loop",
    "includes",
    "layout",
    "components",
];

/// Rows in the loop, include and component scenarios.
pub const ROWS: usize = 1000;

fn templates(engine: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("templates")
        .join(engine)
}

/// One row of the loop, include and component scenarios.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Row {
    /// The row number.
    pub id: usize,
    /// A name that needs escaping.
    pub name: String,
    /// An address.
    pub email: String,
    /// Every second row.
    pub active: bool,
}

/// The data every engine renders: a user with fields that need escaping, 30 flags, and
/// [`ROWS`] rows.
///
/// Typed structs, not `serde_json::Value`: in a workspace build, Laravel Rust turns on
/// serde_json's `arbitrary_precision` feature, and MiniJinja then receives serde_json's
/// private number wrapper instead of a number.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Data {
    /// Ten text fields and a role.
    pub user: BTreeMap<String, String>,
    /// `f0` … `f29`; every third is true.
    pub flags: BTreeMap<String, bool>,
    /// [`ROWS`] rows.
    pub rows: Vec<Row>,
}

/// Builds the [`Data`].
#[must_use]
pub fn data() -> Data {
    let fields = [
        "name", "email", "city", "bio", "company", "title", "phone", "website", "country", "motto",
    ];
    let user = fields
        .iter()
        .map(|field| {
            (
                (*field).to_owned(),
                format!("{field} <b>&</b> \"quoted\" value"),
            )
        })
        .chain([("role".to_owned(), "editor".to_owned())])
        .collect();
    let flags = (0..30).map(|i| (format!("f{i}"), i % 3 == 0)).collect();
    let rows = (0..ROWS)
        .map(|i| Row {
            id: i,
            name: format!("User {i} <x>"),
            email: format!("user{i}@example.com"),
            active: i % 2 == 0,
        })
        .collect();
    Data { user, flags, rows }
}

/// The engines, each with its data converted in advance. Compiled templates take the typed
/// [`Data`] itself.
pub struct Engines {
    data: Data,
    rustblade: RustBlade,
    rustblade_data: Map,
    minijinja: minijinja::Environment<'static>,
    minijinja_data: minijinja::Value,
    rustlavel: rustlavel_view::Engine,
    rustlavel_data: rustlavel_view::Context,
}

impl Engines {
    /// Loads every template and converts the data.
    ///
    /// # Panics
    ///
    /// Panics if a template doesn't load; the benchmarks can't run without them.
    #[must_use]
    pub fn new() -> Self {
        let data = data();

        let rustblade = RustBlade::builder()
            .root(templates("rustblade"))
            .reload(false)
            .build();
        let Value::Map(map) = rustblade::to_value(&data).expect("the data converts") else {
            unreachable!("the data is a map");
        };

        let mut minijinja = minijinja::Environment::new();
        for entry in std::fs::read_dir(templates("minijinja")).expect("templates/minijinja") {
            let path = entry.expect("a directory entry").path();
            let name = path
                .file_name()
                .expect("a file name")
                .to_string_lossy()
                .into_owned();
            let source = std::fs::read_to_string(&path).expect("a template");
            minijinja
                .add_template_owned(name, source)
                .expect("a MiniJinja template");
        }

        let rustlavel = rustlavel_view::Engine::new(templates("rustlavel"));
        let json_data = serde_json::to_string(&data).expect("JSON");
        let minijinja_data = minijinja::Value::from_serialize(&data);
        let json = rustlavel_core::Json::parse(&json_data).expect("JSON");
        Self {
            data,
            rustblade,
            rustblade_data: (*map).clone(),
            minijinja,
            minijinja_data,
            rustlavel,
            rustlavel_data: rustlavel_view::Context::from_json(json),
        }
    }

    /// Renders a scenario with RustBlade.
    ///
    /// # Panics
    ///
    /// Panics if rendering fails.
    #[must_use]
    pub fn rustblade(&self, scenario: &str) -> String {
        self.rustblade
            .render_with(RenderRequest::view(scenario).data(self.rustblade_data.clone()))
            .unwrap_or_else(|error| panic!("RustBlade {scenario}: {error}"))
    }

    /// Renders a scenario with a compiled template (`rustblade::view!`), from
    /// `templates/compiled/`: the same pages, with Rust expressions over the typed [`Data`].
    ///
    /// # Panics
    ///
    /// Panics for an unknown scenario.
    #[must_use]
    pub fn compiled(&self, scenario: &str) -> String {
        let Data { user, flags, rows } = &self.data;
        match scenario {
            "plain" => rustblade::view!("plain", root = "templates/compiled"),
            "interpolation" => rustblade::view!("interpolation", root = "templates/compiled", user),
            "conditionals" => {
                rustblade::view!("conditionals", root = "templates/compiled", user, flags)
            }
            "loop" => rustblade::view!("loop", root = "templates/compiled", rows),
            "includes" => rustblade::view!("includes", root = "templates/compiled", rows),
            "layout" => rustblade::view!("layout", root = "templates/compiled", user),
            "components" => rustblade::view!("components", root = "templates/compiled", rows),
            other => panic!("no compiled template for {other}"),
        }
    }

    /// Renders a scenario with MiniJinja.
    ///
    /// # Panics
    ///
    /// Panics if rendering fails.
    #[must_use]
    pub fn minijinja(&self, scenario: &str) -> String {
        self.minijinja
            .get_template(&format!("{scenario}.html"))
            .and_then(|template| template.render(&self.minijinja_data))
            .unwrap_or_else(|error| panic!("MiniJinja {scenario}: {error}"))
    }

    /// Renders a scenario with rustlavel-view, or `None` for one it can't express.
    ///
    /// # Panics
    ///
    /// Panics if rendering fails.
    #[must_use]
    pub fn rustlavel(&self, scenario: &str) -> Option<String> {
        (scenario != "components").then(|| {
            self.rustlavel
                .render(scenario, &self.rustlavel_data)
                .unwrap_or_else(|error| panic!("rustlavel-view {scenario}: {error}"))
        })
    }
}

impl Default for Engines {
    fn default() -> Self {
        Self::new()
    }
}

/// A scenario's source for one engine, for the cold-compilation benchmarks.
///
/// # Panics
///
/// Panics if the file is missing.
#[must_use]
pub fn source(engine: &str, scenario: &str) -> String {
    let extension = match engine {
        "rustblade" => "blade.rs",
        "rustlavel" => "rl.html",
        _ => "html",
    };
    std::fs::read_to_string(templates(engine).join(format!("{scenario}.{extension}")))
        .expect("a template")
}

/// Output with whitespace removed and each escaped character spelled one way, so outputs that
/// differ only in layout or entity spelling compare equal.
#[must_use]
pub fn normalize(html: &str) -> String {
    let mut text: String = html.split_whitespace().collect();
    for (from, to) in [
        ("&#x2f;", "/"),
        ("&#x27;", "'"),
        ("&#39;", "'"),
        ("&#039;", "'"),
        ("&#34;", "&quot;"),
        ("&#x22;", "&quot;"),
    ] {
        text = text.replace(from, to);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engine_produces_the_same_page() {
        let engines = Engines::new();
        for scenario in SCENARIOS {
            let expected = normalize(&engines.rustblade(scenario));
            assert!(expected.len() > 100, "{scenario} renders something");
            assert_eq!(
                normalize(&engines.minijinja(scenario)),
                expected,
                "MiniJinja {scenario}"
            );
            if let Some(html) = engines.rustlavel(scenario) {
                assert_eq!(normalize(&html), expected, "rustlavel-view {scenario}");
            }
            assert_eq!(
                normalize(&engines.compiled(scenario)),
                expected,
                "compiled {scenario}"
            );
        }
    }

    #[test]
    fn each_scenario_does_the_work_it_claims() {
        let engines = Engines::new();
        let page = |scenario| normalize(&engines.rustblade(scenario));
        let count = |scenario, needle| page(scenario).matches(needle).count();

        assert_eq!(count("loop", "<trid="), ROWS);
        assert!(page("loop").contains("User999&lt;x&gt;"));
        assert_eq!(count("includes", "<liid="), ROWS);
        assert_eq!(count("components", "class=\"card\""), ROWS);
        assert_eq!(count("components", "class=\"badge\""), ROWS);
        assert_eq!(
            count(
                "interpolation",
                "&lt;b&gt;&amp;&lt;/b&gt;&quot;quoted&quot;"
            ),
            20
        );
        assert_eq!(count("conditionals", "<p>on"), 10);
        assert_eq!(count("conditionals", "<p>off"), 20);
        assert!(page("layout").contains("<footer>Defaultfooter</footer>"));
        assert_eq!(count("layout", "<p>Paragraph"), 10);
    }

    #[test]
    fn cold_sources_parse() {
        for scenario in SCENARIOS {
            rustblade_core::parser::parse(&source("rustblade", scenario)).unwrap();
        }
    }
}
