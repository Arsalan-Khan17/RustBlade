//! Summarises a `cargo bench` run and optionally checks it against a baseline.
//!
//! ```text
//! bench-report <criterion-dir> [--json <out>] [--check <baseline.json> --tolerance <x> [--min-time <ns>]]
//! bench-report --merge <summary.json>... [--json <out>]
//! ```
//!
//! Prints a Markdown table. `--min-time` leaves benchmarks whose baseline median is shorter
//! out of the check (they are still in the table). `--merge` combines summaries written by `--json` (each value is
//! the median across them), which is how `benchmarks/baseline.json` is made. With `--check`, exits with status 1 if any engine's ratio to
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

const USAGE: &str =
    "usage: bench-report <criterion-dir> [--json <out>] [--check <baseline.json> --tolerance <x> [--min-time <ns>]]
       bench-report --merge <summary.json>... [--json <out>]";

fn read_summary(path: &std::path::Path) -> Result<Summary, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn run() -> Result<ExitCode, String> {
    let mut args = std::env::args().skip(1);
    let mut inputs = Vec::new();
    let mut merge = false;
    let mut json = None;
    let mut check = None;
    let mut tolerance = None;
    let mut min_time = 0.0;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--merge" => merge = true,
            "--min-time" => {
                let text = value()?;
                min_time = text
                    .parse::<f64>()
                    .ok()
                    .filter(|x| *x >= 0.0)
                    .ok_or_else(|| format!("--min-time must be nanoseconds, not {text}"))?;
            }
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
            _ if !arg.starts_with("--") => inputs.push(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument `{arg}`")),
        }
    }
    let summary = match (merge, inputs.as_slice()) {
        (false, [criterion]) => Summary::read(criterion)?,
        (true, files) if !files.is_empty() => {
            let runs = files
                .iter()
                .map(|path| read_summary(path))
                .collect::<Result<Vec<_>, _>>()?;
            Summary::merge(&runs)
        }
        _ => return Err(USAGE.to_owned()),
    };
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
    let baseline = read_summary(&path)?;
    print!("{}", summary.table(Some(&baseline)));

    let unchecked: Vec<&String> = summary
        .ratios
        .keys()
        .filter(|id| {
            baseline
                .medians
                .get(*id)
                .is_some_and(|&median| median < min_time)
        })
        .collect();
    if !unchecked.is_empty() {
        let names: Vec<String> = unchecked.iter().map(|id| format!("`{id}`")).collect();
        println!(
            "\nNot checked, shorter than {min_time} ns in the baseline: {}.",
            names.join(", ")
        );
    }
    let regressions = summary.regressions(&baseline, tolerance, min_time);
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
