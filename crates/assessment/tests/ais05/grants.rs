use crate::support::{
    ACCOUNT, KIND, REGION, SnapshotPins, committed, committed_snapshot, endpoint,
    endpoint_evidence, legacy_snapshot, observation, reference,
};
use inventory_assessment::snapshot::s01::SectionKind;
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference,
    ReferenceGrantKey, ReferenceGrants, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    ReferenceSection, ReferenceTerm, Resolution, ResolutionStatus,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation, ResourceId};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;
const RELATION: &str = "attached-to";
const SOURCE: EdgeSource = EdgeSource::ReviewedRule;
const KEYS: &[&str] = &["evidence-a", "evidence-b"];

fn claim<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    selector: Reference<'a>,
    to: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, CodecError> {
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, provenance),
        selector,
        to,
        KEYS,
    )
}

fn assert_edges(section: &ReferenceSection<'_>, from: Endpoint<'_>, expected: &[Endpoint<'_>]) {
    assert_eq!(section.entries().len(), expected.len());
    for outcome in section.entries() {
        assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedResolved);
        assert!(outcome.evidence_traceable());
    }
    for key in KEYS {
        let mut edges = section.edges_for_evidence(key);
        for &to in expected {
            assert_eq!(
                edges.next().map(|edge| (
                    edge.from(),
                    edge.to(),
                    edge.relation(),
                    edge.provenance(),
                    edge.evidence_keys(),
                )),
                Some((from, to, RELATION, SOURCE, KEYS)),
            );
        }
        assert!(edges.next().is_none());
    }
}

fn entries(observations: &[Observation; 4]) -> [EndpointEvidence<'_>; 4] {
    observations
        .each_ref()
        .map(|observation| endpoint_evidence(observation, &[]))
}

fn observations() -> Result<[Observation; 4], Box<dyn Error>> {
    Ok([
        observation("i-competitor", "i-field-value")?,
        observation("i-other-source", "source-value")?,
        observation("i-source", "source-value")?,
        observation("i-target", "i-field-value")?,
    ])
}

fn bound_context_reference() -> Result<Reference<'static>, CodecError> {
    reference()?.with_components(vec![ReferenceTerm::new(
        RelationTargetMode::BoundContextFields,
        &[101],
        "i-field-value",
    )?])
}

fn assert_substitute_grants_rejected(
    entries: &[EndpointEvidence<'_>],
    grant: &ReferenceGrants<'_>,
    bytes: &[u8],
    check_original: impl Fn() -> TestResult,
) -> TestResult {
    for (kind_mask, ids) in [
        (1, [None].as_slice()),
        (2, grant.expected),
        (4, grant.expected),
    ] {
        let substitute = [ReferenceGrants {
            key: grant.key,
            kind_mask,
            expected: ids,
        }];
        let (changed_directory, changed_file) = committed_snapshot(entries, &substitute, 1, bytes)?;
        assert_eq!(
            SnapshotPins::new(&changed_directory)?.reload(
                &changed_directory,
                &changed_file,
                entries,
            ),
            Err(CodecError::Resolution),
            "unexpected verification for mask {kind_mask:b} and grants {ids:?}",
        );
        check_original()?;
    }

    Ok(())
}

#[test]
fn exact_target_grant_survives_snapshot_reload_with_competing_match() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let to = endpoint("i-target")?;
    let other = endpoint("i-competitor")?;
    let selector = reference()?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let id = ResourceId::parse(to.id())?;
    let expected = [Some(&id)];
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &expected,
    }];
    let bytes = ReferenceSection::new(vec![claim(from, RELATION, SOURCE, selector, to)?])?
        .encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 1, &bytes)?;
    let pins = SnapshotPins::new(&directory)?;
    let verified = pins.reload(&directory, &file, &entries)?;
    let [outcome] = verified.entries() else {
        return Err("expected one exact-grant outcome".into());
    };
    assert_eq!(outcome.target().mode(), RelationTargetMode::SelectedFields);
    assert!(outcome.target().components().is_empty());
    assert_edges(&verified, from, &[to]);

    let [original_grant] = &grants;
    assert_substitute_grants_rejected(&entries, original_grant, &bytes, || {
        assert_edges(&pins.reload(&directory, &file, &entries)?, from, &[to]);
        Ok(())
    })?;

    let different_selector = reference()?.with_components(vec![ReferenceTerm::new(
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
    )?])?;
    for (different_from, relation, provenance, target, different_to) in [
        (from, RELATION, SOURCE, reference()?, other),
        (
            endpoint("i-other-source")?,
            RELATION,
            SOURCE,
            reference()?,
            to,
        ),
        (from, "uses", SOURCE, reference()?, to),
        (from, RELATION, EdgeSource::Model, reference()?, to),
        (from, RELATION, SOURCE, different_selector, to),
    ] {
        let changed = claim(different_from, relation, provenance, target, different_to)?;
        let changed_bytes = ReferenceSection::new(vec![changed])?.encode_to_vec()?;
        let (substitute, file_bytes) = committed_snapshot(&entries, &grants, 1, &changed_bytes)?;
        assert_eq!(
            SnapshotPins::new(&substitute)?.reload(&substitute, &file_bytes, &entries),
            Err(CodecError::Resolution),
            "substituted claim verified: {different_from:?}, {relation}, {provenance:?}, {different_to:?}",
        );
        assert_edges(&pins.reload(&directory, &file, &entries)?, from, &[to]);
    }
    Ok(())
}

