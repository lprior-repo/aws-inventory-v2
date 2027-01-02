use crate::support::{
    ACCOUNT, KIND, OTHER_KIND, REGION, SnapshotPins, committed, committed_snapshot, endpoint,
    endpoint_evidence, observation, observation_for_endpoint, observation_with_fields,
    record_for_term, reference, resolved_outcome, wildcard_for, wildcard_grant,
};
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, MAX_COMPONENTS, MAX_PATH_FIELDS, Reference,
    ReferenceGrantKey, ReferenceGrants, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    ReferenceSection, ReferenceTerm, Resolution, ResolutionStatus,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ResourceId};
use inventory_core::record::Exclusions;

#[path = "behavior/codec_limits.rs"]
mod codec_limits;
#[path = "behavior/header.rs"]
mod header;
#[path = "behavior/opaque.rs"]
mod opaque;
#[path = "behavior/reload.rs"]
mod reload;

#[test]
fn graph_retains_verification_state_independently_of_claim_order()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceKey};

    let key = |id: &str| -> Result<ResourceKey, Box<dyn std::error::Error>> {
        Ok(ResourceKey {
            account: AccountId::parse(ACCOUNT)?,
            region: Region::parse(REGION)?,
            kind: Kind::parse(KIND)?,
            id: ResourceId::parse(id)?,
        })
    };
    let nodes = [key("i-source")?, key("i-target")?];
    let verified = resolved_outcome()?;
    let bytes = verified.encode_to_vec()?;
    let mut edges = [ReferenceOutcome::decode(&bytes)?, verified];
    for _ in 0..2 {
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &edges,
            evidence: &[],
        })?;
        let [first, second] = graph.edges() else {
            return Err("graph lost an edge outcome".into());
        };
        assert_eq!(first.resolution(), ResolutionStatus::VerifiedResolved);
        assert_eq!(
            first.edge().ok_or("missing verified edge")?.to().id(),
            "i-target"
        );
        assert_eq!(second.resolution(), ResolutionStatus::UnverifiedClaim);
        assert!(second.edge().is_none());
        edges.reverse();
    }
    Ok(())
}

fn selected_reference(value: &str) -> Result<Reference<'_>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        value,
        &[KIND, OTHER_KIND],
    )
}

fn resolution_wire(ids: &[&str]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    {
        let mut encoder = minicbor::Encoder::new(&mut bytes);
        encoder.array(u64::try_from(ids.len())?)?;
        for id in ids {
            encoder.array(4)?;
            encoder.str(ACCOUNT)?;
            encoder.str(REGION)?;
            encoder.str(KIND)?;
            encoder.str(id)?;
        }
    }
    Ok(bytes)
}

fn compound_reference_wire_slots(
    bytes: &[u8],
) -> Result<(usize, usize, usize, usize), Box<dyn std::error::Error>> {
    let mut decoder = minicbor::Decoder::new(bytes);
    if decoder.array()? != Some(8) {
        return Err("expected an eight-field outcome".into());
    }
    for _ in 0..5 {
        decoder.skip()?;
    }
    if decoder.array()? != Some(8) {
        return Err("expected a compound target".into());
    }
    for _ in 0..7 {
        decoder.skip()?;
    }
    let component_header = decoder.position();
    let count = decoder.array()?.ok_or("indefinite components")?;
    if count == 0 || decoder.array()? != Some(3) {
        return Err("missing first component".into());
    }
    decoder.u8()?;
    let path_count = decoder.position();
    decoder.skip()?;
    let path_end = decoder.position();
    decoder.str()?;
    for _ in 1..count {
        decoder.skip()?;
    }
    Ok((path_count, path_end, component_header, decoder.position()))
}

