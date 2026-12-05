//! Reads Criterion's results and compares them with a stored baseline. Used by
//! `bench-report` and the benchmark CI job; see `benchmarks/README.md`.
//!
//! Absolute times depend on the machine, and CI runners differ from run to run, so the
//! comparison is of **ratios**: each engine's median divided by MiniJinja's median for the
//! same page, from the same run. MiniJinja is the control: a slower runner slows it too.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The engine every other engine is divided by.
pub const CONTROL: &str = "minijinja";

/// One run's medians and ratios.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Criterion's median estimate in nanoseconds, by benchmark id (`warm/loop/rustblade`).
    pub medians: BTreeMap<String, f64>,
    /// Each non-control benchmark's median divided by the control's median for the same group.
    pub ratios: BTreeMap<String, f64>,
}

/// A ratio that grew past the tolerance.
#[derive(Clone, Debug, PartialEq)]
pub struct Regression {
    /// The benchmark id.
    pub id: String,
    /// The ratio in the baseline.
    pub baseline: f64,
    /// The ratio in this run.
    pub current: f64,
}

impl Regression {
    /// How many times the baseline's ratio this run's ratio is.
    #[must_use]
    pub fn factor(&self) -> f64 {
        self.current / self.baseline
    }
}

#[derive(Deserialize)]
struct BenchmarkJson {
    full_id: String,
}

#[derive(Deserialize)]
struct Estimate {
    point_estimate: f64,
}

#[derive(Deserialize)]
struct EstimatesJson {
    median: Estimate,
}

impl Summary {
    /// Reads every benchmark's latest result under Criterion's directory
    /// (`target/criterion`).
    ///
    /// # Errors
    ///
    /// If a directory or file can't be read or parsed.
    pub fn read(criterion: &Path) -> Result<Self, String> {
        let mut medians = BTreeMap::new();
        collect(criterion, &mut medians)?;
        if medians.is_empty() {
            return Err(format!(
                "no Criterion results under {}",
                criterion.display()
            ));
        }
        Ok(Self::from_medians(medians))
    }

    /// The summary of `medians`, with ratios computed.
    #[must_use]
    pub fn from_medians(medians: BTreeMap<String, f64>) -> Self {
        let mut ratios = BTreeMap::new();
        for (id, median) in &medians {
            let Some((group, engine)) = id.rsplit_once('/') else {
                continue;
            };
            if engine == CONTROL {
                continue;
            }
            if let Some(control) = medians.get(&format!("{group}/{CONTROL}")) {
                ratios.insert(id.clone(), median / control);
            }
        }
        Self { medians, ratios }
    }

    /// Several runs combined into one: for each benchmark, the median across runs of its
    /// median and of its ratio. Used to make a baseline that no single runner decides.
    #[must_use]
    pub fn merge(runs: &[Self]) -> Self {
        fn middle(mut values: Vec<f64>) -> f64 {
            values.sort_by(f64::total_cmp);
            let half = values.len() / 2;
            if values.len().is_multiple_of(2) {
                (values[half - 1] + values[half]) / 2.0
            } else {
                values[half]
            }
        }
        fn combine(maps: Vec<&BTreeMap<String, f64>>) -> BTreeMap<String, f64> {
            let mut all: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for map in maps {
                for (id, value) in map {
                    all.entry(id.clone()).or_default().push(*value);
                }
            }
            all.into_iter()
                .map(|(id, values)| (id, middle(values)))
                .collect()
        }
        Self {
            medians: combine(runs.iter().map(|run| &run.medians).collect()),
            ratios: combine(runs.iter().map(|run| &run.ratios).collect()),
        }
    }

    /// The ratios that are more than `tolerance` times their baseline (`1.25` allows 25%).
    /// Benchmarks missing from either side are skipped, and so are those whose baseline
    /// median is under `min_nanos`: too short to compare across machines.
    #[must_use]
    pub fn regressions(&self, baseline: &Self, tolerance: f64, min_nanos: f64) -> Vec<Regression> {
        self.ratios
            .iter()
            .filter_map(|(id, &current)| {
                let &before = baseline.ratios.get(id)?;
                if baseline
                    .medians
                    .get(id)
                    .is_none_or(|&median| median < min_nanos)
                {
                    return None;
                }
                (current > before * tolerance).then(|| Regression {
                    id: id.clone(),
                    baseline: before,
                    current,
                })
            })
            .collect()
    }

    /// A Markdown table of the medians and ratios, with the baseline's ratios if given.
    #[must_use]
    pub fn table(&self, baseline: Option<&Self>) -> String {
        let mut out = String::from("| Benchmark | Median | ÷ MiniJinja |");
        if baseline.is_some() {
            out.push_str(" Baseline ÷ MiniJinja | Change |");
        }
        out.push_str("\n|---|---:|---:|");
        if baseline.is_some() {
            out.push_str("---:|---:|");
        }
        out.push('\n');
        for (id, median) in &self.medians {
            let ratio = self
                .ratios
                .get(id)
                .map_or_else(|| "—".to_owned(), |ratio| format!("{ratio:.2}×"));
            out.push_str(&format!("| `{id}` | {} | {ratio} |", duration(*median)));
            if let Some(baseline) = baseline {
                match (self.ratios.get(id), baseline.ratios.get(id)) {
                    (Some(now), Some(before)) => out.push_str(&format!(
                        " {before:.2}× | {:+.1}% |",
                        (now / before - 1.0) * 100.0
                    )),
                    _ => out.push_str(" — | — |"),
                }
            }
            out.push('\n');
        }
        out
    }
}

