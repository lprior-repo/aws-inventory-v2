use super::{
    TestResult, fixture_for_partition, observed_identity, sealed_snapshot,
    sweep_snapshot_for_partition,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s01::SectionKind;
use inventory_assessment::snapshot::s02::{SweepCodecError, SweepSnapshot};
use inventory_assessment::snapshot::s07::{FrameValidationError, read_section};
use inventory_assessment::snapshot::s08::{PublishError, validate_snapshot};
use inventory_fleet_core::Partition;
use std::error::Error;
use std::fs;
use std::io;

fn aws_fixture(observed_at: i64, digest: [u8; 32]) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    fixture_for_partition(
        observed_at,
        digest,
        Partition::Aws,
        "us-east-1",
        "us-west-2",
        "arn:aws:s3:::bucket/",
        "arn:aws:s3:::bucket/child/",
    )
}

fn resealed_sweep_only_fixture(
    observed_at: i64,
    digest: [u8; 32],
    restricted_region: &str,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let (valid, directory_length) = aws_fixture(observed_at, digest)?;
    let identity = read_section(&valid, directory_length, SectionKind::Identity)?;
    let history = read_section(&valid, directory_length, SectionKind::History)?;
    let tags = read_section(&valid, directory_length, SectionKind::Tags)?;
    let edges = read_section(&valid, directory_length, SectionKind::Edges)?;
    let authority = read_section(&valid, directory_length, SectionKind::Authority)?;
    let mut sweep =
        sweep_snapshot_for_partition(observed_at, Partition::Aws, "us-east-1", "eu-west-1")?
            .to_bytes()?;
    let field = minicbor::to_vec("eu-west-1")?;
    let replacement = minicbor::to_vec(restricted_region)?;
    let mut positions = sweep
        .windows(field.len())
        .enumerate()
        .filter_map(|(offset, window)| (window == field).then_some(offset));
    let identity_offset = positions.next().ok_or("missing sweep region")?;
    let coverage_offset = positions.next().ok_or("missing coverage region")?;
    assert_eq!(positions.next(), None);
    for start in [coverage_offset, identity_offset] {
        sweep.splice(start..start + field.len(), replacement.iter().copied());
    }

    sealed_snapshot(&[
        (SectionKind::Identity, 1, identity.bytes),
        (SectionKind::Sweep, 2, &sweep),
        (SectionKind::History, 3, history.bytes),
        (SectionKind::Tags, 3, tags.bytes),
        (SectionKind::Edges, 2, edges.bytes),
        (SectionKind::Authority, 2, authority.bytes),
    ])
}

fn verify_aws_snapshot(
    stream: &[u8],
    directory_length: usize,
    digest: &[u8; 32],
    expected_regions: [&str; 2],
) -> TestResult {
    validate_snapshot(stream, directory_length)?;
    let identity_bytes = read_section(stream, directory_length, SectionKind::Identity)?.bytes;
    let observed = observed_identity(identity_bytes)?;
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: digest,
    };
    assert_eq!(expected.open(1, &observed, || true), Ok(true));

    let sweep_bytes = read_section(stream, directory_length, SectionKind::Sweep)?.bytes;
    let sweep = SweepSnapshot::decode(sweep_bytes)?;
    assert_eq!(sweep.identity().partition(), Partition::Aws);
    assert!(
        sweep
            .identity()
            .regions()
            .iter()
            .map(|region| region.as_str())
            .eq(expected_regions)
    );
    Ok(())
}

#[test]
fn resealed_aws_sweep_restricted_regions_cannot_replace_and_recover() -> TestResult {
    let digest = [0x47; 32];
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &digest,
    };
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");

    for restricted_region in ["eusc-de-east-1", "eu-isoe-west-1"] {
        let (baseline, baseline_length) = aws_fixture(200, digest)?;
        let (control, control_length) = resealed_sweep_only_fixture(300, digest, "eu-central-1")?;
        let (candidate, candidate_length) =
            resealed_sweep_only_fixture(300, digest, restricted_region)?;
        expected.publish(&destination, &baseline, baseline_length)?;
        verify_aws_snapshot(
            &fs::read(&destination)?,
            baseline_length,
            &digest,
            ["us-east-1", "us-west-2"],
        )?;

        for section in [
            SectionKind::Identity,
            SectionKind::History,
            SectionKind::Tags,
            SectionKind::Edges,
            SectionKind::Authority,
        ] {
            assert_eq!(
                read_section(&control, control_length, section)?.bytes,
                read_section(&candidate, candidate_length, section)?.bytes,
            );
        }
        expected.publish(&destination, &control, control_length)?;
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, control);
        verify_aws_snapshot(
            &reopened,
            control_length,
            &digest,
            ["eu-central-1", "us-east-1"],
        )?;

        let sweep = read_section(&candidate, candidate_length, SectionKind::Sweep)?;
        assert_eq!(
            SweepSnapshot::decode(sweep.bytes),
            Err(SweepCodecError::Invalid)
        );
        assert!(matches!(
            expected.publish(&destination, &candidate, candidate_length),
            Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
        ));
        let resolved_reopened = fs::read(&destination)?;
        assert_eq!(resolved_reopened, control);
        verify_aws_snapshot(
            &resolved_reopened,
            control_length,
            &digest,
            ["eu-central-1", "us-east-1"],
        )?;

        let (recovery, recovery_length) = aws_fixture(400, digest)?;
        expected.publish(&destination, &recovery, recovery_length)?;
        let resolved_reopened = fs::read(&destination)?;
        assert_eq!(resolved_reopened, recovery);
        verify_aws_snapshot(
            &resolved_reopened,
            recovery_length,
            &digest,
            ["us-east-1", "us-west-2"],
        )?;
    }
    Ok(())
}

#[test]
fn resealed_aws_sweep_restricted_baseline_is_rejected_until_removed() -> TestResult {
    let digest = [0x58; 32];
    let expected = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &digest,
    };
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");

    for restricted_region in ["eusc-de-east-1", "eu-isoe-west-1"] {
        let (malformed_baseline, _) = resealed_sweep_only_fixture(200, digest, restricted_region)?;
        let (recovery, recovery_length) = aws_fixture(300, digest)?;
        fs::write(&destination, &malformed_baseline)?;

        assert!(matches!(
            expected.publish(&destination, &recovery, recovery_length),
            Err(PublishError::BeforeRename(error))
                if error.kind() == io::ErrorKind::InvalidData
        ));
        assert_eq!(fs::read(&destination)?, malformed_baseline);

        fs::remove_file(&destination)?;
        expected.publish(&destination, &recovery, recovery_length)?;
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, recovery);
        verify_aws_snapshot(
            &reopened,
            recovery_length,
            &digest,
            ["us-east-1", "us-west-2"],
        )?;
    }
    Ok(())
}
