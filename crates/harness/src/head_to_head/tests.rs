use super::*;
use std::{cell::Cell, future, task::Poll};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn build(
    names: &[String],
    samples: &[Sample],
    versions: Value,
    dataset: Value,
    machine: Value,
) -> Value {
    let services = vec!["ec2".into(), "s3".into()];
    let scopes = names
        .iter()
        .map(|name| (name.clone(), services.clone()))
        .collect();
    let seeded_counts = dataset
        .get("seeded_counts")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(kind, count)| count.as_u64().map(|item_count| (kind.clone(), item_count)))
        .collect();
    report::build(
        names,
        samples,
        &report::Evidence {
            versions,
            dataset,
            seeded_counts,
            machine,
            services,
            scopes,
        },
    )
}

fn success(tool: &str, run: usize, seconds: f64, counts: &[(&str, u64)]) -> Sample {
    Sample {
        tool: tool.into(),
        run,
        outcome: Outcome::Success {
            seconds,
            counts: counts
                .iter()
                .map(|(kind, count)| ((*kind).into(), *count))
                .collect(),
            api_calls: Some(42),
            left_processes: false,
        },
    }
}

fn arguments(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

fn complete_arguments() -> Vec<String> {
    arguments(&[
        "--work",
        "/tmp/work",
        "--ours",
        "/bin/ours",
        "--tool",
        "a=/tmp/a.toml",
    ])
}
#[path = "tests/part1.rs"]
mod part1;
#[path = "tests/part2.rs"]
mod part2;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn comparison_records_local_machine_details() -> TestResult {
    let details = machine()?;
    for field in ["os", "architecture", "cpu", "memory", "kernel"] {
        assert!(
            details
                .get(field)
                .and_then(Value::as_str)
                .is_some_and(|value| !value.is_empty())
        );
    }
    assert!(
        details
            .get("logical_cpus")
            .and_then(Value::as_u64)
            .is_some_and(|value| value > 0)
    );
    Ok(())
}
