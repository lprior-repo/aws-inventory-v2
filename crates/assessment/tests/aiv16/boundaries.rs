use super::*;

#[test]
fn expansion_budget_is_exact_across_dead_end_backtracking() -> Result<(), Box<dyn std::error::Error>>
{
    let [dead_end, middle, source, target] = [
        key("dead-end")?,
        key("middle")?,
        key("source")?,
        key("target")?,
    ];
    let nodes = [dead_end, middle, source, target];
    let evidence = ["backtracking-proof"];
    let edges = [
        verified_edge(
            endpoint("source")?,
            endpoint("dead-end")?,
            "branch-a",
            &evidence,
        )?,
        verified_edge(
            endpoint("source")?,
            endpoint("dead-end")?,
            "branch-b",
            &evidence,
        )?,
        verified_edge(
            endpoint("source")?,
            endpoint("dead-end")?,
            "branch-c",
            &evidence,
        )?,
        verified_edge(endpoint("source")?, endpoint("middle")?, "route", &evidence)?,
        verified_edge(endpoint("middle")?, endpoint("target")?, "route", &evidence)?,
    ];
    let graph = make_graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let resolved_source = nodes.get(2).ok_or("source is absent")?;
    let resolved_middle = nodes.get(1).ok_or("middle is absent")?;
    let resolved_target = nodes.last().ok_or("target is absent")?;
    let exact = graph.explain_paths(resolved_source, resolved_target, limits(2, 4, 5, 3)?)?;
    assert!(matches!(exact, PathSearch::Paths { .. }));
    assert_eq!(exact.paths().len(), 1);
    let [path] = exact.paths() else {
        return Err("expected exactly one valid path".into());
    };
    assert_eq!(
        path.nodes(),
        &[resolved_source, &resolved_middle, resolved_target]
    );
    let [first, second] = path.edges() else {
        return Err("expected exactly two route edges".into());
    };
    assert_eq!(first.relation(), "route");
    assert_eq!(second.relation(), "route");
    assert!(exact.is_complete());
    let one_short = graph.explain_paths(resolved_source, resolved_target, limits(2, 4, 4, 3)?)?;
    assert!(matches!(
        one_short,
        PathSearch::Truncated {
            bound: PathBound::Visits,
            ..
        }
    ));
    assert!(!one_short.is_complete());
    assert!(one_short.paths().is_empty());
    Ok(())
}
