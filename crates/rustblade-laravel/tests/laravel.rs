//! Milestone 5: `.blade.rs` views rendered through a real Laravel Rust application.
//!
//! Every test builds an `Application` with `RustBladeServiceProvider` and renders through
//! Laravel Rust's normal view workflow: `view(..)` → `Views::find` → `ViewFinder` → this
//! crate's `Engine`. Nothing is mocked.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::config::Env;
use laravel::container::Registrar;
use laravel::crypt::{Cipher, Encrypter};
use laravel::foundation::{ApplicationBuilder, ServiceProvider};
use laravel::http::{Middleware, Next, Request, Response};
use laravel::mail::{self, Message};
use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use laravel::view::{Html, TemplateError, data, view};
use rustblade_laravel::{BladeEngine, RustBladeServiceProvider};
use serde::Serialize;

/// A temporary application root, removed on drop.
struct Root(PathBuf);

impl Root {
    fn new(label: &str, files: &[(&str, &str)]) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rustblade-laravel-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        let root = Self(path);
        for (name, contents) in files {
            root.write(name, contents);
        }
        root
    }

    fn write(&self, name: &str, contents: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn configure(root: &Root, debug: bool) -> ApplicationBuilder {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_BASE_PATH", root.path().to_str().unwrap()),
            ("APP_DEBUG", if debug { "true" } else { "false" }),
            ("APP_NAME", "Acme"),
            ("APP_URL", "https://acme.test"),
            ("MAIL_FROM_ADDRESS", "orders@acme.test"),
        ]))
        .with_config(|config, _| {
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
        })
        .with_providers(|providers| {
            providers.add(RustBladeServiceProvider);
        })
}

async fn render(app: &Application, view: laravel::view::View) -> laravel::Result<String> {
    app.scope(async move || view.render().map(Html::into_string))
        .await
}

#[derive(Serialize)]
struct User {
    name: &'static str,
}

// --- The first integration test (spec §10) --------------------------------------------------

#[tokio::test]
async fn welcome_renders_through_laravel_rusts_normal_view_workflow() {
    let root = Root::new(
        "welcome",
        &[(
            "resources/views/welcome.blade.rs",
            "<h1>Hello, {{ user.name }}</h1>",
        )],
    );
    let app = configure(&root, false)
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/", || async {
                    view("welcome", data! { user => User { name: "Taylor" } })
                });
            });
        })
        .create();

    app.get("/")
        .await
        .assert_ok()
        .assert_see_html("<h1>Hello, Taylor</h1>");
}

// --- MiniJinja keeps working ----------------------------------------------------------------

#[tokio::test]
async fn minijinja_html_views_keep_working_beside_blade_rs() {
    let root = Root::new(
        "coexist",
        &[
            (
                "resources/views/legacy.html",
                "<p>{{ name }} from MiniJinja</p>",
            ),
            ("resources/views/page.blade.rs", "blade {{ name }}"),
            ("resources/views/page.html", "jinja {{ name }}"),
        ],
    );
    let app = configure(&root, false).create();
    let name = "Ada";
    assert_eq!(
        render(&app, view("legacy", data! { name })).await.unwrap(),
        "<p>Ada from MiniJinja</p>"
    );
    // Both extensions exist: the engine registered last (RustBlade's provider) is tried first.
    assert_eq!(
        render(&app, view("page", data! { name })).await.unwrap(),
        "blade Ada"
    );
    // An explicit extension picks the engine.
    assert_eq!(
        render(&app, view("page.html", data! { name }))
            .await
            .unwrap(),
        "jinja Ada"
    );
}

// --- Data ------------------------------------------------------------------------------------

struct ShareUser;

impl Middleware for ShareUser {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        laravel::view::share("user", "request user");
        Ok(next.run(request).await)
    }
}

#[tokio::test]
async fn shared_request_and_view_data_take_precedence_in_laravels_order() {
    let root = Root::new(
        "data",
        &[
            (
                "resources/views/greeting.blade.rs",
                "{{ app }}: {{ user }} <x-who />",
            ),
            ("resources/views/components/who.blade.rs", "[{{ user }}]"),
        ],
    );
    let app = configure(&root, false)
        .with_views(|views, _| {
            views.share("app", "Acme").share("user", "shared user");
        })
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/shared", || async { view("greeting", ()) });
                route
                    .get("/request", || async { view("greeting", ()) })
                    .middleware(ShareUser);
                route
                    .get("/view", || async {
                        view("greeting", data! { user => "view user" })
                    })
                    .middleware(ShareUser);
            });
        })
        .create();

    app.get("/shared")
        .await
        .assert_ok()
        .assert_see_html("Acme: shared user [shared user]");
    app.get("/request")
        .await
        .assert_ok()
        .assert_see_html("Acme: request user [request user]");
    // The view's own data wins in the view; components see shared and request data only.
    app.get("/view")
        .await
        .assert_ok()
        .assert_see_html("Acme: view user [request user]");
}

