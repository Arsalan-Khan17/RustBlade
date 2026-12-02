//! Snapshot tests of representative pages. Whitespace in the snapshots is deliberate: it is
//! the D-8 rule (lines holding only structural directives disappear) applied to real markup.
//!
//! To review a change: `cargo insta review` (or rerun with `INSTA_UPDATE=always` and inspect
//! the diff before committing).

mod common;

use rustblade::{RustBlade, context};
use serde::Serialize;

#[derive(Serialize)]
struct Team {
    name: &'static str,
    archived: bool,
}

#[derive(Serialize)]
struct Manager {
    name: &'static str,
}

#[derive(Serialize)]
struct User {
    name: &'static str,
    email: Option<&'static str>,
    role: &'static str,
    active: bool,
    teams: Vec<Team>,
    #[serde(skip_serializing_if = "Option::is_none")]
    manager: Option<Manager>,
}

fn users() -> Vec<User> {
    vec![
        User {
            name: "Ada <Lovelace>",
            email: Some("ada@example.com"),
            role: "admin",
            active: true,
            teams: vec![
                Team {
                    name: "Core",
                    archived: false,
                },
                Team {
                    name: "Old project",
                    archived: true,
                },
                Team {
                    name: "Docs & Guides",
                    archived: false,
                },
            ],
            manager: None,
        },
        User {
            name: "Grace",
            email: None,
            role: "author",
            active: false,
            teams: Vec::new(),
            manager: Some(Manager { name: "Ada" }),
        },
        User {
            name: "Linus",
            email: Some("linus@example.com"),
            role: "guest",
            active: true,
            teams: vec![Team {
                name: "Kernel",
                archived: false,
            }],
            manager: None,
        },
    ]
}

fn engine() -> RustBlade {
    RustBlade::new(common::fixtures("listing"))
}

#[test]
fn user_listing() {
    let html = engine()
        .render(
            "users.index",
            &context! { title => "Team members", users => users(), can_edit => false },
        )
        .unwrap();
    insta::assert_snapshot!(html);
}

#[test]
fn empty_user_listing() {
    let html = engine()
        .render(
            "users.index",
            &context! { title => "Team members", users => Vec::<User>::new(), can_edit => true },
        )
        .unwrap();
    insta::assert_snapshot!(html);
}
