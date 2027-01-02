use super::*;
use inventory_assessment::snapshot::s05::{ReferenceRelation, ReferenceScope};

#[test]
fn verified_instance_volume_attachment_reaches_typed_presentation()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let to = endpoint("123456789012", "us-east-1", "AWS::EC2::Volume", "vol-1")?;
    let edge = verified_outcome(
        from,
        "attached-to",
        to,
        &["attachment-proof", "snapshot-proof"],
    )?;
    let nodes = [
        key("123456789012", "us-east-1", from.kind(), from.id())?,
        key("123456789012", "us-east-1", to.kind(), to.id())?,
    ];
    let edges = [edge];
    let view = compute_view(&nodes, &edges, SnapshotCoverage::Complete)?;
    let presented = view.presentation()?;
    let [link] = presented.links() else {
        return Err("attachment link missing".into());
    };
    let typed = link
        .typed_edge()
        .ok_or("verified attachment lacks typed edge")?;

    assert_eq!(presented.resources().len(), 2);
    assert_eq!(link.relation(), ComputeRelation::Attachment);
    assert_eq!(link.source(), from);
    assert_eq!(link.target().value(), "vol-1");
    assert_eq!(link.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(
        link.evidence_keys(),
        &["attachment-proof", "snapshot-proof"]
    );
    assert_eq!(typed.from(), from);
    assert_eq!(typed.to(), to);
    assert_eq!(typed.relation(), "attached-to");
    assert_eq!(
        typed.evidence_keys(),
        &["attachment-proof", "snapshot-proof"]
    );
    assert_eq!(link.resolution(), &ComputeLinkResolution::Verified(typed));
    Ok(())
}

#[test]
fn dependency_claim_without_catalog_relation_remains_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint("123456789012", "us-east-1", "aws::ec2::instance", "i-2")?;
    let to = endpoint("123456789012", "us-east-1", "aws::ec2::volume", "vol-2")?;
    let edge = verified_outcome(from, "depends-on", to, &["dependency-proof"])?;
    let edges = [edge];
    let catalog = runtime_catalog()?;
    let nodes = [
        key("123456789012", "us-east-1", from.kind(), from.id())?,
        key("123456789012", "us-east-1", to.kind(), to.id())?,
    ];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    })?;
    let view = ComputeGraph::from_graph(&graph, &catalog)?;

    let presented = view.presentation()?;
    let [link] = presented.links() else {
        return Err("unsupported dependency must remain visible as unknown".into());
    };
    assert_eq!(
        link.resolution(),
        &ComputeLinkResolution::UnconfiguredRelation
    );
    assert_eq!(link.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(link.evidence_keys(), &["dependency-proof"]);
    assert!(link.typed_edge().is_none());
    assert_eq!(view.edges().len(), 1);
    assert_eq!(view.attachment_coverage(), SnapshotCoverage::Unobserved);
    Ok(())
}

#[test]
fn unresolved_dependency_without_catalog_relation_remains_inspectable()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-unresolved-dependency",
    )?;
    let target = target_reference(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "vol-unresolved-dependency",
    )?;
    let edge = unresolved_outcome(from, "depends-on", target, &["unresolved-dependency-proof"])?;
    let nodes = [key(from.account(), from.region(), from.kind(), from.id())?];
    let edges = [edge];
    let view = compute_view(&nodes, &edges, SnapshotCoverage::Partial)?;
    let presented = view.presentation()?;
    let [link] = presented.links() else {
        return Err("unresolved dependency must remain visible".into());
    };

    assert_eq!(link.resolution(), &ComputeLinkResolution::Unresolved);
    assert_eq!(link.evidence_keys(), &["unresolved-dependency-proof"]);
    assert!(link.typed_edge().is_none());
    Ok(())
}
#[test]
fn ambiguous_attachment_preserves_ordered_candidates_without_typed_success()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-ambiguous",
    )?;
    let subnet = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::subnet",
        "shared-target",
    )?;
    let volume = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "shared-target",
    )?;
    let target = Reference::new(
        &ReferenceScope::new(from.account(), from.region(), volume.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        "shared-target",
        &["aws::ec2::subnet", "aws::ec2::volume"],
    )?;
    let candidates = [subnet, volume];
    let edge = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target,
        &candidates,
        &["ambiguous-proof"],
    )?;
    let edges = [edge];
    let nodes = [key(from.account(), from.region(), from.kind(), from.id())?];
    let view = compute_view(&nodes, &edges, SnapshotCoverage::Partial)?;
    let presented = view.presentation()?;
    let [link] = presented.links() else {
        return Err("ambiguous attachment missing".into());
    };

    assert_eq!(
        link.resolution(),
        &ComputeLinkResolution::Ambiguous(&candidates)
    );
    assert_eq!(link.provenance(), EdgeSource::Model);
    assert_eq!(link.evidence_keys(), &["ambiguous-proof"]);
    assert!(link.typed_edge().is_none());
    Ok(())
}

