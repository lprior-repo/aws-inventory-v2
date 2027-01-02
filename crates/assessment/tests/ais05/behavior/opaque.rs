use crate::support::{
    ACCOUNT, KIND, REGION, committed, endpoint, endpoint_evidence, observation,
    observation_with_fields, reference, wildcard_for,
};
use inventory_assessment::snapshot::s01::MAX_FILE_BYTES;
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, EndpointEvidence, MAX_SECTION_ENTRIES, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, ReferenceSection, ReferenceTerm,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::{Exclusions, FieldId, Record};
use minicbor::{Encoder, data::Tag};

const NAMESPACE_PATH: &[u32] = &[11, 21];
const ZONE_PATH: &[u32] = &[12];
const SCAN_OVERHEAD: usize = 4;

fn bound_context_claim(
    path: &[u32],
    value: &'static str,
) -> Result<ReferenceOutcome<'static>, CodecError> {
    let target = reference()?.with_components(vec![ReferenceTerm::new(
        RelationTargetMode::BoundContextFields,
        path,
        value,
    )?])?;
    resolved_claim(target)
}

fn resolved_claim(target: Reference<'static>) -> Result<ReferenceOutcome<'static>, CodecError> {
    ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )
}

fn large_nonmatching_context_record() -> Result<Record, Box<dyn std::error::Error>> {
    const PADDING_BYTES: u32 = 1_048_576;
    const CBOR_BYTES_U32: u8 = 0x5a;
    let padding = usize::try_from(PADDING_BYTES)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(padding.checked_add(64).ok_or(CodecError::Bound)?)?;
    let mut encoder = Encoder::new(bytes);
    encoder
        .map(3)?
        .u8(11)?
        .map(1)?
        .u8(21)?
        .str("other-namespace")?
        .u8(12)?
        .str("other-zone")?
        .u8(13)?;
    let mut next_bytes = encoder.into_writer();
    next_bytes.push(CBOR_BYTES_U32);
    next_bytes.extend_from_slice(&PADDING_BYTES.to_be_bytes());
    next_bytes.resize(
        next_bytes
            .len()
            .checked_add(padding)
            .ok_or(CodecError::Bound)?,
        0,
    );
    Ok(Record::from_bytes(next_bytes)?)
}

fn assert_target_edges(
    section: &ReferenceSection<'_>,
    count: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    for key in ["evidence-a", "evidence-b"] {
        let mut edges = section.edges_for_evidence(key);
        for _ in 0..count {
            let edge = edges
                .next()
                .ok_or_else(|| format!("verified edge missing for {key}"))?;
            assert_eq!(edge.from().id(), "i-source");
            assert_eq!(edge.to().id(), "i-target");
            assert_eq!(edge.relation(), "attached-to");
            assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
            assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
        }
        assert!(edges.next().is_none());
    }
    Ok(())
}

fn compound_record(
    namespace: Option<&str>,
    zone: &str,
) -> Result<Record, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes);
    encoder.map(2)?.u8(11)?.map(1)?.u8(21)?;
    match namespace {
        Some(present_namespace) => encoder.str(present_namespace)?,
        None => encoder.tag(Tag::new(99))?.u8(0)?,
    };
    encoder.u8(12)?.str(zone)?;
    Ok(Record::from_bytes(bytes)?)
}

fn compound_observation(
    id: &str,
    namespace: Option<&str>,
    zone: &str,
) -> Result<Observation, Box<dyn std::error::Error>> {
    let exclusions = if namespace.is_none() {
        Exclusions::new([vec![FieldId::new(11)?]])?
    } else {
        Exclusions::none()
    };
    Ok(Observation::new(
        endpoint(id)?.resource_key()?,
        compound_record(namespace, zone)?,
        &exclusions,
        None,
    )?)
}

type CompoundTerm = (RelationTargetMode, &'static [u32], &'static str);

fn compound_claim(
    (mode, path, value): CompoundTerm,
    (next_mode, next_path, next_value): CompoundTerm,
) -> Result<ReferenceOutcome<'static>, CodecError> {
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        mode,
        path,
        value,
        &[KIND],
    )?
    .with_components(vec![ReferenceTerm::new(next_mode, next_path, next_value)?])?;
    resolved_claim(target)
}

