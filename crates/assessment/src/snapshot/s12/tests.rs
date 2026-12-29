use super::{
    PublishDecision, Refusal, Section, SectionOutcome, SnapshotSections, decide_publication,
};

const fn verified(rows: u64) -> SectionOutcome {
    SectionOutcome::Verified {
        sql_rows: rows,
        reopened_rows: rows,
    }
}

const fn all_verified() -> SnapshotSections {
    SnapshotSections {
        inventory_keys: verified(3),
        tag_coverage: verified(0),
        authority: verified(2),
        scope: verified(1),
        edge: verified(5),
        retirement: verified(0),
        durability: verified(1),
    }
}

#[test]
fn all_sections_verified_replaces_the_file() {
    assert_eq!(
        decide_publication(&all_verified()),
        PublishDecision::ReplaceFile
    );
}

#[test]
fn verified_zero_rows_still_publish_every_section() {
    let sections = SnapshotSections {
        edge: verified(0),
        retirement: verified(0),
        ..all_verified()
    };
    assert_eq!(decide_publication(&sections), PublishDecision::ReplaceFile);
}

#[test]
fn unknown_section_keeps_previous_file_and_is_not_a_zero() {
    let sections = SnapshotSections {
        edge: SectionOutcome::Unknown,
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionUnverified(Section::Edge))
    );
}

#[test]
fn failed_section_keeps_previous_file() {
    let sections = SnapshotSections {
        durability: SectionOutcome::Failed,
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionFailed(Section::Durability))
    );
}

#[test]
fn reopen_mismatch_keeps_previous_file_with_both_counts() {
    let sections = SnapshotSections {
        inventory_keys: SectionOutcome::Verified {
            sql_rows: 4,
            reopened_rows: 3,
        },
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::ReopenMismatch {
            section: Section::InventoryKeys,
            sql_rows: 4,
            reopened_rows: 3,
        })
    );
}

#[test]
fn earliest_section_in_contract_order_is_reported() {
    let sections = SnapshotSections {
        tag_coverage: SectionOutcome::Failed,
        scope: SectionOutcome::Unknown,
        retirement: SectionOutcome::Failed,
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionFailed(Section::TagCoverage))
    );
}

#[test]
fn failure_wins_over_later_unknown_and_mismatch() {
    let sections = SnapshotSections {
        authority: SectionOutcome::Failed,
        edge: SectionOutcome::Verified {
            sql_rows: 2,
            reopened_rows: 1,
        },
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionFailed(Section::Authority))
    );
}

use super::super::SnapshotIdentity;
use super::super::s01::SectionKind;
use super::super::s02::{
    SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use super::super::s05::ReferenceSection;
use super::super::s06::AuthoritySnapshot;
use super::{
    ALL_SECTIONS, ComposeError as Err_, SectionRead as Read_, SectionSource as Source_,
    compose_and_publish,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ServiceId,
};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::error::Error;
use std::fs;

#[test]
fn every_section_maps_to_a_distinct_s01_kind() {
    let mut kinds: Vec<SectionKind> = ALL_SECTIONS.iter().map(|section| section.kind()).collect();
    kinds.sort_by_key(|kind| kind.byte());
    kinds.dedup();
    assert_eq!(kinds.len(), ALL_SECTIONS.len());
    assert!(!kinds.contains(&SectionKind::Reserved));
}

fn identity_payload(digest: &[u8; 32]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(3)?.u8(1)?.u8(1)?.bytes(digest)?;
    Ok(encoder.into_writer())
}

fn sweep_payload(id: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::AwsCn,
        accounts: vec![AccountId::parse("111111111111")?],
        regions: vec![Region::parse("cn-north-1")?],
        services: vec![ServiceId::parse("s3")?],
        operations: vec![OperationId::parse("ListBuckets")?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(10)?,
        finished_at: EpochMillis::new(11)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse(id)?,
    })?;
    Ok(SweepSnapshot::new(identity, Vec::new())?.to_bytes()?)
}

fn payload(section: Section, digest: &[u8; 32]) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(match section {
        Section::InventoryKeys => {
            let mut encoder = minicbor::Encoder::new(Vec::new());
            encoder.array(2)?.bool(false)?.array(0)?;
            encoder.into_writer()
        }
        Section::TagCoverage | Section::Retirement => vec![0x80],
        Section::Authority => AuthoritySnapshot {
            resource_count: 0,
            scopes: Vec::new(),
            parent_links: Vec::new(),
            retirement_members: Vec::new(),
        }
        .encode()?,
        Section::Scope => sweep_payload("sweep-1")?,
        Section::Edge => ReferenceSection::new(Vec::new())?.encode_to_vec()?,
        Section::Durability => identity_payload(digest)?,
    })
}

#[derive(Default)]
struct Fake(HashMap<Section, Read_>);

impl Fake {
    fn verified(
        &mut self,
        section: Section,
        digest: &[u8; 32],
        rows: u64,
    ) -> Result<(), Box<dyn Error>> {
        self.0.insert(
            section,
            Read_::Read {
                payload: payload(section, digest)?,
                sql_rows: rows,
                reopened_rows: rows,
            },
        );
        Ok(())
    }
}

impl Source_ for Fake {
    fn read(&mut self, section: Section) -> Read_ {
        self.0.remove(&section).unwrap_or(Read_::Unknown)
    }
}

