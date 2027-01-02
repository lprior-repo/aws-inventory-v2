use super::*;
use inventory_assessment::snapshot::s05::{
    EndpointEvidence, ReferenceGrants, ReferenceRelation, ReferenceScope, ResolutionStatus,
};

#[path = "../../../test_support/reference_records.rs"]
mod ais05_support;

pub(super) fn edge_payload() -> Result<Vec<u8>, Box<dyn Error>> {
    edge_payload_for_region("cn-north-1")
}

pub(super) fn edge_payload_for_region(region: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let from = Endpoint::new("123456789012", region, "aws::s3::bucket", "bucket-1")?;
    let to = Endpoint::new("123456789012", region, "aws::s3::bucket", "bucket-2")?;
    let target = Reference::new(
        &ReferenceScope::new("123456789012", region, "aws::s3::bucket"),
        RelationTargetMode::CanonicalId,
        &[],
        "bucket-2",
        &["aws::s3::bucket"],
    )?;
    let outcome = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        target,
        to,
        &["history.content_hash", "sweep.coverage"],
    )?;
    let by_name = Reference::new(
        &ReferenceScope::new("123456789012", region, "aws::s3::bucket"),
        RelationTargetMode::SelectedFields,
        &[31],
        "shared",
        &["aws::s3::bucket"],
    )?
    .with_components(vec![ReferenceTerm::new(
        RelationTargetMode::BoundContextFields,
        &[41],
        "namespace",
    )?])?;
    let ambiguous = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new("selects", EdgeSource::Model),
        by_name,
        &[from, to],
        &["sweep.coverage"],
    )?;
    Ok(ReferenceSection::new(vec![outcome, ambiguous])?.encode_to_vec()?)
}