#[test]
fn two_sources_for_one_edge_stay_traceable_through_codec() -> Result<(), Box<dyn std::error::Error>>
{
    let outcome = resolved_outcome()?;
    assert!(outcome.evidence_traceable());
    assert_eq!(outcome.evidence_keys(), &["evidence-a", "evidence-b"]);
    assert_eq!(outcome.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(outcome.relation(), "attached-to");
    assert_eq!(outcome.from().id(), "i-source");

    let edge = outcome.edge().ok_or("resolved outcome lacks an edge")?;
    assert_eq!(edge.from().resource_key()?, outcome.from().resource_key()?);
    assert_eq!(edge.to().id(), "i-target");
    assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
    assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);

    let bytes = outcome.encode_to_vec()?;
    let unverified = ReferenceOutcome::decode(&bytes)?;
    assert_eq!(unverified, outcome);
    assert!(unverified.edge().is_none());
    let source_observation = observation("i-source", "source-value")?;
    let target_observation = observation("i-target", "i-field-value")?;
    let entries = [&source_observation, &target_observation]
        .map(|observation| endpoint_evidence(observation, &[]));
    let records = committed(&entries, &[wildcard_for(&outcome)?])?;
    let evidence = records.evidence(&entries)?;
    let decoded = ReferenceOutcome::decode_with_evidence(&bytes, &evidence)?;
    assert_eq!(decoded.edge(), Some(edge));
    assert_eq!(decoded, outcome);
    assert_eq!(decoded.evidence_keys(), &["evidence-a", "evidence-b"]);
    assert_eq!(decoded.target().path(), &[101]);
    assert_eq!(decoded.target().mode(), RelationTargetMode::SelectedFields);
    assert_eq!(decoded.target().candidate_kinds(), &[KIND, OTHER_KIND]);
    assert_eq!(decoded.target().value(), "i-field-value");
    assert!(decoded.evidence_traceable());

    let mut buffer = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut buffer);
    outcome.encode(&mut encoder)?;
    assert_eq!(buffer, bytes);
    Ok(())
}

