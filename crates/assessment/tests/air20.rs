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
#![cfg(any(target_os = "linux", target_vendor = "apple"))]

use inventory_assessment::evidence::view::{
    ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::delivery::bounds::{OutputLimits, prepare_view_summary};
use inventory_assessment::report::delivery::path::{
    DeliveryError, PathError, PublishedReport, publish_report, resolve_output_path,
    write_view_summary,
};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

#[derive(Clone, Copy)]
enum ExpectedPathError {
    AbsolutePath,
    ParentTraversal,
    InvalidComponent,
    EmptyStem,
    DisallowedExtension,
}

fn has_expected_path_error(
    result: &Result<PublishedReport, DeliveryError>,
    expected: ExpectedPathError,
) -> bool {
    match expected {
        ExpectedPathError::AbsolutePath => {
            matches!(result, Err(DeliveryError::Path(PathError::AbsolutePath)))
        }
        ExpectedPathError::ParentTraversal => {
            matches!(result, Err(DeliveryError::Path(PathError::ParentTraversal)))
        }
        ExpectedPathError::InvalidComponent => matches!(
            result,
            Err(DeliveryError::Path(PathError::InvalidComponent))
        ),
        ExpectedPathError::EmptyStem => {
            matches!(result, Err(DeliveryError::Path(PathError::EmptyStem)))
        }
        ExpectedPathError::DisallowedExtension => matches!(
            result,
            Err(DeliveryError::Path(PathError::DisallowedExtension))
        ),
    }
}

fn add_recovered_section(builder: &mut ViewBuilder) -> bool {
    builder
        .add_section(SectionInput {
            id: "recovered",
            status: SectionStatus::Unknown,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 0,
        })
        .is_ok()
}

fn write_existing(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}

#[test]
fn consumer_publishes_bounded_report_then_rejects_traversal_without_file_changes() -> io::Result<()>
{
    let destination = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    fs::create_dir(destination.path().join("quarterly"))?;
    let output = destination.path().join("quarterly/executive.json");
    write_existing(&output, b"prior good report")?;
    let outside = remote.path().join("executive.json");
    write_existing(&outside, b"remote sentinel")?;

    let view = ViewBuilder::new().finish();
    let published = write_view_summary(
        destination.path(),
        "quarterly/executive.json",
        &view,
        OutputLimits::new(1024, 1),
    );
    let receipt = published
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(receipt.file_name(), "executive.json");
    assert_eq!(
        u64::try_from(receipt.byte_len()).map_err(|_| io::ErrorKind::InvalidData)?,
        fs::metadata(&output)?.len(),
    );
    let good = fs::read(&output)?;
    let mut opened = receipt.open_file().map_err(io::Error::other)?;
    let mut receipt_bytes = Vec::new();
    opened.read_to_end(&mut receipt_bytes)?;
    assert_eq!(receipt_bytes, good);
    assert!(good.starts_with(b"Assessment summary\n"));
    assert_eq!(
        fs::read_dir(destination.path().join("quarterly"))?.count(),
        1
    );
    let destination_entries = fs::read_dir(destination.path())?.count();
    let quarterly_entries = fs::read_dir(destination.path().join("quarterly"))?.count();

    let rejected = write_view_summary(
        destination.path(),
        "quarterly/../executive.json",
        &view,
        OutputLimits::new(1024, 1),
    );
    assert!(matches!(
        rejected,
        Err(DeliveryError::Path(PathError::ParentTraversal))
    ));
    assert_eq!(fs::read(&output)?, good);
    assert_eq!(fs::read(&outside)?, b"remote sentinel");
    assert_eq!(
        fs::read_dir(destination.path())?.count(),
        destination_entries
    );
    assert_eq!(
        fs::read_dir(destination.path().join("quarterly"))?.count(),
        quarterly_entries
    );
    let mut different = ViewBuilder::new();
    assert!(add_recovered_section(&mut different));
    let inner_different = different.finish();
    let recovered = write_view_summary(
        destination.path(),
        "quarterly/executive.json",
        &inner_different,
        OutputLimits::new(1024, 1),
    );
    let recovered_receipt = recovered
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(recovered_receipt.file_name(), "executive.json");
    assert_ne!(recovered_receipt.file_identity(), receipt.file_identity());
    let resolved_recovered = fs::read(&output)?;
    assert_ne!(resolved_recovered, good);
    assert_eq!(
        fs::read_dir(destination.path().join("quarterly"))?.count(),
        1
    );
    Ok(())
}

#[test]
fn shortest_allowed_stems_are_published_through_the_consumer() -> io::Result<()> {
    let destination = tempfile::tempdir()?;
    let view = ViewBuilder::new().finish();
    for requested in ["a.json", "a.csv"] {
        let published = write_view_summary(
            destination.path(),
            requested,
            &view,
            OutputLimits::new(1024, 1),
        );
        let expected = destination.path().join(requested);
        let receipt = published
            .as_ref()
            .map_err(|error| io::Error::other(error.to_string()))?;
        assert_eq!(
            receipt.file_name(),
            requested
                .rsplit('/')
                .next()
                .ok_or(io::ErrorKind::InvalidData)?
        );
        assert!(fs::read(expected)?.starts_with(b"Assessment summary\n"));
    }
    Ok(())
}

#[test]
fn invalid_extensions_empty_stems_absolute_and_windows_paths_are_rejected_without_changes()
-> io::Result<()> {
    let destination = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    let output = destination.path().join("summary.json");
    let remote_file = remote.path().join("sentinel.json");
    write_existing(&output, b"prior good")?;
    write_existing(&remote_file, b"remote sentinel")?;
    let view = ViewBuilder::new().finish();
    let accepted = write_view_summary(
        destination.path(),
        "summary.json",
        &view,
        OutputLimits::new(1024, 1),
    );
    let receipt = accepted
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(receipt.file_name(), "summary.json");
    let prior = fs::read(&output)?;
    for (requested, expected) in [
        ("report.exe", ExpectedPathError::DisallowedExtension),
        (".json", ExpectedPathError::EmptyStem),
        ("/tmp/report.json", ExpectedPathError::AbsolutePath),
        ("C:\\outside\\report.json", ExpectedPathError::AbsolutePath),
        (
            "quarterly\\..\\report.json",
            ExpectedPathError::ParentTraversal,
        ),
        (
            "quarterly\\CON\\report.json",
            ExpectedPathError::InvalidComponent,
        ),
        (
            "quarterly\\report.json",
            ExpectedPathError::InvalidComponent,
        ),
        (
            "quarterly//report.json",
            ExpectedPathError::InvalidComponent,
        ),
        (
            "reports/../summary.json",
            ExpectedPathError::ParentTraversal,
        ),
        ("CON/report.json", ExpectedPathError::InvalidComponent),
    ] {
        let result = write_view_summary(
            destination.path(),
            requested,
            &view,
            OutputLimits::new(1024, 1),
        );
        assert!(has_expected_path_error(&result, expected));
        assert_eq!(fs::read(&output)?, prior);
        assert_eq!(fs::read(&remote_file)?, b"remote sentinel");
        assert_eq!(fs::read_dir(destination.path())?.count(), 1);
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn approved_parent_handle_rejects_path_replacement_without_stale_success() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let destination = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    let approved_dir = destination.path().join("quarterly");
    fs::create_dir(&approved_dir)?;
    let remote_output = remote.path().join("executive.json");
    write_existing(&remote_output, b"remote sentinel")?;
    let approved = resolve_output_path(destination.path(), "quarterly/executive.json")
        .map_err(io::Error::other)?;
    fs::rename(&approved_dir, destination.path().join("moved"))?;
    symlink(remote.path(), &approved_dir)?;

    let report = prepare_view_summary(&ViewBuilder::new().finish(), OutputLimits::new(1024, 1))
        .map_err(|_| io::Error::other("bounded summary rejected"))?;
    let published = approved.publish(report, OutputLimits::new(1024, 1));
    assert!(matches!(
        published,
        Err(DeliveryError::Path(PathError::ApprovedParentChanged))
    ));
    assert_eq!(fs::read(&remote_output)?, b"remote sentinel");
    assert!(fs::read(destination.path().join("moved/executive.json")).is_err());
    assert_eq!(fs::read_dir(destination.path().join("moved"))?.count(), 0);

    let approved_again = resolve_output_path(destination.path(), "quarterly/executive.json");
    assert!(matches!(approved_again, Err(PathError::SymlinkComponent)));
    let mut recovered = ViewBuilder::new();
    assert!(add_recovered_section(&mut recovered));
    let inner_recovered = recovered.finish();
    let next_published = write_view_summary(
        destination.path().join("moved"),
        "executive.json",
        &inner_recovered,
        OutputLimits::new(1024, 1),
    );
    let receipt = next_published
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(receipt.file_name(), "executive.json");
    let output_metadata = fs::metadata(destination.path().join("moved/executive.json"))?;
    let parent_metadata = fs::metadata(destination.path().join("moved"))?;
    use std::os::unix::fs::MetadataExt;
    assert_eq!(receipt.parent_identity().device(), parent_metadata.dev());
    assert_eq!(receipt.parent_identity().inode(), parent_metadata.ino());
    assert_eq!(receipt.file_identity().device(), output_metadata.dev());
    assert_eq!(receipt.file_identity().inode(), output_metadata.ino());
    let mut opened = receipt.open_file().map_err(io::Error::other)?;
    let opened_metadata = opened.metadata()?;
    assert_eq!(receipt.file_identity().device(), opened_metadata.dev());
    assert_eq!(receipt.file_identity().inode(), opened_metadata.ino());
    let mut opened_bytes = Vec::new();
    opened.read_to_end(&mut opened_bytes)?;
    assert!(opened_bytes.starts_with(b"Assessment summary\n"));
    assert_eq!(
        fs::read(approved_dir.join("executive.json"))?,
        b"remote sentinel"
    );
    assert_eq!(fs::read(&remote_output)?, b"remote sentinel");
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn descendant_symlinks_are_rejected_without_touching_remote_files() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let destination = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    let remote_file = remote.path().join("report.json");
    write_existing(&remote_file, b"untouched")?;
    symlink(remote.path(), destination.path().join("linked-dir"))?;
    symlink(&remote_file, destination.path().join("report.json"))?;

    let view = ViewBuilder::new().finish();
    for requested in ["linked-dir/report.json", "report.json"] {
        let rejected = write_view_summary(
            destination.path(),
            requested,
            &view,
            OutputLimits::new(1024, 1),
        );
        assert!(matches!(
            rejected,
            Err(DeliveryError::Path(PathError::SymlinkComponent))
        ));
        assert_eq!(fs::read(&remote_file)?, b"untouched");
    }
    assert_eq!(fs::read_dir(destination.path())?.count(), 2);
    Ok(())
}

#[test]
fn exact_encoded_byte_limit_succeeds_and_one_byte_less_preserves_previous_output() -> io::Result<()>
{
    let destination = tempfile::tempdir()?;
    let output = destination.path().join("summary.json");
    write_existing(&output, b"previous good")?;
    let view = ViewBuilder::new().finish();
    let prepared = prepare_view_summary(&view, OutputLimits::new(1024, 1))
        .map_err(|_| io::Error::other("bounded summary rejected"))?;
    let expected_bytes = prepared.file(0).ok_or(io::ErrorKind::InvalidData)?.to_vec();
    let exact_bytes =
        u128::try_from(expected_bytes.len()).map_err(|_| io::ErrorKind::InvalidData)?;

    let accepted = publish_report(
        destination.path(),
        "summary.json",
        prepared,
        OutputLimits::new(exact_bytes, 1),
    );
    let receipt = accepted
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(receipt.file_name(), "summary.json");
    assert_eq!(receipt.byte_len(), expected_bytes.len());
    assert_eq!(fs::read(&output)?, expected_bytes);
    assert_eq!(fs::read_dir(destination.path())?.count(), 1);

    let below_exact = exact_bytes
        .checked_sub(1)
        .ok_or(io::ErrorKind::InvalidData)?;
    let rejected = write_view_summary(
        destination.path(),
        "summary.json",
        &view,
        OutputLimits::new(below_exact, 1),
    );
    assert!(matches!(rejected, Err(DeliveryError::Bounds(_))));
    assert_eq!(fs::read(&output)?, expected_bytes);

    let recovered = write_view_summary(
        destination.path(),
        "summary.json",
        &view,
        OutputLimits::new(exact_bytes, 1),
    );
    let recovered_receipt = recovered
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(recovered_receipt.file_name(), "summary.json");
    assert_ne!(recovered_receipt.file_identity(), receipt.file_identity());
    assert_eq!(fs::read(&output)?, expected_bytes);
    Ok(())
}

#[test]
fn output_limit_rejection_preserves_last_good_publication_and_recovery_succeeds() -> io::Result<()>
{
    let destination = tempfile::tempdir()?;
    let output = destination.path().join("summary.json");
    write_existing(&output, b"previous")?;
    let first_view = ViewBuilder::new().finish();
    let prepared = prepare_view_summary(&first_view, OutputLimits::new(1024, 1))
        .map_err(|_| io::Error::other("bounded summary rejected"))?;
    let expected_bytes = prepared.file(0).ok_or(io::ErrorKind::InvalidData)?.to_vec();
    let exact_limit =
        u128::try_from(expected_bytes.len()).map_err(|_| io::ErrorKind::InvalidData)?;
    let accepted = write_view_summary(
        destination.path(),
        "summary.json",
        &first_view,
        OutputLimits::new(exact_limit, 1),
    );
    let receipt = accepted
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(
        receipt.byte_len(),
        usize::try_from(exact_limit).map_err(|_| io::ErrorKind::InvalidData)?
    );
    let first = fs::read(&output)?;
    assert_eq!(first, expected_bytes);
    let below_exact = exact_limit
        .checked_sub(1)
        .ok_or(io::ErrorKind::InvalidData)?;
    let rejected = write_view_summary(
        destination.path(),
        "summary.json",
        &first_view,
        OutputLimits::new(below_exact, 1),
    );
    assert!(matches!(rejected, Err(DeliveryError::Bounds(_))));
    assert_eq!(fs::read(&output)?, first);

    let mut recovered = ViewBuilder::new();
    assert!(add_recovered_section(&mut recovered));
    let recovered_view = recovered.finish();
    let next_prepared = prepare_view_summary(&recovered_view, OutputLimits::new(1024, 1))
        .map_err(|_| io::Error::other("bounded recovery summary rejected"))?;
    let recovered_bytes = next_prepared
        .file(0)
        .ok_or(io::ErrorKind::InvalidData)?
        .to_vec();
    assert_ne!(recovered_bytes, first);
    let published = publish_report(
        destination.path(),
        "summary.json",
        next_prepared,
        OutputLimits::new(1024, 1),
    );
    let recovered_receipt = published
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?;
    assert_eq!(recovered_receipt.file_name(), "summary.json");
    assert_ne!(recovered_receipt.file_identity(), receipt.file_identity());
    let mut opened = recovered_receipt.open_file().map_err(io::Error::other)?;
    let mut opened_bytes = Vec::new();
    opened.read_to_end(&mut opened_bytes)?;
    assert_eq!(opened_bytes, recovered_bytes);
    assert_eq!(fs::read(&output)?, recovered_bytes);
    assert_ne!(fs::read(&output)?, first);
    Ok(())
}
