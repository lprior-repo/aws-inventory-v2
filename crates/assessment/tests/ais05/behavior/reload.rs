use super::selected_reference;
use crate::support::{
    ABSENT_KIND, ACCOUNT, KIND, OTHER_KIND, REGION, SnapshotPins, committed, committed_snapshot,
    committed_snapshot_with_authority, complete_authority, endpoint, endpoint_evidence,
    observation, observation_for_endpoint, observation_with_fields, reference,
    reference_with_value, resolved_outcome, wildcard_for, wildcard_grant,
};
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, MAX_BOUND_CONTEXTS,
    ReferenceOutcome, ReferenceRelation, ReferenceSection, ReferenceTerm, ResolutionStatus,
};
use inventory_assessment::snapshot::s06;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;

#[path = "../../../test_support/census.rs"]
mod census;

#[test]
fn broken_endpoint_cannot_resolve_and_previous_success_is_not_reused()
-> Result<(), Box<dyn std::error::Error>> {
    let valid = resolved_outcome()?;
    let outcome_bytes = valid.encode_to_vec()?;
    let unverified = ReferenceOutcome::decode(&outcome_bytes)?;
    assert_eq!(unverified, valid);
    assert!(unverified.edge().is_none());

    let source = observation("i-source", "source-value")?;
    let matching = observation("i-target", "i-field-value")?;
    let broken = observation("i-target", "not-i-field-value")?;
    let other = observation("i-other", "not-i-field-value")?;
    let second_match = observation("i-other", "i-field-value")?;
    let [
        source_entry,
        matching_entry,
        broken_entry,
        other_entry,
        second_match_entry,
    ] = [&source, &matching, &broken, &other, &second_match]
        .map(|observation| endpoint_evidence(observation, &[]));
    let valid_entries = [other_entry, source_entry, matching_entry];
    let broken_entries = [other_entry, source_entry, broken_entry];
    let ambiguous_entries = [second_match_entry, source_entry, matching_entry];
    let missing_source_entries = [other_entry, matching_entry];
    let grants = [wildcard_for(&valid)?];
    let valid_records = committed(&valid_entries, &grants)?;
    let broken_records = committed(&broken_entries, &grants)?;
    let ambiguous_records = committed(&ambiguous_entries, &grants)?;
    let missing_source_records = committed(&missing_source_entries, &grants)?;
    let valid_evidence = valid_records.evidence(&valid_entries)?;
    let broken_evidence = broken_records.evidence(&broken_entries)?;
    let ambiguous_evidence = ambiguous_records.evidence(&ambiguous_entries)?;
    let missing_source_evidence = missing_source_records.evidence(&missing_source_entries)?;

    let expected = valid.edge().ok_or("verified construction lacks an edge")?;
    assert_eq!(expected.to().id(), "i-target");
    let section = ReferenceSection::new(vec![valid.clone()])?;
    assert_eq!(
        section.edges_for_evidence("evidence-a").next(),
        Some(expected)
    );
    let section_bytes = section.encode_to_vec()?;
    assert!(
        ReferenceSection::decode(&section_bytes)?
            .edges_for_evidence("evidence-a")
            .next()
            .is_none()
    );
    let consume = |evidence: &EndpointEvidenceSet<'_>| {
        ReferenceSection::decode_with_evidence(&section_bytes, evidence)
    };
    let assert_replayed = || -> Result<(), CodecError> {
        let resolved_section = consume(&valid_evidence)?;
        for key in ["evidence-a", "evidence-b"] {
            let mut edges = resolved_section.edges_for_evidence(key);
            assert_eq!(edges.next(), Some(expected));
            assert!(edges.next().is_none());
        }
        Ok(())
    };
    assert_replayed()?;
    for invalid in [
        &broken_evidence,
        &ambiguous_evidence,
        &missing_source_evidence,
    ] {
        assert_eq!(consume(invalid), Err(CodecError::Resolution));
        assert_replayed()?;
    }

    for (id, evidence) in [
        ("i-target", &ambiguous_evidence),
        ("i-other", &broken_evidence),
    ] {
        assert_eq!(
            ReferenceOutcome::resolved_with_evidence(
                endpoint("i-source")?,
                &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
                reference()?,
                endpoint(id)?,
                &(evidence, &["evidence-a", "evidence-b"]),
            ),
            Err(CodecError::Resolution)
        );
    }
    let after = ReferenceOutcome::decode(&outcome_bytes)?;
    assert_eq!(after, valid);
    assert!(after.edge().is_none());
    Ok(())
}