fn assert_changed_projection(resolved_changed: &ReferenceSection<'_>, to: &Endpoint<'_>) {
    let mut projected = resolved_changed.edges_for_evidence("other-key");
    assert_eq!(projected.next().map(|edge| edge.to()), Some(*to));
    assert!(projected.next().is_none());
    for current_key in KEYS {
        assert!(
            resolved_changed
                .edges_for_evidence(current_key)
                .next()
                .is_none()
        );
    }
}

#[test]
fn snapshot_pins_bind_grants_and_edges_independently() -> TestResult {
    let mut observations = observations()?;
    observations[0] = observation("i-competitor", "different-field-value")?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let to = endpoint("i-target")?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &reference()?)?;
    let id = ResourceId::parse(to.id())?;
    let expected = [None, Some(&id)];
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &expected,
    }];
    let bytes = ReferenceSection::new(vec![claim(from, RELATION, SOURCE, reference()?, to)?])?
        .encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 1, &bytes)?;
    let pins = SnapshotPins::new(&directory)?;
    assert_edges(&pins.reload(&directory, &file, &entries)?, from, &[to]);

    let substituted = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &[Some(&id)],
    }];
    let (substitute, changed_file) = committed_snapshot(&entries, &substituted, 1, &bytes)?;
    assert_eq!(
        substitute.verify(SectionKind::Edges, &changed_file)?.bytes,
        directory.verify(SectionKind::Edges, &file)?.bytes,
    );
    let substituted_pins = SnapshotPins::new(&substitute)?;
    assert_edges(
        &substituted_pins.reload(&substitute, &changed_file, &entries)?,
        from,
        &[to],
    );
    assert_eq!(
        pins.reload(&substitute, &changed_file, &entries),
        Err(CodecError::Resolution),
    );
    assert_edges(&pins.reload(&directory, &file, &entries)?, from, &[to]);

    let changed = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        reference()?,
        to,
        &["other-key"],
    )?;
    let changed_bytes = ReferenceSection::new(vec![changed])?.encode_to_vec()?;
    let (resolved_substitute, resolved_changed_file) =
        committed_snapshot(&entries, &grants, 1, &changed_bytes)?;
    for kind in [SectionKind::Records, SectionKind::Authority] {
        assert_eq!(
            resolved_substitute
                .verify(kind, &resolved_changed_file)?
                .frame
                .digest,
            directory.verify(kind, &file)?.frame.digest,
        );
    }
    let resolved_changed = SnapshotPins::new(&resolved_substitute)?.reload(
        &resolved_substitute,
        &resolved_changed_file,
        &entries,
    )?;
    assert_changed_projection(&resolved_changed, &to);
    assert_eq!(
        pins.reload(&resolved_substitute, &resolved_changed_file, &entries),
        Err(CodecError::Resolution),
    );
    assert_edges(&pins.reload(&directory, &file, &entries)?, from, &[to]);
    Ok(())
}

#[test]
fn an_exact_edge_does_not_hide_the_wildcard_census() -> TestResult {
    let from = endpoint("i-source")?;
    let selector = reference()?;
    let observations = [
        observation("i-source", "source")?,
        observation("i-x", selector.value())?,
        observation("i-y", selector.value())?,
        observation("i-z", selector.value())?,
    ];
    let entries = entries(&observations);
    let target = endpoint("i-x")?;
    let exact = ResourceId::parse(target.id())?;
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?,
        kind_mask: 1,
        expected: &[None, Some(&exact)],
    }];
    let edge = claim(from, RELATION, SOURCE, selector.clone(), target)?;
    let ambiguity = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector,
        &[target, endpoint("i-y")?, endpoint("i-z")?],
        KEYS,
    )?;
    for omitted in [&edge, &ambiguity] {
        let bytes = ReferenceSection::new(vec![omitted.clone()])?.encode_to_vec()?;
        let (directory, file) = committed_snapshot(&entries, &grants, 1, &bytes)?;
        assert_eq!(
            SnapshotPins::new(&directory)?.reload(&directory, &file, &entries),
            Err(CodecError::Resolution)
        );
    }
    let bytes = ReferenceSection::new(vec![edge, ambiguity])?.encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 2, &bytes)?;
    let section = SnapshotPins::new(&directory)?.reload(&directory, &file, &entries)?;
    let [resolved, ambiguous] = section.entries() else {
        return Err("expected an exact edge and wildcard ambiguity".into());
    };
    assert_eq!(resolved.resolution(), ResolutionStatus::VerifiedResolved);
    assert_eq!(ambiguous.resolution(), ResolutionStatus::VerifiedAmbiguous);
    for key in KEYS {
        let mut edges = section.edges_for_evidence(key);
        assert_eq!(edges.next().map(|item_edge| item_edge.to()), Some(target));
        assert!(edges.next().is_none());
    }
    Ok(())
}

fn assert_duplicate_target_rejected(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
    from: &Endpoint<'_>,
    first: &Endpoint<'_>,
) -> TestResult {
    let duplicate = ReferenceSection::new(vec![
        claim(*from, RELATION, SOURCE, reference()?, *first)?,
        claim(*from, RELATION, SOURCE, reference()?, *first)?,
    ])?
    .encode_to_vec()?;
    let (duplicate_directory, duplicate_file) = committed_snapshot(entries, grants, 2, &duplicate)?;
    assert_eq!(
        SnapshotPins::new(&duplicate_directory)?.reload(
            &duplicate_directory,
            &duplicate_file,
            entries,
        ),
        Err(CodecError::Resolution),
        "duplicating one granted target must not satisfy both exact grants",
    );

    Ok(())
}

