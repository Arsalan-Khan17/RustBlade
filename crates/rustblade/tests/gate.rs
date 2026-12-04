//! `@can`, `@cannot`, `@canany`, `@auth` and `@guest` (0.4): answers from a `Gate` the
//! application fills in Rust before rendering.

use rustblade::{Gate, Map, MemoryLoader, RenderRequest, RustBlade, to_value};

#[derive(serde::Serialize)]
struct Post {
    id: i64,
    author_id: i64,
}

fn render(templates: &[(&str, &str)], gate: Option<&Gate>) -> Result<String, rustblade::Error> {
    let mut loader = MemoryLoader::new();
    for (name, source) in templates {
        loader.insert(name, *source).unwrap();
    }
    let engine = RustBlade::builder().loader(loader).build();
    let mut data = Map::new();
    data.insert(
        "post",
        to_value(&Post {
            id: 1,
            author_id: 7,
        })
        .unwrap(),
    );
    data.insert(
        "other",
        to_value(&Post {
            id: 2,
            author_id: 8,
        })
        .unwrap(),
    );
    let mut request = RenderRequest::view("page").data(data);
    if let Some(gate) = gate {
        request = request.gate(gate);
    }
    engine.render_with(request)
}

fn gate() -> Gate {
    Gate::new()
        .authenticated(true)
        .guard("admin", false)
        .allow(
            "update",
            &Post {
                id: 1,
                author_id: 7,
            },
        )
        .deny(
            "update",
            &Post {
                id: 2,
                author_id: 8,
            },
        )
        .deny(
            "delete",
            &Post {
                id: 1,
                author_id: 7,
            },
        )
        .allow("publish", ())
}

#[test]
fn blades_authorization_directives() {
    let source = "@auth in @endauth|@auth('admin') admin @else not admin @endauth|@guest guest @elseguest('admin') admin guest @else member @endguest|@can('update', post) edit @elsecan('publish') publish @else no @endcan|@can('update', other) edit @elsecan('publish') publish instead @endcan|@cannot('delete', post) keep @endcannot|@canany(['delete', 'update'], post) any @endcanany|@canany(['delete'], post) none @else neither @endcanany";
    let html = render(&[("page", source)], Some(&gate())).unwrap();
    assert_eq!(
        html,
        " in | not admin | admin guest | edit | publish instead | keep | any | neither "
    );
}

#[test]
fn components_see_the_gate() {
    let html = render(
        &[
            ("page", "<x-toolbar :post=\"post\" />"),
            ("components.toolbar", "@can('update', post) edit @endcan"),
        ],
        Some(&gate()),
    )
    .unwrap();
    assert_eq!(html, " edit ");
}

#[test]
fn what_the_gate_was_not_told_is_an_error() {
    let error = render(
        &[("page", "@can('archive', post) x @endcan")],
        Some(&gate()),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("wasn't asked about `archive` with these arguments"),
        "{error}"
    );
    let error = render(&[("page", "@auth x @endauth")], None).unwrap_err();
    assert!(
        error.to_string().contains("needs the request's gate"),
        "{error}"
    );
    let error = render(&[("page", "@auth x @endauth")], Some(&Gate::new())).unwrap_err();
    assert!(
        error.to_string().contains("set `Gate::authenticated`"),
        "{error}"
    );
}

#[test]
fn arguments_are_wrapped_as_in_laravel() {
    // `@can('x', [a, b])` and `Gate::check("x", (a, b), …)` are the same arguments.
    let gate = Gate::new().allow("move", (1, "draft"));
    let mut loader = MemoryLoader::new();
    loader
        .insert("page", "@can('move', [1, 'draft']) yes @endcan")
        .unwrap();
    let html = RustBlade::builder()
        .loader(loader)
        .build()
        .render_with(RenderRequest::view("page").gate(&gate))
        .unwrap();
    assert_eq!(html, " yes ");
}
