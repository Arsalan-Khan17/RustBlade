//! Summarises a `cargo bench` run and optionally checks it against a baseline.
//!
//! ```text
//! bench-report <criterion-dir> [--json <out>] [--check <baseline.json> --tolerance <x>]
//! ```
//!
//! Prints a Markdown table. With `--check`, exits with status 1 if any engine's ratio to
//! MiniJinja is more than `tolerance` times the baseline's. See `benchmarks/README.md`.

use std::path::PathBuf;
use std::process::ExitCode;

use rustblade_benchmarks::report::Summary;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("bench-report: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut args = std::env::args().skip(1);
    let mut criterion = None;
    let mut json = None;
    let mut check = None;
    let mut tolerance = None;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--json" => json = Some(PathBuf::from(value()?)),
            "--check" => check = Some(PathBuf::from(value()?)),
            "--tolerance" => {
                let text = value()?;
                tolerance = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|x| *x >= 1.0)
                        .ok_or_else(|| format!("--tolerance must be a number ≥ 1, not {text}"))?,
                );
            }
            _ if criterion.is_none() && !arg.starts_with("--") => {
                criterion = Some(PathBuf::from(arg))
            }
            _ => return Err(format!("unexpected argument `{arg}`")),
        }
    }
    let criterion = criterion.ok_or("usage: bench-report <criterion-dir> [--json <out>] [--check <baseline.json> --tolerance <x>]")?;

    let summary = Summary::read(&criterion)?;
    if let Some(path) = json {
        let text = serde_json::to_string_pretty(&summary).map_err(|error| error.to_string())?;
        std::fs::write(&path, text + "\n")
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }

    let Some(path) = check else {
        print!("{}", summary.table(None));
        return Ok(ExitCode::SUCCESS);
    };
    let tolerance = tolerance.ok_or("--check needs --tolerance")?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let baseline: Summary =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    print!("{}", summary.table(Some(&baseline)));

    let regressions = summary.regressions(&baseline, tolerance);
    if regressions.is_empty() {
        println!("\nNo ratio is more than {tolerance}× its baseline.");
        return Ok(ExitCode::SUCCESS);
    }
    println!("\n**Regressions** (ratio to MiniJinja more than {tolerance}× the baseline):\n");
    for regression in &regressions {
        println!(
            "- `{}`: {:.2}× → {:.2}× ({:.2}× the baseline)",
            regression.id,
            regression.baseline,
            regression.current,
            regression.factor()
        );
    }
    Ok(ExitCode::FAILURE)
}
