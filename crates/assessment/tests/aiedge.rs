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

use inventory_assessment::evidence::edge::{
    EdgeIndex, NativeAuthorityEvidence, NeighborhoodAssessment, NeighborhoodDecision,
    ReferenceState, ScopeEvidence, ScopeState,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, Resolution, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use sha2::{Digest, Sha256};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const KEYS: &[&str] = &["evidence-a"];

#[path = "../test_support/census.rs"]
mod census;
#[path = "../test_support/reference_records.rs"]
mod reference_records;

fn endpoint(id: &str) -> Result<Endpoint<'_>, CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

fn scoped_endpoint<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, CodecError> {
    Endpoint::new(account, region, kind, id)
}

fn target_for(endpoint: Endpoint<'_>) -> Result<Reference<'_>, CodecError> {
    Reference::new(
        &ReferenceScope::new(endpoint.account(), endpoint.region(), endpoint.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        endpoint.id(),
        &[endpoint.kind()],
    )
}

fn target<'a>() -> Result<Reference<'a>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        "target-value",
        &[KIND],
    )
}

fn complete_authority() -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
    let authority = census::complete(1, 1);
    authority.validate()?;
    Ok(authority)
}

fn endpoint_evidence<'a>(observations: &'a [Observation]) -> Vec<EndpointEvidence<'a>> {
    observations
        .iter()
        .map(|observation| EndpointEvidence::new(observation, &[]))
        .collect()
}

fn assert_complete_native_scope(
    assessment: &NeighborhoodAssessment<'_, '_, '_, '_>,
    expected_outcomes: &[ScopeOutcome],
) {
    assert_eq!(assessment.scope_state, ScopeState::Complete);
    assert_eq!(assessment.expected_scope_count, Some(1));
    assert_eq!(assessment.scope_outcomes, Some(expected_outcomes));
    assert!(assessment.authority_scope.is_some_and(|scope| {
        scope.sweeps.len() == 3
            && scope
                .sweeps
                .iter()
                .all(|sweep| sweep.outcome == RecordOutcome::Complete && sweep.authority_complete)
            && scope.sweeps.last().is_some_and(|sweep| {
                sweep.sequence == 3 && sweep.generation == 1 && sweep.authority_generation == 1
            })
    }));
}

fn native_census_file(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = evidence_frame(
        SectionKind::Records,
        u32::try_from(entries.len())?,
        records_offset,
        &records,
    )?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = evidence_frame(
        SectionKind::Authority,
        u32::try_from(authority.scopes.len())?,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << (SectionKind::Records as u8)) | (1_u8 << (SectionKind::Authority as u8)),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn endpoint_observation(endpoint: Endpoint<'_>) -> Result<Observation, Box<dyn Error>> {
    endpoint_observation_with_value(endpoint, "target-value")
}

fn endpoint_observation_with_value(
    endpoint: Endpoint<'_>,
    value: &str,
) -> Result<Observation, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text(value),
    )?;
    record.end()?;
    Ok(Observation::new(
        endpoint.resource_key()?,
        record.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn evidence_frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn verified_self_reference(source: Endpoint<'_>) -> Result<ReferenceOutcome<'_>, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text("target-value"),
    )?;
    record.end()?;
    let observation = Observation::new(
        source.resource_key()?,
        record.finish()?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        &entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = complete_authority()?.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = evidence_frame(SectionKind::Records, 1, records_offset, &records)?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = evidence_frame(
        SectionKind::Authority,
        1,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << (SectionKind::Records as u8)) | (1_u8 << (SectionKind::Authority as u8)),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target()?,
        source,
        &(&evidence, KEYS),
    )?)
}

