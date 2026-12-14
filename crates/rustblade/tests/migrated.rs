//! Decision R-9, end to end: Blade views written for PHP Laravel (`tests/migrated/views/**/*.blade.php`),
//! converted by `rustblade migrate --compiled` (the `.blade.rs` files beside them, kept current
//! by `rustblade-cli`'s tests), render through `view!` to the HTML that Laravel 13.45 renders
//! from the originals (`tests/migrated/laravel.html`, from `tests/migrated/run.sh`).
//!
//! The HTML is compared as `tests/laravel-conformance/compare.py` compares it: equal apart from
//! whitespace. Blade's PHP drops the line break after each directive, and RustBlade removes
//! lines holding only directives (D-8), so blank lines differ (`docs/COMPATIBILITY.md` §4).
//!
//! The Rust types mirror `tests/migrated/laravel.php`'s PHP classes: the same fields, and the
//! same methods in Rust's spelling (`fullName()` → `full_name()`).

struct User {
    first: &'static str,
    last: &'static str,
    role: String,
    posts_count: i64,
}

impl User {
    fn full_name(&self) -> String {
        format!("{} {}", self.first, self.last)
    }
}

struct Team {
    id: i64,
    name: String,
    // `@switch(team.plan)` with `@case("pro")` matches a `&str`; a `String` field would need
    // `@switch(team.plan.as_str())`.
    plan: &'static str,
    users: Vec<User>,
}

impl Team {
    fn label(&self) -> String {
        format!("{} & co", self.plan.to_ascii_uppercase())
    }

    fn posts_total(&self) -> i64 {
        self.users.iter().map(|user| user.posts_count).sum()
    }

    fn is_locked(&self) -> bool {
        self.plan != "pro"
    }
}

#[test]
fn migrated_views_render_as_laravel_does() {
    let team = Team {
        id: 7,
        name: "Analytical \"Engines\"".to_owned(),
        plan: "pro",
        users: vec![
            User {
                first: "Ada",
                last: "Lovelace",
                role: "admin".to_owned(),
                posts_count: 3,
            },
            User {
                first: "Grace",
                last: "Hopper <GH>",
                role: "editor".to_owned(),
                posts_count: 1,
            },
        ],
    };
    let html = rustblade::view!(
        "users.index",
        root = "tests/migrated/views",
        team = &team,
        users = &team.users,
        names = ["Ada", "Grace <b>"],
        notice = Some("Read-only until Friday"),
        csrf_token = "test-token",
    );
    assert_eq!(
        normalize(&html),
        normalize(include_str!("migrated/laravel.html")),
        "\n{html}"
    );
}

/// `compare.py`'s `norm`: whitespace collapsed, and removed between tags and before `>`.
/// RustBlade escapes `'` as `&#039;`, as Laravel does (since 0.7), so entities aren't touched.
fn normalize(html: &str) -> String {
    html.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("> <", "><")
        .replace(" >", ">")
}