#[test]
fn broken_second_entry_rejects_the_whole_section() -> Result<(), Box<dyn std::error::Error>> {
    let first = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let second = ReferenceOutcome::resolved(
        endpoint("i-source-2")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        selected_reference("i-other-value")?,
        endpoint("i-other")?,
        &["evidence-a", "evidence-b"],
    )?;
    let mut grants = [wildcard_for(&first)?, wildcard_for(&second)?];
    grants.sort_unstable_by_key(|row| row.key);
    let bytes = ReferenceSection::new(vec![first, second])?.encode_to_vec()?;
    let other = observation("i-other", "i-other-value")?;
    let broken_other = observation("i-other", "not-i-other-value")?;
    let source = observation("i-source", "source-value")?;
    let second_source = observation("i-source-2", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let [inner_source, inner_second_source, inner_target] =
        [&source, &second_source, &target].map(|observation| endpoint_evidence(observation, &[]));
    let valid_entries = [
        endpoint_evidence(&other, &[]),
        inner_source,
        inner_second_source,
        inner_target,
    ];
    let broken_entries = [
        endpoint_evidence(&broken_other, &[]),
        inner_source,
        inner_second_source,
        inner_target,
    ];
    let valid_records = committed(&valid_entries, &grants)?;
    let broken_records = committed(&broken_entries, &grants)?;
    let valid = valid_records.evidence(&valid_entries)?;
    let broken = broken_records.evidence(&broken_entries)?;
    let consume = |evidence: &EndpointEvidenceSet<'_>| {
        ReferenceSection::decode_with_evidence(&bytes, evidence)
    };

    assert_two_edges(&consume(&valid)?);
    assert_eq!(consume(&broken), Err(CodecError::Resolution));
    assert_two_edges(&consume(&valid)?);
    assert_two_edges(&ReferenceSection::decode(&bytes)?.revalidate(&valid)?);
    assert_eq!(
        consume(&valid)?.revalidate(&broken),
        Err(CodecError::Resolution)
    );
    Ok(())
}

