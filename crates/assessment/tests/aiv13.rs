use inventory_assessment::maps::graph::{
    GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::maps::layout::{Layout, LayoutError, layout, layout_published};
use inventory_assessment::maps::scene::{prepare_published_scene, prepare_scene};
use inventory_assessment::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};

const CANDIDATE_KINDS: &[&str] = &["aws::ec2::instance"];

#[path = "aiv13/acceptance.rs"]
mod acceptance;

#[path = "aiv13/determinism.rs"]
mod determinism;
#[path = "ais05/support.rs"]
mod edge_verification_fixtures;
#[path = "aiv13/limits.rs"]
mod limits;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse("123456789012")?,
        region: inventory_core::inventory::Region::parse("us-east-1")?,
        kind: inventory_core::inventory::Kind::parse("aws::ec2::instance")?,
        id: inventory_core::inventory::ResourceId::parse(id)?,
    })
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", id)
}

fn unresolved_edge<'a>(
    from_id: &'a str,
    to_id: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let from = endpoint(from_id)?;
    let reference = Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::CanonicalId,
        &[],
        to_id,
        CANDIDATE_KINDS,
    )?;
    ReferenceOutcome::unresolved(
        from,
        relation,
        EdgeSource::ReviewedRule,
        reference,
        &["instance-id"],
    )
}

fn edge<'a>(
    from_id: &'a str,
    to_id: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let from = endpoint(from_id)?;
    let to = endpoint(to_id)?;
    let reference = Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::CanonicalId,
        &[],
        to_id,
        CANDIDATE_KINDS,
    )?;
    ReferenceOutcome::resolved(
        from,
        relation,
        EdgeSource::ReviewedRule,
        reference,
        to,
        &["instance-id"],
    )
}

fn snapshot_evidence<'a>(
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

fn nodes(count: usize) -> Result<Vec<ResourceKey>, inventory_core::inventory::InventoryError> {
    (0..count).map(|index| key(&format!("r-{index}"))).collect()
}

fn repeated_edges(
    count: usize,
) -> Result<Vec<ReferenceOutcome<'static>>, inventory_assessment::snapshot::s05::CodecError> {
    let edge = edge("r-0", "r-1", "connects")?;
    Ok(vec![edge; count])
}

fn positions_bytes(layout: &Layout<'_>) -> Result<Vec<u8>, std::num::TryFromIntError> {
    fn append_field(output: &mut Vec<u8>, value: &[u8]) -> Result<(), std::num::TryFromIntError> {
        let length = u64::try_from(value.len())?;
        output.extend_from_slice(&length.to_be_bytes());
        output.extend_from_slice(value);
        Ok(())
    }

    let mut output = Vec::new();
    for position in layout.positions() {
        let node = position.node();
        append_field(&mut output, node.account.as_str().as_bytes())?;
        append_field(&mut output, node.region.as_str().as_bytes())?;
        append_field(&mut output, node.kind.as_str().as_bytes())?;
        append_field(&mut output, node.id.as_str().as_bytes())?;
        let x = u64::try_from(position.x())?;
        let y = u64::try_from(position.y())?;
        output.extend_from_slice(&x.to_be_bytes());
        output.extend_from_slice(&y.to_be_bytes());
    }
    Ok(output)
}
