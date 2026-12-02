//! `cargo run -p rustblade-example-laravel -- serve`

use std::process::ExitCode;

fn main() -> ExitCode {
    rustblade_example_laravel::configure().run()
}
