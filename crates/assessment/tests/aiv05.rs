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

use inventory_assessment::maps::graph::{SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::vpc::{VpcError, VpcPublication, VpcTopology};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};

#[path = "../test_support/reference_records.rs"]
mod reference_records;

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv05/replay.rs"]
mod replay;

fn check(condition: bool, message: &'static str) -> Result<(), Box<dyn std::error::Error>> {
    aiv_common::expect(condition, message)
}

fn check_eq<L, R>(left: L, right: R) -> Result<(), Box<dyn std::error::Error>>
where
    L: PartialEq<R> + std::fmt::Debug,
    R: std::fmt::Debug,
{
    if left == right {
        Ok(())
    } else {
        Err(format!("assertion failed: left == right\n  left: {left:?}\n right: {right:?}").into())
    }
}

fn key(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(aiv_common::key_with("123456789012", "us-east-1", kind, id)?)
}

fn endpoint<'a>(kind: &'a str, id: &'a str) -> Result<Endpoint<'a>, Box<dyn std::error::Error>> {
    Ok(aiv_common::endpoint_with(
        "123456789012",
        "us-east-1",
        kind,
        id,
    )?)
}

fn unverified_claim<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    target_kind: &'a str,
    target_id: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let reference = Reference::new(
        &ReferenceScope::new(from.account(), from.region(), target_kind),
        RelationTargetMode::CanonicalId,
        &[],
        target_id,
        &[target_kind],
    )?;
    let target = endpoint(target_kind, target_id)?;
    Ok(ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        reference,
        target,
        &["recorded-reference"],
    )?)
}

fn verified_claim<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    target_kind: &'a str,
    target_id: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let reference = Reference::new(
        &ReferenceScope::new(from.account(), from.region(), target_kind),
        RelationTargetMode::CanonicalId,
        &[],
        target_id,
        &[target_kind],
    )?;
    let target = Endpoint::new(from.account(), from.region(), target_kind, target_id)?;
    let source_observation = reference_records::observation_for_endpoint(from, &reference)?;
    let target_observation = reference_records::observation_for_endpoint(target, &reference)?;
    let mut entries = [
        EndpointEvidence::new(&source_observation, &[]),
        EndpointEvidence::new(&target_observation, &[]),
    ];
    entries.sort_unstable_by_key(|entry| entry.endpoint());
    let grant = [reference_records::wildcard_grant(
        from,
        relation,
        EdgeSource::ReviewedRule,
        &reference,
    )?];
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        inventory_assessment::snapshot::s06::RecordOutcome::Complete,
        Some(&grant),
        None,
        Some(&authority),
    )?;
    let pins = reference_records::census_digests(&directory)?;
    let evidence = EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &pins)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        reference,
        target,
        &(&evidence, &["recorded-reference"]),
    )?)
}

#[test]
fn public_vpc_view_projects_only_explicit_topology_claims() -> Result<(), Box<dyn std::error::Error>>
{
    let vpc = key("AWS::EC2::VPC", "vpc-1")?;
    let subnet_a = key("AWS::EC2::Subnet", "subnet-a")?;
    let subnet_b = key("AWS::EC2::Subnet", "subnet-b")?;
    let subnet_c = key("AWS::EC2::Subnet", "subnet-unattached")?;
    let nodes = [vpc.clone(), subnet_a.clone(), subnet_b.clone(), subnet_c];
    let edge_a = unverified_claim(
        endpoint("AWS::EC2::Subnet", "subnet-a")?,
        "IN_VPC",
        "AWS::EC2::VPC",
        "vpc-1",
    )?;
    let edge_b = unverified_claim(
        endpoint("AWS::EC2::Subnet", "subnet-b")?,
        "IN_VPC",
        "AWS::EC2::VPC",
        "vpc-1",
    )?;
    let edges = [edge_a, edge_b];
    let evidence = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let topology = VpcTopology::from_snapshot(&evidence)?;
    let projected = topology.vpc_topology_edges(&vpc)?;
    check(projected.is_empty(), "expected no projected topology edges")?;
    check(
        !projected
            .iter()
            .any(|edge| edge.from.id() == "subnet-unattached"),
        "unattached subnet entered the VPC projection",
    )?;
    check_eq(topology.vpcs().count(), 1)?;
    Ok(())
}

