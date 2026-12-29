#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::super::bounds::{BoundedReport, OutputLimits, PreparedReport};
use super::*;
use std::error::Error;
use std::os::unix::fs::symlink;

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
    assert!(
        matches!(over_dir, Err(DeliveryError::Path(PathError::NonFileTarget))),
        "{over_dir:?}"
    );
    assert_eq!(entries(directory.path())?, ["a.json", "d.json"]);
    publish_report(directory.path(), "a.json", prepared(&[b"three"])?, LIMITS)?;
    assert_eq!(fs::read(directory.path().join("a.json"))?, b"three");
    Ok(())
}

#[test]
fn an_entry_name_is_one_safe_component() {
    for name in ["client", "report.json", "a b", "é.pdf", "console"] {
        assert!(entry_name_valid(name), "{name:?}");
    }
    for name in [
        "",
        ".",
        "..",
        "/abs",
        "a/b",
        "a\\b",
        "a:b",
        "a?",
        "a\nb",
        "nul",
        "com1.json",
        "x.",
        "x ",
    ] {
        assert!(!entry_name_valid(name), "{name:?}");
    }
}

#[test]
fn a_target_swapped_after_the_rename_is_not_confirmed() -> TestResult {
    let regular = rustix::fs::FileType::RegularFile;
    let directory = tempfile::tempdir()?;
    let root = fs::canonicalize(directory.path())?.join("out");
    fs::create_dir(&root)?;
    let parent = open_approved_root(&root)?;
    fs::write(root.join("a.json"), b"ours")?;
    let ours = file_identity(&File::open(root.join("a.json"))?)?;
    finish_publication(&root, &parent, "a.json", ours, regular)?;

    fs::rename(root.join("a.json"), root.join("moved.json"))?;
    let missing = finish_publication(&root, &parent, "a.json", ours, regular);
    assert!(
        matches!(missing, Err(DeliveryError::PublicationIndeterminate(_))),
        "{missing:?}"
    );
    fs::write(root.join("a.json"), b"theirs")?;
    let swapped = finish_publication(&root, &parent, "a.json", ours, regular);
    assert!(
        matches!(swapped, Err(DeliveryError::PublicationIndeterminate(_))),
        "{swapped:?}"
    );

    fs::rename(root.join("moved.json"), root.join("a.json"))?;
    fs::rename(&root, directory.path().join("old"))?;
    fs::create_dir(&root)?;
    let other_parent = finish_publication(&root, &parent, "a.json", ours, regular);
    assert!(
        matches!(
            other_parent,
            Err(DeliveryError::PublicationIndeterminate(_))
        ),
        "{other_parent:?}"
    );
    Ok(())
}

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
fn resolution_rejects_live_and_dangling_symlinks() -> TestResult {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    fs::create_dir(root.join("real"))?;
    fs::write(root.join("real/existing.json"), b"existing")?;
    symlink("real", root.join("linked"))?;
    symlink("missing", root.join("dangling-parent"))?;
    symlink("missing.json", root.join("dangling.json"))?;
    symlink("real/existing.json", root.join("linked-file.json"))?;

    for requested in ["linked/report.json", "dangling-parent/report.json"] {
        let result = resolve_output_path(root, requested);
        assert!(
            matches!(result, Err(PathError::SymlinkComponent)),
            "{requested}: {result:?}"
        );
    }
    for requested in ["dangling.json", "linked-file.json"] {
        let result = resolve_output_path(root, requested);
        assert!(
            matches!(result, Err(PathError::SymlinkComponent)),
            "{requested}: {result:?}"
        );
    }
    assert_eq!(fs::read(root.join("real/existing.json"))?, b"existing");
    Ok(())
}

#[test]
fn publication_refuses_a_parent_renamed_after_approval() -> TestResult {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("root");
    fs::create_dir(&root)?;
    let approved = resolve_output_path(&root, "report.json")?;
    let moved = directory.path().join("moved");
    fs::rename(&root, &moved)?;
    fs::create_dir(&root)?;

    let result = approved.publish(prepared(&[b"report"])?, LIMITS);
    assert!(matches!(
        result,
        Err(DeliveryError::Path(PathError::ApprovedParentChanged))
    ));
    assert!(entries(&root)?.is_empty());
    assert!(entries(&moved)?.is_empty());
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
    for names in [["a.csv", "a.csv"], ["x/a.csv", "b.csv"]] {
        let refused = publish_bundle_new(directory.path(), "ok", &report, LIMITS, &names);
        assert!(
            matches!(
                refused,
                Err(DeliveryError::Path(PathError::InvalidComponent))
            ),
            "{names:?}"
        );
    }
    assert!(entries(directory.path())?.is_empty());
    Ok(())
}

#[test]
fn staging_refuses_a_file_it_did_not_create() -> TestResult {
    let directory = tempfile::tempdir()?;
    let root = fs::canonicalize(directory.path())?;
    let parent = open_approved_root(&root)?;
    fs::create_dir(root.join("staged"))?;
    fs::write(root.join("staged/a.csv"), b"theirs")?;
    let files: [&[u8]; 1] = [b"ours"];
    let refused = stage_and_rename_bundle(&root, &parent, "staged", "out", &["a.csv"], &files);
    assert!(
        matches!(&refused, Err(DeliveryError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists),
        "{refused:?}"
    );
    assert_eq!(fs::read(root.join("staged/a.csv"))?, b"theirs");
    assert!(!root.join("out").exists());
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
