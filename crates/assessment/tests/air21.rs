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
#![forbid(unsafe_code)]

use inventory_assessment::evidence::view::{AssessmentView, ViewBuilder};
use inventory_assessment::report::delivery::bounds::{
    BoundedReport, OutputLimits, prepare_view_summary,
};
use inventory_assessment::report::delivery::path::{
    DeliveryError, PathError, PublishedReport, publish_report, resolve_output_path,
    write_view_summary,
};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

fn empty_view() -> AssessmentView<'static> {
    ViewBuilder::new().finish()
}

fn expected_summary() -> &'static [u8] {
    b"Assessment summary\nSections: 0\nStatus: unknown (no sections reported)\n"
}

fn assert_no_staged_report(directory: &Path) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let resolved_entry = entry?;
        let name = resolved_entry.file_name();
        let inner_name = name.to_string_lossy();
        assert!(
            !(inner_name.starts_with(".inventory-report-") && inner_name.ends_with(".tmp")),
            "stale report staging file remains"
        );
    }
    Ok(())
}

fn receipt_bytes(receipt: &PublishedReport) -> Result<Vec<u8>, DeliveryError> {
    let mut file = receipt.open_file()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| DeliveryError::Io(error))?;
    Ok(bytes)
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn report_consumer_rejects_traversal_after_success_and_recovers_exactly() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let parent = directory.path().join("quarterly");
    fs::create_dir(&parent)?;
    let destination = parent.join("summary.JSON");
    fs::write(&destination, b"previous complete report")?;
    let view = empty_view();

    let first = write_view_summary(
        directory.path(),
        "quarterly/summary.JSON",
        &view,
        OutputLimits::new(128, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(fs::read(&destination)?, expected_summary());
    assert_eq!(
        receipt_bytes(&first).map_err(|error| io::Error::other(error.to_string()))?,
        expected_summary()
    );
    assert_no_staged_report(&parent)?;

    let rejected = write_view_summary(
        directory.path(),
        "quarterly/../summary.JSON",
        &view,
        OutputLimits::new(128, 1),
    );
    assert!(matches!(
        rejected,
        Err(DeliveryError::Path(PathError::ParentTraversal))
    ));
    assert_eq!(fs::read(&destination)?, expected_summary());
    assert_no_staged_report(&parent)?;

    let precedence = write_view_summary(
        directory.path(),
        "quarterly/../summary.exe",
        &view,
        OutputLimits::new(128, 1),
    );
    assert!(matches!(
        precedence,
        Err(DeliveryError::Path(PathError::ParentTraversal))
    ));
    assert_eq!(fs::read(&destination)?, expected_summary());
    assert_no_staged_report(&parent)?;

    let recovered = write_view_summary(
        directory.path(),
        "quarterly/summary.JSON",
        &view,
        OutputLimits::new(128, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    assert_ne!(recovered.file_identity(), first.file_identity());
    assert_eq!(fs::read(&destination)?, expected_summary());
    assert_eq!(
        receipt_bytes(&recovered).map_err(|error| io::Error::other(error.to_string()))?,
        expected_summary()
    );
    assert_no_staged_report(&parent)?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn public_report_consumer_replaces_prior_with_exact_output_and_no_temporary() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    fs::write(&destination, b"previous complete report")?;

    let receipt = write_view_summary(
        directory.path(),
        "summary.json",
        &empty_view(),
        OutputLimits::new(128, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;

    assert_eq!(fs::read(&destination)?, expected_summary());
    assert_eq!(receipt.byte_len(), expected_summary().len());
    assert_eq!(
        receipt_bytes(&receipt).map_err(|error| io::Error::other(error.to_string()))?,
        expected_summary()
    );
    assert_no_staged_report(directory.path())?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn bounded_publication_rejection_keeps_last_good_and_allows_recovery() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    fs::write(&destination, b"previous complete report")?;

    let rejected = write_view_summary(
        directory.path(),
        "summary.json",
        &empty_view(),
        OutputLimits::new(69, 1),
    );
    assert!(matches!(rejected, Err(DeliveryError::Bounds(_))));
    assert_eq!(fs::read(&destination)?, b"previous complete report");
    assert_no_staged_report(directory.path())?;

    let recovered = write_view_summary(
        directory.path(),
        "summary.json",
        &empty_view(),
        OutputLimits::new(70, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(fs::read(&destination)?, expected_summary());
    assert_eq!(recovered.byte_len(), expected_summary().len());
    assert_no_staged_report(directory.path())?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn public_report_consumer_atomically_replaces_with_zero_bytes() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    fs::write(&destination, b"previous complete report")?;
    let mut output = BoundedReport::new(OutputLimits::new(0, 1));
    output
        .reserve_file()
        .map_err(|error| io::Error::other(error.to_string()))?;
    output
        .finish_file()
        .map_err(|error| io::Error::other(error.to_string()))?;
    let prepared = output
        .finish()
        .map_err(|error| io::Error::other(error.to_string()))?;

    let receipt = publish_report(
        directory.path(),
        "summary.json",
        prepared,
        OutputLimits::new(0, 1),
    )
    .map_err(|error| io::Error::other(error.to_string()))?;

    assert!(fs::read(&destination)?.is_empty());
    assert_eq!(receipt.byte_len(), 0);
    assert!(
        receipt_bytes(&receipt)
            .map_err(|error| io::Error::other(error.to_string()))?
            .is_empty()
    );
    assert_no_staged_report(directory.path())?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn approved_target_replaced_by_symlink_never_redirects_report_output() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    let destination = directory.path().join("summary.json");
    let remote_target = remote.path().join("summary.json");
    fs::write(&destination, b"prior destination")?;
    fs::write(&remote_target, b"remote sentinel")?;
    let approved = resolve_output_path(directory.path(), "summary.json")
        .map_err(|error| io::Error::other(error.to_string()))?;
    fs::remove_file(&destination)?;
    symlink(&remote_target, &destination)?;
    let prepared = prepare_view_summary(&empty_view(), OutputLimits::new(128, 1))
        .map_err(|error| io::Error::other(error.to_string()))?;

    let result = approved.publish(prepared, OutputLimits::new(128, 1));

    assert!(matches!(
        result,
        Err(DeliveryError::Path(PathError::NonFileTarget))
    ));
    assert_eq!(fs::read(&remote_target)?, b"remote sentinel");
    assert_no_staged_report(directory.path())?;
    Ok(())
}