#[test]
fn cross_account_and_region_id_collisions_never_become_attachments()
-> Result<(), Box<dyn std::error::Error>> {
    let source = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-collision",
    )?;
    let region_target = endpoint(
        "123456789012",
        "us-west-2",
        "aws::ec2::volume",
        "vol-shared",
    )?;
    let account_target = endpoint(
        "210987654321",
        "us-east-1",
        "aws::ec2::volume",
        "vol-shared",
    )?;
    let edges = [
        observed_outcome(
            source,
            "attached-to",
            target_reference(
                region_target.account(),
                region_target.region(),
                region_target.kind(),
                region_target.id(),
            )?,
            region_target,
            &["region-collision"],
        )?,
        observed_outcome(
            source,
            "attached-to",
            target_reference(
                account_target.account(),
                account_target.region(),
                account_target.kind(),
                account_target.id(),
            )?,
            account_target,
            &["account-collision"],
        )?,
    ];
    let nodes = [
        key(
            source.account(),
            source.region(),
            source.kind(),
            source.id(),
        )?,
        key(
            region_target.account(),
            region_target.region(),
            region_target.kind(),
            region_target.id(),
        )?,
        key(
            account_target.account(),
            account_target.region(),
            account_target.kind(),
            account_target.id(),
        )?,
    ];
    let view = compute_view(&nodes, &edges, SnapshotCoverage::Partial)?;
    let presented = view.presentation()?;

    assert_eq!(presented.resources().len(), 3);
    assert_eq!(presented.links().len(), 2);
    for ((link, target), evidence) in presented
        .links()
        .iter()
        .zip([region_target, account_target])
        .zip(["region-collision", "account-collision"])
    {
        assert_eq!(link.target().account(), target.account());
        assert_eq!(link.target().region(), target.region());
        assert_eq!(link.target().value(), "vol-shared");
        assert_eq!(link.evidence_keys(), &[evidence]);
        assert!(matches!(
            link.resolution(),
            ComputeLinkResolution::InvalidAttachment(AttachmentIssue::CrossScope)
        ));
        assert!(link.typed_edge().is_none());
    }
    Ok(())
}

#[test]
fn unverified_and_unrelated_claims_keep_provenance_without_false_success()
-> Result<(), Box<dyn std::error::Error>> {
    let from = endpoint("123456789012", "us-east-1", "AWS::EC2::Instance", "i-3")?;
    let to = endpoint("123456789012", "us-east-1", "AWS::EC2::Volume", "vol-3")?;
    let target = target_reference(to.account(), to.region(), to.kind(), to.id())?;
    let claims = [
        observed_outcome(
            from,
            "attached-to",
            target.clone(),
            to,
            &["unverified-attachment"],
        )?,
        unresolved_outcome(from, "references", target, &["unrelated-reference"])?,
    ];
    let nodes = [
        key(from.account(), from.region(), from.kind(), from.id())?,
        key(to.account(), to.region(), to.kind(), to.id())?,
    ];
    let view = compute_view(&nodes, &claims, SnapshotCoverage::Partial)?;
    let presented = view.presentation()?;
    let [link] = presented.links() else {
        return Err("compute attachment claim missing".into());
    };

    assert_eq!(link.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(link.evidence_keys(), &["unverified-attachment"]);
    assert_eq!(link.resolution(), &ComputeLinkResolution::Unverified);
    assert!(link.typed_edge().is_none());
    assert_eq!(view.edges().len(), 1);
    Ok(())
}
