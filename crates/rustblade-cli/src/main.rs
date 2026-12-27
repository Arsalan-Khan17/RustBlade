//! `rustblade`: check RustBlade templates, and report on or migrate Laravel Blade templates.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rustblade_cli::{
    Options, Outcome, Severity, Target, check_dir_with, migrate_dir_with, report_dir_with,
};
use rustblade_core::directives::{CustomDirectives, CustomKind};

#[derive(Parser)]
#[command(name = "rustblade", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse every `.blade.rs` file in a directory and report errors and warnings.
    Check {
        /// The view directory.
        path: PathBuf,
        /// A custom directive your application registers with RustBlade
        /// (`Builder::directive` or `assign_directive`): `@NAME` is a directive, not text.
        /// Repeatable.
        #[arg(long = "directive", value_name = "NAME")]
        directives: Vec<String>,
        /// A custom condition your application registers with RustBlade
        /// (`Builder::if_directive`): `@NAME`, `@unlessNAME`, `@elseNAME` and `@endNAME` are
        /// directives. Repeatable.
        #[arg(long = "if-directive", value_name = "NAME")]
        if_directives: Vec<String>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Report what in a directory of `.blade.php` files converts automatically, and what needs
    /// manual work. Writes nothing.
    Report {
        /// The view directory, such as `resources/views`.
        path: PathBuf,
        /// Report on migrating to compiled templates (`view!`), whose expressions are Rust.
        #[arg(long)]
        compiled: bool,
        /// A custom directive your application registers with RustBlade (`Blade::directive`
        /// in Laravel): `@NAME(args)` is kept and its arguments translated. Repeatable.
        #[arg(long = "directive", value_name = "NAME")]
        directives: Vec<String>,
        /// A custom condition your application registers with RustBlade (`Blade::if` in
        /// Laravel): `@NAME(args)`, `@unlessNAME`, `@elseNAME` and `@endNAME` are kept and
        /// their arguments translated. Repeatable.
        #[arg(long = "if-directive", value_name = "NAME")]
        if_directives: Vec<String>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Write a `.blade.rs` file beside every `.blade.php` file. Originals are never changed.
    Migrate {
        /// The view directory, such as `resources/views`.
        path: PathBuf,
        /// Show what would be written without writing it.
        #[arg(long)]
        dry_run: bool,
        /// Overwrite existing `.blade.rs` files.
        #[arg(long)]
        force: bool,
        /// Write compiled templates (`view!`, `#[derive(Template)]`), whose expressions are
        /// Rust: method calls on your data convert, and `cargo build` checks them.
        #[arg(long)]
        compiled: bool,
        /// A custom directive your application registers with RustBlade (`Blade::directive`
        /// in Laravel): `@NAME(args)` is kept and its arguments translated. Repeatable.
        #[arg(long = "directive", value_name = "NAME")]
        directives: Vec<String>,
        /// A custom condition your application registers with RustBlade (`Blade::if` in
        /// Laravel): `@NAME(args)`, `@unlessNAME`, `@elseNAME` and `@endNAME` are kept and
        /// their arguments translated. Repeatable.
        #[arg(long = "if-directive", value_name = "NAME")]
        if_directives: Vec<String>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
}

fn options(compiled: bool, mut directives: Vec<String>, conditions: Vec<String>) -> Options {
    // A condition is four directives, as `Blade::if` registers them.
    for name in conditions {
        for prefix in ["", "unless", "else", "end"] {
            directives.push(format!("{prefix}{name}"));
        }
    }
    Options {
        target: if compiled {
            Target::Compiled
        } else {
            Target::Runtime
        },
        directives,
    }
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).expect("reports serialize")
}

fn run(cli: Cli) -> std::io::Result<ExitCode> {
    let (Command::Check { path, .. }
    | Command::Report { path, .. }
    | Command::Migrate { path, .. }) = &cli.command;
    if !path.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("`{}` isn't a directory", path.display()),
        ));
    }
    match cli.command {
        Command::Check {
            path,
            directives,
            if_directives,
            json: as_json,
        } => {
            let mut custom = CustomDirectives::new();
            let kinds = directives
                .iter()
                .map(|name| (name, CustomKind::Output))
                .chain(
                    if_directives
                        .iter()
                        .map(|name| (name, CustomKind::Condition)),
                );
            for (name, kind) in kinds {
                custom.insert(name, kind).map_err(|message| {
                    std::io::Error::new(std::io::ErrorKind::InvalidInput, message)
                })?;
            }
            let (files, findings) = check_dir_with(&path, &custom)?;
            let errors = findings.iter().filter(|f| f.severity == "error").count();
            if as_json {
                println!(
                    "{}",
                    json(
                        &serde_json::json!({ "files": files, "errors": errors, "findings": findings })
                    )
                );
            } else {
                for f in &findings {
                    println!(
                        "{}:{}:{}: {}: {}",
                        f.file, f.line, f.column, f.severity, f.message
                    );
                    if let Some(help) = &f.help {
                        println!("    help: {help}");
                    }
                }
                println!(
                    "{files} file(s) checked: {errors} error(s), {} warning(s)",
                    findings.len() - errors
                );
            }
            Ok(if errors == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Command::Report {
            path,
            compiled,
            directives,
            if_directives,
            json: as_json,
        } => {
            let report = report_dir_with(&path, &options(compiled, directives, if_directives))?;
            if as_json {
                println!("{}", json(&report));
            } else {
                for file in &report.files {
                    let manual = file
                        .issues
                        .iter()
                        .filter(|i| i.severity == Severity::Manual)
                        .count();
                    println!(
                        "{}: {} converted, {manual} manual, {} warning(s)",
                        file.file,
                        file.converted,
                        file.issues.len() - manual
                    );
                    for issue in &file.issues {
                        let severity = match issue.severity {
                            Severity::Manual => "manual",
                            Severity::Warning => "warning",
                        };
                        println!(
                            "  {}:{} {severity}: {}",
                            issue.line, issue.column, issue.construct
                        );
                        println!("      {}", issue.message);
                    }
                }
                let convertible = report.converted + report.manual;
                // Rounded to the nearest percent; `checked_div` yields `None` (so no
                // rate is shown) when there is nothing to convert.
                let rate = (report.converted * 100 + convertible / 2)
                    .checked_div(convertible)
                    .map(|percent| format!(" ({percent}%)"))
                    .unwrap_or_default();
                println!(
                    "{} file(s): {} construct(s) convert automatically{rate}, {} need manual work, {} warning(s)",
                    report.files.len(),
                    report.converted,
                    report.manual,
                    report.warnings
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Migrate {
            path,
            dry_run,
            force,
            compiled,
            directives,
            if_directives,
            json: as_json,
        } => {
            let results = migrate_dir_with(
                &path,
                dry_run,
                force,
                &options(compiled, directives, if_directives),
            )?;
            if as_json {
                println!("{}", json(&results));
            } else {
                for result in &results {
                    let outcome = match result.outcome {
                        Outcome::Written => "wrote",
                        Outcome::WouldWrite => "would write",
                        Outcome::SkippedExisting => "skipped (exists; --force to overwrite)",
                        Outcome::SkippedNotAFile => {
                            "skipped (not a regular file, such as a symbolic link; never written through)"
                        }
                    };
                    println!(
                        "{outcome} {} -> {}: {} converted, {} TODO{}",
                        result.source,
                        result.target,
                        result.converted,
                        result.todo,
                        if result.parses {
                            ""
                        } else {
                            ", needs work before it parses"
                        }
                    );
                }
                let todo: usize = results.iter().map(|r| r.todo).sum();
                println!(
                    "{} file(s){}; {todo} RUSTBLADE-TODO item(s). {}",
                    results.len(),
                    if dry_run {
                        ", nothing written (dry run)"
                    } else {
                        ""
                    },
                    if compiled {
                        "Run `rustblade report --compiled` for the reasons; after finishing them, `cargo build` checks the templates you render with `view!`."
                    } else {
                        "Run `rustblade report` for the reasons and `rustblade check` after finishing them."
                    }
                );
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}