fn collect(dir: &Path, medians: &mut BTreeMap<String, f64>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if !path.is_dir() {
            continue;
        }
        let benchmark = path.join("new").join("benchmark.json");
        if benchmark.is_file() {
            let info: BenchmarkJson = read_json(&benchmark)?;
            let estimates: EstimatesJson = read_json(&path.join("new").join("estimates.json"))?;
            medians.insert(info.full_id, estimates.median.point_estimate);
        } else if path.file_name().is_some_and(|name| name != "report") {
            collect(&path, medians)?;
        }
    }
    Ok(())
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn duration(nanoseconds: f64) -> String {
    if nanoseconds >= 1e6 {
        format!("{:.2} ms", nanoseconds / 1e6)
    } else if nanoseconds >= 1e3 {
        format!("{:.2} µs", nanoseconds / 1e3)
    } else {
        format!("{nanoseconds:.0} ns")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(entries: &[(&str, f64)]) -> Summary {
        Summary::from_medians(
            entries
                .iter()
                .map(|(id, median)| ((*id).to_owned(), *median))
                .collect(),
        )
    }

    #[test]
    fn ratios_divide_by_minijinja_in_the_same_group() {
        let run = summary(&[
            ("warm/loop/rustblade", 300.0),
            ("warm/loop/minijinja", 200.0),
            ("warm/plain/rustblade", 50.0),
        ]);
        assert_eq!(run.ratios.len(), 1);
        assert!((run.ratios["warm/loop/rustblade"] - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_slower_machine_is_not_a_regression_but_a_slower_engine_is() {
        let baseline = summary(&[
            ("warm/loop/rustblade", 300.0),
            ("warm/loop/minijinja", 200.0),
        ]);
        // Everything twice as slow: the ratio is unchanged.
        let slower_machine = summary(&[
            ("warm/loop/rustblade", 600.0),
            ("warm/loop/minijinja", 400.0),
        ]);
        assert!(slower_machine.regressions(&baseline, 1.2, 0.0).is_empty());

        let slower_engine = summary(&[
            ("warm/loop/rustblade", 390.0),
            ("warm/loop/minijinja", 200.0),
        ]);
        let regressions = slower_engine.regressions(&baseline, 1.2, 0.0);
        assert_eq!(regressions.len(), 1);
        assert!((regressions[0].factor() - 1.3).abs() < 1e-9);
    }

    #[test]
    fn benchmarks_shorter_than_the_minimum_are_not_checked() {
        let baseline = summary(&[
            ("warm/plain/rustblade", 300.0),
            ("warm/plain/minijinja", 200.0),
        ]);
        let slower = summary(&[
            ("warm/plain/rustblade", 600.0),
            ("warm/plain/minijinja", 200.0),
        ]);
        assert_eq!(slower.regressions(&baseline, 1.35, 250.0).len(), 1);
        // The baseline's 300 ns is under the minimum.
        assert!(slower.regressions(&baseline, 1.35, 1000.0).is_empty());
    }

    #[test]
    fn merging_takes_the_median_of_each_value() {
        let runs = [
            summary(&[
                ("warm/loop/rustblade", 300.0),
                ("warm/loop/minijinja", 200.0),
            ]),
            summary(&[
                ("warm/loop/rustblade", 330.0),
                ("warm/loop/minijinja", 200.0),
            ]),
            summary(&[
                ("warm/loop/rustblade", 900.0),
                ("warm/loop/minijinja", 300.0),
            ]),
            summary(&[
                ("warm/loop/rustblade", 320.0),
                ("warm/loop/minijinja", 200.0),
            ]),
        ];
        let merged = Summary::merge(&runs);
        assert!((merged.medians["warm/loop/rustblade"] - 325.0).abs() < 1e-9);
        assert!((merged.medians["warm/loop/minijinja"] - 200.0).abs() < 1e-9);
        // Ratios 1.5, 1.65, 3.0, 1.6: the median of the ratios, not a ratio of medians.
        assert!((merged.ratios["warm/loop/rustblade"] - 1.625).abs() < 1e-9);
    }

    #[test]
    fn reads_criterions_directory_layout() {
        let dir = std::env::temp_dir().join(format!("rustblade-report-{}", std::process::id()));
        for (path, id, median) in [
            ("warm_loop/rustblade", "warm/loop/rustblade", 300.0),
            ("warm_loop/minijinja", "warm/loop/minijinja", 200.0),
        ] {
            let new = dir.join(path).join("new");
            fs::create_dir_all(&new).unwrap();
            fs::write(
                new.join("benchmark.json"),
                format!(r#"{{"full_id":"{id}"}}"#),
            )
            .unwrap();
            fs::write(
                new.join("estimates.json"),
                format!(r#"{{"median":{{"point_estimate":{median}}}}}"#),
            )
            .unwrap();
        }
        // Criterion's HTML reports and previous results are ignored.
        fs::create_dir_all(dir.join("report")).unwrap();
        fs::create_dir_all(dir.join("warm_loop/rustblade/base")).unwrap();

        let run = Summary::read(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            run,
            summary(&[
                ("warm/loop/rustblade", 300.0),
                ("warm/loop/minijinja", 200.0)
            ])
        );
    }
}