#[test]
fn exact_grants_cannot_drop_one_of_two_resolved_edges() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let first = endpoint("i-competitor")?;
    let second = endpoint("i-target")?;
    let first_id = ResourceId::parse(first.id())?;
    let second_id = ResourceId::parse(second.id())?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &reference()?)?;
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &[Some(&first_id), Some(&second_id)],
    }];
    let first_claim = claim(from, RELATION, SOURCE, reference()?, first)?;
    let second_claim = claim(from, RELATION, SOURCE, reference()?, second)?;
    let incomplete_claim = claim(from, RELATION, SOURCE, reference()?, first)?;
    let incomplete = ReferenceSection::new(vec![incomplete_claim])?.encode_to_vec()?;
    let complete = ReferenceSection::new(vec![first_claim, second_claim])?.encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 2, &complete)?;
    let pins = SnapshotPins::new(&directory)?;
    assert_edges(
        &pins.reload(&directory, &file, &entries)?,
        from,
        &[first, second],
    );
    let (short_directory, short_file) = committed_snapshot(&entries, &grants, 1, &incomplete)?;
    assert_eq!(
        SnapshotPins::new(&short_directory)?.reload(&short_directory, &short_file, &entries),
        Err(CodecError::Resolution),
    );

    assert_duplicate_target_rejected(&entries, &grants, &from, &first)?;

    let reordered = ReferenceSection::new(vec![
        claim(from, RELATION, SOURCE, reference()?, second)?,
        claim(from, RELATION, SOURCE, reference()?, first)?,
    ])?
    .encode_to_vec()?;
    let (reordered_directory, reordered_file) =
        committed_snapshot(&entries, &grants, 2, &reordered)?;
    assert_edges(
        &SnapshotPins::new(&reordered_directory)?.reload(
            &reordered_directory,
            &reordered_file,
            &entries,
        )?,
        from,
        &[second, first],
    );

    let absent = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let (absent_directory, absent_file) = committed_snapshot(&entries, &grants, 0, &absent)?;
    assert_eq!(
        SnapshotPins::new(&absent_directory)?.reload(&absent_directory, &absent_file, &entries),
        Err(CodecError::Resolution),
        "a fresh snapshot with no claims must not satisfy nonempty exact grants",
    );

    assert_edges(
        &pins.reload(&directory, &file, &entries)?,
        from,
        &[first, second],
    );
    Ok(())
}

#[test]
fn exact_grant_sibling_census_rejects_omitted_indeterminate_peer_on_public_loads() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let competitor = observation("i-competitor", "i-field-value")?;
    let target = observation("i-target", "i-field-value")?;
    let competitor_context = [BoundContext::new(&competitor)?];
    let target_context = [BoundContext::new(&target)?];
    let complete_entries = [
        endpoint_evidence(&competitor, &competitor_context),
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, &target_context),
    ];
    let opaque_entries = [
        EndpointEvidence::unknown_context(&competitor),
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, &target_context),
    ];
    let from = endpoint("i-source")?;
    let competitor_endpoint = endpoint("i-competitor")?;
    let target_endpoint = endpoint("i-target")?;
    let selector = bound_context_reference()?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let competitor_id = ResourceId::parse(competitor_endpoint.id())?;
    let target_id = ResourceId::parse(target_endpoint.id())?;
    let expected = [Some(&competitor_id), Some(&target_id)];
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &expected,
    }];
    let complete = ReferenceSection::new(vec![
        claim(
            from,
            RELATION,
            SOURCE,
            selector.clone(),
            competitor_endpoint,
        )?,
        claim(from, RELATION, SOURCE, selector.clone(), target_endpoint)?,
    ])?;
    let complete_bytes = complete.encode_to_vec()?;

    let complete_records = committed(&complete_entries, &grants)?;
    let complete_evidence = complete_records.evidence(&complete_entries)?;
    assert_edges(
        &ReferenceSection::decode_with_evidence(&complete_bytes, &complete_evidence)?,
        from,
        &[competitor_endpoint, target_endpoint],
    );
    assert_edges(
        &ReferenceSection::decode(&complete_bytes)?.revalidate(&complete_evidence)?,
        from,
        &[competitor_endpoint, target_endpoint],
    );
    let (complete_directory, complete_file) =
        committed_snapshot(&complete_entries, &grants, 2, &complete_bytes)?;
    assert_edges(
        &SnapshotPins::new(&complete_directory)?.reload(
            &complete_directory,
            &complete_file,
            &complete_entries,
        )?,
        from,
        &[competitor_endpoint, target_endpoint],
    );

    let singleton = claim(from, RELATION, SOURCE, selector, target_endpoint)?;
    let singleton_bytes = singleton.encode_to_vec()?;
    let omitted = ReferenceSection::new(vec![singleton])?.encode_to_vec()?;
    let opaque_records = committed(&opaque_entries, &grants)?;
    let opaque_evidence = opaque_records.evidence(&opaque_entries)?;
    assert_individual_not_projected(ReferenceOutcome::decode_with_evidence(
        &singleton_bytes,
        &opaque_evidence,
    ))?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(&omitted, &opaque_evidence),
        Err(CodecError::Resolution),
        "an opaque exact-grant peer must not be treated as absent",
    );
    assert_eq!(
        ReferenceSection::decode(&omitted)?.revalidate(&opaque_evidence),
        Err(CodecError::Resolution),
    );
    let (opaque_directory, opaque_file) =
        committed_snapshot(&opaque_entries, &grants, 1, &omitted)?;
    assert_eq!(
        SnapshotPins::new(&opaque_directory)?.reload(
            &opaque_directory,
            &opaque_file,
            &opaque_entries,
        ),
        Err(CodecError::Resolution),
    );
    Ok(())
}