#[tokio::test]
async fn with_html_markup_is_trusted_and_ordinary_data_is_not() {
    let root = Root::new(
        "markup",
        &[("resources/views/post.blade.rs", "{{ title }}|{!! body !!}")],
    );
    let app = configure(&root, false).create();
    let html = render(
        &app,
        view("post", data! { title => "<b>title</b>" })
            .with_html("body", Html::raw("<em>body</em>")),
    )
    .await
    .unwrap();
    assert_eq!(html, "&lt;b&gt;title&lt;/b&gt;|<em>body</em>");

    // Laravel Rust's `Html` in ordinary data serializes as a plain string: never trusted.
    let error = render(
        &app,
        view(
            "post",
            data! { title => "t", body => Html::raw("<em>x</em>") },
        ),
    )
    .await
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("would print an untrusted string"),
        "{error}"
    );
}

// --- Embedded package views ----------------------------------------------------------------

struct BillingServiceProvider;

impl ServiceProvider for BillingServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.views()
            .namespace("billing", laravel::embed!("tests/fixtures/billing/views"));
    }
}

#[tokio::test]
async fn embedded_package_views_includes_components_and_vendor_overrides() {
    let root = Root::new("package", &[]);
    let app = configure(&root, false)
        .with_providers(|providers| {
            providers.add(BillingServiceProvider);
        })
        .create();
    let html = render(
        &app,
        view("billing::invoice", data! { number => 7, paid => true }),
    )
    .await
    .unwrap();
    assert_eq!(
        html,
        // The included partial and the component keep their final line breaks.
        "<h1>Invoice 7</h1>\n<p>package line: Hosting</p>\n<span class=\"badge\">Paid </span>\n"
    );

    // An application overrides a package view in resources/views/vendor/<namespace>.
    root.write(
        "resources/views/vendor/billing/partials/line.blade.rs",
        "<p>overridden: {{ item }}</p>\n",
    );
    let app = configure(&root, false)
        .with_providers(|providers| {
            providers.add(BillingServiceProvider);
        })
        .create();
    let html = render(
        &app,
        view("billing::invoice", data! { number => 7, paid => false }),
    )
    .await
    .unwrap();
    assert!(html.contains("<p>overridden: Hosting</p>"), "{html}");
}

// --- Sessions, CSRF, old input, errors ------------------------------------------------------

#[tokio::test]
async fn session_csrf_old_input_and_error_helpers() {
    let root = Root::new(
        "session",
        &[(
            "resources/views/form.blade.rs",
            "<form>@csrf</form>|@session('status'){{ value }}@endsession|@error('email'){{ message }}@enderror|@error('password', 'login'){{ message }}@enderror|@error('name') x @else no name error @enderror|{{ old('email', 'none') }}|{{ old('missing', 'default') }}",
        )],
    );
    let app = configure(&root, false)
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/form", |request: Request| async move {
                    let session = request.session()?;
                    session.flash("status", "Saved");
                    session.flash(
                        "errors",
                        serde_json::json!({
                            "default": { "email": ["The email is invalid."] },
                            "login": { "password": ["The password is required."] },
                        }),
                    );
                    session.flash(
                        "_old_input",
                        serde_json::json!({ "email": "ada@example.com" }),
                    );
                    Ok::<_, laravel::Error>(view("form", ()))
                });
            });
        })
        .create();

    let response = app.get("/form").await;
    response
        .assert_ok()
        .assert_see_html(r#"<form><input type="hidden" name="_token" value=""#)
        .assert_see_html(
            "|Saved|The email is invalid.|The password is required.| no name error |ada@example.com|default",
        );
}