#[test]
fn section_preserves_resolved_ambiguous_and_unresolved_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    let source = endpoint("i-source")?;
    let target = endpoint("i-target")?;
    let a = endpoint("i-a")?;
    let b = endpoint("i-b")?;
    let ambiguous_target = selected_reference("i-ambiguous-value")?;
    let observations = [
        observation_for_endpoint(a, &ambiguous_target)?,
        observation_for_endpoint(b, &ambiguous_target)?,
        observation(source.id(), "source-value")?,
        observation(target.id(), "i-field-value")?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| endpoint_evidence(observation, &[]));
    let selected = reference()?;
    let mut grants = [
        wildcard_grant(source, "attached-to", EdgeSource::ReviewedRule, &selected)?,
        wildcard_grant(source, "attached-to", EdgeSource::Model, &ambiguous_target)?,
    ];
    grants.sort_unstable_by_key(|row| row.key);
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let resolved = ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        selected,
        target,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let ambiguous = ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        ambiguous_target,
        &[a, b],
        &(&evidence, &["evidence-a"]),
    )?;
    assert!(!ambiguous.evidence_traceable());
    assert!(ambiguous.edge().is_none());
    let Resolution::Ambiguous(candidates) = ambiguous.claimed_resolution() else {
        return Err("ambiguous outcome lost its candidates".into());
    };
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates.first().map(|item| item.id()), Some("i-a"));
    assert_eq!(candidates.get(1).map(|item| item.id()), Some("i-b"));

    let unresolved = ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::InferredExact),
        selected_reference("i-missing-value")?,
        &["evidence-a"],
    )?;
    assert!(unresolved.edge().is_none());
    assert_eq!(unresolved.provenance(), EdgeSource::InferredExact);

    let section = ReferenceSection::new(vec![resolved, ambiguous, unresolved])?;
    for key in ["evidence-a", "evidence-b"] {
        assert!(section.edges_for_evidence(key).next().is_none());
    }
    let bytes = section.encode_to_vec()?;
    let decoded = ReferenceSection::decode(&bytes)?;
    assert_eq!(decoded, section);
    let [raw_resolved, raw_ambiguous, raw_unresolved] = decoded.entries() else {
        return Err("expected three decoded claims".into());
    };
    assert_eq!(raw_resolved.resolution(), ResolutionStatus::UnverifiedClaim);
    assert_eq!(
        raw_ambiguous.resolution(),
        ResolutionStatus::UnverifiedClaim
    );
    assert_eq!(raw_unresolved.resolution(), ResolutionStatus::Unresolved);
    for key in ["evidence-a", "evidence-b"] {
        assert!(decoded.edges_for_evidence(key).next().is_none());
    }
    let resolved_decoded = ReferenceSection::decode_with_evidence(&bytes, &evidence)?;
    assert_eq!(resolved_decoded, section);
    let [next_resolved, next_ambiguous, next_unresolved] = resolved_decoded.entries() else {
        return Err("expected three reference outcomes".into());
    };
    assert_eq!(
        next_resolved.resolution(),
        ResolutionStatus::VerifiedResolved
    );
    assert_eq!(
        next_ambiguous.resolution(),
        ResolutionStatus::VerifiedAmbiguous
    );
    assert_eq!(
        next_resolved.claimed_resolution(),
        &Resolution::Resolved(target)
    );
    assert!(
        matches!(next_ambiguous.claimed_resolution(), Resolution::Ambiguous(ambiguous_candidates)
        if ambiguous_candidates.as_ref() == [a, b].as_slice())
    );
    assert_eq!(next_unresolved.resolution(), ResolutionStatus::Unresolved);
    for key in ["evidence-a", "evidence-b"] {
        let mut matches = resolved_decoded.edges_for_evidence(key);
        let edge = matches.next().ok_or("expected evidence-backed edge")?;
        assert_eq!(edge.from().id(), "i-source");
        assert_eq!(edge.to().id(), "i-target");
        assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
        assert!(matches.next().is_none());
    }
    assert!(
        resolved_decoded
            .edges_for_evidence("evidence-c")
            .next()
            .is_none()
    );

    let empty = ReferenceSection::new(Vec::new())?;
    let empty_bytes = empty.encode_to_vec()?;
    assert_eq!(ReferenceSection::decode(&empty_bytes)?, empty);
    Ok(())
}