#[test]
fn individually_verified_exact_sibling_cannot_be_projected_as_a_singleton() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let competitor = endpoint("i-competitor")?;
    let target = endpoint("i-target")?;
    let selector = reference()?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let competitor_id = ResourceId::parse(competitor.id())?;
    let target_id = ResourceId::parse(target.id())?;
    let expected = [Some(&competitor_id), Some(&target_id)];
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &expected,
    }];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;

    let individually_verified = ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector.clone(),
        competitor,
        &(&evidence, KEYS),
    );
    assert_individual_not_projected(individually_verified)?;

    let singleton_bytes = claim(from, RELATION, SOURCE, selector, competitor)?.encode_to_vec()?;
    assert_individual_not_projected(ReferenceOutcome::decode_with_evidence(
        &singleton_bytes,
        &evidence,
    ))?;
    Ok(())
}

fn assert_individual_not_projected(
    outcome: Result<ReferenceOutcome<'_>, CodecError>,
) -> TestResult {
    match outcome {
        Ok(resolved_outcome) => {
            assert!(resolved_outcome.edge().is_none());
            match ReferenceSection::new(vec![resolved_outcome]) {
                Ok(section) => {
                    for key in KEYS {
                        assert!(section.edges_for_evidence(key).next().is_none());
                    }
                }
                Err(CodecError::Resolution) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err(CodecError::Resolution) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

#[test]
fn extracted_cloned_batch_outcomes_cannot_be_projected_standalone() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let first = endpoint("i-competitor")?;
    let second = endpoint("i-target")?;
    let selector = reference()?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let first_id = ResourceId::parse(first.id())?;
    let second_id = ResourceId::parse(second.id())?;
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &[Some(&first_id), Some(&second_id)],
    }];
    let bytes = ReferenceSection::new(vec![
        claim(from, RELATION, SOURCE, selector.clone(), first)?,
        claim(from, RELATION, SOURCE, selector, second)?,
    ])?
    .encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 2, &bytes)?;
    let section = SnapshotPins::new(&directory)?.reload(&directory, &file, &entries)?;
    assert_edges(&section, from, &[first, second]);
    let [first_outcome, second_outcome] = section.entries() else {
        return Err("expected two batch-verified outcomes".into());
    };
    assert!(first_outcome.edge().is_none());
    assert!(second_outcome.edge().is_none());
    assert_individual_not_projected(Ok(first_outcome.clone()))?;
    assert_individual_not_projected(Ok(second_outcome.clone()))?;
    Ok(())
}

#[test]
fn wildcard_with_exact_grant_rejects_opaque_matching_peer() -> TestResult {
    let source_observation = observation("i-source", "source-value")?;
    let target_observation = observation("i-target", "i-field-value")?;
    let opaque_observation = observation("i-unknown", "i-field-value")?;
    let target_context = [BoundContext::new(&target_observation)?];
    let known_entries = [
        endpoint_evidence(&source_observation, &[]),
        endpoint_evidence(&target_observation, &target_context),
    ];
    let opaque_entries = [
        endpoint_evidence(&source_observation, &[]),
        endpoint_evidence(&target_observation, &target_context),
        EndpointEvidence::unknown_context(&opaque_observation),
    ];
    let from = endpoint("i-source")?;
    let target = endpoint("i-target")?;
    let target_id = ResourceId::parse(target.id())?;
    let selector = bound_context_reference()?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let expected = [None, Some(&target_id)];
    let grants = [ReferenceGrants {
        key,
        kind_mask: 1,
        expected: &expected,
    }];
    let bytes = ReferenceSection::new(vec![claim(from, RELATION, SOURCE, selector, target)?])?
        .encode_to_vec()?;

    let known_records = committed(&known_entries, &grants)?;
    let known = known_records.evidence(&known_entries)?;
    assert_edges(
        &ReferenceSection::decode_with_evidence(&bytes, &known)?,
        from,
        &[target],
    );
    let (known_directory, known_file) = committed_snapshot(&known_entries, &grants, 1, &bytes)?;
    assert_edges(
        &SnapshotPins::new(&known_directory)?.reload(
            &known_directory,
            &known_file,
            &known_entries,
        )?,
        from,
        &[target],
    );

    let opaque_records = committed(&opaque_entries, &grants)?;
    let opaque = opaque_records.evidence(&opaque_entries)?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(&bytes, &opaque),
        Err(CodecError::Resolution),
        "an exact match must not satisfy the wildcard while another match is opaque",
    );
    let (opaque_directory, opaque_file) = committed_snapshot(&opaque_entries, &grants, 1, &bytes)?;
    assert_eq!(
        SnapshotPins::new(&opaque_directory)?.reload(
            &opaque_directory,
            &opaque_file,
            &opaque_entries,
        ),
        Err(CodecError::Resolution),
    );
    Ok(())
}

