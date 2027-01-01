use serde_json::Value;
use std::{env, path::PathBuf, process::ExitCode};

mod catalog_validation;
use catalog_validation::{Result, compare, read};
const USAGE: &str = "usage: compare_catalog_validation BASELINE CANDIDATE --output FILE [--max-service-ratio RATIO] [--max-runtime-ratio RATIO]";
struct Args {
    baseline: PathBuf,
    candidate: PathBuf,
    output: PathBuf,
    thresholds: [f64; 2],
}

fn args(items: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Args> {
    let mut items_iter = items.into_iter();
    let mut positional = Vec::with_capacity(2);
    let mut output = None;
    let mut thresholds = [0.5, 0.8];
    while let Some(item) = items_iter.next() {
        match item.to_str() {
            Some("--output") => {
                output = Some(PathBuf::from(
                    items_iter.next().ok_or("--output needs a path")?,
                ))
            }
            Some(opt @ ("--max-service-ratio" | "--max-runtime-ratio")) => {
                let raw = items_iter
                    .next()
                    .ok_or_else(|| format!("{opt} needs a ratio"))?;
                let ratio = raw
                    .to_str()
                    .and_then(|text| text.parse::<f64>().ok())
                    .filter(|&ratio| ratio > 0.0 && ratio <= 1.0)
                    .ok_or_else(|| format!("{opt}: ratio must be in (0, 1]"))?;
                let [service, runtime] = &mut thresholds;
                *(if opt == "--max-runtime-ratio" {
                    runtime
                } else {
                    service
                }) = ratio;
            }
            Some("--") => {
                positional.extend(items_iter.map(PathBuf::from));
                break;
            }
            Some(flag) if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            _ => positional.push(PathBuf::from(item)),
        }
    }
    let [baseline, candidate] = positional
        .try_into()
        .map_err(|_| "baseline and candidate are required")?;
    Ok(Args {
        baseline,
        candidate,
        output: output.ok_or("--output is required")?,
        thresholds,
    })
}

fn execute(args: &Args) -> Result<bool> {
    let old = read(&args.baseline)?;
    let new = read(&args.candidate)?;
    let report = compare(&old, &new, args.thresholds)?;
    let phases = serde_json::to_string_pretty(report.get("phases").ok_or("missing phases")?)
        .map_err(|err| err.to_string())?;
    let document = serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?;
    std::fs::write(&args.output, format!("{document}\n"))
        .map_err(|err| format!("{}: {err}", args.output.display()))?;
    println!("{phases}");
    Ok(report.get("passed") == Some(&Value::Bool(true)))
}

fn main() -> ExitCode {
    let mut items = env::args_os().skip(1).peekable();
    if items
        .peek()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let args = match args(items) {
        Ok(args) => args,
        Err(err) => {
            eprintln!("{USAGE}\n{err}");
            return ExitCode::from(2);
        }
    };
    match execute(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_validation::{Run, parse};
    use serde_json::json;
    fn records(duration: Value, digest: char, samples: usize) -> Vec<Value> {
        let digest: String = std::iter::repeat_n(digest, 64).collect();
        let mut rows = vec![
            json!({"catalog_bytes": 19220741, "catalog_sha256": digest, "file_io_excluded": true}),
        ];
        for sample in 0..samples {
            rows.push(json!({"sample": sample, "phase": "service_validation", "elapsed_ns": duration, "services": 436, "shapes": 142762}));
            rows.push(json!({"sample": sample, "phase": "runtime_catalog", "elapsed_ns": duration, "plans": 2231, "schemas": 1971, "relations": 527}));
        }
        rows
    }
    fn parsed(rows: &[Value]) -> Result<Run> {
        parse(
            &rows
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
    fn baseline() -> Run {
        parsed(&records(json!(100), 'a', 3)).unwrap()
    }
    #[test]
    fn thresholds_and_report() {
        let old = baseline();
        let new = parsed(&records(json!(25), 'a', 3)).unwrap();
        let reports = compare(&old, &new, [0.25, 0.8]).unwrap();
        assert_eq!(reports["passed"], true);
        assert_eq!(
            reports["phases"]["service_validation"]["baseline_median_ns"],
            100
        );
        assert_eq!(reports["phases"]["runtime_catalog"]["speedup"], 4.0);
        assert_eq!(
            reports["candidate"]["phases"]["runtime_catalog"]["samples_ns"],
            json!([25, 25, 25])
        );
        assert_eq!(compare(&old, &old, [0.5, 0.8]).unwrap()["passed"], false);
    }
    #[test]
    fn metadata_mismatch() {
        let old = baseline();
        let new = parsed(&records(json!(25), 'b', 3)).unwrap();
        assert!(compare(&old, &new, [0.5, 0.8]).is_err());
        let mut rows = records(json!(100), 'a', 3);
        rows.extend(records(json!(100), 'b', 3));
        assert!(parsed(&rows).is_err());
        let mut rows = records(json!(100), 'a', 3);
        rows[0].as_object_mut().unwrap().remove("catalog_sha256");
        assert!(parsed(&rows).is_err());
        rows[0]["catalog_sha256"] = json!("a".repeat(64));
        rows[0]["file_io_excluded"] = json!(1);
        assert!(parsed(&rows).is_err());
    }
    #[test]
    fn counts_and_balance() {
        let old = baseline();
        let mut rows = records(json!(25), 'a', 3);
        rows[6]["plans"] = json!(2);
        assert!(parsed(&rows).is_err());
        for row in rows
            .iter_mut()
            .filter(|row| row["phase"] == "runtime_catalog")
        {
            row["plans"] = json!(2);
        }
        assert!(compare(&old, &parsed(&rows).unwrap(), [0.5, 0.8]).is_err());
        assert!(parsed(&records(json!(100), 'a', 2)).is_err());
        assert!(
            compare(
                &old,
                &parsed(&records(json!(100), 'a', 4)).unwrap(),
                [0.5, 0.8]
            )
            .is_err()
        );
    }
    #[test]
    fn invalid_duration_and_even_median() {
        for value in [json!(0), json!(-1), json!(1.5), json!(true)] {
            assert!(parsed(&records(value, 'a', 3)).is_err());
        }
        let mut rows = records(json!(100), 'a', 4);
        rows[1]["elapsed_ns"] = json!(1);
        rows[3]["elapsed_ns"] = json!(3);
        assert_eq!(
            parsed(&rows).unwrap().report()["phases"]["service_validation"]["median_ns"],
            51.5
        );
    }
    #[test]
    fn duplicate_sample_identifier_within_an_invocation_is_rejected() {
        let mut rows = vec![json!({
            "catalog_bytes": 19220741,
            "catalog_sha256": "a".repeat(64),
            "file_io_excluded": true,
        })];
        for _ in 0..3 {
            rows.push(json!({"sample": 0, "phase": "service_validation", "elapsed_ns": 100, "services": 436, "shapes": 142762}));
            rows.push(json!({"sample": 0, "phase": "runtime_catalog", "elapsed_ns": 100, "plans": 2231, "schemas": 1971, "relations": 527}));
        }
        assert!(parsed(&rows).is_err());
    }

    #[test]
    fn missing_sample_identifier_is_rejected() {
        let mut rows = records(json!(100), 'a', 3);
        rows[1].as_object_mut().unwrap().remove("sample");
        assert!(parsed(&rows).is_err());
    }

    #[test]
    fn repeated_invocations_with_identical_metadata_are_accepted() {
        let mut rows = Vec::new();
        for _ in 0..3 {
            rows.extend(records(json!(100), 'a', 1));
        }
        assert!(parsed(&rows).is_ok());
    }

    #[test]
    fn cli_threshold_guard() {
        let parse_args = |ratio: &str| {
            args(
                [
                    "old",
                    "new",
                    "--output",
                    "report",
                    "--max-runtime-ratio",
                    ratio,
                ]
                .into_iter()
                .map(Into::into),
            )
        };
        assert_eq!(parse_args("1").unwrap().thresholds, [0.5, 1.0]);
        for ratio in ["0", "-1", "NaN", "inf", "1.1"] {
            assert!(parse_args(ratio).is_err(), "accepted {ratio}");
        }
    }
}
