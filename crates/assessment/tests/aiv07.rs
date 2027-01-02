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

use inventory_assessment::maps::compute::{
    AttachmentIssue, ComputeGraph, ComputeLinkResolution, ComputeRelation,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{
    BoundContext, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{EdgeSource, Kind, ResourceKey};
use inventory_core::record::{Exclusions, ValueRef, scalar_record};

#[path = "../test_support/reference_records.rs"]
mod reference_records;

#[path = "aiv07/acceptance.rs"]
mod acceptance;
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv07/boundary.rs"]
mod boundary;
#[path = "aiv07/replay.rs"]
mod replay;
#[path = "aiv07/report.rs"]
mod report;

fn key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, region, kind, id)
}

fn endpoint<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::endpoint_with(account, region, kind, id)
}

fn target_reference<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Reference<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::reference_with(account, region, kind, id)
}

fn verified_outcome<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    to: Endpoint<'a>,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let target = target_reference(to.account(), to.region(), to.kind(), to.id())?;
    let target_observation = reference_records::observation_for_endpoint(to, &target)?;
    let target_context = [BoundContext::new(&target_observation)?];
    let target_entry = EndpointEvidence::new(&target_observation, &target_context);
    let source_record = scalar_record(ValueRef::Text("source"))?;
    let source_observation = inventory_core::inventory::Observation::new(
        from.resource_key()?,
        source_record,
        &Exclusions::none(),
        None,
    )?;
    let source_entry = EndpointEvidence::new(&source_observation, &[]);
    let mut entries = [source_entry, target_entry];
    entries.sort_unstable_by_key(|entry| entry.endpoint());
    let grants = [reference_records::wildcard_grant(
        from,
        relation,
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
    let census = reference_records::census_digests(&directory)?;
    let evidence = EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &census)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        target,
        to,
        &(&evidence, evidence_keys),
    )?)
}

fn observed_outcome<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    target: Reference<'a>,
    to: Endpoint<'a>,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        target,
        to,
        evidence_keys,
    )
}

fn unresolved_outcome<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    target: Reference<'a>,
    evidence_keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::Model),
        target,
        evidence_keys,
    )
}

const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");

fn runtime_catalog() -> Result<RuntimeCatalog<'static>, Box<dyn std::error::Error>> {
    Ok(RuntimeCatalog::from_bytes(CATALOG)?)
}

fn compute_view<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> Result<ComputeGraph<'a>, Box<dyn std::error::Error>> {
    let catalog = runtime_catalog()?;
    Ok(ComputeGraph::from_snapshot(
        &SnapshotEvidence {
            coverage,
            nodes,
            edges,
            evidence: &[],
        },
        &catalog,
    )?)
}