#[test]
fn reload_preserves_live_edge_and_unresolved_claim_beside_retired_record()
-> Result<(), Box<dyn std::error::Error>> {
    let competitor = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-competing")?,
        &reference()?,
    )?;
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let observations = [&source, &target, &competitor];
    let entries = observations.map(|observation| endpoint_evidence(observation, &[]));
    let live = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let unresolved = ReferenceOutcome::unresolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::InferredExact),
        reference_with_value("missing-value")?,
        &["evidence-a"],
    )?;
    let grants = [wildcard_for(&live)?];
    let bytes = ReferenceSection::new(vec![live, unresolved])?.encode_to_vec()?;
    let live_authority = complete_authority(entries.len())?;
    let (directory, file) =
        committed_snapshot_with_authority(&entries, &grants, 2, &bytes, Some(&live_authority))?;
    assert_eq!(
        SnapshotPins::new(&directory)?.reload(&directory, &file, &entries),
        Err(CodecError::Resolution),
        "two live matching targets must reject the resolution"
    );

    let mut retired_competitor_authority = complete_census(&entries)?;
    retire_resource(&mut retired_competitor_authority, 2)?;
    let (next_directory, next_file) = committed_snapshot_with_authority(
        &entries,
        &grants,
        2,
        &bytes,
        Some(&retired_competitor_authority),
    )?;
    let reloaded =
        SnapshotPins::new(&next_directory)?.reload(&next_directory, &next_file, &entries)?;
    let [next_live, next_unresolved] = reloaded.entries() else {
        return Err("expected the live and unresolved reference outcomes".into());
    };
    assert_eq!(next_live.resolution(), ResolutionStatus::VerifiedResolved);
    assert!(next_live.evidence_traceable());
    assert_eq!(next_unresolved.resolution(), ResolutionStatus::Unresolved);
    assert_eq!(next_unresolved.target().value(), "missing-value");
    assert_eq!(next_unresolved.provenance(), EdgeSource::InferredExact);
    assert!(next_unresolved.edge().is_none());
    for key in ["evidence-a", "evidence-b"] {
        let mut edges = reloaded.edges_for_evidence(key);
        assert_eq!(
            edges.next().map(|edge| (
                edge.from().id(),
                edge.to().id(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            )),
            Some((
                "i-source",
                "i-target",
                "attached-to",
                EdgeSource::ReviewedRule,
                ["evidence-a", "evidence-b"].as_slice(),
            ))
        );
        assert!(edges.next().is_none());
    }

    let restored_authority = complete_authority(entries.len())?;
    let (pending_directory, pending_file) =
        committed_snapshot_with_authority(&entries, &grants, 2, &bytes, Some(&restored_authority))?;
    assert_eq!(
        SnapshotPins::new(&pending_directory)?.reload(&pending_directory, &pending_file, &entries),
        Err(CodecError::Resolution),
        "restoring the competitor to live census must reject the resolution"
    );

    for (retired_member, role) in [(0, "source"), (1, "target")] {
        let mut retired_endpoint_authority = complete_census(&entries)?;
        retire_resource(&mut retired_endpoint_authority, retired_member)?;
        if retired_member == 1 {
            retire_resource(&mut retired_endpoint_authority, 2)?;
        }
        let (queued_directory, candidate_file) = committed_snapshot_with_authority(
            &entries,
            &grants,
            2,
            &bytes,
            Some(&retired_endpoint_authority),
        )?;
        assert_eq!(
            SnapshotPins::new(&queued_directory)?.reload(
                &queued_directory,
                &candidate_file,
                &entries
            ),
            Err(CodecError::Resolution),
            "retired {role} endpoint authorized a resolution"
        );
    }

    let (candidate_directory, queued_file) = committed_snapshot_with_authority(
        &entries,
        &grants,
        2,
        &bytes,
        Some(&retired_competitor_authority),
    )?;
    let recovered = SnapshotPins::new(&candidate_directory)?.reload(
        &candidate_directory,
        &queued_file,
        &entries,
    )?;
    let [live_snapshot, unresolved_file] = recovered.entries() else {
        return Err("expected the live and unresolved reference outcomes".into());
    };
    assert_eq!(
        live_snapshot.resolution(),
        ResolutionStatus::VerifiedResolved
    );
    assert!(live_snapshot.evidence_traceable());
    assert!(live_snapshot.edge().is_none());
    for key in ["evidence-a", "evidence-b"] {
        let mut edges = recovered.edges_for_evidence(key);
        let edge = edges.next().ok_or("recovered edge is absent")?;
        assert_eq!(edge.from().id(), "i-source");
        assert_eq!(edge.to().id(), "i-target");
        assert_eq!(edge.relation(), "attached-to");
        assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(edge.evidence_keys(), ["evidence-a", "evidence-b"]);
        assert!(edges.next().is_none());
    }
    assert_eq!(unresolved_file.resolution(), ResolutionStatus::Unresolved);
    assert!(unresolved_file.edge().is_none());
    Ok(())
}

fn assert_two_edges(section: &ReferenceSection<'_>) {
    for key in ["evidence-a", "evidence-b"] {
        let mut edges = section.edges_for_evidence(key);
        for (source, target) in [("i-source", "i-target"), ("i-source-2", "i-other")] {
            assert_eq!(
                edges.next().map(|edge| (
                    edge.from().id(),
                    edge.to().id(),
                    edge.relation(),
                    edge.provenance(),
                    edge.evidence_keys(),
                )),
                Some((
                    source,
                    target,
                    "attached-to",
                    EdgeSource::ReviewedRule,
                    ["evidence-a", "evidence-b"].as_slice(),
                ))
            );
        }
        assert!(edges.next().is_none());
    }
}

