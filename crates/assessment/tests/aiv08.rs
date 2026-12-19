use inventory_assessment::evidence::edge::{NeighborhoodDecision, ReferenceState};
use inventory_assessment::maps::graph::{GraphError, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::serverless::{
    ALIAS_KIND, FUNCTION_KIND, ServerlessError, ServerlessPublication, ServerlessView,
    TriggerCoverageEvidence, TriggerState, VERSION_KIND,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidenceSet, Reference, ReferenceOutcome, Resolution, ResolutionStatus,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

#[path = "aiv08/acceptance.rs"]
mod acceptance;
#[path = "aiv08/boundary.rs"]
mod boundary;
#[path = "aiv08/function_topology.rs"]
mod function_topology;
#[path = "aiv08/persisted.rs"]
mod persisted;
#[path = "../test_support/reference_records.rs"]
mod reference_records;
#[path = "aiv08/replay.rs"]
mod replay;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const QUEUE_KIND: &str = "aws::sqs::queue";
const TABLE_KIND: &str = "aws::dynamodb::table";
const TOPIC_KIND: &str = "aws::sns::topic";

type TestResult = Result<(), Box<dyn Error>>;

fn endpoint<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new(account, region, kind, id)
}

fn key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn lambda(
    account: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    key(account, REGION, FUNCTION_KIND, id)
}

fn source_observation_for_reference(
    from: Endpoint<'_>,
    target: &Reference<'_>,
) -> Result<inventory_core::inventory::Observation, Box<dyn Error>> {
    let term = target.components().first();
    let (mode, path) = term.map_or((target.mode(), target.path()), |term| {
        (term.mode(), term.path())
    });
    let record = reference_records::record_for_term(mode, path, "unrelated-source-value")?;
    Ok(inventory_core::inventory::Observation::new(
        from.resource_key()?,
        record,
        &inventory_core::record::Exclusions::none(),
        None,
    )?)
}

fn verified_relationship<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target = Reference::new(
        to.account(),
        to.region(),
        to.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let source_observation = source_observation_for_reference(from, &target)?;
    let target_observation = reference_records::observation_for_endpoint(to, &target)?;
    let mut observations = vec![source_observation, target_observation];
    observations.sort_unstable_by(|left, right| left.key().cmp(right.key()));
    let target_key = to.resource_key()?;
    let target_index = observations
        .iter()
        .position(|observation| observation.key() == &target_key)
        .ok_or("target observation is absent")?;
    let target_context = inventory_assessment::snapshot::s05::BoundContext::new(
        observations
            .get(target_index)
            .ok_or("target observation is absent")?,
    )?;
    let contexts = [target_context];
    let entries = observations
        .iter()
        .map(|observation| {
            let bound = if observation.key() == &target_key {
                contexts.as_slice()
            } else {
                &[]
            };
            reference_records::endpoint_evidence(observation, bound)
        })
        .collect::<Vec<_>>();
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let facts = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        relation,
        EdgeSource::ReviewedRule,
        target,
        to,
        &facts,
        evidence,
    )?)
}

fn relationship<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target = Reference::new(
        to.account(),
        to.region(),
        to.kind(),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let source_observation = source_observation_for_reference(from, &target)?;
    let target_observation = reference_records::observation_for_endpoint(to, &target)?;
    let mut observations = vec![source_observation, target_observation];
    observations.sort_unstable_by(|left, right| left.key().cmp(right.key()));
    let target_key = to.resource_key()?;
    let target_index = observations
        .iter()
        .position(|observation| observation.key() == &target_key)
        .ok_or("target observation is absent")?;
    let contexts = [inventory_assessment::snapshot::s05::BoundContext::new(
        observations
            .get(target_index)
            .ok_or("target observation is absent")?,
    )?];
    let entries = observations
        .iter()
        .map(|observation| {
            let bound = if observation.key() == &target_key {
                contexts.as_slice()
            } else {
                &[]
            };
            reference_records::endpoint_evidence(observation, bound)
        })
        .collect::<Vec<_>>();
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let facts = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        relation,
        EdgeSource::ReviewedRule,
        target,
        to,
        &facts,
        evidence,
    )?)
}

fn qualified_reference<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Reference<'a>, inventory_assessment::snapshot::s05::CodecError> {
    Reference::new(
        account,
        region,
        kind,
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &[kind],
    )
}

fn unresolved_relationship<'a>(
    from: Endpoint<'a>,
    target: Reference<'a>,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(from, relation, EdgeSource::Model, target, evidence)
}

fn ambiguous_relationship<'a>(
    from: Endpoint<'a>,
    first: Endpoint<'a>,
    second: Endpoint<'a>,
    relation: &'a str,
    evidence: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target = Reference::new(
        first.account(),
        first.region(),
        first.kind(),
        RelationTargetMode::SelectedRootText,
        &[],
        "ambiguous-function",
        &[first.kind()],
    )?;
    let mut observations = [
        reference_records::observation_for_endpoint(from, &target)?,
        reference_records::observation_for_endpoint(first, &target)?,
        reference_records::observation_for_endpoint(second, &target)?,
    ];
    observations.sort_unstable_by(|left, right| left.key().cmp(right.key()));
    let entries = observations
        .each_ref()
        .map(|observation| reference_records::endpoint_evidence(observation, &[]));
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let facts = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    Ok(ReferenceOutcome::ambiguous_with_evidence(
        from,
        relation,
        EdgeSource::Model,
        target,
        &[first, second],
        &facts,
        evidence,
    )?)
}

fn input<'a>(
    coverage: SnapshotCoverage,
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> SnapshotEvidence<'a> {
    SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence: &[],
    }
}