#[tokio::test]
async fn session_helpers_need_a_session() {
    let root = Root::new("no-session", &[("resources/views/form.blade.rs", "@csrf")]);
    let app = configure(&root, false)
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/form", || async { view("form", ()) });
            });
        })
        .create();
    let error = app
        .scope(async || view("form", ()).render().unwrap_err())
        .await;
    assert!(
        error.to_string().contains("`csrf_field()` needs a session"),
        "{error}"
    );
    app.get("/form").await.assert_internal_server_error();
}

// --- Fragments, plain text, Vite, helpers ---------------------------------------------------

#[tokio::test]
async fn fragments_render_only_their_block() {
    let root = Root::new(
        "fragment",
        &[
            (
                "resources/views/layouts/app.blade.rs",
                "<html>@yield('content')</html>",
            ),
            (
                "resources/views/users/index.blade.rs",
                "@extends('layouts.app')@section('content')<input><ul>@fragment('results')@foreach(users as user)<li>{{ user }}</li>@endforeach @endfragment</ul>@endsection",
            ),
        ],
    );
    let app = configure(&root, false).create();
    let users = vec!["Ada", "Grace"];
    assert_eq!(
        render(
            &app,
            view("users.index", data! { users }).fragment("results")
        )
        .await
        .unwrap(),
        "<li>Ada</li><li>Grace</li> "
    );
    let users = vec!["Ada"];
    assert_eq!(
        render(
            &app,
            view("users.index", data! { users }).fragment_if(false, "results")
        )
        .await
        .unwrap(),
        "<html><input><ul><li>Ada</li> </ul></html>"
    );
    let users = vec!["Ada"];
    let error = render(&app, view("users.index", data! { users }).fragment("nope"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no fragment `nope`"), "{error}");
}

#[tokio::test]
async fn plain_text_email_bodies_are_not_escaped() {
    let root = Root::new(
        "mail",
        &[
            ("resources/views/mail/topic.blade.rs", "<p>{{ topic }}</p>"),
            (
                "resources/views/mail/topic-text.blade.rs",
                "{{ app_name() }}: {{ topic }}",
            ),
        ],
    );
    let app = configure(&root, false).create();
    app.scope(async || {
        let topic = "Q&A: <script> isn't \"code\"";
        let email = mail::render(
            Message::new()
                .html(view("mail.topic", data! { topic }))
                .text(view("mail.topic-text", data! { topic })),
        )
        .unwrap();
        assert_eq!(email.text(), Some("Acme: Q&A: <script> isn't \"code\""));
        assert_eq!(
            email.html(),
            Some("<p>Q&amp;A: &lt;script&gt; isn&#039;t &quot;code&quot;</p>")
        );
    })
    .await;
}

#[tokio::test]
async fn vite_and_url_helpers() {
    let root = Root::new(
        "vite",
        &[
            (
                "public/build/.vite/manifest.json",
                r#"{"resources/js/app.ts": {"file": "assets/app-1a2b.js", "css": ["assets/app-3c4d.css"]}}"#,
            ),
            (
                "resources/views/head.blade.rs",
                "@vite(['resources/js/app.ts'])|{{ url('/docs') }}|{{ app_name() }}|{{ csp_nonce() }}",
            ),
        ],
    );
    let app = configure(&root, false).create();
    let html = render(&app, view("head", ())).await.unwrap();
    assert!(
        html.contains(r#"<script type="module" src="/build/assets/app-1a2b.js"></script>"#),
        "{html}"
    );
    assert!(
        html.contains(r#"<link rel="stylesheet" href="/build/assets/app-3c4d.css">"#),
        "{html}"
    );
    assert!(html.ends_with("|https://acme.test/docs|Acme|"), "{html}");
}

#[tokio::test]
async fn asset_config_and_format_helpers() {
    let root = Root::new(
        "asset-config",
        &[(
            "resources/views/footer.blade.rs",
            "{{ asset('images/logo.svg') }}|{{ asset('/css/app.css') }}|{{ asset('https://cdn.test/x.js') }}|{{ config('app.name') }}|{{ config('app.url') }}|{{ config('app.env') }}|{{ config('app.debug') }}|{{ config('lio.ads', 'none') }}|{{ format('{:.2}', total) }}",
        )],
    );
    let app = configure(&root, false).create();
    let html = render(&app, view("footer", data! { total => 1234.5 }))
        .await
        .unwrap();
    assert_eq!(
        html,
        "https://acme.test/images/logo.svg|https://acme.test/css/app.css|https://cdn.test/x.js|Acme|https://acme.test|production||none|1234.50"
    );

    // Anything else, and secrets in particular, isn't readable.
    root.write("resources/views/secret.blade.rs", "{{ config('app.key') }}");
    let error = render(&app, view("secret", ())).await.unwrap_err();
    assert!(
        error.to_string().contains("isn't available to templates"),
        "{error}"
    );
}

// --- Debug reload, caching and isolation ----------------------------------------------------

#[tokio::test]
async fn debug_mode_reloads_and_production_caches() {
    let root = Root::new("reload", &[("resources/views/page.blade.rs", "one")]);
    let debug = configure(&root, true).create();
    assert_eq!(render(&debug, view("page", ())).await.unwrap(), "one");
    root.write("resources/views/page.blade.rs", "two");
    assert_eq!(
        render(&debug, view("page", ())).await.unwrap(),
        "two",
        "debug reloads"
    );

    let production = configure(&root, false).create();
    assert_eq!(render(&production, view("page", ())).await.unwrap(), "two");
    root.write("resources/views/page.blade.rs", "three");
    assert_eq!(
        render(&production, view("page", ())).await.unwrap(),
        "two",
        "production caches"
    );
}

#[tokio::test]
async fn one_engine_serving_two_applications_keeps_them_apart() {
    let engine = Arc::new(BladeEngine::new());
    let first = Root::new("app-one", &[("resources/views/page.blade.rs", "first")]);
    let second = Root::new("app-two", &[("resources/views/page.blade.rs", "second")]);
    let app = |root: &Root| {
        let engine = Arc::clone(&engine);
        Application::configure()
            .replace_env(Env::from_iter([(
                "APP_BASE_PATH",
                root.path().to_str().unwrap(),
            )]))
            .with_views(move |views, _| {
                views.engine("blade.rs", Arc::clone(&engine));
            })
            .create()
    };
    let (one, two) = (app(&first), app(&second));
    for _ in 0..2 {
        assert_eq!(render(&one, view("page", ())).await.unwrap(), "first");
        assert_eq!(render(&two, view("page", ())).await.unwrap(), "second");
    }
}

// --- Errors ----------------------------------------------------------------------------------

#[tokio::test]
async fn errors_point_at_the_failing_template_file_and_line() {
    let root = Root::new(
        "errors",
        &[
            (
                "resources/views/page.blade.rs",
                "<main>\n@include('partials.broken')\n</main>",
            ),
            (
                "resources/views/partials/broken.blade.rs",
                "ok\n{{ nmae }}\n",
            ),
        ],
    );
    let app = configure(&root, false).create();
    let error = render(&app, view("page", ())).await.unwrap_err();
    let located = error
        .downcast_ref::<TemplateError>()
        .expect("RustBlade errors are TemplateErrors");
    assert!(
        located.path().ends_with("partials/broken.blade.rs"),
        "{located}"
    );
    assert_eq!(located.line_number(), Some(2));
    assert!(
        error.to_string().contains("undefined variable `nmae`"),
        "{error}"
    );
    assert!(
        error.to_string().contains("included from page:2"),
        "{error}"
    );

    // The debug page shows the template's source around the line.
    let debug = configure(&root, true)
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/", || async { view("page", ()) });
            });
        })
        .create();
    debug
        .get("/")
        .await
        .assert_internal_server_error()
        .assert_see("broken.blade.rs:2")
        .assert_see("{{ nmae }}");
}