#[test]
fn compound_targets_keep_every_constraint_and_reject_contradictions()
-> Result<(), Box<dyn std::error::Error>> {
    let bound = ReferenceTerm::new(
        RelationTargetMode::BoundContextFields,
        &[11, 12],
        "namespace",
    )?;
    let canonical = ReferenceTerm::new(RelationTargetMode::CanonicalId, &[], "i-other")?;
    let target = reference()?.with_components(vec![bound.clone(), canonical.clone()])?;
    let unresolved = ReferenceOutcome::unresolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target.clone(),
        &["one"],
    )?;
    let bytes = unresolved.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode(&bytes)?;
    let namespace_changed =
        crate::support::replace_occurrence(&bytes, b"namespace", b"wrongname", 0)?;
    let changed_unresolved = ReferenceOutcome::decode(&namespace_changed)?;
    assert_eq!(
        changed_unresolved
            .target()
            .components()
            .first()
            .map(ReferenceTerm::value),
        Some("wrongname"),
    );
    assert!(changed_unresolved.edge().is_none());
    assert_eq!(
        decoded.target().components(),
        &[bound.clone(), canonical.clone()]
    );
    assert_eq!(decoded.claimed_resolution(), &Resolution::Unresolved);
    assert_eq!(decoded.target().path(), &[101]);
    assert_eq!(
        decoded
            .target()
            .components()
            .first()
            .map(ReferenceTerm::path),
        Some([11, 12].as_slice())
    );
    let build = |next_target| {
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            &ReferenceRelation::new("uses", EdgeSource::Model),
            next_target,
            endpoint("i-other")?,
            &["one"],
        )
    };
    let accepted = build(target)?;
    let resolved_bytes = accepted.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&resolved_bytes)?, accepted);
    let damaged = crate::support::replace_occurrence(&resolved_bytes, b"i-other", b"i-wrong", 0)?;
    assert_eq!(
        ReferenceOutcome::decode(&damaged),
        Err(CodecError::Resolution)
    );
    let mismatch = ReferenceTerm::new(RelationTargetMode::CanonicalId, &[], "i-wrong")?;
    assert_eq!(
        build(reference()?.with_components(vec![bound.clone(), mismatch])?),
        Err(CodecError::Resolution)
    );
    assert!(build(reference()?.with_components(vec![bound.clone()])?).is_ok());
    let maximum = build(reference()?.with_components(vec![bound.clone(); MAX_COMPONENTS])?)?;
    let max_encoded_len = maximum.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&max_encoded_len)?, maximum);
    let (_, _, component_header, component_end) = compound_reference_wire_slots(&max_encoded_len)?;
    let mut eight_component_wire = max_encoded_len.clone();
    *eight_component_wire
        .get_mut(component_header)
        .ok_or("component count missing")? = 0x88;
    let mut eighth_component = Vec::new();
    {
        let mut encoder = minicbor::Encoder::new(&mut eighth_component);
        encoder.array(3)?;
        encoder.u8(2)?;
        encoder.array(2)?;
        encoder.u32(11)?;
        encoder.u32(12)?;
        encoder.str("namespace")?;
    }
    eight_component_wire.splice(component_end..component_end, eighth_component);
    assert_eq!(
        ReferenceOutcome::decode(&eight_component_wire),
        Err(CodecError::Target)
    );
    assert_eq!(ReferenceOutcome::decode(&max_encoded_len)?, maximum);
    assert_eq!(
        reference()?.with_components(vec![bound; MAX_COMPONENTS.saturating_add(1)]),
        Err(CodecError::Target)
    );
    assert_eq!(
        ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[], "namespace"),
        Err(CodecError::Target)
    );
    Ok(())
}