#[test]
fn wildcard_ambiguity_must_be_retained_and_complete() -> TestResult {
    let first_observation = observation("i-a", "i-field-value")?;
    let second_observation = observation("i-b", "i-field-value")?;
    let source_observation = observation("i-source", "source-value")?;
    let first_context = [BoundContext::new(&first_observation)?];
    let second_context = [BoundContext::new(&second_observation)?];
    let known_entries = [
        endpoint_evidence(&first_observation, &first_context),
        endpoint_evidence(&second_observation, &second_context),
        endpoint_evidence(&source_observation, &[]),
    ];
    let from = endpoint("i-source")?;
    let first = endpoint("i-a")?;
    let second = endpoint("i-b")?;
    let candidates = [first, second];
    let selector = bound_context_reference()?;
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?,
        kind_mask: 1,
        expected: &[None],
    }];
    let ambiguous = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector.clone(),
        &candidates,
        KEYS,
    )?;
    let ambiguous_bytes = ReferenceSection::new(vec![ambiguous])?.encode_to_vec()?;

    let known_records = committed(&known_entries, &grants)?;
    let known = known_records.evidence(&known_entries)?;
    let retained = ReferenceSection::decode_with_evidence(&ambiguous_bytes, &known)?;
    let [outcome] = retained.entries() else {
        return Err("expected one retained ambiguity".into());
    };
    assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedAmbiguous);
    assert!(matches!(
        outcome.claimed_resolution(),
        Resolution::Ambiguous(actual) if actual.as_ref() == candidates.as_slice()
    ));
    assert!(outcome.edge().is_none());
    for key in KEYS {
        assert!(retained.edges_for_evidence(key).next().is_none());
    }
    let (known_directory, known_file) =
        committed_snapshot(&known_entries, &grants, 1, &ambiguous_bytes)?;
    let resolved_retained = SnapshotPins::new(&known_directory)?.reload(
        &known_directory,
        &known_file,
        &known_entries,
    )?;
    let [next_outcome] = resolved_retained.entries() else {
        return Err("expected one full-snapshot ambiguity".into());
    };
    assert_eq!(
        next_outcome.resolution(),
        ResolutionStatus::VerifiedAmbiguous
    );
    assert!(next_outcome.edge().is_none());

    let unresolved = ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector.clone(),
        KEYS,
    )?;
    let unresolved_bytes = ReferenceSection::new(vec![unresolved])?.encode_to_vec()?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(&unresolved_bytes, &known),
        Err(CodecError::Resolution),
        "multiple matches must be represented as the retained ambiguous candidates",
    );
    let (unresolved_directory, unresolved_file) =
        committed_snapshot(&known_entries, &grants, 1, &unresolved_bytes)?;
    assert_eq!(
        SnapshotPins::new(&unresolved_directory)?.reload(
            &unresolved_directory,
            &unresolved_file,
            &known_entries,
        ),
        Err(CodecError::Resolution),
    );

    let late_observation = observation("i-c", "i-field-value")?;
    let late_unknown_entries = [
        known_entries[0],
        known_entries[1],
        EndpointEvidence::unknown_context(&late_observation),
        known_entries[2],
    ];
    let late_records = committed(&late_unknown_entries, &grants)?;
    let late_evidence = late_records.evidence(&late_unknown_entries)?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(&ambiguous_bytes, &late_evidence),
        Err(CodecError::Resolution),
        "a matching opaque candidate after two matches must not be skipped",
    );
    assert_eq!(
        ReferenceSection::decode_with_evidence(&unresolved_bytes, &late_evidence),
        Err(CodecError::Resolution),
    );
    let (late_directory, late_file) =
        committed_snapshot(&late_unknown_entries, &grants, 1, &ambiguous_bytes)?;
    assert_eq!(
        SnapshotPins::new(&late_directory)?.reload(
            &late_directory,
            &late_file,
            &late_unknown_entries,
        ),
        Err(CodecError::Resolution),
    );
    Ok(())
}

#[test]
fn unresolved_claim_rejects_out_of_range_kinds_on_both_load_paths() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let selector = reference()?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let missing = ResourceId::parse("i-missing")?;
    let expected = [Some(&missing)];
    let unresolved = ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector,
        KEYS,
    )?;
    let single = unresolved.encode_to_vec()?;
    let bytes = ReferenceSection::new(vec![unresolved])?.encode_to_vec()?;
    for kind_mask in [3, 7] {
        let grants = [ReferenceGrants {
            key,
            kind_mask,
            expected: &expected,
        }];
        let records = committed(&entries, &grants)?;
        let evidence = records.evidence(&entries)?;
        for outcome in [
            ReferenceOutcome::decode_with_evidence(&single, &evidence),
            ReferenceOutcome::decode(&single)?.revalidate(&evidence),
        ] {
            if kind_mask == 3 {
                assert_eq!(outcome?.resolution(), ResolutionStatus::Unresolved);
            } else {
                assert_eq!(outcome, Err(CodecError::Resolution));
            }
        }
        let direct = ReferenceSection::decode_with_evidence(&bytes, &evidence);
        let (directory, file) = committed_snapshot(&entries, &grants, 1, &bytes)?;
        let restored = SnapshotPins::new(&directory)?.reload(&directory, &file, &entries);
        for result in [direct, restored] {
            if kind_mask == 3 {
                assert!(result?.edges_for_evidence(KEYS[0]).next().is_none());
            } else {
                assert_eq!(result, Err(CodecError::Resolution));
            }
        }
    }
    Ok(())
}

