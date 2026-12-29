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

use catalog_tool::ReportMode;
use catalog_tool::smithy::{self, Error};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const ADDED: &str = r#"{"shapes":{
"n#Svc":{"type":"service"},
"n#Input":{"type":"structure","members":{"Shared":{},"Aardvark":{}}}}}"#;

fn registry_path(root: &Path) -> PathBuf {
    root.join("catalog/field-ids.txt")
}

fn registry_fixture() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let root = fixture()?;
    write_fixture(root.path(), "catalog/field-ids.txt", "Shared\n")?;
    Ok(root)
}

fn fields(root: &Path, mode: &str) -> std::io::Result<std::process::Output> {
    std::process::Command::new(env!("CARGO_BIN_EXE_catalog-tool"))
        .args(["models", "fields", "--root"])
        .arg(root)
        .arg("--source")
        .arg(root)
        .arg(mode)
        .output()
}

fn set_old_modified(root: &Path) -> std::io::Result<SystemTime> {
    let file = std::fs::File::options()
        .write(true)
        .open(registry_path(root))?;
    let old = std::time::UNIX_EPOCH
        .checked_add(std::time::Duration::from_secs(1))
        .ok_or_else(|| std::io::Error::other("old modification time overflow"))?;
    file.set_times(std::fs::FileTimes::new().set_modified(old))?;
    file.metadata()?.modified()
}

fn assert_unchanged(root: &Path, before: SystemTime) -> std::io::Result<()> {
    assert_eq!(std::fs::read(registry_path(root))?, b"Shared\n");
    assert_eq!(std::fs::metadata(registry_path(root))?.modified()?, before);
    Ok(())
}

#[test]
fn write_replaces_registry_without_mutating_its_old_hard_link()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    let previous = root.path().join("previous-registry.txt");
    std::fs::hard_link(registry_path(root.path()), &previous)?;
    write_fixture(root.path(), "models/added.json", ADDED)?;

    success_silent(&fields(root.path(), "--write")?);
    assert_eq!(
        std::fs::read(registry_path(root.path()))?,
        b"Shared\nAardvark\n"
    );
    assert_eq!(std::fs::read(previous)?, b"Shared\n");
    Ok(())
}

#[test]
fn successful_check_preserves_registry_bytes_and_modification_time()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    let before = set_old_modified(root.path())?;

    success_silent(&fields(root.path(), "--check")?);
    assert_unchanged(root.path(), before)?;
    Ok(())
}

#[test]
fn stale_check_preserves_registry_bytes_and_modification_time()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    write_fixture(root.path(), "models/added.json", ADDED)?;
    let before = set_old_modified(root.path())?;

    let output = fields(root.path(), "--check")?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        concat!(
            "1 member names are not in the registry, first: Aardvark; ",
            "run `catalog-tool models fields --write`\n"
        )
    );
    assert_unchanged(root.path(), before)?;
    Ok(())
}

#[test]
fn library_check_returns_typed_stale_path_count_and_first_name()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    write_fixture(root.path(), "models/added.json", ADDED)?;

    let result = smithy::fields(root.path(), root.path(), ReportMode::Check);
    let Err(Error::RegistryStale {
        path,
        new_names,
        first,
    }) = result
    else {
        return Err(format!("expected RegistryStale, got {result:?}").into());
    };
    assert_eq!(path, root.path().join("catalog/field-ids.txt"));
    assert_eq!(new_names, 1);
    assert_eq!(first, "Aardvark");
    Ok(())
}

fn assert_write_in_progress(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let output = fields(root, "--write")?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8(output.stderr)?,
        format!(
            "{}: another run is writing or a previous run crashed; remove the temporary file\n",
            root.join("catalog/field-ids.txt.tmp").display()
        )
    );
    assert_eq!(std::fs::read(registry_path(root))?, b"Shared\n");
    Ok(())
}

#[test]
fn existing_temporary_file_rejects_write_without_touching_registry_or_lock()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    write_fixture(root.path(), "catalog/field-ids.txt.tmp", "other writer\n")?;

    assert_write_in_progress(root.path())?;
    assert_eq!(
        std::fs::read(root.path().join("catalog/field-ids.txt.tmp"))?,
        b"other writer\n"
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn temporary_symlink_rejects_write_without_truncating_live_registry()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    write_fixture(root.path(), "models/added.json", ADDED)?;
    let temporary = root.path().join("catalog/field-ids.txt.tmp");
    std::os::unix::fs::symlink(registry_path(root.path()), &temporary)?;

    assert_write_in_progress(root.path())?;
    assert_eq!(std::fs::read_link(temporary)?, registry_path(root.path()));
    Ok(())
}

#[test]
fn oversized_registry_is_rejected_before_parsing_and_creates_no_temporary_file()
-> Result<(), Box<dyn std::error::Error>> {
    let root = registry_fixture()?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(registry_path(root.path()))?
        .set_len(16_777_217)?;

    let result = smithy::fields(root.path(), root.path(), ReportMode::Write);
    let Err(Error::RegistryTooLarge { path, limit }) = result else {
        return Err(format!("expected RegistryTooLarge, got {result:?}").into());
    };
    assert_eq!(path, root.path().join("catalog/field-ids.txt"));
    assert_eq!(limit, 16_777_216);
    assert_eq!(std::fs::metadata(path)?.len(), 16_777_217);
    assert!(!root.path().join("catalog/field-ids.txt.tmp").exists());
    Ok(())
}

fn assert_registry_open_failure(
    root: &Path,
    flags: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_catalog-tool"))
        .args(["models", "fields", "--root"])
        .arg(root)
        .arg("--source")
        .arg(root)
        .args(flags)
        .output()?;
    let path = registry_path(root);
    let unreadable = std::fs::read(&path)
        .err()
        .ok_or("registry path unexpectedly readable")?;
    let expected = format!("{}: {unreadable}\n", path.display());
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(String::from_utf8(output.stderr)?, expected);
    Ok(())
}

#[test]
fn non_directory_catalog_fails_print_and_write_without_bootstrapping()
-> Result<(), Box<dyn std::error::Error>> {
    let root = fixture()?;
    write_fixture(root.path(), "catalog", "not a directory\n")?;

    [&[][..], &["--write"][..]]
        .into_iter()
        .try_for_each(|flags| assert_registry_open_failure(root.path(), flags))?;
    assert_eq!(
        std::fs::read(root.path().join("catalog"))?,
        b"not a directory\n"
    );
    Ok(())
}