// --- route() (decision R-7) -----------------------------------------------------------------

struct RoutesProvider;

impl ServiceProvider for RoutesProvider {
    fn register(&self, app: &mut Registrar) {
        app.views().engine(
            "blade.rs",
            BladeEngine::new().routes(
                rustblade::Routes::new()
                    .add("articles", "/articles")
                    .add("articles.show", "/articles/{article:slug}"),
            ),
        );
    }
}

#[tokio::test]
async fn route_builds_laravels_urls_on_the_request_origin() {
    let root = Root::new(
        "routes",
        &[(
            "resources/views/links.blade.rs",
            "{{ route('articles', { 'tag': 'rust' }) }} {{ route('articles.show', [article], false) }}",
        )],
    );
    let app = configure(&root, false)
        .with_providers(|providers| {
            providers.add(RoutesProvider);
        })
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/links", || async {
                    #[derive(Serialize)]
                    struct Article {
                        id: u32,
                        slug: &'static str,
                    }
                    view(
                        "links",
                        data! { article => Article { id: 1, slug: "hello" } },
                    )
                });
            });
        })
        .create();

    // Outside a request the root is `APP_URL`, as in Laravel's console.
    let html = render(
        &app,
        view(
            "links",
            data! { article => serde_json::json!({ "id": 1, "slug": "hello" }) },
        ),
    )
    .await
    .unwrap();
    assert_eq!(html, "https://acme.test/articles?tag=rust /articles/hello");

    // In a request it's the request's scheme and host, from `laravel::url::to`; the test client
    // sends its requests to `APP_URL`.
    app.get("/links")
        .await
        .assert_ok()
        .assert_see_html("https://acme.test/articles?tag=rust /articles/hello");
}

