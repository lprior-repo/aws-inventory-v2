#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use serde_json::Value;
use std::{
    error::Error,
    path::{Path, PathBuf},
    process::{Command, Output},
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn check(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned().into())
    }
}

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog")
}

fn suite(arguments: &[&str], out: Option<&Path>) -> TestResult<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cmdb-bench"));
    command
        .arg("suite")
        .args(arguments)
        .env("CMDB_BENCH_MACHINE_ID", "suite-cli-contract-fixture")
        .env_remove("INVENTORY_POSTGRES_URL");
    if let Some(present_out) = out {
        command.arg("--out").arg(present_out);
    }
    Ok(command.output()?)
}

fn report(path: &Path) -> TestResult<Value> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn run_cpu(out: &Path) -> TestResult<Output> {
    let listing_directory = tempfile::tempdir()?;
    let listing = suite(
        &["list", "--profile", "smoke", "--family", "cpu"],
        Some(listing_directory.path()),
    )?;
    check(
        listing.status.success(),
        &String::from_utf8_lossy(&listing.stderr),
    )?;
    let manifest: Value = serde_json::from_slice(&listing.stdout)?;
    let id = manifest
        .get("cases")
        .and_then(Value::as_array)
        .and_then(|cases| cases.first())
        .and_then(|case| case.get("metadata"))
        .and_then(|metadata| metadata.get("id"))
        .and_then(Value::as_str)
        .ok_or("CPU manifest has no scenario ID")?;
    suite(
        &[
            "run",
            "--profile",
            "smoke",
            "--family",
            "cpu",
            "--filter",
            id,
            "--samples",
            "5",
            "--warmup",
            "0",
            "--catalog",
            catalog().to_str().ok_or("non-UTF-8 catalog path")?,
        ],
        Some(out),
    )
}

#[test]
fn actual_worker_report_compares_and_output_cannot_be_reused() -> TestResult {
    let directory = tempfile::tempdir()?;
    let out = directory.path().join("run");
    let execution = run_cpu(&out)?;
    check(
        execution.status.success(),
        &String::from_utf8_lossy(&execution.stderr),
    )?;
    let path = out.join("report.json");
    let value = report(&path)?;
    check(
        value.pointer("/counts/passed").and_then(Value::as_u64) == Some(1),
        "worker did not report exactly one passed case",
    )?;
    check(
        value
            .pointer("/results/0/samples")
            .and_then(Value::as_array)
            .map(Vec::len)
            == Some(5),
        "raw measured samples missing",
    )?;
    let path_text = path.to_str().ok_or("non-UTF-8 report path")?;
    check(
        suite(
            &["compare", "--baseline", path_text, "--candidate", path_text],
            None,
        )?
        .status
        .success(),
        "valid report could not be compared to itself",
    )?;
    let original = std::fs::read(&path)?;
    let repeated = run_cpu(&out)?;
    check(
        !repeated.status.success(),
        "previous output directory accepted",
    )?;
    check(
        String::from_utf8_lossy(&repeated.stderr)
            .contains("output directory already contains a run"),
        "repeated run failed before checking the existing output directory",
    )?;
    check(
        std::fs::read(&path)? == original,
        "refused run changed original report",
    )?;
    Ok(())
}

#[test]
fn invalid_report_remains_refused_even_with_advisory() -> TestResult {
    let directory = tempfile::tempdir()?;
    let out = directory.path().join("run");
    check(run_cpu(&out)?.status.success(), "CPU run failed")?;
    let baseline = out.join("report.json");
    let candidate = directory.path().join("incomplete.json");
    let mut value = report(&baseline)?;
    *value.pointer_mut("/counts/passed").ok_or("missing count")? = Value::from(0);
    std::fs::write(&candidate, serde_json::to_vec(&value)?)?;
    let result = suite(
        &[
            "compare",
            "--baseline",
            baseline.to_str().ok_or("baseline path")?,
            "--candidate",
            candidate.to_str().ok_or("candidate path")?,
            "--advisory",
        ],
        None,
    )?;
    check(
        result.status.code() == Some(2),
        "invalid report did not return refusal code",
    )?;
    check(
        String::from_utf8(result.stderr)?.contains("comparison refused"),
        "missing refusal diagnostic",
    )?;
    Ok(())
}

#[test]
fn whole_case_deadline_is_recorded_as_failure_with_a_retained_report() -> TestResult {
    let directory = tempfile::tempdir()?;
    let out = directory.path().join("deadline");
    let result = suite(
        &[
            "run",
            "--profile",
            "full",
            "--family",
            "network",
            "--filter",
            "network/v1/http1/cold/ok/c1/n256/b0/d25/o1/cap256",
            "--samples",
            "1",
            "--warmup",
            "0",
            "--timeout-secs",
            "1",
            "--catalog",
            catalog().to_str().ok_or("catalog path")?,
        ],
        Some(&out),
    )?;
    check(
        result.status.code() == Some(1),
        "deadline did not fail the run",
    )?;
    let value = report(&out.join("report.json"))?;
    check(
        value.pointer("/counts/selected").and_then(Value::as_u64) == Some(1),
        "incorrect selected count",
    )?;
    check(
        value.pointer("/counts/timed_out").and_then(Value::as_u64) == Some(1),
        "deadline not counted",
    )?;
    check(
        value.pointer("/counts/passed").and_then(Value::as_u64) == Some(0),
        "timed-out scenario marked passed",
    )?;
    check(
        value.pointer("/results/0/status").and_then(Value::as_str) == Some("timed_out"),
        "deadline status missing",
    )?;
    check(
        out.join("results.jsonl").is_file(),
        "completion journal missing",
    )?;
    Ok(())
}
