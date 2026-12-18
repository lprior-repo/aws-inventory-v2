#[cfg(all(test, target_os = "linux"))]
use super::{
    DeliveryError, PublishedReport, publish_report, publication_decision::{
        PublicationDecision, classify_publication,
    }, test_faults::PublicationFailure, test_faults::with_publication_failure,
    write_view_summary,
};
#[cfg(all(test, target_os = "linux"))]
use crate::evidence::view::ViewBuilder;
#[cfg(all(test, target_os = "linux"))]
use crate::report::delivery::bounds::{BoundedReport, OutputLimits, PreparedReport};
#[cfg(all(test, target_os = "linux"))]
use std::fs;
#[cfg(all(test, target_os = "linux"))]
use std::io::{self, Read};
#[cfg(all(test, target_os = "linux"))]
use std::path::Path;

#[cfg(all(test, target_os = "linux"))]
const PREVIOUS: &[u8] = b"previous complete report";
#[cfg(all(test, target_os = "linux"))]
const EXPECTED: &[u8] = b"Assessment summary\nSections: 0\nStatus: unknown (no sections reported)\n";

#[cfg(all(test, target_os = "linux"))]
#[test]
fn publication_classifier_preserves_zero_bytes_and_distinguishes_uncertainty() {
    assert_eq!(
        classify_publication(false, 0, 0, false, false, false),
        PublicationDecision::StagingFailed,
    );
    assert_eq!(
        classify_publication(true, 0, 0, false, false, false),
        PublicationDecision::ReadyForReplacement,
    );
    assert_eq!(
        classify_publication(true, 3, 2, false, false, false),
        PublicationDecision::StagingFailed,
    );
    assert_eq!(
        classify_publication(true, 3, 3, true, false, false),
        PublicationDecision::ReplacementFailed,
    );
    assert_eq!(
        classify_publication(true, 3, 3, true, true, false),
        PublicationDecision::Indeterminate,
    );
    assert_eq!(
        classify_publication(true, 3, 3, true, true, true),
        PublicationDecision::Published,
    );
}

#[cfg(all(test, target_os = "linux"))]
fn has_no_temporary(directory: &Path) -> io::Result<bool> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(".inventory-report-") && name.ends_with(".tmp") {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(all(test, target_os = "linux"))]
fn receipt_bytes(receipt: &PublishedReport) -> Result<Vec<u8>, DeliveryError> {
    let mut file = receipt.open_file()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(DeliveryError::Io)?;
    Ok(bytes)
}

#[cfg(all(test, target_os = "linux"))]
fn empty_report() -> io::Result<PreparedReport> {
    let mut output = BoundedReport::new(OutputLimits::new(0, 1));
    output
        .reserve_file()
        .map_err(|error| io::Error::other(error.to_string()))?;
    output
        .finish_file()
        .map_err(|error| io::Error::other(error.to_string()))?;
    output
        .finish()
        .map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(all(test, target_os = "linux"))]
