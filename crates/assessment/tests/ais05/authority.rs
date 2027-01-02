use crate::support::{
    ACCOUNT, OTHER_KIND, REGION, SnapshotPins, committed_snapshot_with_authority,
    complete_authority, endpoint, endpoint_evidence, observation, observation_for_endpoint,
    reference, reference_with_value, wildcard_grant, write_directory_header,
};
use inventory_assessment::snapshot::s01::{DirectoryError, SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, ReferenceOutcome, ReferenceRelation, ReferenceSection,
    ResolutionStatus,
};
use inventory_assessment::snapshot::s06;
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome, ResourceScope};
use inventory_core::inventory::EdgeSource;
use std::error::Error;

#[path = "../../test_support/census.rs"]
mod census;
#[path = "authority/coverage.rs"]
mod coverage;

type TestResult = Result<(), Box<dyn Error>>;
const KEYS: &[&str] = &["evidence-a", "evidence-b"];

#[derive(Debug)]
enum InvalidAuthority {
    Partial,
    MissingSection,
    MissingScope,
    MissingResourceCensus,
    DuplicateResourceScope,
    InvalidScopeIndex,
    InvalidRetirementHistory,
    StaleRetirementEvidence,
    MismatchedCompleteGeneration,
    StaleLiveObservation,
    SingleMissLiveObservation,
    FailedLatestSweep,
    MissingSelectedPrefix,
    RetiredTarget,
    ZeroGeneration,
    ZeroAuthorityGeneration,
    ZeroGenerations,
}

impl InvalidAuthority {
    fn snapshot(
        &self,
        entry_count: usize,
    ) -> Result<Option<AuthoritySnapshot<'static>>, CodecError> {
        let mut authority = complete_authority(entry_count)?;
        match self {
            Self::Partial => {
                let latest = latest_sweep(&mut authority, 0)?;
                latest.outcome = RecordOutcome::Partial;
                latest.authority_complete = false;
            }
            Self::MissingSection => return Ok(None),
            Self::MissingScope => {
                authority.scopes.clear();
                authority.retirement_members.clear();
            }
            Self::MissingResourceCensus => {
                authority.retirement_members.retain(|row| row.resource != 2);
            }
            Self::DuplicateResourceScope => {
                let duplicate = authority
                    .retirement_members
                    .first()
                    .cloned()
                    .ok_or(CodecError::Resolution)?;
                authority.retirement_members.push(duplicate);
            }
            Self::InvalidScopeIndex => {
                authority
                    .retirement_members
                    .first_mut()
                    .ok_or(CodecError::Resolution)?
                    .scope = 1;
            }
            Self::InvalidRetirementHistory => {
                retire_resource(&mut authority, 1)?;
                let row = authority
                    .retirement_members
                    .iter_mut()
                    .find(|row| row.resource == 1)
                    .ok_or(CodecError::Resolution)?;
                row.evidence.completed_sweeps = vec!["miss2", "miss2"];
            }
            Self::MismatchedCompleteGeneration => {
                latest_sweep(&mut authority, 0)?.authority_generation = 8;
            }
            Self::StaleRetirementEvidence => {
                retire_resource(&mut authority, 1)?;
                let row = authority
                    .retirement_members
                    .iter_mut()
                    .find(|row| row.resource == 1)
                    .ok_or(CodecError::Resolution)?;
                row.evidence.completed_sweeps = vec!["miss1", "seen"];
            }
            Self::StaleLiveObservation => {
                let row = authority
                    .retirement_members
                    .first_mut()
                    .ok_or(CodecError::Resolution)?;
                row.evidence.observed_sweep = "seen";
            }
            Self::SingleMissLiveObservation => {
                let row = authority
                    .retirement_members
                    .first_mut()
                    .ok_or(CodecError::Resolution)?;
                row.evidence = s06::SweepEvidence {
                    observed_sweep: "seen",
                    completed_sweeps: vec!["miss1"],
                    missing_complete: 1,
                };
            }
            Self::FailedLatestSweep => {
                let latest = latest_sweep(&mut authority, 0)?;
                latest.outcome = RecordOutcome::Failed;
                latest.authority_complete = false;
                latest.selected_prefixes.clear();
                latest.generation = 8;
                latest.authority_generation = 7;
            }
            Self::MissingSelectedPrefix => {
                let latest = latest_sweep(&mut authority, 0)?;
                latest.authority_complete = false;
                latest.selected_prefixes.clear();
            }
            Self::RetiredTarget => retire_resource(&mut authority, 1)?,
            Self::ZeroGeneration => {
                let latest = latest_sweep(&mut authority, 0)?;
                latest.authority_complete = false;
                latest.generation = 0;
            }
            Self::ZeroAuthorityGeneration => {
                let latest = latest_sweep(&mut authority, 0)?;
                latest.authority_complete = false;
                latest.authority_generation = 0;
            }
            Self::ZeroGenerations => {
                let latest = latest_sweep(&mut authority, 0)?;
                latest.authority_complete = false;
                latest.generation = 0;
                latest.authority_generation = 0;
            }
        }
        Ok(Some(authority))
    }
}

