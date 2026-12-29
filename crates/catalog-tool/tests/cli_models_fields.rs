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

fn fields(root: &std::path::Path, flags: &[&str]) -> std::io::Result<std::process::Output> {
    std::process::Command::new(env!("CARGO_BIN_EXE_catalog-tool"))
        .args(["models", "fields", "--root"])
        .arg(root)
        .arg("--source")
        .arg(root)
        .args(flags)
        .output()
}

fn registry_path(root: &std::path::Path) -> std::path::PathBuf {
    root.join("catalog/field-ids.txt")
}

fn read_registry(root: &std::path::Path) -> std::io::Result<String> {
    std::fs::read_to_string(registry_path(root))
}

const MODEL_A: &str = r#"{"shapes":{
"n#S":{"type":"structure","members":{"Name":{},"Age":{}}},
"n#U":{"type":"union","members":{"Name":{},"Email":{}}}}}"#;
const MODEL_B: &str = r#"{"shapes":{
"n#S":{"type":"structure","members":{"Email":{}}}}}"#;
const ADDED: &str = r#"{"shapes":{
"n#S":{"type":"structure","members":{"Name":{},"Age":{},"Aardvark":{}}},
"n#U":{"type":"union","members":{"Name":{},"Email":{}}}}}"#;

fn field_fixture() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    write_fixture(root.path(), "models/a.json", MODEL_A)?;
    Ok(root)
}

fn failure(output: &std::process::Output, message: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(String::from_utf8_lossy(&output.stderr), message);
}

#[test]
fn bootstrap_deduplicates_structure_union_and_reversed_models()
-> Result<(), Box<dyn std::error::Error>> {
    let first = field_fixture()?;
    write_fixture(first.path(), "models/z.json", MODEL_B)?;
    let second = tempfile::tempdir()?;
    write_fixture(second.path(), "models/a.json", MODEL_B)?;
    write_fixture(second.path(), "models/z.json", MODEL_A)?;

    success_silent(&fields(first.path(), &["--write"])?);
    success_silent(&fields(second.path(), &["--write"])?);
    assert_eq!(read_registry(first.path())?, "Age\nEmail\nName\n");
    assert_eq!(read_registry(second.path())?, "Age\nEmail\nName\n");
    Ok(())
}

#[test]
fn second_write_preserves_bytes_and_modification_time() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    success_silent(&fields(root.path(), &["--write"])?);
    let file = std::fs::File::options()
        .write(true)
        .open(registry_path(root.path()))?;
    let old = std::time::UNIX_EPOCH
        .checked_add(std::time::Duration::from_secs(1))
        .ok_or("time")?;
    file.set_times(std::fs::FileTimes::new().set_modified(old))?;
    let before = file.metadata()?.modified()?;

    success_silent(&fields(root.path(), &["--write"])?);
    assert_eq!(read_registry(root.path())?, "Age\nEmail\nName\n");
    assert_eq!(
        std::fs::metadata(registry_path(root.path()))?.modified()?,
        before
    );
    success_silent(&fields(root.path(), &["--check"])?);
    Ok(())
}

#[test]
fn check_names_new_member_without_writing() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    success_silent(&fields(root.path(), &["--write"])?);
    write_fixture(root.path(), "models/a.json", ADDED)?;

    failure(
        &fields(root.path(), &["--check"])?,
        concat!(
            "1 member names are not in the registry, first: Aardvark; ",
            "run `catalog-tool models fields --write`\n"
        ),
    );
    assert_eq!(read_registry(root.path())?, "Age\nEmail\nName\n");
    assert!(!root.path().join("catalog/field-ids.txt.tmp").exists());
    Ok(())
}

#[test]
fn write_appends_earlier_name_and_subsequent_writes_preserve_history()
-> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    success_silent(&fields(root.path(), &["--write"])?);
    write_fixture(root.path(), "models/a.json", ADDED)?;

    success_silent(&fields(root.path(), &["--write"])?);
    assert_eq!(read_registry(root.path())?, "Age\nEmail\nName\nAardvark\n");
    success_silent(&fields(root.path(), &["--write"])?);
    success_silent(&fields(root.path(), &["--check"])?);
    Ok(())
}

#[test]
fn removing_member_retains_its_line_and_check_passes() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    success_silent(&fields(root.path(), &["--write"])?);
    write_fixture(root.path(), "models/a.json", MODEL_B)?;

    success_silent(&fields(root.path(), &["--write"])?);
    assert_eq!(read_registry(root.path())?, "Age\nEmail\nName\n");
    success_silent(&fields(root.path(), &["--check"])?);
    Ok(())
}

fn rejects_corruption(text: &str, message: &str) -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    write_fixture(root.path(), "catalog/field-ids.txt", text)?;
    ["--write", "--check"].into_iter().try_for_each(|mode| {
        failure(&fields(root.path(), &[mode])?, message);
        assert_eq!(std::fs::read(registry_path(root.path()))?, text.as_bytes());
        assert!(!root.path().join("catalog/field-ids.txt.tmp").exists());
        Ok::<_, Box<dyn std::error::Error>>(())
    })
}

