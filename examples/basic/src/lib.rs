//! A small multi-page site rendered with RustBlade: a site layout and an admin layout that
//! extends it, shared partials (navigation, flash messages, member cards and recursive reply
//! threads), and `@push`/`@pushOnce` stacks.
//!
//! Run it with `cargo run -p rustblade-example-basic -- users.index`.

use std::path::Path;

use rustblade::{Context, RustBlade, context};
use serde::Serialize;

/// The engine, reading `resources/views` next to this crate. Debug builds reload edited
/// templates; release builds parse each template once.
#[must_use]
pub fn engine() -> RustBlade {
    RustBlade::builder()
        .root(Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/views"))
        .reload(cfg!(debug_assertions))
        .build()
}

#[derive(Serialize)]
struct Link {
    url: &'static str,
    label: &'static str,
}

#[derive(Serialize)]
struct Site {
    name: &'static str,
    year: u16,
    links: Vec<Link>,
}

#[derive(Serialize)]
struct User {
    name: &'static str,
}

#[derive(Serialize)]
struct Flash {
    #[serde(rename = "type")]
    kind: &'static str,
    message: &'static str,
}

#[derive(Serialize)]
struct Reply {
    text: &'static str,
    replies: Vec<Reply>,
}

#[derive(Serialize)]
struct Member {
    name: &'static str,
    bio: Option<&'static str>,
    replies: Vec<Reply>,
}

fn site() -> Site {
    Site {
        name: "RustBlade Example",
        year: 2026,
        links: vec![
            Link {
                url: "/",
                label: "Home",
            },
            Link {
                url: "/members",
                label: "Members",
            },
            Link {
                url: "/admin",
                label: "Admin",
            },
        ],
    }
}

fn reply(text: &'static str, replies: Vec<Reply>) -> Reply {
    Reply { text, replies }
}

fn members() -> Vec<Member> {
    vec![
        Member {
            name: "Ada <Lovelace>",
            bio: Some("Wrote the first program."),
            replies: vec![reply(
                "Welcome!",
                vec![reply("Thanks!", vec![reply("You're welcome.", Vec::new())])],
            )],
        },
        Member {
            name: "Grace",
            bio: None,
            replies: Vec::new(),
        },
    ]
}

/// A page of the site: the view to render and its data.
pub struct Page {
    /// The view, such as `users.index`.
    pub view: &'static str,
    /// The data.
    pub context: Context,
}

/// Every page of the site, with sample data.
#[must_use]
pub fn pages() -> Vec<Page> {
    let user = User { name: "Grace" };
    let featured = members().into_iter().next();
    let mut stats = Context::new();
    stats.insert("members", &2);
    stats.insert("replies", &3);
    stats.insert("reports", &0);
    vec![
        Page {
            view: "home",
            context: context! {
                site => site(),
                current => "/",
                user => Option::<User>::None,
                featured,
            },
        },
        Page {
            view: "users.index",
            context: context! {
                site => site(),
                current => "/members",
                user,
                flash => Flash { kind: "success", message: "Profile saved." },
                members => members(),
            },
        },
        Page {
            view: "admin.dashboard",
            context: context! {
                site => site(),
                current => "/admin",
                user => User { name: "Ada" },
                stats,
                alerts => vec![Flash { kind: "warning", message: "2 reports are waiting." }],
            },
        },
    ]
}
