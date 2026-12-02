//! Rendering through a real Axum router.

use axum::Router;
use axum::body::Body;
use axum::extract::{FromRef, State};
use axum::http::{Request, StatusCode};
use axum::response::Html;
use axum::routing::get;
use http_body_util::BodyExt;
use rustblade::{MemoryLoader, RustBlade, context};
use rustblade_axum::{ViewError, Views};
use tower::ServiceExt;

fn views() -> Views {
    Views::new(
        RustBlade::builder()
            .loader(
                MemoryLoader::new()
                    .with("layout", "<html>@yield('body')</html>")
                    .with(
                        "users.index",
                        "@extends('layout')@section('body')<ul>@fragment('rows')@foreach(users as u)<li>{{ u }}</li>@endforeach @endfragment</ul>@endsection",
                    )
                    .with("broken", "ok\n{{ nobody }}"),
            )
            .build(),
    )
}

async fn get_page(app: Router, uri: &str) -> (StatusCode, String, String) {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        content_type,
        String::from_utf8(body.to_vec()).unwrap(),
    )
}

async fn index(State(views): State<Views>) -> Result<Html<String>, ViewError> {
    views.render("users.index", &context! { users => vec!["Ada", "<Grace>"] })
}

async fn rows(State(views): State<Views>) -> Result<Html<String>, ViewError> {
    views.render_fragment("users.index", "rows", &context! { users => vec!["Ada"] })
}

async fn broken(State(views): State<Views>) -> Result<Html<String>, ViewError> {
    views.render("broken", &context! {})
}

fn app(views: Views) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/rows", get(rows))
        .route("/broken", get(broken))
        .with_state(views)
}

#[tokio::test]
async fn renders_html_responses() {
    let (status, content_type, body) = get_page(app(views()), "/").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type, "text/html; charset=utf-8");
    assert_eq!(
        body,
        "<html><ul><li>Ada</li><li>&lt;Grace&gt;</li> </ul></html>"
    );
}

#[tokio::test]
async fn renders_fragments() {
    let (status, _, body) = get_page(app(views()), "/rows").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "<li>Ada</li> ");
}

#[tokio::test]
async fn errors_are_500_pages_with_details_only_when_asked() {
    let (status, content_type, body) = get_page(app(views()), "/broken").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(content_type, "text/html; charset=utf-8");
    assert!(body.contains("<h1>Internal Server Error</h1>"), "{body}");
    assert!(!body.contains("nobody"), "no details by default: {body}");

    let (status, _, body) = get_page(app(views().show_error_details(true)), "/broken").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body.contains("undefined variable `nobody`"), "{body}");
    assert!(
        body.contains("{{ nobody }}"),
        "the excerpt is shown, escaped: {body}"
    );
}

#[derive(Clone, FromRef)]
struct AppState {
    views: Views,
    name: &'static str,
}

#[tokio::test]
async fn views_can_live_in_a_larger_state() {
    async fn hello(
        State(views): State<Views>,
        State(name): State<&'static str>,
    ) -> Result<Html<String>, ViewError> {
        views.render("users.index", &context! { users => vec![name] })
    }
    let app = Router::new().route("/", get(hello)).with_state(AppState {
        views: views(),
        name: "State",
    });
    let (status, _, body) = get_page(app, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("<li>State</li>"), "{body}");
}
