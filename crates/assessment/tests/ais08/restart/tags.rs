use super::super::directory_length;
use super::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagSource, TestResult,
    payload_list, read_payload_list, sealed_snapshot, typed_fixture, verify_restart,
};
use inventory_assessment::snapshot::s01::{SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s04::{TagCodecError, TagHistory};
use inventory_assessment::snapshot::s07::{FrameValidationError, ValidatedSnapshot, read_section};
use inventory_assessment::snapshot::s08::{PublishError, publish_snapshot};
use minicbor::Encoder;
use std::error::Error;
use std::fs;

fn complete_without_timestamp(observed_at: i64) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = Encoder::new(Vec::new());
    encoder
        .array(10)?
        .u8(1)?
        .str("123456789012")?
        .str("cn-north-1")?
        .str("aws::s3::bucket")?
        .str("bucket-2")?
        .u8(0)?
        .u8(1)?
        .i64(observed_at)?
        .null()?
        .array(0)?;
    Ok(encoder.into_writer())
}

fn tag_record_in_region(region: &str, observed_at: i64) -> Result<Vec<u8>, Box<dyn Error>> {
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(region)?,
        kind: Kind::parse("aws::s3::bucket")?,
        id: ResourceId::parse("bucket-2")?,
    };
    let record = TagHistory::new(
        resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        observed_at,
        Some(observed_at),
        Vec::new(),
    )?;
    Ok(record.to_bytes()?)
}

fn reseal_middle_record(
    stream: &[u8],
    header: usize,
    kind: SectionKind,
    invalid: &[u8],
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let encoded = stream
        .get(..header)
        .ok_or("fixture directory exceeds stream")?;
    let directory = SectionDirectory::decode(encoded, u64::try_from(stream.len())?)?;
    let snapshot = ValidatedSnapshot::validate(&directory, stream)?;
    let original = snapshot.section(kind).ok_or("missing record section")?;
    let [first, _, last] = read_payload_list(original.bytes)?;
    let replacement = payload_list(&[first, invalid, last])?;
    let sections: Vec<_> = snapshot
        .sections()
        .map(|section| {
            let bytes = if section.frame.kind == kind {
                replacement.as_slice()
            } else {
                section.bytes
            };
            (section.frame.kind, section.frame.count, bytes)
        })
        .collect();
    sealed_snapshot(&sections)
}

#[test]
fn conflicting_records_for_one_resource_cannot_replace_a_reopened_snapshot() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x83; 32];
    let (baseline, header) = typed_fixture(200, digest)?;
    publish_snapshot(&destination, &baseline, header)?;
    let (later, later_header) = typed_fixture(300, [0x84; 32])?;
    for kind in [SectionKind::History, SectionKind::Tags] {
        let source = read_section(&later, later_header, kind)?;
        let [_, _, conflict] = read_payload_list(source.bytes)?;
        let (invalid, length) = reseal_middle_record(&baseline, header, kind, conflict)?;
        let section = read_section(&invalid, length, kind)?;
        let [_, new, old] = read_payload_list(section.bytes)?;
        assert_ne!(new, old);
        assert!(matches!(
            publish_snapshot(&destination, &invalid, length),
            Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
        ));
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, baseline);
        verify_restart(&reopened, header, &digest, 200)?;
    }
    publish_snapshot(&destination, &later, later_header)?;
    verify_restart(&fs::read(destination)?, later_header, &[0x84; 32], 300)
}

#[test]
fn mismatched_region_tag_cannot_replace_reopened_aws_cn_snapshot() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x4a; 32];
    let observed_at = 200;
    let (baseline, header) = typed_fixture(observed_at, digest)?;
    publish_snapshot(&destination, &baseline, header)?;

    let mismatched = tag_record_in_region("us-east-1", observed_at)?;
    assert!(TagHistory::decode(&mismatched).is_ok());
    let (replacement, replacement_header) =
        reseal_middle_record(&baseline, header, SectionKind::Tags, &mismatched)?;
    let tags = read_section(&replacement, replacement_header, SectionKind::Tags)?;
    assert_eq!(tags.frame.count, 3);
    let [_, invalid, _] = read_payload_list(tags.bytes)?;
    assert!(TagHistory::decode(invalid).is_ok());
    let result = publish_snapshot(&destination, &replacement, replacement_header);
    assert!(
        matches!(
            &result,
            Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
        ),
        "unexpected publication result: {result:?}"
    );

    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    verify_restart(&reopened, header, &digest, observed_at)?;

    let (recovery, recovery_header) = typed_fixture(300, [0x84; 32])?;
    publish_snapshot(&destination, &recovery, recovery_header)?;
    let resolved_reopened = fs::read(&destination)?;
    assert_eq!(resolved_reopened, recovery);
    verify_restart(&resolved_reopened, recovery_header, &[0x84; 32], 300)
}

#[test]
fn resealed_complete_tags_without_timestamp_cannot_replace_reopened_typed_baseline() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x49; 32];
    let observed_at = 200;
    let (baseline, header) = typed_fixture(observed_at, digest)?;
    publish_snapshot(&destination, &baseline, header)?;
    let (replacement, replacement_header) = {
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, baseline);
        let resolved_header = directory_length(&reopened)?;
        verify_restart(&reopened, resolved_header, &digest, observed_at)?;
        reseal_middle_record(
            &reopened,
            resolved_header,
            SectionKind::Tags,
            &complete_without_timestamp(observed_at)?,
        )?
    };

    let tags = read_section(&replacement, replacement_header, SectionKind::Tags)?;
    assert_eq!(tags.frame.count, 3);
    let [_, invalid, _] = read_payload_list(tags.bytes)?;
    assert_eq!(
        TagHistory::decode(invalid),
        Err(TagCodecError::InvalidTimestamps)
    );
    let result = publish_snapshot(&destination, &replacement, replacement_header);
    assert!(
        matches!(
            &result,
            Err(PublishError::Invalid(FrameValidationError::InvalidPayload))
        ),
        "unexpected publication result: {result:?}"
    );

    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    verify_restart(
        &reopened,
        directory_length(&reopened)?,
        &digest,
        observed_at,
    )
}