#[test]
fn exact_census_retains_ambiguous_kinds_beside_a_unique_sibling() -> TestResult {
    let from = endpoint("i-source")?;
    let target = endpoint("i-target")?;
    let first = endpoint("i-peer")?;
    let second = Endpoint::new(ACCOUNT, REGION, crate::support::OTHER_KIND, first.id())?;
    let selector = reference()?;
    let observations = [
        observation(first.id(), selector.value())?,
        observation(from.id(), "source-value")?,
        observation(target.id(), selector.value())?,
        crate::support::observation_for_endpoint(second, &selector)?,
    ];
    let entries = observations
        .each_ref()
        .map(|item| endpoint_evidence(item, &[]));
    let peer_id = ResourceId::parse(first.id())?;
    let target_id = ResourceId::parse(target.id())?;
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?,
        kind_mask: 3,
        expected: &[Some(&peer_id), Some(&target_id)],
    }];
    let ambiguous = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector.clone(),
        &[first, second],
        KEYS,
    )?;
    let unique = claim(from, RELATION, SOURCE, selector, target)?;
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    for omitted in [&ambiguous, &unique] {
        let bytes = ReferenceSection::new(vec![omitted.clone()])?.encode_to_vec()?;
        assert_eq!(
            ReferenceSection::decode_with_evidence(&bytes, &evidence),
            Err(CodecError::Resolution)
        );
    }
    let mut reserved = Vec::with_capacity(257);
    reserved.push(ambiguous.clone());
    reserved.push(unique.clone());
    let bytes = ReferenceSection::new(reserved)?.encode_to_vec()?;
    assert_eq!(
        bytes,
        ReferenceSection::new(vec![ambiguous, unique])?.encode_to_vec()?
    );
    let (directory, file) = committed_snapshot(&entries, &grants, 2, &bytes)?;
    for section in [
        ReferenceSection::decode_with_evidence(&bytes, &evidence)?,
        SnapshotPins::new(&directory)?.reload(&directory, &file, &entries)?,
    ] {
        let [peer, endpoint] = section.entries() else {
            return Err("missing mixed census".into());
        };
        assert_eq!(peer.resolution(), ResolutionStatus::VerifiedAmbiguous);
        assert_eq!(endpoint.resolution(), ResolutionStatus::VerifiedResolved);
        for key in KEYS {
            let mut edges = section.edges_for_evidence(key);
            assert_eq!(edges.next().map(|edge| edge.to()), Some(target));
            assert!(edges.next().is_none());
        }
    }
    Ok(())
}

#[test]
fn committed_snapshot_rejects_ambiguity_outside_exact_grant_kind_mask() -> TestResult {
    let from = endpoint("i-source")?;
    let admitted = endpoint("i-peer")?;
    let excluded = Endpoint::new(ACCOUNT, REGION, crate::support::OTHER_KIND, admitted.id())?;
    let sibling = endpoint("i-y")?;
    let selector = reference()?;
    let observations = [
        observation(admitted.id(), selector.value())?,
        observation(from.id(), "source-value")?,
        observation(sibling.id(), selector.value())?,
        crate::support::observation_for_endpoint(excluded, &selector)?,
    ];
    let entries = observations
        .each_ref()
        .map(|item| endpoint_evidence(item, &[]));
    let admitted_id = ResourceId::parse(admitted.id())?;
    let sibling_id = ResourceId::parse(sibling.id())?;
    let expected = [Some(&admitted_id), Some(&sibling_id)];
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?,
        kind_mask: 1,
        expected: &expected,
    }];
    let admitted_claim = claim(from, RELATION, SOURCE, selector.clone(), admitted)?;
    let sibling_claim = claim(from, RELATION, SOURCE, selector.clone(), sibling)?;
    let valid_bytes =
        ReferenceSection::new(vec![admitted_claim, sibling_claim.clone()])?.encode_to_vec()?;
    let (valid_directory, valid_file) = committed_snapshot(&entries, &grants, 2, &valid_bytes)?;
    let valid =
        SnapshotPins::new(&valid_directory)?.reload(&valid_directory, &valid_file, &entries)?;
    assert_edges(&valid, from, &[admitted, sibling]);

    let ambiguous = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector,
        &[admitted, excluded],
        KEYS,
    )?;
    let invalid_bytes = ReferenceSection::new(vec![sibling_claim, ambiguous])?.encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &grants, 2, &invalid_bytes)?;
    assert_eq!(
        SnapshotPins::new(&directory)?.reload(&directory, &file, &entries),
        Err(CodecError::Resolution),
        "the excluded kind must not be included in the ambiguity for pinned i-peer",
    );
    Ok(())
}

fn assert_mixed_grant_cohorts(
    section: &ReferenceSection<'_>,
    from: Endpoint<'_>,
    exact_candidates: &[Endpoint<'_>],
    wildcard_candidates: &[Endpoint<'_>],
    unique_y: Endpoint<'_>,
) -> TestResult {
    let [exact_ambiguity, wildcard_ambiguity, resolved_y] = section.entries() else {
        return Err("expected both ambiguity cohorts and the resolved y claim".into());
    };
    assert_eq!(
        exact_ambiguity.resolution(),
        ResolutionStatus::VerifiedAmbiguous
    );
    assert!(matches!(
        exact_ambiguity.claimed_resolution(),
        Resolution::Ambiguous(actual) if actual.as_ref() == exact_candidates
    ));
    assert_eq!(exact_ambiguity.evidence_keys(), KEYS);
    assert!(exact_ambiguity.edge().is_none());
    assert!(!exact_ambiguity.evidence_traceable());

    assert_eq!(
        wildcard_ambiguity.resolution(),
        ResolutionStatus::VerifiedAmbiguous
    );
    assert!(matches!(
        wildcard_ambiguity.claimed_resolution(),
        Resolution::Ambiguous(actual) if actual.as_ref() == wildcard_candidates
    ));
    assert_eq!(wildcard_ambiguity.evidence_keys(), KEYS);
    assert!(wildcard_ambiguity.edge().is_none());
    assert!(!wildcard_ambiguity.evidence_traceable());

    assert_eq!(resolved_y.resolution(), ResolutionStatus::VerifiedResolved);
    assert_eq!(
        resolved_y.claimed_resolution(),
        &Resolution::Resolved(unique_y)
    );
    assert!(resolved_y.evidence_traceable());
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
            Some((from, unique_y, RELATION, SOURCE, KEYS)),
        );
        assert!(edges.next().is_none());
    }
    Ok(())
}