#[test]
fn contradictory_same_path_terms_cannot_resolve_but_remain_unresolved()
-> Result<(), Box<dyn std::error::Error>> {
    let primary = ReferenceTerm::new(RelationTargetMode::SelectedFields, &[101], "i-field-value")?;
    let conflict = ReferenceTerm::new(RelationTargetMode::SelectedFields, &[101], "i-target")?;
    let target = reference()?.with_components(vec![conflict.clone()])?;
    let unresolved = ReferenceOutcome::unresolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target.clone(),
        &["evidence-a", "evidence-b"],
    )?;
    assert_eq!(unresolved.target().value(), primary.value());
    assert_eq!(
        unresolved.target().components(),
        std::slice::from_ref(&conflict)
    );
    assert!(unresolved.edge().is_none());

    let unresolved_bytes = unresolved.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode(&unresolved_bytes)?;
    assert_eq!(decoded, unresolved);
    assert_eq!(decoded.target().components(), &[conflict]);
    for length in 1..=MAX_PATH_FIELDS {
        let end = 101_u32
            .checked_add(u32::try_from(length)?)
            .ok_or(CodecError::Target)?;
        let path: Vec<u32> = (101..end).collect();
        let value = format!("i-path-{length}");
        let term = ReferenceTerm::new(RelationTargetMode::BoundContextFields, &path, &value)?;
        let resolved_target = reference()?.with_components(vec![term])?;
        let outcome = ReferenceOutcome::unresolved(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            resolved_target,
            &["evidence-a", "evidence-b"],
        )?;
        let bytes = outcome.encode_to_vec()?;
        assert_eq!(ReferenceOutcome::decode(&bytes)?, outcome);
        if length == MAX_PATH_FIELDS {
            let (path_count_at, path_end, _, _) = compound_reference_wire_slots(&bytes)?;
            let mut nine_path_wire = bytes.clone();
            *nine_path_wire
                .get_mut(path_count_at)
                .ok_or("path count missing")? = 0x89;
            let mut ninth = Vec::new();
            {
                let mut encoder = minicbor::Encoder::new(&mut ninth);
                encoder.u32(109)?;
            }
            nine_path_wire.splice(path_end..path_end, ninth);
            assert_eq!(
                ReferenceOutcome::decode(&nine_path_wire),
                Err(CodecError::Target)
            );
            assert_eq!(ReferenceOutcome::decode(&bytes)?, outcome);
        }
    }

    let source = endpoint("i-source")?;
    let candidates = [endpoint("i-a")?, endpoint("i-b")?];
    assert_eq!(
        ReferenceOutcome::resolved(
            source,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            target.clone(),
            endpoint("i-target")?,
            &["evidence-a", "evidence-b"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            source,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            target,
            &candidates,
            &["evidence-a", "evidence-b"],
        ),
        Err(CodecError::Resolution)
    );

    let layout = crate::support::outcome_layout(&unresolved_bytes)?;
    for (status, ids) in [(1, &["i-target"][..]), (2, &["i-a", "i-b"][..])] {
        let mut wire = unresolved_bytes.clone();
        *wire.get_mut(layout.status).ok_or("status byte missing")? = status;
        let replacement = resolution_wire(ids)?;
        drop(wire.splice(layout.resolution.0..layout.resolution.1, replacement));
        assert_eq!(ReferenceOutcome::decode(&wire), Err(CodecError::Resolution));
        assert_eq!(ReferenceOutcome::decode(&unresolved_bytes)?, unresolved);
    }

    let distinct_path = ReferenceTerm::new(RelationTargetMode::SelectedFields, &[102], "i-other")?;
    let consistent = reference()?.with_components(vec![distinct_path])?;
    let neighbor = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        consistent,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let neighbor_bytes = neighbor.encode_to_vec()?;
    let neighbor_decoded = ReferenceOutcome::decode(&neighbor_bytes)?;
    assert_eq!(neighbor_decoded, neighbor);
    assert!(neighbor_decoded.edge().is_none());
    let source_observation = observation("i-source", "source-value")?;
    let source_entry = endpoint_evidence(&source_observation, &[]);
    let neighbor_observation =
        observation_with_fields("i-target", &[(101, "i-field-value"), (102, "i-other")])?;
    let entries = [source_entry, endpoint_evidence(&neighbor_observation, &[])];
    let grant = [wildcard_for(&neighbor)?];
    let records = committed(&entries, &grant)?;
    let evidence = records.evidence(&entries)?;
    let section = ReferenceSection::new(vec![neighbor_decoded])?;
    let section_bytes = section.encode_to_vec()?;
    let resolved_section = ReferenceSection::decode_with_evidence(&section_bytes, &evidence)?;
    for key in ["evidence-a", "evidence-b"] {
        let edge = resolved_section
            .edges_for_evidence(key)
            .next()
            .ok_or("consistent two-key resolution did not project")?;
        assert_eq!(edge.to().id(), "i-target");
        assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
    }
    let missing_field = observation("i-target", "i-field-value")?;
    let incomplete_entries = [source_entry, endpoint_evidence(&missing_field, &[])];
    let resolved_records = committed(&incomplete_entries, &grant)?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(
            &section_bytes,
            &resolved_records.evidence(&incomplete_entries)?,
        ),
        Err(CodecError::Resolution)
    );

    let other_mode = ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[101], "i-other")?;
    let separate_namespace = reference()?.with_components(vec![other_mode])?;
    let outcome = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        separate_namespace,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let bytes = outcome.encode_to_vec()?;
    let resolved_decoded = ReferenceOutcome::decode(&bytes)?;
    assert_eq!(resolved_decoded, outcome);
    assert!(resolved_decoded.edge().is_none());
    let wrong = record_for_term(RelationTargetMode::BoundContextFields, &[101], "wrong")?;
    let right = record_for_term(RelationTargetMode::BoundContextFields, &[101], "i-other")?;
    let wrong_facet = Observation::new(
        missing_field.key().clone(),
        wrong,
        &Exclusions::none(),
        None,
    )?;
    let right_facet = Observation::new(
        missing_field.key().clone(),
        right,
        &Exclusions::none(),
        None,
    )?;
    let wrong_context = [BoundContext::new(&wrong_facet)?];
    let right_context = [BoundContext::new(&right_facet)?];
    let wrong_entries = [
        source_entry,
        endpoint_evidence(&missing_field, &wrong_context),
    ];
    let right_entries = [
        source_entry,
        endpoint_evidence(&missing_field, &right_context),
    ];
    let resolved_grant = [wildcard_for(&outcome)?];
    let resolved_wrong = committed(&wrong_entries, &resolved_grant)?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&bytes, &resolved_wrong.evidence(&wrong_entries)?),
        Err(CodecError::Resolution)
    );
    let resolved_right = committed(&right_entries, &resolved_grant)?;
    let decoded_bytes =
        ReferenceOutcome::decode_with_evidence(&bytes, &resolved_right.evidence(&right_entries)?)?;
    assert_eq!(
        decoded_bytes.edge().map(|edge| edge.to().id()),
        Some("i-target")
    );
    Ok(())
}