pub(super) fn verify_edges(bytes: &[u8]) -> TestResult {
    let section = ReferenceSection::decode(bytes)?;
    assert_eq!(section.entries().len(), 2);
    let ambiguous = section.entries().get(1).ok_or("missing alternatives")?;
    assert_eq!(ambiguous.resolution(), ResolutionStatus::UnverifiedClaim);
    assert!(ambiguous.edge().is_none());
    assert_eq!(
        ambiguous.target().components(),
        &[ReferenceTerm::new(
            RelationTargetMode::BoundContextFields,
            &[41],
            "namespace"
        )?]
    );
    let Resolution::Ambiguous(rows) = ambiguous.claimed_resolution() else {
        return Err("missing ambiguity".into());
    };
    assert_eq!(
        rows.iter().map(Endpoint::id).collect::<Vec<_>>(),
        ["bucket-1", "bucket-2"]
    );
    let outcome = section
        .entries()
        .first()
        .ok_or_else(|| io::Error::other("reference outcome is absent"))?;
    assert_eq!(outcome.from().account(), "123456789012");
    assert_eq!(outcome.from().region(), "cn-north-1");
    assert_eq!(outcome.from().id(), "bucket-1");
    assert_eq!(outcome.relation(), "references");
    assert_eq!(outcome.resolution(), ResolutionStatus::UnverifiedClaim);
    assert_eq!(outcome.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(outcome.target().value(), "bucket-2");
    assert_eq!(outcome.target().mode(), RelationTargetMode::CanonicalId);
    assert_eq!(
        outcome.evidence_keys(),
        &["history.content_hash", "sweep.coverage"]
    );
    let Resolution::Resolved(to) = outcome.claimed_resolution() else {
        return Err("resolved claim lost its endpoint".into());
    };
    assert_eq!(
        to,
        &Endpoint::new("123456789012", "cn-north-1", "aws::s3::bucket", "bucket-2",)?
    );
    assert!(outcome.edge().is_none());
    for key in ["history.content_hash", "sweep.coverage"] {
        assert!(section.edges_for_evidence(key).next().is_none());
    }
    assert_eq!(section.edges_for_evidence("unknown.evidence").count(), 0);
    Ok(())
}

#[test]
fn published_references_revalidate_against_committed_census_after_restart() -> TestResult {
    let bytes = edge_payload()?;
    let section = ReferenceSection::decode(&bytes)?;
    let outcome = section.entries().first().ok_or("missing reference")?;
    let Resolution::Resolved(to) = outcome.claimed_resolution() else {
        return Err("expected a resolved endpoint".into());
    };
    let source_observation =
        ais05_support::observation_for_endpoint(outcome.from(), outcome.target())?;
    let target_observation = ais05_support::observation_for_endpoint(*to, outcome.target())?;
    let entries = [&source_observation, &target_observation]
        .map(|observation| ais05_support::endpoint_evidence(observation, &[]));
    let grant = ais05_support::wildcard_grant(
        outcome.from(),
        outcome.relation(),
        outcome.provenance(),
        outcome.target(),
    )?;
    let grants = [grant];
    let authority = ais05_support::authority_for(&entries)?;
    let standalone = ReferenceSection::new(vec![(*outcome).clone()])?.encode_to_vec()?;

    persist_and_verify(&standalone, 1, &entries, None, &authority)?;
    persist_and_verify(&bytes, 2, &entries, Some(&grants), &authority)
}

fn persist_and_verify(
    edges: &[u8],
    edge_count: u32,
    entries: &[EndpointEvidence<'_>],
    grants: Option<&[ReferenceGrants<'_>]>,
    authority: &inventory_assessment::snapshot::s06::AuthoritySnapshot<'_>,
) -> TestResult {
    let (snapshot, directory_length) =
        reference_snapshot(edges, edge_count, entries, grants, authority)?;
    let committed = SectionDirectory::decode(
        snapshot
            .get(..directory_length)
            .ok_or("missing committed directory")?,
        u64::try_from(snapshot.len())?,
    )?;
    let temporary = tempfile::tempdir()?;
    let destination = temporary.path().join("inventory.snapshot");
    let identity = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &[0x31; 32],
    };
    identity.publish(&destination, &snapshot, directory_length)?;
    let reopened = std::fs::read(&destination)?;
    assert_eq!(reopened, snapshot);
    validate_snapshot(&reopened, directory_length)?;
    verify_reopened(&reopened, &committed, entries, grants)
}

fn reference_snapshot(
    edges: &[u8],
    edge_count: u32,
    entries: &[EndpointEvidence<'_>],
    grants: Option<&[ReferenceGrants<'_>]>,
    authority: &inventory_assessment::snapshot::s06::AuthoritySnapshot<'_>,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    use inventory_assessment::snapshot::s01::{SectionDirectory, SectionKind};

    let (committed_directory, committed_file) = ais05_support::committed_file(
        entries,
        inventory_assessment::snapshot::s06::RecordOutcome::Complete,
        grants,
        Some((edge_count, edges)),
        Some(authority),
    )?;
    let records = committed_directory.verify(SectionKind::Records, &committed_file)?;
    let authority_section = committed_directory.verify(SectionKind::Authority, &committed_file)?;
    let (base, base_directory_length) = super::typed_fixture(300, [0x31; 32])?;
    let base_length = u64::try_from(base.len())?;
    let base_directory = SectionDirectory::decode(
        base.get(..base_directory_length)
            .ok_or_else(|| io::Error::other("base snapshot directory exceeds stream"))?,
        base_length,
    )?;
    let identity = base_directory.verify(SectionKind::Identity, &base)?;
    let sweep = base_directory.verify(SectionKind::Sweep, &base)?;
    let history = base_directory.verify(SectionKind::History, &base)?;
    let tags = base_directory.verify(SectionKind::Tags, &base)?;
    super::sealed_snapshot(&[
        (SectionKind::Identity, identity.frame.count, identity.bytes),
        (SectionKind::Sweep, sweep.frame.count, sweep.bytes),
        (SectionKind::History, history.frame.count, history.bytes),
        (SectionKind::Tags, tags.frame.count, tags.bytes),
        (SectionKind::Edges, edge_count, edges),
        (
            SectionKind::Authority,
            authority_section.frame.count,
            authority_section.bytes,
        ),
        (SectionKind::Records, records.frame.count, records.bytes),
    ])
}

fn verify_reopened(
    reopened: &[u8],
    directory: &SectionDirectory,
    entries: &[EndpointEvidence<'_>],
    grants: Option<&[ReferenceGrants<'_>]>,
) -> TestResult {
    let census = ais05_support::census_digests(directory)?;
    let edge_digest = ais05_support::frame_digest(directory, SectionKind::Edges)?;
    let loaded = match grants {
        Some(_) => ReferenceSection::decode_from_snapshot_with_grants(
            directory,
            reopened,
            entries,
            &census,
            &edge_digest,
        )?,
        None => ReferenceSection::decode_from_snapshot(directory, reopened, entries)?,
    };
    verify_reloaded_edges(&loaded, grants.is_none())?;

    let resolved = loaded
        .entries()
        .first()
        .ok_or_else(|| io::Error::other("reloaded resolved reference is absent"))?;
    let Resolution::Resolved(to) = resolved.claimed_resolution() else {
        return Err("reloaded resolved reference lost its endpoint".into());
    };
    assert_mismatched_evidence_rejected(
        directory,
        reopened,
        grants,
        &census,
        &edge_digest,
        resolved,
        *to,
    )
}

fn assert_mismatched_evidence_rejected(
    directory: &inventory_assessment::snapshot::s01::SectionDirectory,
    reopened: &[u8],
    grants: Option<&[ReferenceGrants<'_>]>,
    census: &[[u8; 32]; 2],
    edge_digest: &[u8; 32],
    resolved: &inventory_assessment::snapshot::s05::ReferenceOutcome<'_>,
    to: Endpoint<'_>,
) -> TestResult {
    let mismatched_target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        "bucket-1",
        &["aws::s3::bucket"],
    )?;
    let mismatched_observations = [resolved.from(), to]
        .map(|endpoint| ais05_support::observation_for_endpoint(endpoint, &mismatched_target))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let mismatched_entries = mismatched_observations
        .iter()
        .map(|observation| ais05_support::endpoint_evidence(observation, &[]))
        .collect::<Vec<_>>();
    let mismatch = match grants {
        Some(_) => ReferenceSection::decode_from_snapshot_with_grants(
            directory,
            reopened,
            &mismatched_entries,
            census,
            edge_digest,
        ),
        None => ReferenceSection::decode_from_snapshot(directory, reopened, &mismatched_entries),
    };
    assert_eq!(
        mismatch,
        Err(inventory_assessment::snapshot::s05::CodecError::Resolution)
    );
    Ok(())
}

fn verify_reloaded_edges(loaded: &ReferenceSection<'_>, standalone: bool) -> TestResult {
    assert_eq!(loaded.entries().len(), if standalone { 1 } else { 2 });
    let resolved = loaded
        .entries()
        .first()
        .ok_or_else(|| io::Error::other("reloaded resolved reference is absent"))?;
    assert_eq!(resolved.resolution(), ResolutionStatus::VerifiedResolved);
    assert_eq!(resolved.from().id(), "bucket-1");
    assert_eq!(resolved.relation(), "references");
    assert_eq!(resolved.provenance(), EdgeSource::ReviewedRule);
    let Resolution::Resolved(to) = resolved.claimed_resolution() else {
        return Err("reloaded resolved reference lost its endpoint".into());
    };
    assert_eq!(to.id(), "bucket-2");
    assert_eq!(resolved.edge().is_some(), standalone);

    for key in ["history.content_hash", "sweep.coverage"] {
        let mut indexed = loaded.edges_for_evidence(key);
        let edge = indexed
            .next()
            .ok_or_else(|| io::Error::other("verified edge is absent from evidence index"))?;
        assert_eq!(edge.from().id(), "bucket-1");
        assert_eq!(edge.to().id(), "bucket-2");
        assert_eq!(
            Relation::parse(edge.relation())?,
            Relation::parse("references")?
        );
        assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(
            edge.evidence_keys(),
            &["history.content_hash", "sweep.coverage"]
        );
        assert!(indexed.next().is_none());
    }
    assert_eq!(loaded.edges_for_evidence("unknown.evidence").count(), 0);

    if !standalone {
        let ambiguous = loaded
            .entries()
            .get(1)
            .ok_or_else(|| io::Error::other("reloaded ambiguous claim is absent"))?;
        assert_eq!(ambiguous.resolution(), ResolutionStatus::UnverifiedClaim);
        assert!(ambiguous.edge().is_none());
        for key in ["history.content_hash", "sweep.coverage"] {
            assert_eq!(loaded.edges_for_evidence(key).count(), 1);
        }
    }
    Ok(())
}