#[test]
fn mixed_wildcard_and_exact_grants_preserve_cohorts_after_reload() -> TestResult {
    let from = endpoint("i-source")?;
    let ambiguous_first = endpoint("i-a")?;
    let ambiguous_second = Endpoint::new(ACCOUNT, REGION, crate::support::OTHER_KIND, "i-a")?;
    let unique_y = endpoint("i-y")?;
    let unique_z = endpoint("i-z")?;
    let selector = reference()?;
    let observations = [
        observation(ambiguous_first.id(), selector.value())?,
        observation(from.id(), "source-value")?,
        observation(unique_y.id(), selector.value())?,
        observation(unique_z.id(), selector.value())?,
        crate::support::observation_for_endpoint(ambiguous_second, &selector)?,
    ];
    let entries = observations
        .each_ref()
        .map(|item| endpoint_evidence(item, &[]));
    let ambiguous_id = ResourceId::parse(ambiguous_first.id())?;
    let unique_y_id = ResourceId::parse(unique_y.id())?;
    let expected = [None, Some(&ambiguous_id), Some(&unique_y_id)];
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?,
        kind_mask: 3,
        expected: &expected,
    }];
    let exact_candidates = [ambiguous_first, ambiguous_second];
    let wildcard_candidates = [ambiguous_first, unique_y, unique_z, ambiguous_second];
    let exact_ambiguity = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector.clone(),
        &exact_candidates,
        KEYS,
    )?;
    let wildcard_ambiguity = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector.clone(),
        &wildcard_candidates,
        KEYS,
    )?;
    let resolved_y = claim(from, RELATION, SOURCE, selector, unique_y)?;
    let complete_bytes = ReferenceSection::new(vec![
        exact_ambiguity.clone(),
        wildcard_ambiguity.clone(),
        resolved_y.clone(),
    ])?
    .encode_to_vec()?;
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let complete = ReferenceSection::decode_with_evidence(&complete_bytes, &evidence)?;
    assert_mixed_grant_cohorts(
        &complete,
        from,
        &exact_candidates,
        &wildcard_candidates,
        unique_y,
    )?;
    let decoded = ReferenceSection::decode(&complete_bytes)?.revalidate(&evidence)?;
    assert_mixed_grant_cohorts(
        &decoded,
        from,
        &exact_candidates,
        &wildcard_candidates,
        unique_y,
    )?;

    let (directory, file) = committed_snapshot(&entries, &grants, 3, &complete_bytes)?;
    let pins = SnapshotPins::new(&directory)?;
    let resolved_complete = pins.reload(&directory, &file, &entries)?;
    assert_mixed_grant_cohorts(
        &resolved_complete,
        from,
        &exact_candidates,
        &wildcard_candidates,
        unique_y,
    )?;

    for (omitted, missing) in [
        (
            vec![wildcard_ambiguity.clone(), resolved_y.clone()],
            "exact x ambiguity",
        ),
        (
            vec![exact_ambiguity.clone(), resolved_y.clone()],
            "wildcard ambiguity",
        ),
        (vec![exact_ambiguity, wildcard_ambiguity], "resolved y"),
    ] {
        let omitted_bytes = ReferenceSection::new(omitted.clone())?.encode_to_vec()?;
        assert_eq!(
            ReferenceSection::decode_with_evidence(&omitted_bytes, &evidence),
            Err(CodecError::Resolution),
            "omitting {missing} must reject evidence-bound reload",
        );
        assert_eq!(
            ReferenceSection::decode(&omitted_bytes)?.revalidate(&evidence),
            Err(CodecError::Resolution),
            "omitting {missing} must reject revalidation",
        );
        let (omitted_directory, omitted_file) = committed_snapshot(
            &entries,
            &grants,
            u32::try_from(omitted.len())?,
            &omitted_bytes,
        )?;
        assert_eq!(
            SnapshotPins::new(&omitted_directory)?.reload(
                &omitted_directory,
                &omitted_file,
                &entries,
            ),
            Err(CodecError::Resolution),
            "omitting {missing} must reject the full pinned reload",
        );

        let replay = pins.reload(&directory, &file, &entries)?;
        assert_eq!(replay.encode_to_vec()?, complete_bytes);
        assert_mixed_grant_cohorts(
            &replay,
            from,
            &exact_candidates,
            &wildcard_candidates,
            unique_y,
        )?;
    }
    Ok(())
}

