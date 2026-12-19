use super::*;

#[test]
fn absent_route_evidence_stays_unobserved_and_rejected_replace_clears_success()
-> Result<(), Box<dyn std::error::Error>> {
    let vpc = key("AWS::EC2::VPC", "vpc-replay")?;
    let subnet = key("AWS::EC2::Subnet", "subnet-replay")?;
    let nodes = [vpc.clone(), subnet.clone()];
    let edge = verified_claim(
        endpoint("AWS::EC2::Subnet", "subnet-replay")?,
        "IN_VPC",
        "AWS::EC2::VPC",
        "vpc-replay",
    )?;
    let edges = [edge];
    let accepted = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let mut published = VpcPublication::default();
    published.replace_snapshot(&accepted)?;
    check(
        published.get().is_some(),
        "accepted snapshot was not published",
    )?;

    let no_routes = VpcTopology::from_snapshot(&accepted)?;
    let catalog = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(include_bytes!(
        "../../../../catalog/aws-api.catalog"
    ))?;
    let route_view = no_routes.vpc_routes(&catalog, &vpc, std::iter::empty())?;
    check_eq(route_view.coverage, SnapshotCoverage::Unobserved)?;
    check(route_view.facts.is_empty(), "absent routes produced facts")?;

    let absent_edge = verified_claim(
        endpoint("AWS::EC2::Subnet", "subnet-replay")?,
        "IN_VPC",
        "AWS::EC2::VPC",
        "vpc-absent",
    )?;
    let invalid_edges = [absent_edge];
    let invalid = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &invalid_edges,
        evidence: &[],
    };
    check(
        published.replace_snapshot(&invalid).is_err(),
        "invalid replacement was accepted",
    )?;
    check(
        published.get().is_none(),
        "failed replacement retained the prior snapshot",
    )?;
    published.replace_snapshot(&accepted)?;
    let recovered = published
        .get()
        .ok_or("successful topology was not restored")?;
    check_eq(recovered.coverage(), SnapshotCoverage::Complete)?;
    check_eq(recovered.vpcs().count(), 1)?;
    Ok(())
}
