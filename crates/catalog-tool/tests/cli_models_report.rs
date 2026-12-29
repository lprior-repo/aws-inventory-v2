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

include!("smithy_helpers.rs");

#[test]
fn write_and_check_are_silent_while_preserving_exact_report_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;

    success_silent(&report(dir.path(), &["--write"])?);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("catalog/aws-models.report"))?,
        REPORT
    );

    write_fixture(dir.path(), "catalog/aws-models.report", "stale\n")?;
    success_silent(&report(dir.path(), &["--write"])?);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("catalog/aws-models.report"))?,
        REPORT
    );
    success_silent(&report(dir.path(), &["--check"])?);
    Ok(())
}

#[test]
fn discovery_reads_all_json_recursively_and_nothing_outside_models()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;
    write_fixture(dir.path(), "models/another/version/api.api.json", MODEL)?;
    write_fixture(dir.path(), "models/readme.txt", "invalid")?;
    write_fixture(dir.path(), "outside.json", "invalid")?;
    write_fixture(dir.path(), "other/deep/ignored.normal.json", "invalid")?;

    success(&report(dir.path(), &[])?, TWO_REPORT);
    Ok(())
}

#[test]
fn check_reports_every_changed_line_and_preserves_whitespace()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;
    let changed = REPORT.replacen(
        "services 1\noperations 1\n",
        "services 9 \noperations 1\r\n",
        1,
    );
    write_fixture(
        dir.path(),
        "catalog/aws-models.report",
        &format!("{changed}extra\n"),
    )?;

    let output = report(dir.path(), &["--check"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        concat!(
            "line 1 differs: expected Some(\"services 1\\n\"), got Some(\"services 9 \\n\")\n",
            "line 2 differs: expected Some(\"operations 1\\n\"), got Some(\"operations 1\\r\\n\")\n",
            "line 17 differs: expected None, got Some(\"extra\\n\")\n\n"
        )
    );
    Ok(())
}

#[test]
fn missing_report_is_silent_and_names_the_missing_path() -> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;

    let output = report(dir.path(), &["--check"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    let path = dir.path().join("catalog/aws-models.report");
    let missing = std::fs::metadata(&path)
        .err()
        .ok_or("report unexpectedly present")?;
    assert_eq!(
        String::from_utf8(output.stderr)?,
        format!("{}: {missing}\n", path.display())
    );
    Ok(())
}

#[test]
fn malformed_later_model_never_prints_or_overwrites_partial_results()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;
    write_fixture(dir.path(), "models/z-last.json", "{")?;
    write_fixture(dir.path(), "catalog/aws-models.report", "preserve\n")?;

    let output = report(dir.path(), &["--write"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("catalog/aws-models.report"))?,
        "preserve\n"
    );
    assert_eq!(
        String::from_utf8(output.stderr)?,
        format!(
            "invalid JSON in {}: EOF while parsing an object at line 1 column 1\n",
            dir.path().join("models").join("z-last.json").display()
        )
    );
    Ok(())
}

#[test]
fn defaults_source_to_root_local_checkout() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    write_fixture(dir.path(), ".local/aws-models/models/service.json", MODEL)?;

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_catalog-tool"))
        .args(["models", "report", "--root"])
        .arg(dir.path())
        .output()?;
    success(&output, REPORT);
    Ok(())
}

#[test]
fn rejects_missing_unknown_duplicate_and_conflicting_arguments()
-> Result<(), Box<dyn std::error::Error>> {
    let cases: &[(&[&str], &str)] = &[
        (&["models"], "expected 'report' subcommand"),
        (&["models", "list"], "unexpected 'list'"),
        (&["models", "report", "--help"], "unexpected '--help'"),
        (
            &["models", "report", "--source"],
            "--source requires a value",
        ),
        (&["models", "report", "--root"], "--root requires a value"),
        (
            &["models", "report", "--source", "--write"],
            "--source requires a value",
        ),
        (
            &["models", "report", "--source", "x", "--source", "y"],
            "repeated or conflicting flag --source",
        ),
        (
            &["models", "report", "--root", "x", "--root", "y"],
            "repeated or conflicting flag --root",
        ),
        (
            &["models", "report", "--write", "--write"],
            "repeated or conflicting flag --write",
        ),
        (
            &["models", "report", "--check", "--check"],
            "repeated or conflicting flag --check",
        ),
        (
            &["models", "report", "--check", "--write"],
            "repeated or conflicting flag --write",
        ),
        (
            &["models", "report", "--write", "--check"],
            "repeated or conflicting flag --check",
        ),
    ];
    cases.iter().try_for_each(|(args, message)| {
        let output = tool(args)?;
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert_eq!(output.stdout, b"");
        assert!(String::from_utf8(output.stderr)?.starts_with(&format!("{message}; usage:\n")));
        Ok::<_, Box<dyn std::error::Error>>(())
    })
}
