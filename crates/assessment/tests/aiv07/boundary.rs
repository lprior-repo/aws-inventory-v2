use super::*;

#[test]
fn unresolved_volume_and_candidate_are_inspectable_but_never_successful()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-unknown",
    )?;
    let target = target_reference(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "vol-missing",
    )?;
    let edge = unresolved_outcome(from, "attached-to", target, &["unresolved-proof"])?;
    let nodes = [key(from.account(), from.region(), from.kind(), from.id())?];
    let edges = [edge];
    let view = compute_view(&nodes, &edges, SnapshotCoverage::Partial)?;
    let presented = view.presentation()?;
    let [link] = presented.links() else {
        return Err("unresolved compute link was lost".into());
    };

    assert_eq!(presented.resources().len(), 1);
    assert_eq!(presented.coverage(), SnapshotCoverage::Partial);
    assert_eq!(link.resolution(), &ComputeLinkResolution::Unresolved);
    assert_eq!(link.target().value(), "vol-missing");
    assert_eq!(link.provenance(), EdgeSource::Model);
    assert_eq!(link.evidence_keys(), &["unresolved-proof"]);
    assert!(link.typed_edge().is_none());
    assert_eq!(presented.attachment_coverage(), SnapshotCoverage::Partial);
    Ok(())
}

#[test]
fn isolated_instance_and_unknown_attachment_data_remain_unobserved()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = key(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-isolated",
    )?;
    let unrelated = key("123456789012", "us-east-1", "aws::ec2::subnet", "subnet-1")?;
    let nodes = [instance, unrelated];
    let view = compute_view(&nodes, &[], SnapshotCoverage::Complete)?;
    let presented = view.presentation()?;

    assert_eq!(presented.coverage(), SnapshotCoverage::Complete);
    assert_eq!(presented.resources(), &[&nodes[0]]);
    assert!(presented.links().is_empty());
    assert_eq!(
        presented.attachment_coverage(),
        SnapshotCoverage::Unobserved
    );
    Ok(())
}

#[test]
fn non_compute_candidates_and_unsupported_relations_are_excluded()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-boundary",
    )?;
    let target = target_reference(
        "123456789012",
        "us-east-1",
        "aws::ec2::subnet",
        "subnet-missing",
    )?;
    let edge = unresolved_outcome(from, "attached-to", target, &["subnet-evidence"])?;
    let nodes = [key(from.account(), from.region(), from.kind(), from.id())?];
    let edges = [edge];
    let view = compute_view(&nodes, &edges, SnapshotCoverage::Partial)?;

    assert!(view.edges().is_empty());
    assert!(view.presentation()?.links().is_empty());
    Ok(())
}

#[test]
fn invalid_attachment_endpoint_kinds_are_typed_adverse_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "vol-source",
    )?;
    let to = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-target",
    )?;
    let edge = verified_outcome(from, "attached-to", to, &["wrong-direction-proof"])?;
    let nodes = [
        key(from.account(), from.region(), from.kind(), from.id())?,
        key(to.account(), to.region(), to.kind(), to.id())?,
    ];
    let edges = [edge];
    let presented = compute_view(&nodes, &edges, SnapshotCoverage::Complete)?.presentation()?;
    let [link] = presented.links() else {
        return Err("attachment claim missing".into());
    };

    assert_eq!(
        link.resolution(),
        &ComputeLinkResolution::InvalidAttachment(AttachmentIssue::EndpointKinds)
    );
    assert_eq!(link.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(link.evidence_keys(), &["wrong-direction-proof"]);
    assert!(link.typed_edge().is_none());
    Ok(())
}