fn latest_sweep<'a>(
    authority: &'a mut AuthoritySnapshot<'static>,
    scope_index: usize,
) -> Result<&'a mut s06::SweepOutcome<'static>, CodecError> {
    authority
        .scopes
        .get_mut(scope_index)
        .and_then(|scope| scope.sweeps.last_mut())
        .ok_or(CodecError::Resolution)
}

fn live_resource(resource: u32, scope: u32) -> ResourceScope<'static> {
    ResourceScope {
        scope,
        resource,
        last_seen: 1,
        evidence: s06::SweepEvidence {
            observed_sweep: "miss2",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
        edge_retirement: None,
        parent_identity: None,
    }
}

fn retired_resource(resource: u32, scope: u32) -> ResourceScope<'static> {
    ResourceScope {
        scope,
        resource,
        last_seen: 1,
        evidence: s06::SweepEvidence {
            observed_sweep: "seen",
            completed_sweeps: vec!["miss1", "miss2"],
            missing_complete: 2,
        },
        edge_retirement: None,
        parent_identity: None,
    }
}

fn retire_resource(
    authority: &mut AuthoritySnapshot<'static>,
    resource: u32,
) -> Result<(), CodecError> {
    let row = authority
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == resource)
        .ok_or(CodecError::Resolution)?;
    let scope = row.scope;
    *row = retired_resource(resource, scope);
    Ok(())
}

#[test]
fn reload_requires_complete_current_authority_and_replays_the_traceable_edge() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let subnet = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-other")?,
        &reference_with_value("not-i-field-value")?,
    )?;
    let entries = [&source, &target, &subnet].map(|obs| endpoint_evidence(obs, &[]));
    let edges = resolved_claim_bytes()?;
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let authority = complete_authority(entries.len())?;
    let (directory, mut file) =
        committed_snapshot_with_authority(&entries, &grants, 1, &edges, Some(&authority))?;
    let pins = SnapshotPins::new(&directory)?;
    let frame = directory.verify(SectionKind::Authority, &file)?;
    assert_eq!(frame.frame.count, 1);
    assert_eq!(AuthoritySnapshot::decode(frame.bytes)?, authority);
    assert_traceable_edge(&pins.reload(&directory, &file, &entries)?)?;

    for case in [
        InvalidAuthority::Partial,
        InvalidAuthority::MissingSection,
        InvalidAuthority::MissingScope,
        InvalidAuthority::MissingResourceCensus,
        InvalidAuthority::DuplicateResourceScope,
        InvalidAuthority::InvalidScopeIndex,
        InvalidAuthority::InvalidRetirementHistory,
        InvalidAuthority::StaleRetirementEvidence,
        InvalidAuthority::MismatchedCompleteGeneration,
        InvalidAuthority::StaleLiveObservation,
        InvalidAuthority::SingleMissLiveObservation,
        InvalidAuthority::FailedLatestSweep,
        InvalidAuthority::MissingSelectedPrefix,
        InvalidAuthority::RetiredTarget,
        InvalidAuthority::ZeroGeneration,
        InvalidAuthority::ZeroAuthorityGeneration,
        InvalidAuthority::ZeroGenerations,
    ] {
        let resolved_authority = case.snapshot(entries.len())?;
        if matches!(
            case,
            InvalidAuthority::DuplicateResourceScope
                | InvalidAuthority::InvalidScopeIndex
                | InvalidAuthority::InvalidRetirementHistory
                | InvalidAuthority::StaleRetirementEvidence
                | InvalidAuthority::MismatchedCompleteGeneration
        ) {
            assert!(
                resolved_authority
                    .as_ref()
                    .ok_or("structural case lacks authority")?
                    .encode()
                    .is_err(),
                "{case:?} passed s06 structural validation"
            );
            assert_traceable_edge(&pins.reload(&directory, &file, &entries)?)?;
            continue;
        }
        let (invalid_directory, invalid_file) = committed_snapshot_with_authority(
            &entries,
            &grants,
            1,
            &edges,
            resolved_authority.as_ref(),
        )?;
        for kind in [SectionKind::Records, SectionKind::Edges] {
            assert_eq!(
                invalid_directory.verify(kind, &invalid_file)?,
                directory.verify(kind, &file)?
            );
        }
        let rejected = if resolved_authority.is_some() {
            SnapshotPins::new(&invalid_directory)?.reload(
                &invalid_directory,
                &invalid_file,
                &entries,
            )
        } else {
            pins.reload(&invalid_directory, &invalid_file, &entries)
        };
        assert!(
            rejected.is_err(),
            "{case:?} authorized the claim: {rejected:?}"
        );
        assert_traceable_edge(&pins.reload(&directory, &file, &entries)?)?;
    }
    assert_invalid_authority_frames(&directory, &mut file, &entries)
}

