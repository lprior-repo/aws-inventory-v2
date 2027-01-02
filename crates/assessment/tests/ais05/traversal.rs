use crate::support::{
    ACCOUNT, KIND, REGION, SnapshotPins, committed_snapshot, endpoint, endpoint_evidence,
    observation, wildcard_for,
};
use inventory_assessment::snapshot::s01::MAX_FILE_BYTES;
use inventory_assessment::snapshot::s05::{
    CodecError, MAX_SECTION_ENTRIES, Reference, ReferenceOutcome, ReferenceRelation,
    ReferenceScope, ReferenceSection, ReferenceTerm,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::{
    Exclusions, FieldId, KeyRef, MAX_RECORD_BYTES, RecordBuilder, ValueRef,
};

const SCAN_OVERHEAD: u64 = 3;
const FITTING_CLAIMS: u64 = 128;

fn traversal_record(
    padding: &str,
) -> Result<inventory_core::record::Record, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(MAX_RECORD_BYTES, 32, 10)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(100)?)),
        ValueRef::Text(padding),
    )?;
    for field in 101..=108 {
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(field)?)),
            ValueRef::Text("i-field-value"),
        )?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

#[test]
fn repeated_field_term_traversals_are_charged_to_the_section_budget()
-> Result<(), Box<dyn std::error::Error>> {
    let source_observation = observation("i-source", "source-value")?;
    let source_bytes = u64::try_from(source_observation.record().as_bytes().len())?;
    let target_bytes = usize::try_from(
        (MAX_FILE_BYTES / FITTING_CLAIMS)
            .checked_sub(
                source_bytes
                    .checked_add(SCAN_OVERHEAD)
                    .ok_or(CodecError::Bound)?,
            )
            .ok_or(CodecError::Bound)?
            / 8,
    )?;
    let probe_padding = "x".repeat(1024);
    let probe_record = traversal_record(&probe_padding)?;
    let record_overhead = probe_record
        .as_bytes()
        .len()
        .checked_sub(probe_padding.len())
        .ok_or(CodecError::Bound)?;
    let padding_size = target_bytes
        .checked_sub(record_overhead)
        .and_then(|size| size.checked_sub(2))
        .ok_or(CodecError::Bound)?;
    let padding = "x".repeat(padding_size);
    let record = traversal_record(&padding)?;
    if record.as_bytes().len() != target_bytes {
        return Err(CodecError::Bound.into());
    }
    let record_bytes = u64::try_from(record.as_bytes().len())?;
    let target_endpoint = endpoint("i-target")?;
    let target_observation = Observation::new(
        target_endpoint.resource_key()?,
        record,
        &Exclusions::none(),
        None,
    )?;
    let evidence_entries = [
        endpoint_evidence(&source_observation, &[]),
        endpoint_evidence(&target_observation, &[]),
    ];
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        "i-field-value",
        &[KIND],
    )?
    .with_components(
        (102..=108)
            .map(|field| {
                ReferenceTerm::new(
                    RelationTargetMode::SelectedFields,
                    &[field],
                    "i-field-value",
                )
            })
            .collect::<Result<Vec<_>, _>>()?,
    )?;
    let claim = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target,
        target_endpoint,
        &["evidence-a", "evidence-b"],
    )?;

    let traversals_per_claim = u64::try_from(claim.target().components().len())?
        .checked_add(1)
        .ok_or(CodecError::Bound)?;
    let converted_source_bytes = u64::try_from(source_observation.record().as_bytes().len())?;
    let fully_matched_endpoint_cost = record_bytes
        .checked_mul(traversals_per_claim)
        .ok_or(CodecError::Bound)?;
    let early_rejected_endpoint_cost = converted_source_bytes;
    let visit_cost = fully_matched_endpoint_cost
        .checked_add(early_rejected_endpoint_cost)
        .ok_or(CodecError::Bound)?;
    let within_budget_count = usize::try_from(FITTING_CLAIMS)?;
    let over_budget_count = within_budget_count
        .checked_add(1)
        .ok_or(CodecError::Bound)?;
    assert!(
        u64::try_from(within_budget_count)?
            .checked_mul(
                visit_cost
                    .checked_add(SCAN_OVERHEAD)
                    .ok_or(CodecError::Bound)?
            )
            .ok_or(CodecError::Bound)?
            <= MAX_FILE_BYTES
    );
    assert!(
        u64::try_from(over_budget_count)?
            .checked_mul(visit_cost)
            .ok_or(CodecError::Bound)?
            > MAX_FILE_BYTES
    );
    assert!(over_budget_count <= MAX_SECTION_ENTRIES);

    let grants = [wildcard_for(&claim)?];
    let within_budget = ReferenceSection::new(vec![claim.clone(); within_budget_count])?;
    let within_budget_bytes = within_budget.encode_to_vec()?;
    let within_budget_wire_count = u32::try_from(within_budget_count)?;
    let (within_directory, within_file) = committed_snapshot(
        &evidence_entries,
        &grants,
        within_budget_wire_count,
        &within_budget_bytes,
    )?;
    let resolved = SnapshotPins::new(&within_directory)?.reload(
        &within_directory,
        &within_file,
        &evidence_entries,
    )?;
    assert_eq!(resolved.entries().len(), within_budget_count);
    let mut edges = resolved.edges_for_evidence("evidence-a");
    for _ in 0..within_budget_count {
        let edge = edges.next().ok_or(CodecError::Resolution)?;
        assert_eq!(edge.from().id(), "i-source");
        assert_eq!(edge.to().id(), "i-target");
        assert_eq!(edge.relation(), "attached-to");
        assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
    }
    assert!(edges.next().is_none());

    let over_budget = ReferenceSection::new(vec![claim; over_budget_count])?;
    let over_budget_bytes = over_budget.encode_to_vec()?;
    let over_budget_wire_count = u32::try_from(over_budget_count)?;
    let (over_directory, over_file) = committed_snapshot(
        &evidence_entries,
        &grants,
        over_budget_wire_count,
        &over_budget_bytes,
    )?;
    assert_eq!(
        SnapshotPins::new(&over_directory)?.reload(&over_directory, &over_file, &evidence_entries),
        Err(CodecError::Bound)
    );
    Ok(())
}
