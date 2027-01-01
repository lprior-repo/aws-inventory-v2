use super::*;

#[test]
fn each_node_identity_component_separates_otherwise_identical_nodes()
-> Result<(), Box<dyn std::error::Error>> {
    for other in [
        key_with("223456789012", "us-east-1", "aws::ec2::instance", "x")?,
        key_with("123456789012", "us-west-2", "aws::ec2::instance", "x")?,
        key_with("123456789012", "us-east-1", "aws::ec2::volume", "x")?,
        key("y")?,
    ] {
        let nodes = [key("x")?, other];
        let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &[]))?;
        assert_eq!(graph.nodes(), nodes.each_ref().as_slice());
    }
    let nodes = [key("x")?, key("x")?];
    assert_eq!(
        CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &[])),
        Err(GraphError::DuplicateNodeId(key("x")?))
    );
    Ok(())
}

#[test]
fn duplicate_node_error_is_independent_of_input_order() -> Result<(), Box<dyn std::error::Error>> {
    let duplicate = key_with("222222222222", "us-west-2", "aws::ec2::volume", "duplicate")?;
    let other = key_with("111111111111", "us-east-1", "aws::ec2::instance", "other")?;
    let nodes = [duplicate.clone(), duplicate.clone(), other.clone()];
    let forward = CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &[]));
    let reversed = [other, duplicate.clone(), duplicate.clone()];
    let reverse = CanonicalGraph::from_snapshot(&graph_input(&reversed, &[], &[]));
    let duplicate_copy = GraphError::DuplicateNodeId(nodes[0].clone());
    assert_eq!(forward, Err(duplicate_copy.clone()));
    assert_eq!(reverse, Err(duplicate_copy));
    Ok(())
}

#[test]
fn interleaved_duplicate_ids_report_the_exact_first_sorted_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let mut nodes = [key("r2")?, key("r1")?, key("r2")?, key("r1")?];
    let expected = Err(GraphError::DuplicateNodeId(key("r1")?));
    assert_eq!(
        CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &[])),
        expected
    );

    nodes.reverse();
    assert_eq!(
        CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &[])),
        expected
    );
    Ok(())
}

#[test]
fn distinct_duplicate_identity_clears_stale_publication_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let initial_nodes = [key("r1")?];
    let initial_input = graph_input(&initial_nodes, &[], &[]);
    let mut publication = GraphPublication::default();
    publication.replace(&initial_input)?;
    assert_eq!(
        publication.get().map(CanonicalGraph::nodes),
        Some(initial_nodes.each_ref().as_slice())
    );

    let duplicate = key_with("222222222222", "us-west-2", "aws::ec2::volume", "duplicate")?;
    assert_ne!(duplicate, initial_nodes[0]);
    let duplicate_nodes = [duplicate.clone(), duplicate.clone()];
    assert_eq!(
        publication.replace(&graph_input(&duplicate_nodes, &[], &[])),
        Err(GraphError::DuplicateNodeId(duplicate.clone()))
    );
    assert!(publication.get().is_none());

    let recovered_nodes = [duplicate];
    let recovered_input = graph_input(&recovered_nodes, &[], &[]);
    publication.replace(&recovered_input)?;
    assert_eq!(
        publication.get().map(CanonicalGraph::nodes),
        Some(recovered_nodes.each_ref().as_slice())
    );
    Ok(())
}

#[test]
fn duplicate_identity_with_distinct_targets_rejects_and_allows_good_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let prior_nodes = [key("prior-source")?, key("prior-target")?];
    let prior_keys = ["prior-edge-proof"];
    let prior_edges = [observed_edge(
        endpoint("prior-source")?,
        endpoint("prior-target")?,
        "attaches",
        &prior_keys,
    )?];
    let prior_evidence = [finding_for(b"prior-publication", 7)?];
    let prior_input = graph_input(&prior_nodes, &prior_edges, &prior_evidence);
    let prior_graph = CanonicalGraph::from_snapshot(&prior_input)?;
    let mut publication = GraphPublication::default();
    publication.replace(&prior_input)?;
    assert_eq!(publication.get(), Some(&prior_graph));

    let duplicate = key("duplicate")?;
    let resolved_target = key("resolved-target")?;
    let duplicate_nodes = [duplicate.clone(), duplicate.clone(), resolved_target];
    let resolved_keys = ["resolved-target-proof"];
    let unresolved_keys = ["unresolved-target-proof"];
    let duplicate_edges = [
        observed_edge(
            endpoint("duplicate")?,
            endpoint("resolved-target")?,
            "attaches",
            &resolved_keys,
        )?,
        unresolved_edge(
            endpoint("duplicate")?,
            "external-target",
            "references",
            &unresolved_keys,
        )?,
    ];
    let duplicate_evidence = [finding_for(b"duplicate-evidence", 8)?];
    let duplicate_input = graph_input(&duplicate_nodes, &duplicate_edges, &duplicate_evidence);

    assert_eq!(
        publication.replace(&duplicate_input),
        Err(GraphError::DuplicateNodeId(duplicate.clone()))
    );
    assert!(publication.get().is_none());

    publication.replace(&prior_input)?;
    assert_eq!(publication.get(), Some(&prior_graph));
    let replayed = publication
        .get()
        .ok_or("good graph replay was not published")?;
    assert_eq!(replayed.nodes().len(), 2);
    assert_eq!(replayed.edges().len(), 1);
    assert_eq!(replayed.edges()[0].target(), &reference("prior-target")?);
    assert_eq!(replayed.edges()[0].evidence_keys(), &prior_keys);
    assert_eq!(
        replayed.evidence()[0].stable_id(),
        prior_evidence[0].stable_id()
    );
    Ok(())
}

#[test]
fn canonical_nodes_sort_by_account_region_kind_and_id() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [
        key_with("222222222222", "us-west-2", "aws::ec2::volume", "d")?,
        key_with("111111111111", "us-west-2", "aws::ec2::instance", "c")?,
        key_with("222222222222", "us-east-1", "aws::ec2::instance", "b")?,
        key_with("222222222222", "us-west-2", "aws::ec2::instance", "a")?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &[], &[]))?;
    let sorted = graph.nodes();
    assert_eq!(sorted[0].account.as_str(), "111111111111");
    assert_eq!(sorted[0].region.as_str(), "us-west-2");
    assert_eq!(sorted[0].kind.as_str(), "aws::ec2::instance");
    assert_eq!(sorted[0].id.as_str(), "c");
    assert_eq!(sorted[1].region.as_str(), "us-east-1");
    assert_eq!(sorted[1].id.as_str(), "b");
    assert_eq!(sorted[2].kind.as_str(), "aws::ec2::instance");
    assert_eq!(sorted[2].id.as_str(), "a");
    assert_eq!(sorted[3].kind.as_str(), "aws::ec2::volume");
    assert_eq!(sorted[3].id.as_str(), "d");
    Ok(())
}
