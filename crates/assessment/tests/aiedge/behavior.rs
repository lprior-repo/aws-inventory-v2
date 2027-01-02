use inventory_assessment::evidence::edge::{
    EdgeIndex, EdgeIndexError, NeighborhoodDecision, ReferenceState, ScopeCompleteness,
    ScopeEvidence, ScopeState,
};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, MAX_CANDIDATES,
    MAX_SECTION_ENTRIES, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    Resolution,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use sha2::{Digest, Sha256};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const KEYS: &[&str] = &["evidence-a"];

type TestResult = Result<(), Box<dyn Error>>;

fn endpoint(id: &str) -> Result<Endpoint<'_>, CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

fn target<'a>() -> Result<Reference<'a>, CodecError> {
    target_with_value("target-value")
}

fn target_with_value<'a>(value: &'a str) -> Result<Reference<'a>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        value,
        &[KIND],
    )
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
    let authority_bytes = super::complete_authority()?.encode()?;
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

#[test]
fn forward_and_reverse_lookups_retain_resolved_and_ambiguous_claims() -> TestResult {
    let source = endpoint("i-source")?;
    let ambiguous_source = endpoint("i-ambiguous-source")?;
    let resolved_target = endpoint("i-resolved-target")?;
    let first_candidate = endpoint("i-candidate-a")?;
    let second_candidate = endpoint("i-candidate-b")?;
    let resolved = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target()?,
        resolved_target,
        KEYS,
    )?;
    let ambiguous = ReferenceOutcome::ambiguous(
        ambiguous_source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target()?,
        &[first_candidate, second_candidate],
        KEYS,
    )?;
    let outcomes = [resolved, ambiguous];
    let index = EdgeIndex::build(&outcomes)?;

    let source_claims = index.forward(source);
    assert_eq!(
        index.reference_state(source),
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(
        index.reference_state(resolved_target),
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(
        index.reference_state(ambiguous_source),
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(
        index.reference_state(first_candidate),
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(
        index.reference_state(second_candidate),
        ReferenceState::UnverifiedClaim
    );
    assert_eq!(index.reference_completeness(), ScopeCompleteness::Partial);
    assert_eq!(
        index.neighborhood(first_candidate).reference_state(),
        ReferenceState::UnverifiedClaim,
    );
    assert_eq!(
        index.neighborhood(first_candidate).reference_completeness(),
        ScopeCompleteness::Partial,
    );
    assert_eq!(source_claims.len(), 1);
    assert!(std::ptr::eq(
        *source_claims.first().ok_or("missing forward claim")?,
        outcomes.first().ok_or("missing source outcome")?,
    ));
    let ambiguous_claims = index.forward(ambiguous_source);
    assert_eq!(ambiguous_claims.len(), 1);
    assert!(std::ptr::eq(
        *ambiguous_claims
            .first()
            .ok_or("missing ambiguous forward claim")?,
        outcomes.get(1).ok_or("missing ambiguous outcome")?,
    ));

    let resolved_reverse = index.reverse(resolved_target);
    assert_eq!(resolved_reverse.len(), 1);
    assert!(std::ptr::eq(
        resolved_reverse
            .first()
            .ok_or("missing resolved reverse claim")?
            .outcome(),
        outcomes.first().ok_or("missing source outcome")?,
    ));
    for candidate in [first_candidate, second_candidate] {
        let reverse = index.reverse(candidate);
        assert_eq!(reverse.len(), 1);
        assert!(std::ptr::eq(
            reverse
                .first()
                .ok_or("missing ambiguous reverse claim")?
                .outcome(),
            outcomes.get(1).ok_or("missing ambiguous outcome")?,
        ));
    }
    let candidate_scope_outcomes = [ScopeOutcome::Complete];
    let candidate_scope = ScopeEvidence::new(
        first_candidate,
        1,
        &candidate_scope_outcomes,
        outcomes.get(1).ok_or("missing ambiguous outcome")?,
    )?;
    let candidate_index =
        EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&candidate_scope))?;
    let candidate_neighborhood = candidate_index.neighborhood(first_candidate);
    assert_eq!(candidate_neighborhood.scope_state(), ScopeState::Incomplete);
    assert_eq!(
        candidate_neighborhood.reference_state(),
        ReferenceState::UnverifiedClaim,
    );
    assert_eq!(
        candidate_neighborhood.reference_completeness(),
        ScopeCompleteness::Partial,
    );
    assert_eq!(
        candidate_neighborhood.decision(),
        NeighborhoodDecision::ReferenceClaimsObserved,
    );
    assert!(index.forward(resolved_target).is_empty());
    assert!(index.reverse(source).is_empty());
    assert!(index.forward(endpoint("i-unknown")?).is_empty());

    let Resolution::Ambiguous(candidates) = outcomes
        .get(1)
        .ok_or("missing ambiguous outcome")?
        .claimed_resolution()
    else {
        return Err("ambiguous claim lost its candidate list".into());
    };
    assert_eq!(
        candidates.as_ref(),
        &[first_candidate, second_candidate][..]
    );
    Ok(())
}

#[test]
fn unbound_self_loop_neighbors_remain_directionally_symmetric() -> TestResult {
    let target = endpoint("i-neighborhood")?;
    let source = verified_self_reference(target)?;
    let outcomes = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(target, 1, &outcomes, &source)?;
    let index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&source),
        std::slice::from_ref(&scope),
    )?;
    let neighborhood = index.neighborhood(target);
    assert_eq!(neighborhood.scope_state(), ScopeState::Incomplete);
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
    assert_eq!(
        neighborhood.decision(),
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    Ok(())
}