#[test]
fn canonical_catalog_kinds_reach_compute_projection_and_typed_attachment()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-canonical",
    )?;
    let to = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Volume",
        "vol-canonical",
    )?;
    let edge = verified_outcome(from, "attached-to", to, &["canonical-kind-proof"])?;
    let unresolved_target = target_reference(
        from.account(),
        from.region(),
        "AWS::EC2::Volume",
        "vol-canonical-missing",
    )?;
    let unresolved = unresolved_outcome(
        from,
        "attached-to",
        unresolved_target,
        &["canonical-unresolved-proof"],
    )?;
    let observed_to = endpoint(
        from.account(),
        from.region(),
        "AWS::EC2::Volume",
        "vol-canonical-unverified",
    )?;
    let observed_target = target_reference(
        observed_to.account(),
        observed_to.region(),
        observed_to.kind(),
        observed_to.id(),
    )?;
    let observed = observed_outcome(
        from,
        "attached-to",
        observed_target,
        observed_to,
        &["canonical-unverified-proof"],
    )?;
    let nodes = [
        key(from.account(), from.region(), from.kind(), from.id())?,
        key(to.account(), to.region(), to.kind(), to.id())?,
        key(
            observed_to.account(),
            observed_to.region(),
            observed_to.kind(),
            observed_to.id(),
        )?,
    ];
    let edges = [edge, unresolved, observed];
    let catalog = runtime_catalog()?;
    let instance_kind = Kind::parse("AWS::EC2::Instance")?;
    let mut attachment_plans = catalog
        .relationships_from(&instance_kind)
        .filter(|plan| plan.relation.as_str() == "attached-to");
    let attachment_plan = attachment_plans
        .next()
        .ok_or("real catalog is missing the instance-volume attachment")?;
    assert!(matches!(
        attachment_plan.source,
        inventory_core::catalog::runtime::RelationSource::SelectedOutput
    ));
    let describe_instances = catalog
        .lookup("ec2", "DescribeInstances")
        .ok_or("real catalog is missing DescribeInstances")?;
    assert!(
        describe_instances
            .resource_emissions()
            .iter()
            .any(|emission| emission.emits_kind(&instance_kind))
    );
    assert_eq!(
        describe_instances.scope(),
        inventory_core::catalog::runtime::PlanScope::Region
    );
    assert_eq!(
        attachment_plan.source_path_mode,
        inventory_core::catalog::runtime::RelationPathMode::Fields
    );
    assert_eq!(
        attachment_plan.target_mode,
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields
    );
    assert_eq!(
        attachment_plan
            .source_path
            .iter()
            .map(|field| catalog.catalog().field_name(*field))
            .collect::<Result<Vec<_>, _>>()?,
        ["BlockDeviceMappings", "Ebs", "VolumeId"]
    );
    assert_eq!(attachment_plan.target_kind.as_str(), "AWS::EC2::Volume");
    assert_eq!(
        attachment_plan
            .target_path
            .iter()
            .map(|field| catalog.catalog().field_name(*field))
            .collect::<Result<Vec<_>, _>>()?,
        ["VolumeId"]
    );
    assert_eq!(
        attachment_plan.scope,
        inventory_core::catalog::runtime::RelationScope::AccountRegion
    );
    let unsupported_from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-unconfigured",
    )?;
    let unsupported_target = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "vol-unconfigured",
    )?;
    let unsupported = [observed_outcome(
        unsupported_from,
        "depends-on",
        target_reference(
            unsupported_target.account(),
            unsupported_target.region(),
            unsupported_target.kind(),
            unsupported_target.id(),
        )?,
        unsupported_target,
        &["unsupported-compute-relation"],
    )?];
    let unsupported_nodes = [
        key(
            unsupported_from.account(),
            unsupported_from.region(),
            unsupported_from.kind(),
            unsupported_from.id(),
        )?,
        key(
            unsupported_target.account(),
            unsupported_target.region(),
            unsupported_target.kind(),
            unsupported_target.id(),
        )?,
    ];
    let unsupported_view = ComputeGraph::from_graph(
        &CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes: &unsupported_nodes,
            edges: &unsupported,
            evidence: &[],
        })?,
        &catalog,
    )?;
    let unsupported_presentation = unsupported_view.presentation()?;
    let [unsupported_link] = unsupported_presentation.links() else {
        return Err("unresolved attachment must remain inspectable".into());
    };
    assert_eq!(
        unsupported_link.resolution(),
        &ComputeLinkResolution::UnconfiguredRelation
    );
    assert_eq!(
        unsupported_link.evidence_keys(),
        &["unsupported-compute-relation"]
    );
    assert!(unsupported_link.typed_edge().is_none());
    assert!(attachment_plans.next().is_none());
    let snapshot = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&snapshot)?;
    let compute = ComputeGraph::from_graph(&graph, &catalog)?;
    let presented = compute.presentation()?;
    assert_eq!(presented.links().len(), 3);
    assert_eq!(presented.coverage(), SnapshotCoverage::Partial);
    let link = presented
        .links()
        .iter()
        .find(|link| link.target().value() == "vol-canonical")
        .ok_or("canonical catalog attachment missing")?;
    let typed = link
        .typed_edge()
        .ok_or("canonical attachment is not typed")?;
    assert_eq!(typed.from(), from);
    assert_eq!(typed.to(), to);
    assert_eq!(typed.relation(), "attached-to");
    assert_eq!(link.evidence_keys(), &["canonical-kind-proof"]);

    let next_unresolved = presented
        .links()
        .iter()
        .find(|item_link| item_link.target().value() == "vol-canonical-missing")
        .ok_or("canonical unresolved attachment missing")?;
    assert_eq!(
        next_unresolved.resolution(),
        &ComputeLinkResolution::Unresolved
    );
    assert_eq!(
        next_unresolved.evidence_keys(),
        &["canonical-unresolved-proof"]
    );
    assert!(next_unresolved.typed_edge().is_none());

    let unverified = presented
        .links()
        .iter()
        .find(|item_link| item_link.target().value() == "vol-canonical-unverified")
        .ok_or("canonical observation without grant missing")?;
    assert_eq!(unverified.resolution(), &ComputeLinkResolution::Unverified);
    assert_eq!(unverified.evidence_keys(), &["canonical-unverified-proof"]);
    assert!(unverified.typed_edge().is_none());
    Ok(())
}