fn complete_census(
    entries: &[EndpointEvidence<'_>],
) -> Result<s06::AuthoritySnapshot<'static>, CodecError> {
    let resource_count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    Ok(census::complete(resource_count, 7))
}

fn retire_resource(
    authority: &mut s06::AuthoritySnapshot<'_>,
    resource: u32,
) -> Result<(), CodecError> {
    let member = authority
        .retirement_members
        .iter_mut()
        .find(|member| member.scope == 0 && member.resource == resource)
        .ok_or(CodecError::Resolution)?;
    member.evidence.observed_sweep = "seen";
    member.evidence.completed_sweeps = vec!["miss1", "miss2"];
    member.evidence.missing_complete = 2;
    Ok(())
}

#[test]
fn foreign_context_cannot_verify_a_matching_endpoint() -> Result<(), Box<dyn std::error::Error>> {
    let bound_context =
        ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[11], "namespace")?;
    let target = reference()?.with_components(vec![bound_context])?;
    let source = observation("i-source", "source-value")?;
    let target_record =
        observation_with_fields("i-target", &[(11, "namespace"), (101, "i-field-value")])?;
    let foreign = observation_with_fields("i-foreign", &[(11, "namespace")])?;
    let valid_context = [BoundContext::new(&target_record)?];
    let foreign_entry = endpoint_evidence(&foreign, &[]);
    let source_entry = endpoint_evidence(&source, &[]);
    let entries = [
        foreign_entry,
        source_entry,
        endpoint_evidence(&target_record, &valid_context),
    ];
    let from = endpoint("i-source")?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::Model,
        &target,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a"]),
    )?;
    let bytes = outcome.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode_with_evidence(&bytes, &evidence)?;
    assert_eq!(decoded.edge().map(|edge| edge.to().id()), Some("i-target"));

    let foreign_context = [BoundContext::new(&foreign)?];
    let foreign_entries = [
        foreign_entry,
        source_entry,
        endpoint_evidence(&target_record, &foreign_context),
    ];
    assert!(matches!(
        committed(&foreign_entries, &grants),
        Err(CodecError::Resolution)
    ));
    Ok(())
}

#[test]
fn identical_context_bytes_are_valid_but_uncommitted_substitutions_are_not()
-> Result<(), Box<dyn std::error::Error>> {
    let bound_context =
        ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[11], "namespace")?;
    let target = reference()?.with_components(vec![bound_context])?;
    let source = observation("i-source", "source-value")?;
    let target_record =
        observation_with_fields("i-target", &[(11, "namespace"), (101, "i-field-value")])?;
    let foreign = observation_with_fields("i-foreign", &[(11, "namespace")])?;
    assert_ne!(target_record.key(), foreign.key());
    assert_ne!(
        target_record.record().as_bytes(),
        foreign.record().as_bytes()
    );

    let context_observation = observation_with_fields("i-target", &[(11, "namespace")])?;
    assert_eq!(context_observation.key(), target_record.key());
    assert_eq!(
        context_observation.record().as_bytes(),
        foreign.record().as_bytes()
    );
    let committed_context = [BoundContext::new(&context_observation)?];
    let entries = [
        endpoint_evidence(&foreign, &[]),
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target_record, &committed_context),
    ];
    let from = endpoint("i-source")?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::Model,
        &target,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let relabeled_context = [BoundContext::new(&foreign)?];
    let relabeled_entries = [
        entries[0],
        entries[1],
        endpoint_evidence(&target_record, &relabeled_context),
    ];
    assert!(matches!(
        committed(&relabeled_entries, &grants),
        Err(CodecError::Resolution)
    ));

    let to = endpoint("i-target")?;
    let outcome = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target,
        to,
        &["evidence-a"],
    )?;
    let bytes = outcome.encode_to_vec()?;
    let verified = ReferenceOutcome::decode_with_evidence(&bytes, &evidence)?;
    assert_eq!(verified.edge().map(|edge| edge.to().id()), Some("i-target"));
    let section = ReferenceSection::new(vec![verified])?;
    let encoded = section.encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 1, &encoded)?;
    let pins = SnapshotPins::new(&directory)?;
    let replaced = [BoundContext::new(&target_record)?];
    let altered_entries = [
        entries[0],
        entries[1],
        endpoint_evidence(&target_record, &replaced),
    ];
    assert_eq!(
        pins.reload(&directory, &file, &altered_entries),
        Err(CodecError::Resolution)
    );
    let foreign_context = [BoundContext::new(&foreign)?];
    let foreign_entries = [
        entries[0],
        entries[1],
        endpoint_evidence(&target_record, &foreign_context),
    ];
    assert_eq!(
        pins.reload(&directory, &file, &foreign_entries),
        Err(CodecError::Resolution)
    );
    let restored = pins.reload(&directory, &file, &entries)?;
    assert_eq!(restored.edges_for_evidence("evidence-a").count(), 1);
    Ok(())
}

