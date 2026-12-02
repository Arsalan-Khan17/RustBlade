//! Prints a page of the example site: `cargo run -p rustblade-example-basic -- users.index`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let pages = rustblade_example_basic::pages();
    let Some(view) = std::env::args().nth(1) else {
        eprintln!("usage: rustblade-example-basic <page>");
        for page in &pages {
            eprintln!("  {}", page.view);
        }
        return ExitCode::FAILURE;
    };
    let Some(page) = pages.iter().find(|page| page.view == view) else {
        eprintln!("no page named `{view}`");
        return ExitCode::FAILURE;
    };
    match rustblade_example_basic::engine().render(page.view, &page.context) {
        Ok(html) => {
            print!("{html}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