#[test]
fn accepted_topology_contains_only_verified_attachments() -> Result<(), Box<dyn std::error::Error>>
{
    let vpc = key("AWS::EC2::VPC", "vpc-1")?;
    let subnet_a = key("AWS::EC2::Subnet", "subnet-a")?;
    let subnet_b = key("AWS::EC2::Subnet", "subnet-b")?;
    let unattached = key("AWS::EC2::Subnet", "subnet-unattached")?;
    let interface = key("AWS::EC2::NetworkInterface", "eni-a")?;
    let nodes = [
        vpc.clone(),
        subnet_a.clone(),
        subnet_b.clone(),
        unattached,
        interface,
    ];
    let edges = [
        verified_claim(
            endpoint("AWS::EC2::Subnet", "subnet-a")?,
            "IN_VPC",
            "AWS::EC2::VPC",
            "vpc-1",
        )?,
        verified_claim(
            endpoint("AWS::EC2::Subnet", "subnet-b")?,
            "IN_VPC",
            "AWS::EC2::VPC",
            "vpc-1",
        )?,
        verified_claim(
            endpoint("AWS::EC2::NetworkInterface", "eni-a")?,
            "IN_SUBNET",
            "AWS::EC2::Subnet",
            "subnet-a",
        )?,
    ];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let topology = VpcTopology::from_snapshot(&input)?;
    let projected = topology.vpc_topology_edges(&vpc)?;
    check_eq(projected.len(), 3)?;
    check(
        projected.iter().all(|edge| edge.verified()),
        "unverified attachment entered the VPC projection",
    )?;
    check_eq(
        projected
            .iter()
            .map(|edge| edge.from.id())
            .collect::<Vec<_>>(),
        ["eni-a", "subnet-a", "subnet-b"],
    )?;
    Ok(())
}
#[test]
fn unsupported_inventory_relationships_do_not_enter_vpc_view()
-> Result<(), Box<dyn std::error::Error>> {
    let vpc = key("AWS::EC2::VPC", "vpc-1")?;
    let kinds = [
        "AWS::EC2::Instance",
        "AWS::S3::AccessPoint",
        "AWS::MSK::VpcConnection",
        "AWS::RDS::DBSnapshot",
    ];
    let ids = ["resource-0", "resource-1", "resource-2", "resource-3"];
    let mut nodes = Vec::new();
    nodes.push(vpc.clone());
    let mut edges = Vec::new();
    for (kind, id) in kinds.iter().zip(ids) {
        nodes.push(key(kind, id)?);
        edges.push(verified_claim(
            endpoint(kind, id)?,
            "IN_VPC",
            "AWS::EC2::VPC",
            "vpc-1",
        )?);
    }
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let topology = VpcTopology::from_snapshot(&input)?;
    check(
        topology.vpc_topology_edges(&vpc)?.is_empty(),
        "unsupported relationship entered the VPC projection",
    )?;
    Ok(())
}
#[test]
fn selection_rejects_non_vpc_and_unobserved_vpc() -> Result<(), Box<dyn std::error::Error>> {
    let observed = key("AWS::EC2::VPC", "vpc-seen")?;
    let absent = key("AWS::EC2::VPC", "vpc-absent")?;
    let subnet = key("AWS::EC2::Subnet", "subnet")?;
    let nodes = [observed];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let topology = VpcTopology::from_snapshot(&input)?;
    check(
        matches!(topology.vpc_topology_edges(&subnet), Err(VpcError::NotVpc)),
        "non-VPC selection did not return NotVpc",
    )?;
    check(
        matches!(
            topology.vpc_topology_edges(&absent),
            Err(VpcError::VpcAbsent)
        ),
        "unobserved VPC selection did not return VpcAbsent",
    )?;
    Ok(())
}

#[test]
fn vpc_projection_at_graph_limits_stays_fast() -> Result<(), Box<dyn std::error::Error>> {
    const SUBNETS: usize = 999;
    const INTERFACES: usize = 1_000;
    let subnet_ids: Vec<String> = (0..SUBNETS)
        .map(|index| format!("subnet-{index:04}"))
        .collect();
    let interface_ids: Vec<String> = (0..INTERFACES)
        .map(|index| format!("eni-{index:04}"))
        .collect();
    let vpc = key("AWS::EC2::VPC", "vpc-1")?;
    let mut nodes = vec![vpc.clone()];
    let mut edges = Vec::new();
    for id in &subnet_ids {
        nodes.push(key("AWS::EC2::Subnet", id)?);
        edges.push(verified_claim(
            endpoint("AWS::EC2::Subnet", id)?,
            "IN_VPC",
            "AWS::EC2::VPC",
            "vpc-1",
        )?);
    }
    for (id, subnet) in interface_ids.iter().zip(subnet_ids.iter().cycle()) {
        nodes.push(key("AWS::EC2::NetworkInterface", id)?);
        edges.push(verified_claim(
            endpoint("AWS::EC2::NetworkInterface", id)?,
            "IN_SUBNET",
            "AWS::EC2::Subnet",
            subnet,
        )?);
        edges.push(verified_claim(
            endpoint("AWS::EC2::NetworkInterface", id)?,
            "IN_VPC",
            "AWS::EC2::VPC",
            "vpc-1",
        )?);
    }
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let topology = VpcTopology::from_snapshot(&input)?;
    let started = std::time::Instant::now();
    let projected = topology.vpc_topology_edges(&vpc)?;
    let elapsed = started.elapsed();
    eprintln!(
        "VPC projection over {} nodes and {} edges took {elapsed:?}",
        nodes.len(),
        edges.len()
    );
    check_eq(projected.len(), edges.len())?;
    check(
        projected.iter().all(|edge| edge.verified()),
        "unverified attachment entered the VPC projection",
    )?;
    check(
        elapsed < std::time::Duration::from_secs(30),
        "VPC projection exceeded its time bound",
    )?;
    Ok(())
}