#[test]
fn shared_key_preserves_order_relation_and_nonprimary_endpoint()
-> Result<(), Box<dyn std::error::Error>> {
    let invalid_keys = |keys: &[&str]| {
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            reference()?,
            endpoint("i-target")?,
            keys,
        )
        .map(|_| ())
    };
    assert_eq!(invalid_keys(&[]), Err(CodecError::Evidence));
    assert_eq!(
        invalid_keys(&["evidence-a", "evidence-a"]),
        Err(CodecError::Evidence)
    );
    assert_eq!(
        invalid_keys(&["evidence-b", "evidence-a"]),
        Err(CodecError::Evidence)
    );

    let alternate = Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-1")?;
    let first = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let second = ReferenceOutcome::resolved(
        endpoint("i-next")?,
        &ReferenceRelation::new("inside", EdgeSource::InferredExact),
        selected_reference("subnet-value")?,
        alternate,
        &["aaa", "bbb", "evidence-b"],
    )?;
    let observations = [
        observation("i-next", "source-value")?,
        observation("i-source", "source-value")?,
        observation("i-target", "i-field-value")?,
        observation_for_endpoint(alternate, second.target())?,
    ];
    let mut grants = [wildcard_for(&first)?, wildcard_for(&second)?];
    grants.sort_unstable_by_key(|row| row.key);
    let bytes = ReferenceSection::new(vec![first, second])?.encode_to_vec()?;
    let entries = observations
        .each_ref()
        .map(|observation| endpoint_evidence(observation, &[]));
    let records = committed(&entries, &grants)?;
    let decoded = ReferenceSection::decode_with_evidence(&bytes, &records.evidence(&entries)?)?;
    let project = |key| {
        decoded
            .edges_for_evidence(key)
            .map(|edge| {
                (
                    edge.from().id(),
                    edge.to(),
                    edge.relation(),
                    edge.provenance(),
                    edge.evidence_keys(),
                )
            })
            .collect::<Vec<_>>()
    };
    let first_keys = &["evidence-a", "evidence-b"];
    let second_keys = &["aaa", "bbb", "evidence-b"];
    assert_eq!(
        project("evidence-b"),
        [
            (
                "i-source",
                endpoint("i-target")?,
                "attached-to",
                EdgeSource::ReviewedRule,
                first_keys.as_slice(),
            ),
            (
                "i-next",
                alternate,
                "inside",
                EdgeSource::InferredExact,
                second_keys.as_slice(),
            )
        ]
    );
    assert_eq!(
        project("evidence-a"),
        [(
            "i-source",
            endpoint("i-target")?,
            "attached-to",
            EdgeSource::ReviewedRule,
            first_keys.as_slice(),
        )]
    );
    for key in ["aaa", "bbb"] {
        assert_eq!(
            project(key),
            [(
                "i-next",
                alternate,
                "inside",
                EdgeSource::InferredExact,
                second_keys.as_slice(),
            )]
        );
    }
    for key in ["absent-key", "ccc"] {
        assert!(project(key).is_empty());
    }
    Ok(())
}