#[test]
fn exact_grant_batch_may_omit_an_unrelated_key() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let other_from = endpoint("i-other-source")?;
    let competitor = endpoint("i-competitor")?;
    let target = endpoint("i-target")?;
    let selector = reference()?;
    let first_key = ReferenceGrantKey::new(from, RELATION, SOURCE, &selector)?;
    let other_key = ReferenceGrantKey::new(other_from, RELATION, SOURCE, &selector)?;
    let competitor_id = ResourceId::parse(competitor.id())?;
    let target_id = ResourceId::parse(target.id())?;
    let selected = [Some(&target_id)];
    let other = [Some(&competitor_id)];
    let mut grants = [
        ReferenceGrants {
            key: first_key,
            kind_mask: 1,
            expected: &selected,
        },
        ReferenceGrants {
            key: other_key,
            kind_mask: 1,
            expected: &other,
        },
    ];
    grants.sort_unstable_by_key(|grant| grant.key);
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let bytes = ReferenceSection::new(vec![claim(from, RELATION, SOURCE, reference()?, target)?])?
        .encode_to_vec()?;
    let subset = ReferenceSection::decode_with_evidence(&bytes, &evidence)?;
    assert_edges(&subset, from, &[target]);
    let singleton_bytes = subset.encode_to_vec()?;
    assert_eq!(singleton_bytes, bytes);

    let unresolved = ReferenceOutcome::unresolved(
        other_from,
        &ReferenceRelation::new(RELATION, SOURCE),
        selector,
        KEYS,
    )?;
    let [standalone] = subset.entries() else {
        return Err("expected a verified singleton".into());
    };
    match ReferenceSection::new(vec![standalone.clone(), unresolved]) {
        Err(CodecError::Resolution) => {}
        Err(error) => return Err(error.into()),
        Ok(composed) => {
            let [resolved, next_unresolved] = composed.entries() else {
                return Err("expected a composed resolved and unresolved pair".into());
            };
            assert_eq!(resolved.resolution(), ResolutionStatus::UnverifiedClaim);
            assert_eq!(next_unresolved.resolution(), ResolutionStatus::Unresolved);
            for key in KEYS {
                assert!(composed.edges_for_evidence(key).next().is_none());
            }
            assert_eq!(composed.revalidate(&evidence), Err(CodecError::Resolution));
        }
    }
    assert_edges(&subset, from, &[target]);
    assert_eq!(subset.encode_to_vec()?, singleton_bytes);

    let (directory, file) = committed_snapshot(&entries, &grants, 1, &bytes)?;
    assert_eq!(
        SnapshotPins::new(&directory)?.reload(&directory, &file, &entries),
        Err(CodecError::Resolution),
        "a full snapshot must not omit an unrelated grant key",
    );
    Ok(())
}

fn assert_unverified_ambiguity(
    entries: &[EndpointEvidence<'_>],
    from: &Endpoint<'_>,
    candidates: &[Endpoint<'_>; 2],
) -> TestResult {
    let ambiguous = ReferenceOutcome::ambiguous(
        *from,
        &ReferenceRelation::new(RELATION, SOURCE),
        reference()?,
        candidates,
        KEYS,
    )?;
    let resolved_bytes = ReferenceSection::new(vec![ambiguous])?.encode_to_vec()?;
    let (resolved_directory, resolved_file) = committed_snapshot(entries, &[], 1, &resolved_bytes)?;
    let unverified = SnapshotPins::new(&resolved_directory)?.reload(
        &resolved_directory,
        &resolved_file,
        entries,
    )?;
    let [outcome] = unverified.entries() else {
        return Err("expected one ambiguous claim".into());
    };
    assert_eq!(outcome.resolution(), ResolutionStatus::UnverifiedClaim);
    assert_eq!(outcome.from(), *from);
    assert_eq!(outcome.target().value(), "i-field-value");
    assert!(matches!(
        outcome.claimed_resolution(),
        Resolution::Ambiguous(actual) if actual.as_ref() == candidates.as_slice()
    ));
    assert_eq!(outcome.evidence_keys(), KEYS);
    assert!(!outcome.evidence_traceable());
    for key in KEYS {
        assert!(unverified.edges_for_evidence(key).next().is_none());
    }

    Ok(())
}

#[test]
fn missing_grants_do_not_verify_native_claims_but_legacy_remains_readable() -> TestResult {
    let observations = observations()?;
    let entries = entries(&observations);
    let from = endpoint("i-source")?;
    let to = endpoint("i-target")?;
    let competitor = endpoint("i-competitor")?;
    let canonical = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[KIND],
    )?;
    let resolved = claim(from, RELATION, SOURCE, canonical, to)?;
    let bytes = ReferenceSection::new(vec![resolved])?.encode_to_vec()?;
    let (directory, file) = committed_snapshot(&entries, &[], 1, &bytes)?;
    assert_eq!(
        SnapshotPins::new(&directory)?.reload(&directory, &file, &entries),
        Err(CodecError::Resolution),
    );
    let (resolved_directory, resolved_file) = legacy_snapshot(&entries, 1, &bytes)?;
    assert_edges(
        &ReferenceSection::decode_from_snapshot(&resolved_directory, &resolved_file, &entries)?,
        from,
        &[to],
    );

    assert_unverified_ambiguity(&entries, &from, &[competitor, to])?;

    let unresolved = ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        reference()?,
        KEYS,
    )?;
    let resolved_bytes = ReferenceSection::new(vec![unresolved])?.encode_to_vec()?;
    let (native_directory, native_file) = committed_snapshot(&entries, &[], 1, &resolved_bytes)?;
    let native =
        SnapshotPins::new(&native_directory)?.reload(&native_directory, &native_file, &entries)?;
    let (legacy_directory, legacy_file) = legacy_snapshot(&entries, 1, &resolved_bytes)?;
    let legacy = ReferenceSection::decode_from_snapshot(&legacy_directory, &legacy_file, &entries)?;
    for section in [&native, &legacy] {
        let [next_outcome] = section.entries() else {
            return Err("expected one unresolved reference".into());
        };
        assert_eq!(next_outcome.resolution(), ResolutionStatus::Unresolved);
        assert_eq!(next_outcome.claimed_resolution(), &Resolution::Unresolved);
        assert_eq!(next_outcome.from(), from);
        assert_eq!(next_outcome.target().value(), "i-field-value");
        assert_eq!(next_outcome.evidence_keys(), KEYS);
        for key in KEYS {
            assert!(section.edges_for_evidence(key).next().is_none());
        }
    }
    assert!(matches!(
        EndpointEvidenceSet::new(&entries, &native_directory, &native_file),
        Err(CodecError::Resolution)
    ));
    assert_eq!(
        SnapshotPins::new(&legacy_directory)?.reload(&legacy_directory, &legacy_file, &entries),
        Err(CodecError::Resolution),
    );
    Ok(())
}