#[test]
fn bound_context_census_accepts_limit_and_rejects_one_past_without_losing_edge()
-> Result<(), Box<dyn std::error::Error>> {
    let bound_context =
        ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[11], "namespace")?;
    let target_reference = reference()?.with_components(vec![bound_context])?;
    let source = observation("i-source", "source-value")?;
    let target_record =
        observation_with_fields("i-target", &[(11, "namespace"), (101, "i-field-value")])?;
    let context = BoundContext::new(&target_record)?;
    let contexts = vec![context; MAX_BOUND_CONTEXTS];
    let entries = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target_record, &contexts),
    ];
    let from = endpoint("i-source")?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::Model,
        &target_reference,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target_reference,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a"]),
    )?;
    let bytes = ReferenceSection::new(vec![outcome])?.encode_to_vec()?;
    let decoded = ReferenceSection::decode_with_evidence(&bytes, &evidence)?;
    let mut edges = decoded.edges_for_evidence("evidence-a");
    let edge = edges.next().ok_or("accepted edge is absent")?;
    assert_eq!(edge.from().id(), "i-source");
    assert_eq!(edge.to().id(), "i-target");
    assert_eq!(edge.relation(), "attached-to");
    assert_eq!(edge.provenance(), EdgeSource::Model);
    assert_eq!(edge.evidence_keys(), &["evidence-a"]);
    assert!(edges.next().is_none());

    let one_past = MAX_BOUND_CONTEXTS.checked_add(1).ok_or(CodecError::Bound)?;
    let oversized_contexts = vec![context; one_past];
    let oversized_entries = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target_record, &oversized_contexts),
    ];
    assert!(matches!(
        committed(&oversized_entries, &grants),
        Err(CodecError::Bound)
    ));

    let recovered = ReferenceSection::decode_with_evidence(&bytes, &evidence)?;
    let mut next_edges = recovered.edges_for_evidence("evidence-a");
    assert_eq!(
        next_edges.next().map(|item_edge| item_edge.to().id()),
        Some("i-target")
    );
    assert!(next_edges.next().is_none());
    Ok(())
}

#[test]
fn identical_edges_from_mixed_authorities_reject_the_whole_section()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let first_other = observation("i-other", "not-i-field-value")?;
    let second_other = observation("i-other", "not-i-field-value-2")?;
    assert_ne!(
        first_other.record().as_bytes(),
        second_other.record().as_bytes()
    );
    let first_entries = [
        endpoint_evidence(&first_other, &[]),
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, &[]),
    ];
    let second_entries = [
        endpoint_evidence(&second_other, &[]),
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, &[]),
    ];
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let first_records = committed(&first_entries, &grants)?;
    let second_records = committed(&second_entries, &grants)?;
    let first_evidence = first_records.evidence(&first_entries)?;
    let second_evidence = second_records.evidence(&second_entries)?;
    let keys = ["evidence-a", "evidence-b"];
    let first = ReferenceOutcome::resolved_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &(&first_evidence, &keys),
    )?;
    let second = ReferenceOutcome::resolved_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &(&second_evidence, &keys),
    )?;
    let expected = first.edge().ok_or("first verified edge is absent")?;
    assert_eq!(second.edge(), Some(expected));
    assert_eq!(expected.evidence_keys(), &keys);
    assert_eq!(first, second);
    assert_eq!(
        ReferenceSection::new(vec![first, second]),
        Err(CodecError::Resolution)
    );
    Ok(())
}