#[test]
fn partial_and_unbound_target_scopes_are_never_isolated() -> TestResult {
    let target = endpoint("i-partial-after-isolation")?;
    let source = verified_self_reference(target)?;
    let complete_outcomes = [ScopeOutcome::Complete];
    let complete_scope = ScopeEvidence::new(target, 1, &complete_outcomes, &source)?;
    let accepted_index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&source),
        std::slice::from_ref(&complete_scope),
    )?;
    let accepted = accepted_index.neighborhood(target);
    assert_eq!(accepted.scope_state(), ScopeState::Incomplete);
    assert_eq!(
        accepted.decision(),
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

#[test]
fn unrelated_and_mismatched_scopes_stay_indeterminate() -> TestResult {
    let target = endpoint("i-authority-boundary")?;
    let other_target = endpoint("i-other-authority-boundary")?;
    let other_scope_endpoint = Endpoint::new(ACCOUNT, "us-west-2", KIND, "i-authority-boundary")?;
    let outcomes = [ScopeOutcome::Complete];
    let unrelated_source = ReferenceOutcome::unresolved(
        other_target,
        &ReferenceRelation::new("attached-to", EdgeSource::InferredExact),
        super::target()?,
        KEYS,
    )?;
    let unrelated_scope = ScopeEvidence::new(target, 1, &outcomes, &unrelated_source)?;
    let unrelated_index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&unrelated_source),
        std::slice::from_ref(&unrelated_scope),
    )?;
    let unrelated = unrelated_index.neighborhood(target);
    assert_eq!(unrelated.scope_state(), ScopeState::Incomplete);
    assert_eq!(unrelated.decision(), NeighborhoodDecision::Indeterminate);

    let mismatched_scope =
        ScopeEvidence::new(other_scope_endpoint, 1, &outcomes, &unrelated_source)?;
    let mismatched_index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&unrelated_source),
        std::slice::from_ref(&mismatched_scope),
    )?;
    let mismatched = mismatched_index.neighborhood(target);
    assert_eq!(mismatched.scope_state(), ScopeState::Missing);
    assert_eq!(mismatched.scope_outcomes(), None);
    assert_eq!(mismatched.decision(), NeighborhoodDecision::Indeterminate);
    Ok(())
}

#[test]
fn s05_candidate_and_index_bounds_reject_then_recover() -> TestResult {
    let source = endpoint("i-source")?;
    let candidate_ids: Vec<String> = (0..=MAX_CANDIDATES)
        .map(|index| format!("i-candidate-{index:02}"))
        .collect();
    let reference = target_with_value(
        candidate_ids
            .first()
            .ok_or("missing candidate identifier")?
            .as_str(),
    )?;
    let candidates: Vec<_> = candidate_ids
        .iter()
        .map(|id| endpoint(id))
        .collect::<Result<_, _>>()?;

    assert!(matches!(
        ReferenceOutcome::ambiguous(
            source,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            reference.clone(),
            &candidates,
            KEYS,
        ),
        Err(CodecError::Resolution),
    ));
    let accepted_ambiguity = ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference,
        &candidates[..MAX_CANDIDATES],
        KEYS,
    )?;
    let complete_scope_outcomes = [ScopeOutcome::Complete];
    let complete_scope =
        ScopeEvidence::new(source, 1, &complete_scope_outcomes, &accepted_ambiguity)?;
    let accepted_index = EdgeIndex::build_with_scope_evidence(
        std::slice::from_ref(&accepted_ambiguity),
        std::slice::from_ref(&complete_scope),
    )?;
    for candidate in &candidates[..MAX_CANDIDATES] {
        assert_eq!(accepted_index.reverse(*candidate).len(), 1);
    }

    let unresolved_target = target()?;
    let mut outcomes = Vec::with_capacity(MAX_SECTION_ENTRIES + 1);
    for _ in 0..=MAX_SECTION_ENTRIES {
        outcomes.push(ReferenceOutcome::unresolved(
            source,
            &ReferenceRelation::new("attached-to", EdgeSource::InferredExact),
            unresolved_target.clone(),
            KEYS,
        )?);
    }
    assert!(matches!(
        EdgeIndex::build(&outcomes),
        Err(EdgeIndexError::CountLimit),
    ));
    let bounded_index = EdgeIndex::build(&outcomes[..MAX_SECTION_ENTRIES])?;
    assert_eq!(bounded_index.forward(source).len(), MAX_SECTION_ENTRIES);
    assert_eq!(
        bounded_index.reference_state(source),
        ReferenceState::Unresolved
    );
    let next_complete_scope_outcomes = [ScopeOutcome::Complete];
    let next_complete_scope = ScopeEvidence::new(
        source,
        1,
        &next_complete_scope_outcomes,
        outcomes.first().ok_or("missing unresolved outcome")?,
    )?;
    assert_eq!(next_complete_scope.state(), ScopeState::Incomplete);
    let scoped_index = EdgeIndex::build_with_scope_evidence(
        &outcomes[..MAX_SECTION_ENTRIES],
        std::slice::from_ref(&next_complete_scope),
    )?;
    assert_eq!(
        scoped_index.neighborhood(source).decision(),
        NeighborhoodDecision::ReferenceClaimsObserved,
    );
    Ok(())
}