#[test]
fn mixed_scope_generations_with_retired_competitor_preserve_the_traceable_edge() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let subnet = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-other")?,
        &reference()?,
    )?;
    let entries = [&source, &target, &subnet].map(|obs| endpoint_evidence(obs, &[]));
    let edges = resolved_claim_bytes()?;
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let mut authority = mixed_generation_authority(entries.len())?;
    retire_resource(&mut authority, 2)?;
    let [first, second] = authority.scopes.as_slice() else {
        return Err("expected two authority scopes".into());
    };
    assert_eq!(
        first
            .sweeps
            .last()
            .map(|sweep| (sweep.generation, sweep.authority_generation)),
        Some((7, 7))
    );
    assert_eq!(
        second
            .sweeps
            .last()
            .map(|sweep| (sweep.generation, sweep.authority_generation)),
        Some((8, 8))
    );
    let (directory, file) =
        committed_snapshot_with_authority(&entries, &grants, 1, &edges, Some(&authority))?;
    let pins = SnapshotPins::new(&directory)?;
    assert_traceable_edge(&pins.reload(&directory, &file, &entries)?)?;

    let mut advanced = authority.clone();
    let mut newest = latest_sweep(&mut advanced, 1)?.clone();
    newest.sweep_id = "after-retirement";
    newest.sequence = 4;
    advanced
        .scopes
        .get_mut(1)
        .ok_or(CodecError::Resolution)?
        .sweeps
        .push(newest);
    advanced
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == 1)
        .ok_or("missing live target")?
        .evidence
        .observed_sweep = "after-retirement";
    assert_mixed_authority_accepts(&entries, &edges, &advanced)?;

    for scope_index in 0..authority.scopes.len() {
        for (zero_generation, zero_authority_generation) in
            [(true, false), (false, true), (true, true)]
        {
            let mut zeroed = advanced.clone();
            let latest = latest_sweep(&mut zeroed, scope_index)?;
            latest.authority_complete = false;
            if zero_generation {
                latest.generation = 0;
            }
            if zero_authority_generation {
                latest.authority_generation = 0;
            }
            assert_mixed_authority_rejected(&entries, &edges, &zeroed)?;
        }
    }

    let mut missing_prefix = advanced.clone();
    let latest = latest_sweep(&mut missing_prefix, 1)?;
    latest.authority_complete = false;
    latest.selected_prefixes.clear();
    assert_mixed_authority_rejected(&entries, &edges, &missing_prefix)?;

    let mut retired_endpoint = authority.clone();
    retire_resource(&mut retired_endpoint, 1)?;
    assert_mixed_authority_rejected(&entries, &edges, &retired_endpoint)?;

    let retired = authority
        .retirement_members
        .iter()
        .find(|row| row.resource == 2)
        .ok_or("missing retired competitor scope")?;
    assert_eq!(retired.scope, 1);
    assert_eq!(retired.evidence.observed_sweep, "seen");
    assert_eq!(retired.evidence.completed_sweeps, ["miss1", "miss2"]);
    assert_eq!(retired.evidence.missing_complete, 2);

    let mut live_competitor = authority.clone();
    let competitor = live_competitor
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == 2)
        .ok_or("missing competitor census row")?;
    *competitor = live_resource(2, competitor.scope);
    assert_eq!(
        (competitor.scope, competitor.evidence.missing_complete),
        (1, 0)
    );
    assert_mixed_authority_rejected(&entries, &edges, &live_competitor)?;

    let mut stale = authority.clone();
    let source_row = stale
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == 0)
        .ok_or("missing source census row")?;
    source_row.evidence.observed_sweep = "seen";
    assert_mixed_authority_rejected(&entries, &edges, &stale)?;

    let mut retired_and_live = authority.clone();
    retired_and_live
        .retirement_members
        .push(live_resource(2, 0));
    assert_mixed_authority_rejected(&entries, &edges, &retired_and_live)?;

    let mut single_miss = authority.clone();
    let target_row = single_miss
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == 1)
        .ok_or("missing target census row")?;
    target_row.evidence = s06::SweepEvidence {
        observed_sweep: "seen",
        completed_sweeps: vec!["miss1"],
        missing_complete: 1,
    };
    assert_mixed_authority_rejected(&entries, &edges, &single_miss)?;

    let mut stale_generation = advanced;
    let resolved_latest = latest_sweep(&mut stale_generation, 1)?;
    resolved_latest.authority_complete = false;
    resolved_latest.authority_generation = 7;
    assert_mixed_authority_rejected(&entries, &edges, &stale_generation)
}

