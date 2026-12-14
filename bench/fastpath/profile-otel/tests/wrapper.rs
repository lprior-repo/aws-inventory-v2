#![forbid(unsafe_code)]
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU32, Ordering},
};

static NEXT: AtomicU32 = AtomicU32::new(0);
struct Temp(PathBuf);
impl Temp {
    fn create() -> io::Result<Self> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "inventory-profile-otel-test-{}-{n}",
            std::process::id()
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn invoke(temp: &Temp, mode: &str, program: &str, arg: &str) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_inventory-profile-otel"))
        .env_remove("AWS_INVENTORY_PROFILE_OTLP_PORT")
        .arg(mode)
        .arg(temp.0.join("span.json"))
        .arg("--")
        .arg(program)
        .arg(arg)
        .output()
}

#[test]
fn nonzero_exit_stays_nonzero_and_payload_omits_command_arguments() -> io::Result<()> {
    let temp = Temp::create()?;
    let out = invoke(&temp, "counters", "/bin/false", "sensitive-fixture")?;
    assert_eq!(out.status.code(), Some(1));
    let path = temp.0.join("span.json");
    let report = fs::read_to_string(&path)?;
    assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
    assert!(report.contains("\"stringValue\":\"counters\""));
    assert!(report.contains("\"stringValue\":\"nonzero_exit\""));
    assert!(!report.contains("sensitive-fixture"));
    assert!(!report.contains("/bin/false"));
    let conflict = invoke(&temp, "cold", "/bin/true", "marker")?;
    assert_eq!(conflict.status.code(), Some(125));
    assert_eq!(fs::read_to_string(path)?, report);
    assert_eq!(fs::read_dir(&temp.0)?.count(), 1);
    Ok(())
}

#[test]
fn successful_run_and_launch_failure_emit_distinct_outcomes() -> io::Result<()> {
    let success = Temp::create()?;
    let missing = Temp::create()?;
    assert!(
        invoke(&success, "cpu", "/bin/true", "marker")?
            .status
            .success()
    );
    let fail = invoke(
        &missing,
        "calls",
        "/nonexistent-aws-inventory-test-command",
        "fixture-secret",
    )?;
    assert_eq!(fail.status.code(), Some(125));
    let data = fs::read_to_string(missing.0.join("span.json"))?;
    assert!(data.contains("\"stringValue\":\"launch_error\""));
    assert!(!data.contains("fixture-secret"));
    assert!(!data.contains("nonexistent-aws-inventory"));
    Ok(())
}

#[test]
fn wrapper_passes_real_context_to_its_child() -> io::Result<()> {
    let temp = Temp::create()?;
    let out = invoke(
        &temp,
        "microbench",
        "/usr/bin/printenv",
        "AWS_INVENTORY_PROFILE_TRACEPARENT",
    )?;
    assert!(out.status.success());
    let value = String::from_utf8(out.stdout).map_err(io::Error::other)?;
    let mut fields = value.trim().split('-');
    assert_eq!(fields.next(), Some("00"));
    let trace = fields
        .next()
        .ok_or_else(|| io::Error::other("missing trace ID"))?;
    let span = fields
        .next()
        .ok_or_else(|| io::Error::other("missing span ID"))?;
    assert_eq!((trace.len(), span.len()), (32, 16));
    assert_eq!(fields.next(), Some("01"));
    assert_eq!(fields.next(), None);
    let data = fs::read_to_string(temp.0.join("span.json"))?;
    assert!(data.contains(&format!("\"traceId\":\"{trace}\"")));
    assert!(data.contains(&format!("\"spanId\":\"{span}\"")));
    Ok(())
}

#[test]
fn child_exit_wins_when_publication_fails_after_launch() -> io::Result<()> {
    let temp = Temp::create()?;
    let output = temp.0.join("missing-parent").join("span.json");
    let out = Command::new(env!("CARGO_BIN_EXE_inventory-profile-otel"))
        .env_remove("AWS_INVENTORY_PROFILE_OTLP_PORT")
        .arg("cold")
        .arg(&output)
        .args(["--", "/bin/false"])
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stderr, b"profile trace publication failed\n");
    assert!(!output.exists());
    Ok(())
}

#[test]
fn terminated_fixture_child_maps_to_shell_style_status() -> io::Result<()> {
    let temp = Temp::create()?;
    let out = Command::new(env!("CARGO_BIN_EXE_inventory-profile-otel"))
        .env_remove("AWS_INVENTORY_PROFILE_OTLP_PORT")
        .arg("cpu")
        .arg(temp.0.join("span.json"))
        .args(["--", "/bin/sh", "-c", "kill -TERM $$"])
        .output()?;
    assert_eq!(out.status.code(), Some(143));
    assert!(fs::read_to_string(temp.0.join("span.json"))?.contains("\"stringValue\":\"signal\""));
    Ok(())
}

#[test]
fn invalid_collector_opt_in_is_diagnostic_and_keeps_child_result_and_file() -> io::Result<()> {
    let temp = Temp::create()?;
    let out = Command::new(env!("CARGO_BIN_EXE_inventory-profile-otel"))
        .env_remove("AWS_INVENTORY_PROFILE_OTLP_PORT")
        .env("AWS_INVENTORY_PROFILE_OTLP_PORT", "invalid-private-fixture")
        .arg("cpu")
        .arg(temp.0.join("span.json"))
        .args(["--", "/bin/false"])
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stderr, b"profile trace collector delivery failed\n");
    assert!(temp.0.join("span.json").is_file());
    Ok(())
}