#[test]
fn exact_grants_separate_unique_ids_from_same_id_cross_kind_ambiguity()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint("i-source")?;
    let ambiguous_instance = endpoint("i-peer")?;
    let ambiguous_subnet = Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "i-peer")?;
    let first_target = endpoint("i-target-a")?;
    let second_target = endpoint("i-target-b")?;
    let selector = reference()?;
    let observations = [
        observation(ambiguous_instance.id(), selector.value())?,
        observation(from.id(), "source-value")?,
        observation(first_target.id(), selector.value())?,
        observation(second_target.id(), selector.value())?,
        observation_for_endpoint(ambiguous_subnet, &selector)?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| endpoint_evidence(observation, &[]));
    let ambiguous_id = ResourceId::parse(ambiguous_instance.id())?;
    let first_id = ResourceId::parse(first_target.id())?;
    let second_id = ResourceId::parse(second_target.id())?;
    let expected = [Some(&ambiguous_id), Some(&first_id), Some(&second_id)];
    let key = ReferenceGrantKey::new(from, "attached-to", EdgeSource::ReviewedRule, &selector)?;
    let grants = [ReferenceGrants {
        key,
        kind_mask: 3,
        expected: &expected,
    }];
    let section = ReferenceSection::new(vec![
        ReferenceOutcome::ambiguous(
            from,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            selector.clone(),
            &[ambiguous_instance, ambiguous_subnet],
            &["evidence-a", "evidence-b"],
        )?,
        ReferenceOutcome::resolved(
            from,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            selector.clone(),
            first_target,
            &["evidence-a", "evidence-b"],
        )?,
        ReferenceOutcome::resolved(
            from,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            selector,
            second_target,
            &["evidence-a", "evidence-b"],
        )?,
    ])?;
    let bytes = section.encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 3, &bytes)?;
    let verified = SnapshotPins::new(&directory)?.reload(&directory, &file, &entries)?;
    let [ambiguous, first, second] = verified.entries() else {
        return Err("expected one ambiguous and two independently resolved grant outcomes".into());
    };
    assert_eq!(ambiguous.resolution(), ResolutionStatus::VerifiedAmbiguous);
    assert!(matches!(
        ambiguous.claimed_resolution(),
        Resolution::Ambiguous(candidates)
            if candidates.as_ref() == [ambiguous_instance, ambiguous_subnet].as_slice()
    ));
    assert!(ambiguous.edge().is_none());
    for (outcome, target) in [(first, first_target), (second, second_target)] {
        assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedResolved);
        assert_eq!(outcome.claimed_resolution(), &Resolution::Resolved(target));
        assert!(outcome.evidence_traceable());
        assert!(outcome.edge().is_none());
    }
    for current_key in ["evidence-a", "evidence-b"] {
        let mut edges = verified.edges_for_evidence(current_key);
        for current_expected in [first_target, second_target] {
            let edge = edges.next().ok_or("independently pinned edge missing")?;
            assert_eq!(edge.from(), from);
            assert_eq!(edge.to(), current_expected);
            assert_eq!(edge.relation(), "attached-to");
            assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
            assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
        }
        assert!(edges.next().is_none());
    }
    Ok(())
}

