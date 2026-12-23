//! `Clobber::Never` and the bundle publisher (specs/tla/client_report:
//! `NoOverwrite`, `AtomicOutput`, `StagingCleaned`).

#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::super::bounds::{BoundedReport, OutputLimits, PreparedReport};
use super::*;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const LIMITS: OutputLimits = OutputLimits::new(1 << 20, 8);

fn prepared(files: &[&[u8]]) -> Result<PreparedReport, Box<dyn Error>> {
    let mut output = BoundedReport::new(LIMITS);
    for bytes in files {
        output.reserve_file()?;
        output.write_chunk(bytes)?;
        output.finish_file()?;
    }
    Ok(output.finish()?)
}

/// Every entry of `directory`, sorted.
fn entries(directory: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut names = fs::read_dir(directory)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, io::Error>>()?;
    names.sort();
    Ok(names)
}

#[test]
fn new_report_never_replaces_an_existing_entry_and_leaves_no_staging() -> TestResult {
    let directory = tempfile::tempdir()?;
    let published = publish_report_new(directory.path(), "a.json", prepared(&[b"one"])?, LIMITS)?;
    assert_eq!(published.byte_len(), 3);
    assert_eq!(fs::read(directory.path().join("a.json"))?, b"one");
    let again = publish_report_new(directory.path(), "a.json", prepared(&[b"two"])?, LIMITS);
    assert!(
        matches!(again, Err(DeliveryError::TargetExists)),
        "{again:?}"
    );
    assert_eq!(fs::read(directory.path().join("a.json"))?, b"one");
    fs::create_dir(directory.path().join("d.json"))?;
    let over_dir = publish_report_new(directory.path(), "d.json", prepared(&[b"x"])?, LIMITS);
    // A non-file entry is refused when the path is resolved, before staging.
    assert!(
        matches!(over_dir, Err(DeliveryError::Path(PathError::NonFileTarget))),
        "{over_dir:?}"
    );
    assert_eq!(entries(directory.path())?, ["a.json", "d.json"]);
    // The existing replacing publisher is unchanged.
    publish_report(directory.path(), "a.json", prepared(&[b"three"])?, LIMITS)?;
    assert_eq!(fs::read(directory.path().join("a.json"))?, b"three");
    Ok(())
}

/// A killed run leaves its staging entry under the documented name, and the
/// next report into the same directory neither collides with it nor removes it.
#[test]
fn a_leftover_staging_file_does_not_block_the_next_report() -> TestResult {
    let directory = tempfile::tempdir()?;
    let leftover = staging_name("tmp")?;
    assert!(leftover.starts_with(".inventory-report-"), "{leftover}");
    fs::write(directory.path().join(&leftover), b"killed")?;
    publish_report_new(directory.path(), "a.json", prepared(&[b"one"])?, LIMITS)?;
    assert_eq!(entries(directory.path())?, [leftover.as_str(), "a.json"]);
    assert_eq!(fs::read(directory.path().join(&leftover))?, b"killed");
    Ok(())
}

#[test]
fn no_replace_rename_refuses_a_target_created_after_the_check() -> TestResult {
    let directory = tempfile::tempdir()?;
    let parent = open_approved_root(&fs::canonicalize(directory.path())?)?;
    fs::write(directory.path().join("staged"), b"ours")?;
    // Another process created the name between the check and the rename.
    fs::write(directory.path().join("out.pdf"), b"theirs")?;
    let renamed = rename_entry(&parent, "staged", "out.pdf", Clobber::Never);
    assert!(
        matches!(renamed, Err(DeliveryError::TargetExists)),
        "{renamed:?}"
    );
    assert_eq!(fs::read(directory.path().join("out.pdf"))?, b"theirs");
    rename_entry(&parent, "staged", "out.pdf", Clobber::Replace)?;
    assert_eq!(fs::read(directory.path().join("out.pdf"))?, b"ours");
    Ok(())
}

#[test]
fn bundle_appears_whole_with_its_files() -> TestResult {
    let directory = tempfile::tempdir()?;
    let report = prepared(&[b"a,b\r\n", b"key,value\n"])?;
    let published = publish_bundle_new(
        directory.path(),
        "client",
        &report,
        LIMITS,
        &["inventory.csv", "report.csv"],
    )?;
    assert_eq!(published.file_name(), "client");
    assert_eq!(published.byte_len(), 15);
    let bundle = directory.path().join("client");
    assert_eq!(entries(&bundle)?, ["inventory.csv", "report.csv"]);
    assert_eq!(fs::read(bundle.join("report.csv"))?, b"key,value\n");
    assert_eq!(entries(directory.path())?, ["client"]);
    let again = publish_bundle_new(
        directory.path(),
        "client",
        &report,
        LIMITS,
        &["inventory.csv", "report.csv"],
    );
    assert!(
        matches!(again, Err(DeliveryError::TargetExists)),
        "{again:?}"
    );
    assert_eq!(entries(directory.path())?, ["client"]);
    Ok(())
}

#[test]
fn bundle_refuses_bad_names_and_mismatched_plans_before_staging() -> TestResult {
    let directory = tempfile::tempdir()?;
    let report = prepared(&[b"a", b"b"])?;
    for (dir_name, names) in [
        ("../up", &["a.csv", "b.csv"][..]),
        ("a/b", &["a.csv", "b.csv"][..]),
        ("", &["a.csv", "b.csv"][..]),
        ("/abs", &["a.csv", "b.csv"][..]),
        ("ok", &["a.csv", "a.csv"][..]),
        ("ok", &["a.exe", "b.csv"][..]),
        ("ok", &["x/a.csv", "b.csv"][..]),
        ("ok", &["a.csv"][..]),
        ("ok", &["a.csv", "b.csv", "c.csv"][..]),
    ] {
        let refused = publish_bundle_new(directory.path(), dir_name, &report, LIMITS, names);
        assert!(refused.is_err(), "{dir_name} {names:?} was published");
    }
    assert!(entries(directory.path())?.is_empty());
    Ok(())
}

#[test]
fn failed_bundle_rename_removes_the_staging_directory() -> TestResult {
    let directory = tempfile::tempdir()?;
    let root = fs::canonicalize(directory.path())?;
    let parent = open_approved_root(&root)?;
    fs::create_dir(directory.path().join("taken"))?;
    let staged = staging_name("dir")?;
    rustix::fs::mkdirat(&parent, staged.as_str(), rustix::fs::Mode::RWXU)?;
    let names = ["a.csv", "b.csv"];
    let files: [&[u8]; 2] = [b"a", b"b"];
    let failed = stage_and_rename_bundle(&root, &parent, &staged, "taken", &names, &files);
    let error = match failed {
        Err(error) => remove_staged_bundle(&parent, &staged, &names, error),
        Ok(_) => return Err("the rename replaced an existing directory".into()),
    };
    assert!(matches!(error, DeliveryError::TargetExists), "{error:?}");
    assert_eq!(entries(directory.path())?, ["taken"]);
    assert!(entries(&directory.path().join("taken"))?.is_empty());
    Ok(())
}
