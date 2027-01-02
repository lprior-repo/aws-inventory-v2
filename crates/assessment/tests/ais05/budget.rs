use crate::support::{
    ACCOUNT, KIND, REGION, SnapshotPins, committed_snapshot, endpoint, endpoint_evidence,
    observation, reference, wildcard_for,
};
use inventory_assessment::snapshot::s01::MAX_FILE_BYTES;
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, EndpointEvidence, MAX_SECTION_ENTRIES, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope, ReferenceSection,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::{
    Exclusions, FieldId, KeyRef, MAX_RECORD_BYTES, RecordBuilder, ValueRef,
};

const KIND_VISITS: u64 = 1;
const RANGE_COMPARISONS: u64 = 2 * 2;
const ROW_VISITS: u64 = 2;
const BOUND_SCAN_OVERHEAD: u64 = KIND_VISITS + RANGE_COMPARISONS + ROW_VISITS;
const FITTING_CLAIMS: u64 = 128;

fn context_record() -> Result<inventory_core::record::Record, Box<dyn std::error::Error>> {
    let target_size = usize::try_from(
        (MAX_FILE_BYTES / FITTING_CLAIMS)
            .checked_sub(BOUND_SCAN_OVERHEAD)
            .ok_or(CodecError::Bound)?,
    )?;
    let probe_padding = "x".repeat(1024);
    let probe = context_record_with_padding(&probe_padding)?;
    let overhead = probe
        .as_bytes()
        .len()
        .checked_sub(probe_padding.len())
        .ok_or(CodecError::Bound)?;
    let padding_size = target_size
        .checked_sub(overhead)
        .and_then(|size| size.checked_sub(2))
        .ok_or(CodecError::Bound)?;
    let padding = "x".repeat(padding_size);
    let record = context_record_with_padding(&padding)?;
    if record.as_bytes().len() != target_size {
        return Err(CodecError::Bound.into());
    }
    Ok(record)
}

fn context_record_with_padding(
    padding: &str,
) -> Result<inventory_core::record::Record, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(MAX_RECORD_BYTES, 8, 10)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(201)?)),
        ValueRef::Text("bound-value"),
    )?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(202)?)),
        ValueRef::Text(padding),
    )?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn assert_edge_count(section: &ReferenceSection<'_>, expected_count: usize) {
    let mut count = 0;
    for edge in section.edges_for_evidence("evidence-a") {
        assert_eq!(edge.from().id(), "i-source");
        assert_eq!(edge.to().id(), "i-target");
        assert_eq!(edge.relation(), "attached-to");
        assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
        count += 1;
    }
    assert_eq!(count, expected_count);
}

#[test]
fn unused_contexts_do_not_spend_aggregate_scan_budget_but_required_contexts_do()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let context_backing = context_record()?;
    let context_size = u64::try_from(context_backing.as_bytes().len())?;
    let at_budget_count = usize::try_from(FITTING_CLAIMS)?;
    let one_past_budget_count = at_budget_count.checked_add(1).ok_or(CodecError::Bound)?;
    assert!(one_past_budget_count <= MAX_SECTION_ENTRIES);
    assert_eq!(
        u64::try_from(at_budget_count)?
            .checked_mul(
                context_size
                    .checked_add(BOUND_SCAN_OVERHEAD)
                    .ok_or(CodecError::Bound)?
            )
            .ok_or(CodecError::Bound)?,
        MAX_FILE_BYTES,
    );
    assert!(
        u64::try_from(one_past_budget_count)?
            .checked_mul(context_size)
            .ok_or(CodecError::Bound)?
            > MAX_FILE_BYTES
    );

    let key = target.key().clone();
    let facet = Observation::new(key, context_backing, &Exclusions::none(), None)?;
    let contexts = [BoundContext::new(&facet)?];
    let entries: [EndpointEvidence<'_>; 2] = [
        endpoint_evidence(&source, &[]),
        endpoint_evidence(&target, &contexts),
    ];
    let selected_claim = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let selected_grants = [wildcard_for(&selected_claim)?];
    let selected_section = ReferenceSection::new(vec![selected_claim; MAX_SECTION_ENTRIES])?;
    let selected_bytes = selected_section.encode_to_vec()?;
    let selected_count = u32::try_from(MAX_SECTION_ENTRIES)?;
    let (selected_directory, selected_file) =
        committed_snapshot(&entries, &selected_grants, selected_count, &selected_bytes)?;
    let selected_pins = SnapshotPins::new(&selected_directory)?;
    let selected_reloaded = selected_pins.reload(&selected_directory, &selected_file, &entries)?;
    assert_eq!(selected_reloaded.entries().len(), MAX_SECTION_ENTRIES);
    assert_edge_count(&selected_reloaded, MAX_SECTION_ENTRIES);

    let bound_target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::BoundContextFields,
        &[201],
        "bound-value",
        &[KIND],
    )?;
    let bound_claim = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        bound_target,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let bound_grants = [wildcard_for(&bound_claim)?];
    let at_bound_section = ReferenceSection::new(vec![bound_claim.clone(); at_budget_count])?;
    let at_bound_bytes = at_bound_section.encode_to_vec()?;
    let at_bound_count = u32::try_from(at_budget_count)?;
    let (at_bound_directory, at_bound_file) =
        committed_snapshot(&entries, &bound_grants, at_bound_count, &at_bound_bytes)?;
    let at_bound_reloaded = SnapshotPins::new(&at_bound_directory)?.reload(
        &at_bound_directory,
        &at_bound_file,
        &entries,
    )?;
    assert_eq!(at_bound_reloaded.entries().len(), at_budget_count);
    assert_edge_count(&at_bound_reloaded, at_budget_count);

    let bound_section = ReferenceSection::new(vec![bound_claim; one_past_budget_count])?;
    let bound_bytes = bound_section.encode_to_vec()?;
    let one_past_count = u32::try_from(one_past_budget_count)?;
    let (bound_directory, bound_file) =
        committed_snapshot(&entries, &bound_grants, one_past_count, &bound_bytes)?;
    assert_eq!(
        SnapshotPins::new(&bound_directory)?.reload(&bound_directory, &bound_file, &entries),
        Err(CodecError::Bound)
    );

    let recovered = selected_pins.reload(&selected_directory, &selected_file, &entries)?;
    assert_eq!(recovered.entries().len(), MAX_SECTION_ENTRIES);
    assert_edge_count(&recovered, MAX_SECTION_ENTRIES);
    Ok(())
}