#[test]
fn canonical_targets_require_exact_endpoint_id() -> Result<(), Box<dyn std::error::Error>> {
    let canonical = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        "i-canonical",
        &[KIND],
    )?;
    let matching = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        canonical.clone(),
        endpoint("i-canonical")?,
        &["evidence-a"],
    )?;
    let matching_bytes = matching.encode_to_vec()?;
    let unverified = ReferenceOutcome::decode(&matching_bytes)?;
    assert_eq!(unverified, matching);
    assert!(unverified.edge().is_none());
    let canonical_observation = observation_for_endpoint(endpoint("i-canonical")?, &canonical)?;
    let source_observation = observation("i-source", "source-value")?;
    let entries = [&canonical_observation, &source_observation]
        .map(|observation| endpoint_evidence(observation, &[]));
    let records = committed(&entries, &[wildcard_for(&matching)?])?;
    let decoded =
        ReferenceOutcome::decode_with_evidence(&matching_bytes, &records.evidence(&entries)?)?;
    assert_eq!(decoded, matching);
    assert_eq!(
        decoded.edge().map(|edge| edge.to().id()),
        Some("i-canonical")
    );

    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            canonical.clone(),
            endpoint("i-other")?,
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            canonical,
            &[endpoint("i-canonical")?, endpoint("i-other")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );

    assert_eq!(
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::CanonicalId,
            &[1],
            "i-canonical",
            &[KIND],
        ),
        Err(CodecError::Target)
    );
    Ok(())
}

#[test]
fn ambiguous_target_remains_unresolved_without_edge() -> Result<(), Box<dyn std::error::Error>> {
    let outcome = ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference()?,
        &[endpoint("i-a")?, endpoint("i-b")?],
        &["evidence-a", "evidence-b"],
    )?;
    assert!(outcome.edge().is_none());
    let outcome_bytes = outcome.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&outcome_bytes)?, outcome);

    let observations = [
        observation("i-a", "i-field-value")?,
        observation("i-b", "i-field-value")?,
        observation("i-c", "not-i-field-value")?,
        observation("i-source", "source-value")?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| endpoint_evidence(observation, &[]));
    let grant = [wildcard_for(&outcome)?];
    let records = committed(&entries, &grant)?;
    let evidence = records.evidence(&entries)?;
    let verified = ReferenceOutcome::ambiguous_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference()?,
        &[endpoint("i-a")?, endpoint("i-b")?],
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    assert_eq!(verified, outcome);
    assert_eq!(verified.resolution(), ResolutionStatus::VerifiedAmbiguous);
    assert!(verified.edge().is_none());
    let decoded = ReferenceOutcome::decode_with_evidence(&outcome_bytes, &evidence)?;
    assert_eq!(decoded, outcome);
    assert_eq!(decoded.resolution(), ResolutionStatus::VerifiedAmbiguous);
    assert!(decoded.edge().is_none());

    let third_match = observation("i-c", "i-field-value")?;
    let [a, b, _, source] = entries;
    let expanded = [a, b, endpoint_evidence(&third_match, &[]), source];
    let expanded_records = committed(&expanded, &grant)?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(
            &outcome_bytes,
            &expanded_records.evidence(&expanded)?,
        ),
        Err(CodecError::Resolution)
    );

    let wrong_candidate = ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference()?,
        &[endpoint("i-a")?, endpoint("i-c")?],
        &["evidence-a", "evidence-b"],
    )?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&wrong_candidate.encode_to_vec()?, &evidence),
        Err(CodecError::Resolution)
    );

    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            reference()?,
            &[endpoint("i-b")?, endpoint("i-a")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            reference()?,
            &[endpoint("i-a")?, endpoint("i-a")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            reference()?,
            &[endpoint("i-a")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            &ReferenceRelation::new("attached-to", EdgeSource::Model),
            reference()?,
            &[],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    Ok(())
}