fn assert_failure_preserves_prior_and_recovers(failure: PublicationFailure) -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    fs::write(&destination, PREVIOUS)?;
    let view = ViewBuilder::new().finish();
    let failed = with_publication_failure(failure, || {
        write_view_summary(
            directory.path(),
            "summary.json",
            &view,
            OutputLimits::new(128, 1),
        )
    });
    assert!(matches!(failed, Err(DeliveryError::Io(_))));
    assert_eq!(fs::read(&destination)?, PREVIOUS);
    assert!(has_no_temporary(directory.path())?);
    let recovered = write_view_summary(
        directory.path(),
        "summary.json",
        &view,
        OutputLimits::new(128, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(fs::read(&destination)?, EXPECTED);
    assert_eq!(recovered.byte_len(), EXPECTED.len());
    assert_eq!(
        receipt_bytes(&recovered).map_err(|error| io::Error::other(error.to_string()))?,
        EXPECTED
    );
    assert!(has_no_temporary(directory.path())?);
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn partial_write_failure_keeps_prior_cleans_staging_and_recovers() -> io::Result<()> {
    assert_failure_preserves_prior_and_recovers(PublicationFailure::WriteAfter(7))
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn rename_failure_keeps_prior_cleans_staging_and_recovers() -> io::Result<()> {
    assert_failure_preserves_prior_and_recovers(PublicationFailure::Rename)
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn zero_byte_publication_recovers_after_pre_rename_failure() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    fs::write(&destination, PREVIOUS)?;
    let limits = OutputLimits::new(0, 1);
    let failed_report = empty_report()?;
    let failed = with_publication_failure(PublicationFailure::Rename, || {
        publish_report(directory.path(), "summary.json", failed_report, limits)
    });
    assert!(matches!(failed, Err(DeliveryError::Io(_))));
    assert_eq!(fs::read(&destination)?, PREVIOUS);
    assert!(has_no_temporary(directory.path())?);

    let recovered = publish_report(directory.path(), "summary.json", empty_report()?, limits)
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert!(fs::read(&destination)?.is_empty());
    assert_eq!(recovered.byte_len(), 0);
    assert!(receipt_bytes(&recovered)
        .map_err(|error| io::Error::other(error.to_string()))?
        .is_empty());
    assert!(has_no_temporary(directory.path())?);
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn approved_parent_replacement_after_rename_is_indeterminate() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    let parent = directory.path().join("quarterly");
    fs::create_dir(&parent)?;
    let moved_parent = directory.path().join("moved");
    let destination = parent.join("summary.json");
    let remote_target = remote.path().join("summary.json");
    fs::write(&destination, PREVIOUS)?;
    fs::write(&remote_target, b"remote sentinel")?;
    let approved = super::resolve_output_path(directory.path(), "quarterly/summary.json")
        .map_err(|error| io::Error::other(error.to_string()))?;
    let report = super::prepare_view_summary(
        &ViewBuilder::new().finish(),
        OutputLimits::new(128, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    let result = super::test_faults::with_parent_replacement_after_rename(
        parent.clone(),
        moved_parent.clone(),
        remote.path().to_path_buf(),
        || approved.publish(report, OutputLimits::new(128, 1)),
    );
    assert!(matches!(
        result,
        Err(DeliveryError::PublicationIndeterminate(_))
    ));
    assert_eq!(fs::read(moved_parent.join("summary.json"))?, EXPECTED);
    assert_eq!(fs::read(&remote_target)?, b"remote sentinel");
    assert!(has_no_temporary(&moved_parent)?);
    assert!(has_no_temporary(&parent)?);
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn directory_sync_failure_is_indeterminate_after_atomic_replace() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    fs::write(&destination, PREVIOUS)?;
    let view = ViewBuilder::new().finish();
    let result = with_publication_failure(PublicationFailure::DirectorySync, || {
        write_view_summary(
            directory.path(),
            "summary.json",
            &view,
            OutputLimits::new(128, 1),
        )
    });
    assert!(matches!(
        result,
        Err(DeliveryError::PublicationIndeterminate(_))
    ));
    assert_eq!(fs::read(&destination)?, EXPECTED);
    assert!(has_no_temporary(directory.path())?);
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn rename_failure_is_thread_local_and_one_shot() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let first = directory.path().join("first.json");
    let second = directory.path().join("second.json");
    fs::write(&first, PREVIOUS)?;
    fs::write(&second, PREVIOUS)?;
    let (other_thread_result, failed) = with_publication_failure(PublicationFailure::Rename, || {
        let child_directory = directory.path().to_path_buf();
        let child = std::thread::spawn(move || {
            let view = ViewBuilder::new().finish();
            write_view_summary(
                child_directory,
                "second.json",
                &view,
                OutputLimits::new(128, 1),
            )
            .map(|_| ())
            .map_err(|error| io::Error::other(error.to_string()))
        });
        let other_thread_result = match child.join() {
            Ok(result) => result,
            Err(_) => Err(io::Error::other("publication worker thread failed")),
        };
        let view = ViewBuilder::new().finish();
        let failed = write_view_summary(
            directory.path(),
            "first.json",
            &view,
            OutputLimits::new(128, 1),
        );
        (other_thread_result, failed)
    });
    other_thread_result?;
    assert!(matches!(failed, Err(DeliveryError::Io(_))));
    assert_eq!(fs::read(&first)?, PREVIOUS);
    assert_eq!(fs::read(&second)?, EXPECTED);
    assert!(has_no_temporary(directory.path())?);
    let recovered = write_view_summary(
        directory.path(),
        "first.json",
        &ViewBuilder::new().finish(),
        OutputLimits::new(128, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(fs::read(&first)?, EXPECTED);
    assert_eq!(recovered.byte_len(), EXPECTED.len());
    assert!(has_no_temporary(directory.path())?);
    Ok(())
}