fn verified_relationship<'a>(
    source: Endpoint<'a>,
    target_endpoint: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target = Reference::new(
        &ReferenceScope::new(
            target_endpoint.account(),
            target_endpoint.region(),
            target_endpoint.kind(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        target_endpoint.id(),
        &[target_endpoint.kind()],
    )?;
    let source_observation = reference_records::observation_for_endpoint(source, &target)?;
    let target_observation = reference_records::observation_for_endpoint(target_endpoint, &target)?;
    let mut entries = [
        reference_records::endpoint_evidence(&source_observation, &[]),
        reference_records::endpoint_evidence(&target_observation, &[]),
    ];
    entries.sort_unstable_by_key(|entry| entry.endpoint());
    let grants = [reference_records::wildcard_grant(
        source,
        "attached-to",
        EdgeSource::ReviewedRule,
        &target,
    )?];
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        Some(&grants),
        None,
        Some(&authority),
    )?;
    let pins = reference_records::census_digests(&directory)?;
    let evidence = EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &pins)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target,
        target_endpoint,
        &(&evidence, KEYS),
    )?)
}

#[test]
fn canonical_graph_requires_reference_completeness_for_isolation() -> Result<(), Box<dyn Error>> {
    let target_endpoint = endpoint("i-empty-target")?;
    let observation = endpoint_observation(target_endpoint)?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = complete_authority()?;
    let (directory, file) = native_census_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let omitted = ReferenceOutcome::resolved_with_evidence(
        target_endpoint,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target()?,
        target_endpoint,
        &(&census, KEYS),
    )?;
    let outcomes = [omitted];
    let nodes = [target_endpoint.resource_key()?];
    let no_edges = [];
    let no_findings = [];
    let observed = [ScopeOutcome::Complete];
    let linked_scope = ScopeEvidence::new(target_endpoint, 1, &observed, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let valid_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &outcomes,
        evidence: &no_findings,
    })?;
    let valid_index = valid_graph.neighborhood_index(std::slice::from_ref(&linked_scope))?;
    assert_eq!(
        valid_index.assess(target_endpoint)?.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );

    let omitted_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &no_edges,
        evidence: &no_findings,
    })?;
    let scope = ScopeEvidence::for_empty_target_from_native_census(target_endpoint, &native, 0)?;
    let index = omitted_graph.neighborhood_index(std::slice::from_ref(&scope))?;
    let assessment = index.assess(target_endpoint)?;
    assert!(assessment.forward.is_empty());
    assert!(assessment.reverse.is_empty());
    assert_eq!(assessment.scope_state, ScopeState::Complete);
    assert_eq!(assessment.reference_state, ReferenceState::Complete);
    assert_eq!(assessment.decision, NeighborhoodDecision::Isolated);
    assert!(matches!(
        index.assess(endpoint("i-not-in-graph")?),
        Err(GraphError::InvalidEndpoint)
    ));

    let recovered_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &outcomes,
        evidence: &no_findings,
    })?;
    let recovered_index =
        recovered_graph.neighborhood_index(std::slice::from_ref(&linked_scope))?;
    assert_eq!(
        recovered_index.assess(target_endpoint)?.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    Ok(())
}

