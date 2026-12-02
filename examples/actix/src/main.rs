//! `cargo run -p rustblade-example-actix`, then open <http://127.0.0.1:3001>.

use actix_web::{App, HttpServer};

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let views = rustblade_example_actix::views();
    println!("Listening on http://127.0.0.1:3001");
    HttpServer::new(move || {
        App::new()
            .app_data(views.clone())
            .configure(rustblade_example_actix::configure)
    })
    .bind(("127.0.0.1", 3001))?
    .run()
    .await
}
