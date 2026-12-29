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

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv13/determinism.rs"]
mod determinism;
#[path = "ais05/support.rs"]
mod edge_verification_fixtures;
#[path = "aiv13/limits.rs"]
mod limits;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::instance_key(id)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_endpoint(id)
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
    aiv_common::instance_edge(from_id, to_id, relation)
}

fn snapshot_evidence<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> SnapshotEvidence<'a> {
    aiv_common::snapshot_evidence(nodes, edges, coverage)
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