#[test]
fn complete_census_distinguishes_known_empty_and_unknown_contexts()
-> Result<(), Box<dyn std::error::Error>> {
    let bound = ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[11], "namespace")?;
    let target = reference()?.with_components(vec![bound])?;
    let source = observation("i-source", "source-value")?;
    let matching =
        observation_with_fields("i-target", &[(11, "namespace"), (101, "i-field-value")])?;
    let alternative = observation_with_fields("i-third", &[(101, "i-field-value")])?;
    let unknown_ineligible =
        observation_with_fields("i-unknown-ineligible", &[(101, "not-i-field-value")])?;
    let context = [BoundContext::new(&matching)?];

    let known_entries = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&matching, &context),
        endpoint_evidence(&alternative, &[]),
    ];
    let from = endpoint("i-source")?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::Model,
        &target,
    )?];
    let known_records = committed(&known_entries, &grants)?;
    let known = known_records.evidence(&known_entries)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target,
        endpoint("i-target")?,
        &(&known, &["evidence-a"]),
    )?;
    let section = ReferenceSection::new(vec![outcome])?;
    let expected = section
        .edges_for_evidence("evidence-a")
        .next()
        .ok_or("verified construction lacks an edge")?;
    assert_eq!(expected.to().id(), "i-target");
    let bytes = section.encode_to_vec()?;

    let unknown_entries = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&matching, &context),
        EndpointEvidence::unknown_context(&alternative),
    ];
    let unknown_records = committed(&unknown_entries, &grants)?;
    let unknown = unknown_records.evidence(&unknown_entries)?;
    let consume = |evidence: &EndpointEvidenceSet<'_>| {
        ReferenceSection::decode_with_evidence(&bytes, evidence)
    };
    let accepted = consume(&known)?;
    let mut edges = accepted.edges_for_evidence("evidence-a");
    assert_eq!(edges.next(), Some(expected));
    assert!(edges.next().is_none());
    assert_eq!(consume(&unknown), Err(CodecError::Resolution));

    let ineligible_entries = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&matching, &context),
        EndpointEvidence::unknown_context(&unknown_ineligible),
    ];
    let ineligible_records = committed(&ineligible_entries, &grants)?;
    let ineligible = ineligible_records.evidence(&ineligible_entries)?;
    let recovered = consume(&known)?;
    let mut next_edges = recovered.edges_for_evidence("evidence-a");
    assert_eq!(next_edges.next(), Some(expected));
    assert!(next_edges.next().is_none());
    let resolved_accepted = consume(&ineligible)?;
    let mut accepted_edges = resolved_accepted.edges_for_evidence("evidence-a");
    assert_eq!(accepted_edges.next(), Some(expected));
    assert!(accepted_edges.next().is_none());
    Ok(())
}

#[test]
fn invalid_or_out_of_scope_endpoints_cannot_resolve() -> Result<(), CodecError> {
    let source = endpoint("i-source")?;
    for to in [
        Endpoint::new("210987654321", REGION, KIND, "i-target")?,
        Endpoint::new(ACCOUNT, "eu-west-1", KIND, "i-target")?,
        Endpoint::new(ACCOUNT, REGION, ABSENT_KIND, "i-target")?,
    ] {
        assert_eq!(
            ReferenceOutcome::resolved(
                source,
                &ReferenceRelation::new("attached-to", EdgeSource::Model),
                reference()?,
                to,
                &["evidence-a"],
            ),
            Err(CodecError::Resolution)
        );
    }
    for (account, region, kind, id) in [
        (ACCOUNT, REGION, KIND, "i-broken\0"),
        ("12345", REGION, KIND, "i-target"),
        (ACCOUNT, "", KIND, "i-target"),
        (ACCOUNT, REGION, "", "i-target"),
        (ACCOUNT, REGION, KIND, ""),
    ] {
        assert_eq!(
            Endpoint::new(account, region, kind, id),
            Err(CodecError::Endpoint)
        );
    }
    Ok(())
}