const SECOND_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";

fn mixed_generation_authority(
    entry_count: usize,
) -> Result<AuthoritySnapshot<'static>, CodecError> {
    if entry_count < 2 {
        return Err(CodecError::Resolution);
    }
    let resource_count = u32::try_from(entry_count).map_err(|_| CodecError::Bound)?;
    let mut authority = complete_authority(entry_count)?;
    let mut second = authority
        .scopes
        .first()
        .cloned()
        .ok_or(CodecError::Resolution)?;
    second.key = SECOND_SCOPE_KEY;
    for sweep in &mut second.sweeps {
        sweep.generation = 8;
        sweep.authority_generation = 8;
    }
    let split = resource_count / 2;
    for row in &mut authority.retirement_members {
        if row.resource >= split {
            row.scope = 1;
        }
    }
    authority.scopes.push(second);
    Ok(authority)
}

fn assert_mixed_authority_accepts(
    entries: &[EndpointEvidence<'_>],
    edges: &[u8],
    authority: &AuthoritySnapshot<'static>,
) -> TestResult {
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let (directory, file) =
        committed_snapshot_with_authority(entries, &grants, 1, edges, Some(authority))?;
    assert_traceable_edge(&SnapshotPins::new(&directory)?.reload(&directory, &file, entries)?)
}

fn assert_mixed_authority_rejected(
    entries: &[EndpointEvidence<'_>],
    edges: &[u8],
    authority: &AuthoritySnapshot,
) -> TestResult {
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let (directory, file) =
        committed_snapshot_with_authority(entries, &grants, 1, edges, Some(authority))?;
    let rejected = SnapshotPins::new(&directory)?.reload(&directory, &file, entries);
    assert_eq!(
        rejected,
        Err(CodecError::Resolution),
        "invalid mixed-scope authority did not reject resolution"
    );
    let mut valid = mixed_generation_authority(entries.len())?;
    retire_resource(&mut valid, 2)?;
    assert_mixed_authority_accepts(entries, edges, &valid)?;
    Ok(())
}

fn resolved_claim_bytes() -> Result<Vec<u8>, CodecError> {
    let claim = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        KEYS,
    )?;
    ReferenceSection::new(vec![claim])?.encode_to_vec()
}

fn assert_invalid_authority_frames(
    directory: &SectionDirectory,
    file: &mut [u8],
    entries: &[EndpointEvidence<'_>],
) -> TestResult {
    for bad_count in [true, false] {
        let mut frames = directory.frames().to_vec();
        let frame = frames
            .iter_mut()
            .find(|frame| frame.kind == SectionKind::Authority)
            .ok_or("missing Authority frame")?;
        if bad_count {
            frame.count = 2;
        } else {
            frame.digest = [0; 32];
        }
        let invalid = SectionDirectory::build(
            directory.required_bitmap(),
            frames,
            u64::try_from(file.len())?,
        )?;
        write_directory_header(&invalid, file)?;
        if bad_count {
            assert_eq!(invalid.verify(SectionKind::Authority, file)?.frame.count, 2);
        } else {
            assert_eq!(
                invalid.verify(SectionKind::Authority, file),
                Err(DirectoryError::DigestMismatch)
            );
        }
        let rejected = SnapshotPins::new(directory)?.reload(&invalid, file, entries);
        assert!(
            rejected.is_err(),
            "bad Authority frame count={bad_count}: {rejected:?}"
        );
        write_directory_header(directory, file)?;
        assert_traceable_edge(&SnapshotPins::new(directory)?.reload(directory, file, entries)?)?;
    }
    Ok(())
}

fn assert_traceable_edge(section: &ReferenceSection<'_>) -> TestResult {
    let [outcome] = section.entries() else {
        return Err("expected exactly one reference outcome".into());
    };
    assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedResolved);
    assert!(outcome.evidence_traceable());
    let from = endpoint("i-source")?;
    let to = endpoint("i-target")?;
    for key in KEYS {
        let mut edges = section.edges_for_evidence(key);
        assert_eq!(
            edges.next().map(|edge| (
                edge.from(),
                edge.to(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            )),
            Some((from, to, "attached-to", EdgeSource::ReviewedRule, KEYS))
        );
        assert!(edges.next().is_none());
    }
    assert!(section.edges_for_evidence("unrelated").next().is_none());
    Ok(())
}
