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

use std::{
    error::Error,
    path::Path,
    process::{Command, Output},
};
type TestResult = Result<(), Box<dyn Error>>;
fn check(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned().into())
    }
}
fn compare(before: &Path, after: &Path, flags: &[&str]) -> Result<Output, std::io::Error> {
    Command::new(env!("CARGO_BIN_EXE_cmdb-bench"))
        .arg("compare")
        .arg(before)
        .arg(after)
        .args(flags)
        .output()
}
fn table(profile: &str, value: u64) -> String {
    format!(
        "# profile\t{profile}\n# server.fsync\ton\n# collector.success\tyes\n# seed_fixture_parity\tverified\n# publishable\tyes\nmeasurement\tmin\tmedian\tmax\nP1.cold_wall_ms\t{value}\t{value}\t{value}\n"
    )
}
#[test]
fn given_real_cli_when_medians_regress_then_exit_and_verdict_follow_band() -> TestResult {
    let work = tempfile::tempdir()?;
    let before = work.path().join("before.tsv");
    let after = work.path().join("after.tsv");
    std::fs::write(&before, table("thin", 100))?;
    std::fs::write(&after, table("thin", 105))?;
    check(
        compare(&before, &after, &[])?.status.success(),
        "candidate exactly at the regression band must pass",
    )?;
    std::fs::write(&after, table("thin", 106))?;
    let output = compare(&before, &after, &[])?;
    check(
        output.status.code() == Some(1),
        "verified timing regression must exit 1",
    )?;
    check(
        String::from_utf8(output.stdout)?.contains("regressed"),
        "timing regression verdict missing",
    )?;
    check(
        compare(&before, &after, &["--band", "6"])?.status.success(),
        "explicit wider regression band was ignored",
    )?;
    Ok(())
}

#[test]
fn given_missing_publication_evidence_then_sweep_timing_remains_informational() -> TestResult {
    let work = tempfile::tempdir()?;
    let before = work.path().join("before.tsv");
    let after = work.path().join("after.tsv");
    std::fs::write(&before, table("thin", 100))?;
    for omitted in ["# seed_fixture_parity\tverified\n", "# publishable\tyes\n"] {
        std::fs::write(&after, table("thin", 200).replace(omitted, ""))?;
        let output = compare(&before, &after, &[])?;
        check(
            output.status.success(),
            "unverified sweep timing must remain advisory",
        )?;
        let text = String::from_utf8(output.stdout)?;
        check(
            text.contains("informational"),
            "missing evidence warning was omitted",
        )?;
        check(
            text.lines().any(|line| line.ends_with("\tinfo")),
            "unverified sweep must have an informational row verdict",
        )?;
    }
    Ok(())
}
#[test]
fn given_different_settings_when_override_used_then_warning_is_explicit() -> TestResult {
    let work = tempfile::tempdir()?;
    let before = work.path().join("before.tsv");
    let after = work.path().join("after.tsv");
    std::fs::write(&before, table("thin", 100))?;
    std::fs::write(&after, table("full", 100))?;
    check(
        compare(&before, &after, &[])?.status.code() == Some(2),
        "different profiles must refuse comparison without an override",
    )?;
    let output = compare(&before, &after, &["--allow-different-server"])?;
    check(
        output.status.success(),
        "explicit settings override was rejected",
    )?;
    check(
        String::from_utf8(output.stdout)?.contains("not comparable"),
        "settings override did not emit the comparability warning",
    )?;
    std::fs::write(
        &after,
        "measurement\tmin\tmedian\tmax\nP2.warm_wall_ms\t1\t1\t1\n",
    )?;
    let resolved_output = compare(&before, &after, &["--allow-different-server"])?;
    check(
        resolved_output.status.code() == Some(2),
        "missing measurements must refuse comparison",
    )?;
    check(
        String::from_utf8(resolved_output.stderr)?.contains("missing"),
        "missing measurement diagnostic omitted",
    )?;
    Ok(())
}
#[test]
#[cfg(all(unix, feature = "collector"))]
fn given_zero_runs_when_sweep_requested_then_cli_refuses_before_launching() -> TestResult {
    let output = Command::new(env!("CARGO_BIN_EXE_cmdb-bench"))
        .args([
            "sweep",
            "--collector",
            "absent",
            "--profile",
            "thin",
            "--runs",
            "0",
        ])
        .output()?;
    check(output.status.code() == Some(1), "zero sweep runs must fail")?;
    check(
        String::from_utf8(output.stderr)?.contains("--runs must be in 1..=100"),
        "zero sweep runs did not fail argument validation",
    )?;
    Ok(())
}
#[test]
fn given_invalid_compare_arguments_then_refused_is_distinct_from_regression() -> TestResult {
    let output = Command::new(env!("CARGO_BIN_EXE_cmdb-bench"))
        .args(["compare", "--unknown"])
        .output()?;
    check(
        output.status.code() == Some(2),
        "invalid comparison arguments must exit 2",
    )?;
    check(
        String::from_utf8(output.stderr)?.contains("refused"),
        "comparison refusal diagnostic omitted",
    )?;
    Ok(())
}
