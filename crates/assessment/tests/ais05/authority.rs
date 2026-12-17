use crate::support::{
    ACCOUNT, OTHER_KIND, REGION, SnapshotPins, committed_snapshot_with_authority,
    complete_authority, endpoint, endpoint_evidence, observation, observation_for_endpoint,
    reference, reference_with_value, wildcard_grant, write_directory_header,
};
use inventory_assessment::snapshot::s01::{DirectoryError, SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, ReferenceOutcome, ReferenceSection, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::inventory::EdgeSource;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;
const KEYS: &[&str] = &["evidence-a", "evidence-b"];

#[derive(Debug)]
enum InvalidAuthority {
    Partial,
    MissingSection,
    MissingScope,
    MissingCandidateMember,
    DuplicateMember,
    Stale,
    NoCompletedSweep,
    RetiredTarget,
    ZeroGeneration,
    ZeroAuthorityGeneration,
    ZeroGenerations,
}

impl InvalidAuthority {
    fn snapshot(&self, entry_count: usize) -> Result<Option<AuthoritySnapshot>, CodecError> {
        let mut authority = complete_authority(entry_count)?;
        let [scope] = authority.scopes.as_mut_slice() else {
            return Err(CodecError::Resolution);
        };
        match self {
            Self::Partial => scope.outcome = RecordOutcome::Partial,
            Self::MissingSection => return Ok(None),
            Self::MissingScope => authority.scopes.clear(),
            Self::MissingCandidateMember => scope.members.retain(|&member| member != 2),
            Self::DuplicateMember => scope.members = vec![0, 1, 1],
            Self::Stale => scope.generation = 8,
            Self::NoCompletedSweep => scope.completed_sweep_ids.clear(),
            Self::RetiredTarget => authority.retirement_members.push(1),
            Self::ZeroGeneration => scope.generation = 0,
            Self::ZeroAuthorityGeneration => scope.authority_generation = 0,
            Self::ZeroGenerations => {
                scope.generation = 0;
                scope.authority_generation = 0;
            }
        }
        Ok(Some(authority))
    }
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
        InvalidAuthority::MissingCandidateMember,
        InvalidAuthority::DuplicateMember,
        InvalidAuthority::Stale,
        InvalidAuthority::NoCompletedSweep,
        InvalidAuthority::RetiredTarget,
        InvalidAuthority::ZeroGeneration,
        InvalidAuthority::ZeroAuthorityGeneration,
        InvalidAuthority::ZeroGenerations,
    ] {
        let authority = case.snapshot(entries.len())?;
        let (invalid_directory, invalid_file) =
            committed_snapshot_with_authority(&entries, &grants, 1, &edges, authority.as_ref())?;
        for kind in [SectionKind::Records, SectionKind::Edges] {
            assert_eq!(
                invalid_directory.verify(kind, &invalid_file)?,
                directory.verify(kind, &file)?
            );
        }
        let rejected = if authority.is_some() {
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
fn mixed_scope_generations_with_matching_authority_preserve_the_traceable_edge() -> TestResult {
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
    let authority = mixed_generation_authority(entries.len())?;
    let [first, second] = authority.scopes.as_slice() else {
        return Err("expected two authority scopes".into());
    };
    assert_eq!((first.generation, first.authority_generation), (7, 7));
    assert_eq!((second.generation, second.authority_generation), (8, 8));
    let (directory, file) =
        committed_snapshot_with_authority(&entries, &grants, 1, &edges, Some(&authority))?;
    let pins = SnapshotPins::new(&directory)?;
    assert_traceable_edge(&pins.reload(&directory, &file, &entries)?)?;

    for scope_index in 0..authority.scopes.len() {
        for (zero_generation, zero_authority_generation) in
            [(true, false), (false, true), (true, true)]
        {
            let mut zeroed = authority.clone();
            let scope = zeroed
                .scopes
                .get_mut(scope_index)
                .ok_or("missing authority scope")?;
            if zero_generation {
                scope.generation = 0;
            }
            if zero_authority_generation {
                scope.authority_generation = 0;
            }
            assert_mixed_authority_rejected(&entries, &edges, &zeroed)?;
        }
    }

    let mut prefixed = authority.clone();
    prefixed
        .scopes
        .get_mut(1)
        .ok_or("missing second authority scope")?
        .selected_prefixes
        .push("i-".to_owned());
    assert_mixed_authority_rejected(&entries, &edges, &prefixed)?;

    let mut retired = authority.clone();
    retired.retirement_members.push(1);
    assert_mixed_authority_rejected(&entries, &edges, &retired)?;

    let mut stale = authority;
    stale
        .scopes
        .get_mut(1)
        .ok_or("missing second authority scope")?
        .authority_generation = 7;
    assert_mixed_authority_rejected(&entries, &edges, &stale)
}

fn mixed_generation_authority(entry_count: usize) -> Result<AuthoritySnapshot, CodecError> {
    if entry_count < 2 {
        return Err(CodecError::Resolution);
    }
    let mut authority = complete_authority(entry_count)?;
    let mut second = authority
        .scopes
        .first()
        .cloned()
        .ok_or(CodecError::Resolution)?;
    let split = u32::try_from(entry_count / 2).map_err(|_| CodecError::Bound)?;
    let first = authority.scopes.first_mut().ok_or(CodecError::Resolution)?;
    first.members = (0..split).collect();
    second.members = (split..authority.resource_count).collect();
    second.generation = 8;
    second.authority_generation = 8;
    second.observed_sweep_ids = vec![[0x22; 16]];
    second.completed_sweep_ids = vec![[0x22; 16]];
    authority.scopes.push(second);
    Ok(authority)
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
    Ok(())
}

fn resolved_claim_bytes() -> Result<Vec<u8>, CodecError> {
    let claim = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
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
