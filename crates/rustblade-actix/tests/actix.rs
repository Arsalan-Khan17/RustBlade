//! Rendering through a real Actix Web service.

use actix_web::http::StatusCode;
use actix_web::{App, HttpResponse, test, web};
use rustblade::{MemoryLoader, RustBlade, context};
use rustblade_actix::{ViewError, Views};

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

async fn index(views: web::Data<Views>) -> Result<HttpResponse, ViewError> {
    views.render("users.index", &context! { users => vec!["Ada", "<Grace>"] })
}

async fn rows(views: web::Data<Views>) -> Result<HttpResponse, ViewError> {
    views.render_fragment("users.index", "rows", &context! { users => vec!["Ada"] })
}

async fn broken(views: web::Data<Views>) -> Result<HttpResponse, ViewError> {
    views.render("broken", &context! {})
}

async fn get_page(views: Views, uri: &str) -> (StatusCode, String, String) {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(views))
            .route("/", web::get().to(index))
            .route("/rows", web::get().to(rows))
            .route("/broken", web::get().to(broken)),
    )
    .await;
    let response = test::call_service(&app, test::TestRequest::get().uri(uri).to_request()).await;
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let body = test::read_body(response).await;
    (
        status,
        content_type,
        String::from_utf8(body.to_vec()).unwrap(),
    )
}

#[actix_web::test]
async fn renders_html_responses() {
    let (status, content_type, body) = get_page(views(), "/").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type, "text/html; charset=utf-8");
    assert_eq!(
        body,
        "<html><ul><li>Ada</li><li>&lt;Grace&gt;</li> </ul></html>"
    );
}

#[actix_web::test]
async fn renders_fragments() {
    let (status, _, body) = get_page(views(), "/rows").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "<li>Ada</li> ");
}

#[actix_web::test]
async fn errors_are_500_pages_with_details_only_when_asked() {
    let (status, content_type, body) = get_page(views(), "/broken").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(content_type, "text/html; charset=utf-8");
    assert!(body.contains("<h1>Internal Server Error</h1>"), "{body}");
    assert!(!body.contains("nobody"), "{body}");

    let (_, _, body) = get_page(views().show_error_details(true), "/broken").await;
    assert!(body.contains("undefined variable `nobody`"), "{body}");
}