#[test]
fn canonical_graph_partial_and_missing_scopes_remain_indeterminate() -> Result<(), Box<dyn Error>> {
    let target = endpoint("i-scope-controls")?;
    let observation = endpoint_observation(target)?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = complete_authority()?;
    let (directory, file) = native_census_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let nodes = [target.resource_key()?];
    let no_edges = [];
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &no_edges,
        evidence: &no_findings,
    })?;
    let missing = graph.neighborhood_index(&[])?;
    let missing_assessment = missing.assess(target)?;
    assert!(missing_assessment.missing_scope);
    assert_eq!(
        missing_assessment.reference_state,
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(
        missing_assessment.decision,
        NeighborhoodDecision::Indeterminate
    );

    let partial_outcomes = [ScopeOutcome::Partial];
    let partial = ScopeEvidence::for_target(target, 1, &partial_outcomes)?;
    let partial_native = partial.with_native_authority(&native, 0)?;
    assert_eq!(partial_native.state(), ScopeState::Incomplete);
    let index = graph.neighborhood_index(std::slice::from_ref(&partial_native))?;
    let assessment = index.assess(target)?;
    assert_eq!(assessment.scope_state, ScopeState::Incomplete);
    assert_eq!(assessment.reference_state, ReferenceState::UnverifiedClaim);
    assert_eq!(assessment.decision, NeighborhoodDecision::Indeterminate);

    let complete = ScopeEvidence::for_empty_target_from_native_census(target, &native, 0)?;
    let partial_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &no_edges,
        evidence: &no_findings,
    })?;
    let resolved_index = partial_graph.neighborhood_index(std::slice::from_ref(&complete))?;
    assert_eq!(
        resolved_index.assess(target)?.reference_state,
        ReferenceState::Complete
    );
    assert_eq!(
        resolved_index.assess(target)?.decision,
        NeighborhoodDecision::Indeterminate
    );

    let recovered_graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &no_edges,
        evidence: &no_findings,
    })?;
    let target_index = recovered_graph.neighborhood_index(std::slice::from_ref(&complete))?;
    assert_eq!(
        target_index.assess(target)?.decision,
        NeighborhoodDecision::Isolated
    );
    Ok(())
}

#[test]
fn canonical_graph_directional_states_preserve_verified_and_unverified_incidence()
-> Result<(), Box<dyn Error>> {
    let outbound_source = endpoint("i-outbound-source")?;
    let outbound_target = endpoint("i-outbound-target")?;
    let inbound_source = endpoint("i-inbound-source")?;
    let inbound_target = endpoint("i-inbound-target")?;
    let mixed_source = endpoint("i-mixed-source")?;
    let mixed_target = endpoint("i-mixed-target")?;
    let mixed_other = endpoint("i-mixed-other")?;
    let outbound = verified_relationship(outbound_source, outbound_target)?;
    let inbound = verified_relationship(inbound_source, inbound_target)?;
    let verified = verified_relationship(mixed_source, mixed_target)?;
    let explicit_unverified = ReferenceOutcome::resolved(
        mixed_target,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target_for(mixed_other)?,
        mixed_other,
        KEYS,
    )?;
    let edges = [outbound, inbound, verified, explicit_unverified];
    let nodes = [
        outbound_source.resource_key()?,
        outbound_target.resource_key()?,
        inbound_source.resource_key()?,
        inbound_target.resource_key()?,
        mixed_source.resource_key()?,
        mixed_target.resource_key()?,
        mixed_other.resource_key()?,
    ];
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &no_findings,
    })?;
    let index = graph.neighborhood_index(&[])?;
    assert_eq!(
        index.assess(outbound_source)?.reference_state,
        ReferenceState::Complete
    );
    assert_eq!(
        index.assess(outbound_target)?.reference_state,
        ReferenceState::Complete
    );
    assert_eq!(
        index.assess(inbound_source)?.reference_state,
        ReferenceState::Complete
    );
    assert_eq!(
        index.assess(inbound_target)?.reference_state,
        ReferenceState::Complete
    );
    assert_eq!(
        index.assess(mixed_source)?.reference_state,
        ReferenceState::Complete
    );
    assert_eq!(
        index.assess(mixed_target)?.reference_state,
        ReferenceState::UnverifiedClaim
    );
    Ok(())
}

