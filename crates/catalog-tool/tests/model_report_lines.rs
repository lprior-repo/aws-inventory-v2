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
fn check_detects_a_missing_final_newline() -> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;
    let changed = REPORT
        .strip_suffix('\n')
        .ok_or("fixture has no final newline")?;
    write_fixture(dir.path(), "catalog/aws-models.report", changed)?;

    let output = report(dir.path(), &["--check"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        concat!(
            "line 16 differs: expected Some(\"protocol aws.protocols#restJson1 1\\n\"), ",
            "got Some(\"protocol aws.protocols#restJson1 1\")\n\n"
        )
    );
    Ok(())
}

#[test]
fn check_reports_each_missing_line_not_only_a_line_count() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = fixture()?;
    let changed: String = REPORT.split_inclusive('\n').take(14).collect();
    write_fixture(dir.path(), "catalog/aws-models.report", &changed)?;

    let output = report(dir.path(), &["--check"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        concat!(
            "line 15 differs: expected Some(\"cbor_services 0\\n\"), got None\n",
            "line 16 differs: expected Some(\"protocol aws.protocols#restJson1 1\\n\"), got None\n\n"
        )
    );
    Ok(())
}

#[test]
fn sparse_oversized_file_fails_the_binary_before_output() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = fixture()?;
    let path = dir.path().join("models").join("z-oversized.json");
    std::fs::File::create(&path)?.set_len(67_108_865)?;

    let output = report(dir.path(), &[])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        format!("file exceeds 67108864 bytes: {}\n", path.display())
    );
    Ok(())
}

#[test]
fn malformed_models_fail_in_ascending_path_order() -> Result<(), Box<dyn std::error::Error>> {
    let dir = fixture()?;
    write_fixture(dir.path(), "models/z-last.json", "{")?;
    write_fixture(dir.path(), "models/a-first.json", "{")?;

    let output = report(dir.path(), &[])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        format!(
            "invalid JSON in {}: EOF while parsing an object at line 1 column 1\n",
            dir.path().join("models").join("a-first.json").display()
        )
    );
    Ok(())
}
