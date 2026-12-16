use super::{
    CanonicalGraph, MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES, SnapshotCoverage,
    SnapshotEvidence, decision::bounds_admitted,
};

#[kani::proof]
fn graph_bounds_admit_exactly_the_declared_limits() {
    let nodes: usize = kani::any();
    let edges: usize = kani::any();
    let evidence: usize = kani::any();
    let admitted = bounds_admitted(nodes, edges, evidence);
    assert_eq!(
        admitted,
        nodes <= MAX_GRAPH_NODES && edges <= MAX_GRAPH_EDGES && evidence <= MAX_GRAPH_EVIDENCE
    );
    kani::cover!(
        nodes == 0 && edges == 0 && evidence == 0,
        "empty graph bounds"
    );
    kani::cover!(
        nodes == MAX_GRAPH_NODES && edges == MAX_GRAPH_EDGES && evidence == MAX_GRAPH_EVIDENCE,
        "all exact upper bounds"
    );
    kani::cover!(nodes == MAX_GRAPH_NODES - 1, "node max minus one");
    kani::cover!(nodes == MAX_GRAPH_NODES + 1, "node max plus one");
    kani::cover!(edges == MAX_GRAPH_EDGES - 1, "edge max minus one");
    kani::cover!(edges == MAX_GRAPH_EDGES + 1, "edge max plus one");
    kani::cover!(evidence == MAX_GRAPH_EVIDENCE - 1, "evidence max minus one");
    kani::cover!(evidence == MAX_GRAPH_EVIDENCE + 1, "evidence max plus one");
}

#[kani::proof]
fn empty_snapshot_preserves_observed_coverage_state() {
    let coverage_code: u8 = kani::any();
    kani::assume(coverage_code <= 3);
    kani::cover!(coverage_code == 0, "complete empty snapshot");
    kani::cover!(coverage_code == 1, "partial empty snapshot");
    kani::cover!(coverage_code == 2, "failed empty snapshot");
    kani::cover!(coverage_code == 3, "unobserved empty snapshot");
    let coverage = match coverage_code {
        0 => SnapshotCoverage::Complete,
        1 => SnapshotCoverage::Partial,
        2 => SnapshotCoverage::Failed,
        _ => SnapshotCoverage::Unobserved,
    };
    let input = SnapshotEvidence {
        coverage,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&input);
    assert!(matches!(&graph, Ok(value) if value.coverage() == coverage));
    assert!(matches!(&graph, Ok(value) if value.nodes().is_empty()));
    assert!(matches!(&graph, Ok(value) if value.edges().is_empty()));
    assert!(matches!(&graph, Ok(value) if value.evidence().is_empty()));
}