fn fully_verified(digest: &[u8; 32]) -> Result<Fake, Box<dyn Error>> {
    let mut fake = Fake::default();
    for section in ALL_SECTIONS {
        let rows = u64::from(section == Section::Durability);
        fake.verified(section, digest, rows)?;
    }
    Ok(fake)
}

fn identity(digest: &[u8; 32]) -> SnapshotIdentity<'_> {
    SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: digest,
    }
}

fn digest() -> [u8; 32] {
    Sha256::digest(b"catalog").into()
}

#[test]
fn verified_zero_rows_reach_the_platform_publication_boundary() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let digest = digest();
    let destination = directory.path().join("a.snap");
    let mut source = fully_verified(&digest)?;
    let result = compose_and_publish(&identity(&digest), &destination, &mut source);
    if cfg!(any(target_os = "linux", target_vendor = "apple", windows)) {
        result.map_err(debug_err)?;
        ensure(destination.is_file())?;
    } else {
        assert!(
            matches!(result, Err(Err_::Publish(super::PublishError::BeforeRename(error))) if error.kind() == std::io::ErrorKind::Unsupported)
        );
        assert!(!destination.exists());
        assert_eq!(fs::read_dir(directory.path())?.count(), 0);
    }
    Ok(())
}

#[test]
fn refused_section_leaves_previous_file_untouched() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let digest = digest();
    let destination = directory.path().join("a.snap");
    if cfg!(any(target_os = "linux", target_vendor = "apple", windows)) {
        compose_and_publish(
            &identity(&digest),
            &destination,
            &mut fully_verified(&digest)?,
        )
        .map_err(debug_err)?;
    } else {
        let mut payloads = Vec::new();
        for section in ALL_SECTIONS {
            payloads.push((
                section.kind(),
                u32::from(section == Section::Durability),
                payload(section, &digest)?,
            ));
        }
        fs::write(&destination, super::seal(&payloads)?.0)?;
    }
    let before = fs::read(&destination)?;

    let mut failed = fully_verified(&digest)?;
    failed.0.insert(Section::Scope, Read_::Failed);
    ensure(matches!(
        compose_and_publish(&identity(&digest), &destination, &mut failed),
        Err(Err_::Refused(Refusal::SectionFailed(Section::Scope)))
    ))?;

    let mut unknown = fully_verified(&digest)?;
    unknown.0.insert(Section::Edge, Read_::Unknown);
    ensure(matches!(
        compose_and_publish(&identity(&digest), &destination, &mut unknown),
        Err(Err_::Refused(Refusal::SectionUnverified(Section::Edge)))
    ))?;

    let mut mismatch = fully_verified(&digest)?;
    mismatch.0.insert(
        Section::Retirement,
        Read_::Read {
            payload: vec![0x80],
            sql_rows: 2,
            reopened_rows: 1,
        },
    );
    ensure(matches!(
        compose_and_publish(&identity(&digest), &destination, &mut mismatch),
        Err(Err_::Refused(Refusal::ReopenMismatch {
            section: Section::Retirement,
            sql_rows: 2,
            reopened_rows: 1,
        }))
    ))?;

    ensure_eq(fs::read(&destination)?, before)?;
    ensure_eq(fs::read_dir(directory.path())?.count(), 1)?;
    Ok(())
}

#[test]
fn missing_section_is_refused_before_any_file_is_written() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let digest = digest();
    let destination = directory.path().join("a.snap");
    let mut source = fully_verified(&digest)?;
    source.0.remove(&Section::Authority);
    ensure(matches!(
        compose_and_publish(&identity(&digest), &destination, &mut source),
        Err(Err_::Refused(Refusal::SectionUnverified(
            Section::Authority
        )))
    ))?;
    ensure_eq(fs::read_dir(directory.path())?.count(), 0)?;
    Ok(())
}

fn debug_err(error: Err_) -> String {
    format!("{error:?}")
}

fn ensure(condition: bool) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err("condition failed".into())
    }
}

fn ensure_eq<T: PartialEq + std::fmt::Debug>(left: T, right: T) -> Result<(), Box<dyn Error>> {
    if left == right {
        Ok(())
    } else {
        Err(format!("{left:?} != {right:?}").into())
    }
}

#[cfg(any(target_os = "linux", target_vendor = "apple", windows))]
#[test]
fn verified_second_sweep_replaces_existing_publication() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("a.snap");
    let digest = digest();
    let identity = identity(&digest);
    compose_and_publish(&identity, &destination, &mut fully_verified(&digest)?)
        .map_err(debug_err)?;
    let previous = fs::read(&destination)?;
    let mut next = fully_verified(&digest)?;
    next.0.insert(
        Section::Scope,
        Read_::Read {
            payload: sweep_payload("sweep-2")?,
            sql_rows: 0,
            reopened_rows: 0,
        },
    );
    compose_and_publish(&identity, &destination, &mut next).map_err(debug_err)?;
    let published = fs::read(&destination)?;
    assert_ne!(previous, published);
    assert!(published.windows(7).any(|window| window == b"sweep-2"));
    Ok(())
}

#[test]
fn seal_reports_encoding_failure_when_offsets_do_not_converge() {
    let payloads = [(SectionKind::Identity, 1, vec![0x80])];
    assert!(matches!(
        super::seal_with_budget(&payloads, 1),
        Err(super::DirectoryError::Encode)
    ));
    assert!(super::seal(&payloads).is_ok());
}