#[test]
fn malformed_registry_never_changes_on_write_or_check() -> Result<(), Box<dyn std::error::Error>> {
    rejects_corruption(
        "Age\nAge\n",
        "duplicate member name on registry line 2: \"Age\"\n",
    )?;
    rejects_corruption("Age\nName", "registry is missing its final newline\n")?;
    rejects_corruption("Age\r\n", "carriage return on registry line 1\n")?;
    rejects_corruption(
        "bad-name\n",
        "invalid member name on registry line 1: \"bad-name\"\n",
    )?;
    rejects_corruption("Age\n\n", "invalid member name on registry line 2: \"\"\n")?;
    Ok(())
}

fn malformed_model_error(root: &std::path::Path) -> String {
    format!(
        "invalid JSON in {}: EOF while parsing an object at line 1 column 1\n",
        root.join("models").join("z-last.json").display()
    )
}

#[test]
fn malformed_later_model_creates_no_directory() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    write_fixture(root.path(), "models/z-last.json", "{")?;

    failure(
        &fields(root.path(), &["--write"])?,
        &malformed_model_error(root.path()),
    );
    assert!(!root.path().join("catalog").exists());
    Ok(())
}

#[test]
fn malformed_later_model_preserves_existing_bytes() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    write_fixture(root.path(), "catalog/field-ids.txt", "retired\n")?;
    write_fixture(root.path(), "models/z-last.json", "{")?;

    failure(
        &fields(root.path(), &["--write"])?,
        &malformed_model_error(root.path()),
    );
    assert_eq!(std::fs::read(registry_path(root.path()))?, b"retired\n");
    assert!(!root.path().join("catalog/field-ids.txt.tmp").exists());
    Ok(())
}

#[test]
fn missing_registry_is_io_failure_not_staleness() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    let path = registry_path(root.path());
    let missing = std::fs::metadata(&path)
        .err()
        .ok_or("registry unexpectedly present")?;
    let message = format!("{}: {missing}\n", path.display());
    failure(&fields(root.path(), &["--check"])?, &message);
    assert!(!root.path().join("catalog").exists());
    Ok(())
}

#[test]
fn conflicting_and_unknown_flags_fail_with_usage() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    let cases = [
        (
            &["--write", "--check"][..],
            "repeated or conflicting flag --check",
        ),
        (&["--bogus"][..], "unexpected '--bogus'"),
    ];
    cases.into_iter().try_for_each(|(flags, message)| {
        let output = fields(root.path(), flags)?;
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(output.stdout, b"");
        assert!(String::from_utf8(output.stderr)?.starts_with(&format!("{message}; usage:\n")));
        Ok::<_, Box<dyn std::error::Error>>(())
    })?;
    assert!(!root.path().join("catalog").exists());
    Ok(())
}

#[test]
fn missing_or_unknown_models_subcommand_fails_with_usage() -> Result<(), Box<dyn std::error::Error>>
{
    let cases = [
        (&["models"][..], "expected 'report' subcommand"),
        (&["models", "unknown"][..], "unexpected 'unknown'"),
    ];
    cases.into_iter().try_for_each(|(args, message)| {
        let output = tool(args)?;
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(output.stdout, b"");
        assert!(String::from_utf8(output.stderr)?.starts_with(&format!("{message}; usage:\n")));
        Ok::<_, Box<dyn std::error::Error>>(())
    })
}

#[test]
fn print_bootstraps_full_candidate_without_creating_files() -> Result<(), Box<dyn std::error::Error>>
{
    let root = field_fixture()?;
    success(&fields(root.path(), &[])?, "Age\nEmail\nName\n");
    assert!(!root.path().join("catalog").exists());
    Ok(())
}

#[test]
fn print_extends_existing_history_without_mutating_it() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    write_fixture(root.path(), "catalog/field-ids.txt", "Name\nRetired\nAge\n")?;

    success(&fields(root.path(), &[])?, "Name\nRetired\nAge\nEmail\n");
    assert_eq!(read_registry(root.path())?, "Name\nRetired\nAge\n");
    Ok(())
}

#[test]
fn generated_lines_have_exact_bidirectional_ids() -> Result<(), Box<dyn std::error::Error>> {
    let root = field_fixture()?;
    success_silent(&fields(root.path(), &["--write"])?);
    let registry = catalog_tool::smithy::Registry::parse(&read_registry(root.path())?)?;
    let first = inventory_core::record::FieldId::new(1)?;
    let last = inventory_core::record::FieldId::new(3)?;
    assert_eq!(registry.id("Age"), Some(first));
    assert_eq!(registry.id("Name"), Some(last));
    assert_eq!(registry.name(first), Some("Age"));
    assert_eq!(registry.name(last), Some("Name"));
    Ok(())
}