fn assert_compound_excludes_only_the_mismatching_candidate(
    opaque_mode: RelationTargetMode,
    mismatch_mode: RelationTargetMode,
) -> Result<(), Box<dyn std::error::Error>> {
    let opaque: CompoundTerm = (opaque_mode, NAMESPACE_PATH, "namespace");
    let mismatch: CompoundTerm = (mismatch_mode, ZONE_PATH, "zone");
    let opaque_first = compound_claim(opaque, mismatch)?;
    let mismatch_first = compound_claim(mismatch, opaque)?;
    let mut grants = [wildcard_for(&opaque_first)?, wildcard_for(&mismatch_first)?];
    grants.sort_unstable_by_key(|row| row.key);
    let sections = [
        (
            "opaque first",
            ReferenceSection::new(vec![opaque_first])?.encode_to_vec()?,
        ),
        (
            "mismatch first",
            ReferenceSection::new(vec![mismatch_first])?.encode_to_vec()?,
        ),
    ];
    let source = observation("i-source", "source-value")?;
    let target = compound_observation("i-target", Some("namespace"), "zone")?;
    let target_context = [BoundContext::new(&target)?];
    let selected_opaque = opaque_mode == RelationTargetMode::SelectedFields;
    let selected_mismatch = mismatch_mode == RelationTargetMode::SelectedFields;

    for zone in ["other-zone", "zone"] {
        let competitor = compound_observation(
            "i-third",
            (!selected_opaque).then_some("other-namespace"),
            if selected_mismatch { zone } else { "zone" },
        )?;
        let context_facet = compound_observation(
            "i-third",
            selected_opaque.then_some("other-namespace"),
            if selected_mismatch { "zone" } else { zone },
        )?;
        let context = [BoundContext::new(&context_facet)?];
        let entries = [
            endpoint_evidence(&source, &[]),
            endpoint_evidence(&target, &target_context),
            endpoint_evidence(&competitor, &context),
        ];
        let records = committed(&entries, &grants)?;
        let evidence = records.evidence(&entries)?;
        for (order, bytes) in &sections {
            let decoded = ReferenceSection::decode_with_evidence(bytes, &evidence);
            if zone == "other-zone" {
                let inner_decoded = decoded.map_err(|error| {
                    format!("{order} ({opaque_mode:?}, {mismatch_mode:?}): {error}")
                })?;
                assert_target_edges(&inner_decoded, 1)?;
            } else {
                assert_eq!(
                    decoded,
                    Err(CodecError::Resolution),
                    "{order} ({opaque_mode:?}, {mismatch_mode:?}) without a mismatch"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn selected_mismatch_rules_out_an_indeterminate_candidate_in_either_term_order()
-> Result<(), Box<dyn std::error::Error>> {
    let selected = RelationTargetMode::SelectedFields;
    assert_compound_excludes_only_the_mismatching_candidate(selected, selected)
}

#[test]
fn bound_mismatch_rules_out_an_indeterminate_context_in_either_term_order()
-> Result<(), Box<dyn std::error::Error>> {
    let bound = RelationTargetMode::BoundContextFields;
    assert_compound_excludes_only_the_mismatching_candidate(bound, bound)
}

#[test]
fn selected_and_bound_terms_rule_out_an_indeterminate_candidate_in_either_term_order()
-> Result<(), Box<dyn std::error::Error>> {
    let selected = RelationTargetMode::SelectedFields;
    let bound = RelationTargetMode::BoundContextFields;
    assert_compound_excludes_only_the_mismatching_candidate(selected, bound)?;
    assert_compound_excludes_only_the_mismatching_candidate(bound, selected)
}

#[test]
fn opaque_context_and_exact_context_resolve_in_either_order()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation_with_fields("i-target", &[(11, "other"), (101, "i-field-value")])?;
    let opaque_facet = compound_observation("i-target", None, "zone")?;
    let exact_facet = compound_observation("i-target", Some("namespace"), "zone")?;
    let opaque = BoundContext::new(&opaque_facet)?;
    let exact = BoundContext::new(&exact_facet)?;
    let claim = bound_context_claim(NAMESPACE_PATH, "namespace")?;
    let grant = [wildcard_for(&claim)?];
    let bytes = ReferenceSection::new(vec![claim])?.encode_to_vec()?;

    for contexts in [[opaque, exact], [exact, opaque]] {
        let entries: [EndpointEvidence<'_>; 2] = [
            endpoint_evidence(&source, &[]),
            endpoint_evidence(&target, &contexts),
        ];
        let records = committed(&entries, &grant)?;
        let decoded = ReferenceSection::decode_with_evidence(&bytes, &records.evidence(&entries)?)?;
        assert_target_edges(&decoded, 1)?;
    }
    Ok(())
}

#[test]
fn a_single_indeterminate_endpoint_does_not_resolve_or_reuse_an_edge()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation_with_fields("i-target", &[(11, "other"), (101, "i-field-value")])?;
    let opaque_facet = compound_observation("i-target", None, "zone")?;
    let exact_facet = compound_observation("i-target", Some("namespace"), "zone")?;
    let opaque = BoundContext::new(&opaque_facet)?;
    let exact = BoundContext::new(&exact_facet)?;
    let claim = bound_context_claim(NAMESPACE_PATH, "namespace")?;
    let grant = [wildcard_for(&claim)?];
    let bytes = ReferenceSection::new(vec![claim])?.encode_to_vec()?;

    let valid_entries: [EndpointEvidence<'_>; 2] = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, std::slice::from_ref(&exact)),
    ];
    let valid_records = committed(&valid_entries, &grant)?;
    let valid = valid_records.evidence(&valid_entries)?;
    let resolved = ReferenceSection::decode_with_evidence(&bytes, &valid)?;
    assert_target_edges(&resolved, 1)?;

    let indeterminate_entries: [EndpointEvidence<'_>; 2] = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, std::slice::from_ref(&opaque)),
    ];
    let records = committed(&indeterminate_entries, &grant)?;
    let indeterminate = records.evidence(&indeterminate_entries)?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(&bytes, &indeterminate),
        Err(CodecError::Resolution)
    );
    let recovered = ReferenceSection::decode_with_evidence(&bytes, &valid)?;
    assert_target_edges(&recovered, 1)?;
    Ok(())
}

fn record_bytes(observations: &[&Observation]) -> Result<usize, CodecError> {
    observations
        .iter()
        .map(|observation| observation.record().as_bytes().len())
        .try_fold(0_usize, usize::checked_add)
        .ok_or(CodecError::Bound)
}

fn bound_scan_counts(
    selected_bytes: usize,
    context_bytes: usize,
    opaque_bytes: usize,
) -> Result<(usize, usize), CodecError> {
    let single_visit_bytes = selected_bytes
        .checked_add(context_bytes)
        .ok_or(CodecError::Bound)?;
    let nested_cost = |bytes: usize| {
        bytes
            .checked_mul(NAMESPACE_PATH.len())
            .and_then(|item_bytes| item_bytes.checked_add(selected_bytes))
            .and_then(|item_bytes| item_bytes.checked_add(SCAN_OVERHEAD))
            .ok_or(CodecError::Bound)
    };
    let traversal_bytes = nested_cost(context_bytes)?;
    let budget = usize::try_from(MAX_FILE_BYTES).map_err(|_| CodecError::Bound)?;
    let within = budget
        .checked_div(traversal_bytes)
        .ok_or(CodecError::Bound)?;
    let over = within.checked_add(1).ok_or(CodecError::Bound)?;
    let remaining = budget
        .checked_rem(traversal_bytes)
        .ok_or(CodecError::Bound)?;
    assert!(within > 0 && over <= MAX_SECTION_ENTRIES);
    assert!(
        single_visit_bytes
            .checked_mul(over)
            .ok_or(CodecError::Bound)?
            <= budget,
        "one lookup per record must fit even at the higher claim count"
    );
    assert!(
        traversal_bytes.checked_mul(over).ok_or(CodecError::Bound)? > budget,
        "the nested path must exceed the budget at the higher claim count"
    );
    assert!(
        nested_cost(opaque_bytes)? <= remaining,
        "the last claim must reach the opaque leaf before exhausting the budget"
    );
    Ok((within, over))
}

#[test]
fn opaque_context_uncertainty_does_not_hide_an_exhausted_scan_budget()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation_with_fields("i-target", &[(11, "other"), (101, "i-field-value")])?;
    let opaque_facet = compound_observation("i-target", None, "other-zone")?;
    let large_facet = Observation::new(
        target.key().clone(),
        large_nonmatching_context_record()?,
        &Exclusions::none(),
        None,
    )?;
    let exact_facet = compound_observation("i-target", Some("namespace"), "zone")?;
    let contexts = [
        BoundContext::new(&opaque_facet)?,
        BoundContext::new(&large_facet)?,
        BoundContext::new(&exact_facet)?,
    ];
    let (within, over) = bound_scan_counts(
        record_bytes(&[&source, &target])?,
        record_bytes(&[&opaque_facet, &large_facet, &exact_facet])?,
        record_bytes(&[&opaque_facet])?,
    )?;

    let entries: [EndpointEvidence<'_>; 2] = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, &contexts),
    ];
    let shallow = bound_context_claim(ZONE_PATH, "zone")?;
    let claim = bound_context_claim(NAMESPACE_PATH, "namespace")?;
    let mut grants = [wildcard_for(&shallow)?, wildcard_for(&claim)?];
    grants.sort_unstable_by_key(|row| row.key);
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let shallow_bytes = ReferenceSection::new(vec![shallow; over])?.encode_to_vec()?;
    let accepted = ReferenceSection::decode_with_evidence(&shallow_bytes, &evidence)?;
    assert_target_edges(&accepted, over)?;

    let within_bytes = ReferenceSection::new(vec![claim.clone(); within])?.encode_to_vec()?;
    let resolved_accepted = ReferenceSection::decode_with_evidence(&within_bytes, &evidence)?;
    assert_target_edges(&resolved_accepted, within)?;

    let over_bytes = ReferenceSection::new(vec![claim; over])?.encode_to_vec()?;
    assert_eq!(
        ReferenceSection::decode_with_evidence(&over_bytes, &evidence),
        Err(CodecError::Bound)
    );
    Ok(())
}
