use super::*;
use inventory_assessment::snapshot::s05::{ReferenceRelation, ReferenceScope};

#[test]
fn accepted_missing_cross_scope_and_recovery_render_distinct_current_reports()
-> Result<(), Box<dyn std::error::Error>> {
    let catalog = runtime_catalog()?;
    let from = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-report",
    )?;
    let to = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Volume",
        "vol-report",
    )?;
    let nodes = [
        key(from.account(), from.region(), from.kind(), from.id())?,
        key(to.account(), to.region(), to.kind(), to.id())?,
    ];
    let accepted_edge = [verified_outcome(
        from,
        "attached-to",
        to,
        &["report-proof"],
    )?];
    let accepted = ComputeGraph::from_snapshot(
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &accepted_edge,
            evidence: &[],
        },
        &catalog,
    )?;
    let accepted_report = accepted.presentation()?.render_report()?;
    assert!(accepted_report.contains("resource-count\t2\n"));
    assert!(
        accepted_report.contains("\"verified\"\treviewed-rule\ttrue\tevidence=[\"report-proof\"]")
    );
    assert!(accepted_report.contains("candidates=[]"));
    assert!(accepted_report.contains("AWS::EC2::Instance"));
    assert!(accepted_report.contains("AWS::EC2::Volume"));

    let missing_target =
        target_reference(to.account(), to.region(), to.kind(), "vol-report-missing")?;
    let missing_edge = [unresolved_outcome(
        from,
        "attached-to",
        missing_target,
        &["missing-proof"],
    )?];
    let missing_nodes = [nodes.first().ok_or("source resource missing")?.clone()];
    let missing = ComputeGraph::from_snapshot(
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes: &missing_nodes,
            edges: &missing_edge,
            evidence: &[],
        },
        &catalog,
    )?;
    let missing_report = missing.presentation()?.render_report()?;
    assert!(missing_report.contains("attachment-coverage\tPartial"));
    assert!(missing_report.contains("vol-report-missing"));
    assert!(missing_report.contains("\"unresolved\"\tmodel\tfalse\tevidence=[\"missing-proof\"]"));
    assert!(!missing_report.contains("resource-count\t2\n"));

    let other_scope = endpoint("210987654321", "us-east-1", to.kind(), "vol-report")?;
    let other_scope_node = [key(
        other_scope.account(),
        other_scope.region(),
        other_scope.kind(),
        other_scope.id(),
    )?];
    let collision_edge = [observed_outcome(
        from,
        "attached-to",
        target_reference(
            other_scope.account(),
            other_scope.region(),
            other_scope.kind(),
            other_scope.id(),
        )?,
        other_scope,
        &["cross-scope-proof"],
    )?];
    let cross_scope_nodes = [
        nodes.first().ok_or("source resource missing")?.clone(),
        other_scope_node
            .first()
            .ok_or("cross-scope resource missing")?
            .clone(),
    ];
    let cross_scope = ComputeGraph::from_snapshot(
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes: &cross_scope_nodes,
            edges: &collision_edge,
            evidence: &[],
        },
        &catalog,
    )?;
    let cross_scope_report = cross_scope.presentation()?.render_report()?;
    assert!(cross_scope_report.contains(
        "\"invalid-attachment:cross-scope\"\treviewed-rule\tfalse\tevidence=[\"cross-scope-proof\"]"
    ));
    assert!(cross_scope_report.contains("\"210987654321\""));
    assert!(!cross_scope_report.contains("\"invalid-attachment:cross-scope\"\tmodel\ttrue"));

    let recovered = ComputeGraph::from_snapshot(
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &accepted_edge,
            evidence: &[],
        },
        &catalog,
    )?;
    let recovered_report = recovered.presentation()?.render_report()?;
    assert_eq!(recovered_report, accepted_report);
    assert!(!recovered_report.contains("vol-report-missing"));
    assert!(!recovered_report.contains("cross-scope-proof"));
    Ok(())
}

#[test]
fn ambiguous_same_kind_candidates_render_complete_ordered_endpoints()
-> Result<(), Box<dyn std::error::Error>> {
    let catalog = runtime_catalog()?;
    let source = endpoint(
        "123456789012",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-ambiguous-report",
    )?;
    let first = endpoint("123456789012", "us-east-1", "AWS::EC2::Volume", "vol-a")?;
    let second = endpoint("123456789012", "us-east-1", "AWS::EC2::Volume", "vol-b")?;
    let same_id_other_scope = endpoint("210987654321", "us-east-1", "AWS::EC2::Volume", "vol-a")?;
    let target = Reference::new(
        &ReferenceScope::new(source.account(), source.region(), "AWS::EC2::Volume"),
        RelationTargetMode::SelectedFields,
        &[101],
        "shared-selected-value",
        &["AWS::EC2::Volume"],
    )?;
    let candidates = [first, second];
    let edge = [ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target,
        &candidates,
        &["ambiguous-proof"],
    )?];
    let nodes = [
        key(
            source.account(),
            source.region(),
            source.kind(),
            source.id(),
        )?,
        key(first.account(), first.region(), first.kind(), first.id())?,
        key(
            second.account(),
            second.region(),
            second.kind(),
            second.id(),
        )?,
        key(
            same_id_other_scope.account(),
            same_id_other_scope.region(),
            same_id_other_scope.kind(),
            same_id_other_scope.id(),
        )?,
    ];
    let graph = ComputeGraph::from_snapshot(
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes: &nodes,
            edges: &edge,
            evidence: &[],
        },
        &catalog,
    )?;

    let report = graph.presentation()?.render_report()?;
    let ambiguous_line = report
        .lines()
        .find(|line| line.starts_with("link\t"))
        .ok_or("ambiguous link report line missing")?;
    let expected_ambiguous_line = format!(
        "link\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\tmodel\tfalse\tevidence=[{:?}]\tcandidates=[({:?},{:?},{:?},{:?}),({:?},{:?},{:?},{:?})]",
        "attached-to",
        source.account(),
        source.region(),
        source.kind(),
        source.id(),
        source.account(),
        source.region(),
        "AWS::EC2::Volume",
        "shared-selected-value",
        "ambiguous",
        "ambiguous-proof",
        first.account(),
        first.region(),
        first.kind(),
        first.id(),
        second.account(),
        second.region(),
        second.kind(),
        second.id()
    );
    assert_eq!(ambiguous_line, expected_ambiguous_line);
    assert!(report.contains(&format!(
        "resource\t{:?}\t{:?}\t{:?}\t{:?}\n",
        first.account(),
        first.region(),
        first.kind(),
        first.id()
    )));
    assert!(report.contains(&format!(
        "resource\t{:?}\t{:?}\t{:?}\t{:?}\n",
        same_id_other_scope.account(),
        same_id_other_scope.region(),
        same_id_other_scope.kind(),
        same_id_other_scope.id()
    )));
    Ok(())
}
