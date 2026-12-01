use super::{EdgeRow, GraphBackend, GraphLimits, NodeKey, TestResult, Truncation};
use inventory_graph::GraphNeighborhood;

pub(super) async fn check<G: GraphBackend>(
    graph: &G,
    b: &NodeKey,
    c: &NodeKey,
    edges: &[EdgeRow; 4],
) -> TestResult {
    let [ab, parallel, bc, fc] = edges;
    let both = [ab.clone(), parallel.clone(), bc.clone()];
    let incoming = [bc.clone(), fc.clone()];
    // Each first layer leaves two frontier nodes. The next query must only
    // report truncation, including when parallel edges provide the witness.
    let shallow = GraphLimits::new(1, 20, 20)?;
    check_result(graph.neighbors(b, shallow).await?, &both, Truncation::Depth);
    check_result(
        graph.blast_radius(c, shallow).await?,
        &incoming,
        Truncation::Depth,
    );
    check_result(
        graph
            .neighbors(b, GraphLimits::new(2, 20, both.len())?)
            .await?,
        &both,
        Truncation::Budget,
    );
    check_result(
        graph
            .blast_radius(c, GraphLimits::new(2, 20, incoming.len())?)
            .await?,
        &incoming,
        Truncation::Budget,
    );
    Ok(())
}

fn check_result(actual: GraphNeighborhood, expected: &[EdgeRow], truncation: Truncation) {
    assert_eq!(actual.truncation, truncation);
    assert_eq!(actual.edges.len(), expected.len());
    assert!(expected.iter().all(|edge| actual.edges.contains(edge)));
}
