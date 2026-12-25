//! `publication_refusal`: what the publisher's errors mean to the caller.

#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests, as in the other command tests"
)]

use super::*;
use inventory_assessment::report::delivery::bounds::{BoundedReport, OutputLimits, PreparedReport};
use std::{error::Error, path::PathBuf};

type TestResult = Result<(), Box<dyn Error>>;
const LIMITS: OutputLimits = OutputLimits::new(1 << 10, 1);

fn prepared() -> Result<PreparedReport, Box<dyn Error>> {
    let mut output = BoundedReport::new(LIMITS);
    output.reserve_file()?;
    output.write_chunk(b"ours")?;
    output.finish_file()?;
    Ok(output.finish()?)
}

fn reason(result: Run<PathBuf>) -> Option<Reason> {
    match result {
        Ok(Err(refusal)) => Some(refusal.reason),
        _ => None,
    }
}

/// `NoOverwrite`: whatever kind of entry another process put at `--output`
/// during the run, the refusal is `output_exists` and the entry stays.
#[test]
#[cfg(unix)]
fn an_entry_created_during_the_run_is_output_exists_whatever_its_type() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("file.json"), b"theirs")?;
    std::fs::create_dir(path("dir.json"))?;
    std::os::unix::fs::symlink("file.json", path("link.json"))?;
    std::os::unix::fs::symlink("nowhere", path("dangling.json"))?;
    for name in ["file.json", "dir.json", "link.json", "dangling.json"] {
        let error = publish_report_new(directory.path(), name, prepared()?, LIMITS)
            .err()
            .ok_or("an existing entry was replaced")?;
        let detail = error.to_string();
        assert_eq!(
            reason(publication_refusal(error, &path(name))),
            Some(Reason::OutputExists),
            "{name}: {detail}"
        );
    }
    assert_eq!(std::fs::read(path("file.json"))?, b"theirs");
    assert_eq!(
        std::fs::read_link(path("dangling.json"))?,
        PathBuf::from("nowhere")
    );
    assert_eq!(std::fs::read_dir(directory.path())?.count(), 4);
    Ok(())
}

/// `NoTruncatedOutput`: output over its limit is a size refusal, not an
/// I/O failure.
#[test]
fn an_output_over_its_limit_is_output_too_large() -> TestResult {
    let mut output = BoundedReport::new(LIMITS);
    output.reserve_file()?;
    let error = output
        .write_chunk(&[b'x'; (1 << 10) + 1])
        .err()
        .ok_or("the limit was exceeded")?;
    let refused = publication_refusal(error.into(), Path::new("r.json"));
    assert_eq!(reason(refused), Some(Reason::OutputTooLarge));
    Ok(())
}

/// After the rename nothing is a refusal: the output may exist.
#[test]
fn an_unconfirmed_publication_is_neither_success_nor_refusal() {
    let result = publication_refusal(
        DeliveryError::PublicationIndeterminate(std::io::Error::other("fsync")),
        Path::new("r.json"),
    );
    assert!(result.is_err());
    let failed = publication_refusal(
        DeliveryError::Io(std::io::Error::other("disk full")),
        Path::new("r.json"),
    );
    assert_eq!(reason(failed), Some(Reason::IoFailed));
}
