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
    collections::HashSet,
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output},
};

use anyhow::{Context, Result};
use serde_json::{Value, json};

fn fixture() -> Command {
    Command::new(env!("CARGO_BIN_EXE_aws-benchmark-fixture"))
}

fn plan(path: &Path, counts: &[&str]) -> Result<Output> {
    Ok(fixture()
        .arg("plan")
        .arg(path)
        .args([
            "--account",
            "123456789012",
            "--region",
            "us-east-1",
            "--operator-role",
            "fixture",
            "--sfn-role",
            "arn:aws:iam::123456789012:role/sfn",
            "--lambda-role",
            "arn:aws:iam::123456789012:role/lambda",
        ])
        .args(counts)
        .output()?)
}

#[test]
fn mixed_9000_resource_plan_renders_exact_names_and_cannot_be_overwritten() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("manifest.json");
    let result = plan(
        &path,
        &[
            "--sfn", "4000", "--lambda", "4500", "--ddb", "400", "--rules", "100",
        ],
    )?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let before = fs::read(&path)?;
    assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
    let ledger = dir.path().join("manifest.json.sqlite3");
    assert_eq!(fs::metadata(ledger)?.permissions().mode() & 0o777, 0o600);
    let status = fixture().arg("status").arg(&path).output()?;
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&status.stdout)?,
        json!([
            {"kind":"ddb","state":"planned","count":400},
            {"kind":"lambda","state":"planned","count":4500},
            {"kind":"rules","state":"planned","count":100},
            {"kind":"sfn","state":"planned","count":4000},
        ])
    );
    let output = fixture().arg("render").arg(&path).output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let preview: Value = serde_json::from_slice(&output.stdout)?;
    let id = preview
        .pointer("/manifest/id")
        .and_then(Value::as_str)
        .context("missing fixture id")?;
    let mut names = HashSet::with_capacity(9_000);
    for (kind, count) in [
        ("sfn", 4_000usize),
        ("lambda", 4_500),
        ("ddb", 400),
        ("rules", 100),
    ] {
        let resources = preview
            .pointer(&format!("/resources/{kind}"))
            .and_then(Value::as_array)
            .context("missing planned resources")?;
        assert_eq!(resources.len(), count);
        for (index, resource) in resources.iter().enumerate() {
            let expected = format!("{id}-{kind}-{index:05}");
            assert_eq!(resource.as_str(), Some(expected.as_str()));
            assert!(names.insert(resource));
        }
    }
    assert!(!plan(&path, &["--sfn", "1"])?.status.success());
    assert_eq!(fs::read(&path)?, before);
    Ok(())
}

#[test]
fn destructive_commands_reject_locked_and_legacy_manifests_offline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("manifest.json");
    assert!(plan(&path, &["--rules", "1"])?.status.success());
    let file = File::open(&path)?;
    file.try_lock()?;
    let locked = fixture()
        .arg("destroy")
        .arg(&path)
        .args(["--profile", "unused-offline"])
        .output()?;
    assert!(!locked.status.success());
    assert!(
        String::from_utf8_lossy(&locked.stderr).contains("another fixture action may be running")
    );
    drop(file);
    let mut legacy: Value = serde_json::from_slice(&fs::read(&path)?)?;
    legacy["version"] = Value::from(1);
    fs::write(&path, serde_json::to_vec(&legacy)?)?;
    let rejected = fixture()
        .arg("destroy")
        .arg(&path)
        .args(["--profile", "unused-offline"])
        .output()?;
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("v1 manifests describe CloudFormation fixtures")
    );
    Ok(())
}

#[test]
fn destroy_rejects_a_missing_seeded_ledger_before_loading_aws_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("manifest.json");
    let result = plan(&path, &["--rules", "1"])?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let ledger = dir.path().join("manifest.json.sqlite3");
    fs::remove_file(&ledger)?;

    let result = fixture()
        .arg("destroy")
        .arg(&path)
        .args(["--profile", "missing-offline-profile"])
        .output()?;
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains(&ledger.display().to_string()), "{stderr}");
    assert!(
        !stderr.contains("pinning the fixture operator with STS"),
        "AWS setup ran before the local ledger check: {stderr}"
    );
    assert!(
        !stderr.contains("missing-offline-profile"),
        "the AWS profile was loaded before the local ledger check: {stderr}"
    );
    Ok(())
}

#[test]
fn status_refuses_a_ledger_for_an_altered_manifest() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("manifest.json");
    let result = plan(&path, &["--rules", "1"])?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path)?)?;
    *manifest
        .get_mut("operator_role")
        .context("missing operator role")? = json!("another-role");
    fs::write(&path, serde_json::to_vec(&manifest)?)?;
    let status = fixture().arg("status").arg(&path).output()?;
    assert!(!status.status.success());
    assert!(
        String::from_utf8_lossy(&status.stderr).contains("ledger belongs to a different manifest")
    );
    Ok(())
}

#[test]
fn root_smoke_rejects_more_than_two_of_a_service() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("manifest.json");
    let result = plan(&path, &["--rules", "3"])?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    for action in ["apply", "destroy"] {
        let result = fixture()
            .arg(action)
            .arg(&path)
            .args(["--profile", "unused-offline", "--root-smoke"])
            .output()?;
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr)
                .contains("--root-smoke is limited to 2 resources per service")
        );
    }
    Ok(())
}
