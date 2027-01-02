use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, InventoryError, Kind, Region, ResourceId, ResourceKey,
};
use std::error::Error;

pub const ACCOUNT: &str = "123456789012";
pub const REGION: &str = "us-east-1";
pub const INSTANCE_KIND: &str = "aws::ec2::instance";

pub fn key_with(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

pub fn instance_key(id: &str) -> Result<ResourceKey, InventoryError> {
    key_with(ACCOUNT, REGION, INSTANCE_KIND, id)
}

pub fn endpoint_with<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, CodecError> {
    Endpoint::new(account, region, kind, id)
}

pub fn instance_endpoint<'a>(id: &'a str) -> Result<Endpoint<'a>, CodecError> {
    endpoint_with(ACCOUNT, REGION, INSTANCE_KIND, id)
}

pub fn reference_with<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Reference<'a>, CodecError> {
    Reference::new(
        &ReferenceScope::new(account, region, kind),
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &[kind],
    )
}

pub fn instance_edge<'a>(
    from_id: &'a str,
    to_id: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, CodecError> {
    let reference = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, INSTANCE_KIND),
        RelationTargetMode::CanonicalId,
        &[],
        to_id,
        &[INSTANCE_KIND],
    )?;
    ReferenceOutcome::resolved(
        instance_endpoint(from_id)?,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        reference,
        instance_endpoint(to_id)?,
        &["instance-id"],
    )
}

pub fn snapshot_evidence<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> SnapshotEvidence<'a> {
    SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence: &[],
    }
}

pub fn canonical_graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, GraphError> {
    CanonicalGraph::from_snapshot(&snapshot_evidence(nodes, edges, coverage))
}

pub fn expect(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}