// --- route() from Laravel Rust's handlers (decision R-7) -------------------------------------

mod handlers {
    pub mod articles {
        pub async fn index() -> &'static str {
            "index"
        }
        pub async fn show() -> &'static str {
            "show"
        }
    }
    pub mod archive {
        pub async fn month() -> &'static str {
            "month"
        }
    }
}

struct HandlerRoutesProvider;

impl ServiceProvider for HandlerRoutesProvider {
    fn register(&self, app: &mut Registrar) {
        app.views().engine(
            "blade.rs",
            BladeEngine::new().route_handlers(
                rustblade_laravel::RouteHandlers::new()
                    .add("articles", handlers::articles::index)
                    .add("articles.show", handlers::articles::show)
                    .add("archive", handlers::archive::month),
            ),
        );
    }
}

/// Blade names map to Laravel Rust handlers, so the URI comes from Laravel Rust's route table:
/// the template doesn't repeat it.
#[tokio::test]
async fn route_uses_laravel_rusts_handlers() {
    let root = Root::new(
        "handler-routes",
        &[(
            "resources/views/links.blade.rs",
            "{{ route('articles') }}|{{ route('articles', { 'tag': 'rust lang' }) }}|{{ route('articles.show', [article]) }}|{{ route('articles.show', [article], false) }}|{{ route('archive', [2024, 5]) }}|{{ route('archive', { 'year': 2024, 'month': 5, 'page': 2 }) }}",
        )],
    );
    let app = configure(&root, false)
        .with_providers(|providers| {
            providers.add(HandlerRoutesProvider);
        })
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/articles", handlers::articles::index);
                route.get("/articles/{article:slug}", handlers::articles::show);
                route.get("/archive/{year}/{month}", handlers::archive::month);
            });
        })
        .create();
    let html = render(
        &app,
        view(
            "links",
            data! { article => serde_json::json!({ "id": 1, "slug": "hello-world" }) },
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        html,
        // Laravel Rust's own encoding: a space in the query string is `+` (Laravel: `%20`).
        "https://acme.test/articles|https://acme.test/articles?tag=rust+lang|https://acme.test/articles/hello-world|/articles/hello-world|https://acme.test/archive/2024/5|https://acme.test/archive/2024/5?page=2"
    );

    // A name that isn't registered: Laravel's message.
    let root = Root::new(
        "handler-routes-missing",
        &[("resources/views/missing.blade.rs", "{{ route('nope') }}")],
    );
    let app = configure(&root, false)
        .with_providers(|providers| {
            providers.add(HandlerRoutesProvider);
        })
        .create();
    let error = render(&app, view("missing", data! {})).await.unwrap_err();
    assert!(
        format!("{error:?}").contains("Route [nope] not defined."),
        "{error:?}"
    );
}

/// A handler (or middleware) shares the request's gate, and `@can`/`@auth` read it.
#[tokio::test]
async fn shared_gate_answers_can_and_auth() {
    let root = Root::new(
        "gate",
        &[(
            "resources/views/post.blade.rs",
            "@auth in @endauth|@can('update', post) edit @else read-only @endcan",
        )],
    );
    let app = configure(&root, false)
        .with_routing(|routing, _| {
            routing.routes(|route: &mut Router| {
                route.get("/post", || async {
                    let post = serde_json::json!({ "id": 1 });
                    // In an application: `request.authenticated().await?` and
                    // `request.can(PostPolicy::update, &post).await?`.
                    let gate = rustblade::Gate::new()
                        .authenticated(true)
                        .check("update", &post, false);
                    rustblade_laravel::share_gate(&gate);
                    view("post", data! { post })
                });
            });
        })
        .create();
    app.get("/post")
        .await
        .assert_ok()
        // A view's output starts without white space, as Laravel trims it.
        .assert_see_html("in | read-only ");
}
