use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::Exclusions;

#[path = "../../test_support/reference_records.rs"]
mod reference_records;

pub(crate) fn verified_relation<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let observation = reference_records::observation_for_endpoint(to, &target)?;
    let context = [inventory_assessment::snapshot::s05::BoundContext::new(
        &observation,
    )?];
    let target_entry = EndpointEvidence::new(&observation, &context);
    let source_record = reference_records::record_for_term(
        RelationTargetMode::SelectedRootText,
        &[],
        "data-topology-source",
    )?;
    let source_observation = Observation::new(
        from.resource_key()?,
        source_record,
        &Exclusions::none(),
        None,
    )?;
    let source_entry = EndpointEvidence::new(&source_observation, &[]);
    let entries = if from == to {
        vec![target_entry]
    } else if from < to {
        vec![source_entry, target_entry]
    } else {
        vec![target_entry, source_entry]
    };
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new(relation, provenance),
        target,
        to,
        &(&evidence, &["data-topology-source", "data-topology-target"]),
    )?)
}

pub(crate) fn ambiguous_relation<'a>(
    from: Endpoint<'a>,
    target: Reference<'a>,
    candidates: &[Endpoint<'a>],
    relation: &'a str,
    provenance: EdgeSource,
    evidence_keys: &[&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let mut observations = candidates
        .iter()
        .map(|candidate| reference_records::observation_for_endpoint(*candidate, &target))
        .collect::<Result<Vec<_>, _>>()?;
    let source_record = reference_records::record_for_term(
        RelationTargetMode::SelectedRootText,
        &[],
        "data-topology-source-not-a-target",
    )?;
    observations.push(Observation::new(
        from.resource_key()?,
        source_record,
        &Exclusions::none(),
        None,
    )?);
    let mut entries = observations
        .iter()
        .map(|observation| EndpointEvidence::new(observation, &[]))
        .collect::<Vec<_>>();
    entries.sort_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::ambiguous_with_evidence(
        from,
        &ReferenceRelation::new(relation, provenance),
        target,
        candidates,
        &(&evidence, evidence_keys),
    )?)
}