#[test]
fn canonical_graph_preserves_native_verified_neighbors_directionally() -> Result<(), Box<dyn Error>>
{
    let target_endpoint = endpoint("i-linked-target")?;
    let observation = endpoint_observation(target_endpoint)?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = complete_authority()?;
    let (directory, file) = native_census_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        target_endpoint,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target()?,
        target_endpoint,
        &(&census, KEYS),
    )?;
    assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedResolved);
    let outcomes = [outcome];
    let nodes = [target_endpoint.resource_key()?];
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &outcomes,
        evidence: &no_findings,
    })?;
    let observed = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(target_endpoint, 1, &observed, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = graph.neighborhood_index(std::slice::from_ref(&scope))?;
    let assessment = index.assess(target_endpoint)?;
    assert_eq!(assessment.reference_state, ReferenceState::Complete);
    assert_eq!(assessment.ambiguous_claims, 0);
    assert_eq!(assessment.forward.len(), 1);
    assert_eq!(assessment.reverse.len(), 1);
    assert!(std::ptr::eq(
        assessment.forward[0],
        assessment.reverse[0].outcome()
    ));
    assert_eq!(
        assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_complete_native_scope(&assessment, &observed);
    Ok(())
}

#[test]
fn canonical_graph_preserves_ambiguous_incidence_without_inventing_candidates()
-> Result<(), Box<dyn Error>> {
    let source = endpoint("i-0-source")?;
    let first = endpoint("i-candidate-a")?;
    let omitted = endpoint("i-candidate-b")?;
    let observations = [
        endpoint_observation_with_value(source, "source-not-target")?,
        endpoint_observation(first)?,
        endpoint_observation(omitted)?,
    ];
    let entries = endpoint_evidence(&observations);
    let authority = census::complete(u32::try_from(entries.len())?, 1);
    authority.validate()?;
    let (directory, file) = native_census_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let claim = ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target()?,
        &[first, omitted],
        &(&census, KEYS),
    )?;
    assert_eq!(claim.resolution(), ResolutionStatus::VerifiedAmbiguous);
    let outcomes = [claim];
    let nodes = [source.resource_key()?, first.resource_key()?];
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &outcomes,
        evidence: &no_findings,
    })?;
    let observed = [ScopeOutcome::Complete];
    let source_outcome = outcomes.first().ok_or("missing claim")?;
    let scope = ScopeEvidence::new(source, 1, &observed, source_outcome)?
        .with_native_authority(&native, 0)?;
    let index = graph.neighborhood_index(std::slice::from_ref(&scope))?;

    let source_assessment = index.assess(source)?;
    let source_claim = source_assessment
        .forward
        .first()
        .ok_or("missing source claim")?;
    assert_eq!(source_assessment.ambiguous_claims, 1);
    assert_eq!(source_assessment.reference_state, ReferenceState::Ambiguous);
    assert_eq!(
        source_assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_complete_native_scope(&source_assessment, &observed);
    assert!(matches!(
        source_claim.claimed_resolution(),
        Resolution::Ambiguous(candidates)
            if source_claim.resolution() == ResolutionStatus::VerifiedAmbiguous
                && candidates.as_ref() == &[first, omitted][..]
    ));

    let candidate_assessment = index.assess(first)?;
    let reverse_claim = candidate_assessment
        .reverse
        .first()
        .ok_or("missing reverse claim")?;
    assert!(std::ptr::eq(*source_claim, reverse_claim.outcome()));
    assert_eq!(
        candidate_assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert!(matches!(
        index.assess(omitted),
        Err(GraphError::InvalidEndpoint)
    ));
    Ok(())
}

#[test]
fn canonical_graph_keeps_full_endpoint_identity_for_shared_ids() -> Result<(), Box<dyn Error>> {
    let identities = [
        endpoint("i-shared")?,
        scoped_endpoint("210987654321", REGION, KIND, "i-shared")?,
        scoped_endpoint(ACCOUNT, "us-west-2", KIND, "i-shared")?,
        scoped_endpoint(ACCOUNT, REGION, "AWS::S3::Bucket", "i-shared")?,
    ];
    let edges = identities
        .iter()
        .map(|source| {
            ReferenceOutcome::unresolved(
                *source,
                &ReferenceRelation::new("attached-to", EdgeSource::InferredExact),
                target_for(*source)?,
                KEYS,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let nodes = identities
        .iter()
        .map(|endpoint| endpoint.resource_key())
        .collect::<Result<Vec<_>, _>>()?;
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &no_findings,
    })?;
    let index = graph.neighborhood_index(&[])?;
    for endpoint in identities {
        let assessment = index.assess(endpoint)?;
        assert_eq!(assessment.forward.len(), 1);
        assert_eq!(assessment.reference_state, ReferenceState::Unresolved);
        assert_eq!(
            assessment.decision,
            NeighborhoodDecision::ReferenceClaimsObserved
        );
    }
    Ok(())
}

#[test]
fn unbound_scope_preserves_observed_self_reference() -> Result<(), Box<dyn Error>> {
    let target = endpoint("i-isolated")?;
    let source = verified_self_reference(target)?;
    let outcomes = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(target, 1, &outcomes, &source)?;
    assert!(!scope.is_verified_for(target));
    assert!(scope.is_linked_to(&source));

    let index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&source),
        std::slice::from_ref(&scope),
    )?;
    let neighborhood = index.neighborhood(target);
    assert_eq!(
        neighborhood
            .scope_source()
            .map(|outcome| outcome.resolution()),
        Some(ResolutionStatus::VerifiedResolved)
    );
    assert_eq!(neighborhood.forward().len(), 1);
    assert_eq!(neighborhood.reverse().len(), 1);
    assert!(std::ptr::eq(
        *neighborhood
            .forward()
            .first()
            .ok_or("missing forward self-reference")?,
        neighborhood
            .reverse()
            .first()
            .ok_or("missing reverse self-reference")?
            .outcome(),
    ));
    assert_eq!(neighborhood.scope_state(), ScopeState::Incomplete);
    assert_eq!(
        neighborhood.decision(),
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    Ok(())
}

#[test]
fn unknown_scope_is_indeterminate() -> Result<(), Box<dyn Error>> {
    let target = endpoint("i-unknown-scope")?;
    let index = EdgeIndex::build(&[])?;
    let neighborhood = index.neighborhood(target);
    assert_eq!(neighborhood.scope_state(), ScopeState::Missing);
    assert!(neighborhood.scope_outcomes().is_none());
    assert_eq!(neighborhood.decision(), NeighborhoodDecision::Indeterminate);
    Ok(())
}

#[test]
fn unverified_claim_is_observed_not_isolated() -> Result<(), Box<dyn Error>> {
    let target_endpoint = endpoint("i-unverified-claim")?;
    let claim = ReferenceOutcome::resolved(
        target_endpoint,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target()?,
        target_endpoint,
        KEYS,
    )?;
    let index = EdgeIndex::build(std::slice::from_ref(&claim))?;
    let neighborhood = index.neighborhood(target_endpoint);
    assert_eq!(
        index.reference_state(target_endpoint),
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(
        neighborhood.decision(),
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    Ok(())
}

#[test]
fn partial_scope_after_complete_scope_is_not_isolated() -> Result<(), Box<dyn Error>> {
    let target = endpoint("i-partial-after-isolation")?;
    let source = verified_self_reference(target)?;
    let complete_outcomes = [ScopeOutcome::Complete];
    let complete_scope = ScopeEvidence::new(target, 1, &complete_outcomes, &source)?;
    let accepted_index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&source),
        std::slice::from_ref(&complete_scope),
    )?;
    assert_eq!(
        accepted_index.neighborhood(target).decision(),
        NeighborhoodDecision::ReferenceClaimsObserved
    );

    let partial_outcomes = [ScopeOutcome::Complete, ScopeOutcome::Partial];
    let partial_scope = ScopeEvidence::new(target, 2, &partial_outcomes, &source)?;
    let rejected_index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&source),
        std::slice::from_ref(&partial_scope),
    )?;
    let rejected = rejected_index.neighborhood(target);
    assert_eq!(rejected.scope_state(), ScopeState::Incomplete);
    assert_eq!(rejected.scope_outcomes(), Some(partial_outcomes.as_slice()));
    assert_eq!(
        rejected.decision(),
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_ne!(rejected.decision(), NeighborhoodDecision::Isolated);
    Ok(())
}

#[path = "aiedge/behavior.rs"]
mod behavior;
