use super::*;

fn unresolved<'a>(
    source: EdgeSource,
    target: Reference<'a>,
    keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(endpoint("r1")?, "same", source, target, keys)
}

#[test]
fn compound_reference_components_order_edges() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let target = reference_with(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::SelectedFields,
        &[2, 4],
        "same-target",
        &["aws::ec2::instance"],
    )?;
    let constrained = |value| {
        let term = inventory_assessment::snapshot::s05::ReferenceTerm::new(
            RelationTargetMode::BoundContextFields,
            &[4],
            value,
        )?;
        unresolved(
            EdgeSource::Model,
            target.clone().with_components(vec![term])?,
            &keys,
        )
    };
    let edges = [constrained("namespace-b")?, constrained("namespace-a")?];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(graph.edges(), &[&edges[1], &edges[0]]);
    Ok(())
}

#[test]
fn edge_provenance_orders_after_the_shared_identity() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let target = reference("target")?;
    let reviewed = unresolved(EdgeSource::ReviewedRule, target.clone(), &keys)?;
    let model = unresolved(EdgeSource::Model, target, &keys)?;
    let forward_edges = [reviewed.clone(), model.clone()];
    let reverse_edges = [model.clone(), reviewed.clone()];

    let forward = CanonicalGraph::from_snapshot(&graph_input(&nodes, &forward_edges, &[]))?;
    let reverse = CanonicalGraph::from_snapshot(&graph_input(&nodes, &reverse_edges, &[]))?;

    assert_eq!(forward.edges(), &[&model, &reviewed]);
    assert_eq!(reverse.edges(), &[&model, &reviewed]);
    assert_eq!(forward.edges()[0].provenance(), EdgeSource::Model);
    assert_eq!(forward.edges()[1].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(reverse.edges()[0].provenance(), EdgeSource::Model);
    assert_eq!(reverse.edges()[1].provenance(), EdgeSource::ReviewedRule);
    Ok(())
}

#[test]
fn target_mode_orders_before_path_and_value() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [
        unresolved(
            EdgeSource::Model,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::SelectedRootText,
                &[],
                "same-target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::Model,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::SelectedFields,
                &[1],
                "same-target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(graph.edges()[0].target().mode(), RelationTargetMode::SelectedFields);
    assert_eq!(graph.edges()[1].target().mode(), RelationTargetMode::SelectedRootText);
    Ok(())
}

#[test]
fn target_paths_order_independently_of_input() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [
        unresolved(
            EdgeSource::Model,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::SelectedFields,
                &[2],
                "same-target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::Model,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::SelectedFields,
                &[1],
                "same-target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(graph.edges()[0].target().path(), &[1]);
    assert_eq!(graph.edges()[1].target().path(), &[2]);
    Ok(())
}

#[test]
fn target_values_order_independently_of_input() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [
        unresolved(EdgeSource::Model, reference("value-b")?, &keys)?,
        unresolved(EdgeSource::Model, reference("value-a")?, &keys)?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(graph.edges()[0].target().value(), "value-a");
    assert_eq!(graph.edges()[1].target().value(), "value-b");
    Ok(())
}

#[test]
fn primary_target_kinds_order_edges_with_shared_candidate_kinds()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let candidate_kinds = ["aws::ec2::instance", "aws::ec2::volume"];
    let edges = [
        unresolved(
            EdgeSource::ReviewedRule,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::volume",
                RelationTargetMode::CanonicalId,
                &[],
                "same-target",
                &candidate_kinds,
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::ReviewedRule,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::CanonicalId,
                &[],
                "same-target",
                &candidate_kinds,
            )?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;

    assert_eq!(graph.edges(), &[&edges[1], &edges[0]]);
    assert_eq!(graph.edges()[0].target().kind(), "aws::ec2::instance");
    assert_eq!(graph.edges()[1].target().kind(), "aws::ec2::volume");
    assert_eq!(graph.edges()[0].target().candidate_kinds(), &candidate_kinds);
    assert_eq!(graph.edges()[1].target().candidate_kinds(), &candidate_kinds);
    assert_eq!(graph.edges()[0].provenance(), EdgeSource::ReviewedRule);
    assert_eq!(graph.edges()[1].provenance(), EdgeSource::ReviewedRule);
    Ok(())
}

#[test]
fn candidate_kinds_are_an_edge_order_key() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [
        unresolved(
            EdgeSource::Model,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::CanonicalId,
                &[],
                "same-target",
                &["aws::ec2::instance", "aws::ec2::volume"],
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::Model,
            reference_with(
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::CanonicalId,
                &[],
                "same-target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(
        graph.edges()[0].target().candidate_kinds(),
        &["aws::ec2::instance"]
    );
    assert_eq!(
        graph.edges()[1].target().candidate_kinds(),
        &["aws::ec2::instance", "aws::ec2::volume"]
    );
    Ok(())
}

#[test]
fn opaque_edge_evidence_keys_remain_distinct_and_canonical_after_input_shuffles()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys_a = ["opaque-edge-a"];
    let keys_b = ["opaque-edge-b"];
    let keys_c = ["opaque-edge-c"];
    let target = reference("same-target")?;
    let edges = [
        unresolved(EdgeSource::Model, target.clone(), &keys_c)?,
        unresolved(EdgeSource::Model, target.clone(), &keys_a)?,
        unresolved(EdgeSource::Model, target, &keys_b)?,
    ];
    let facts = [
        finding_for(b"subject-z", 2)?,
        finding_for(b"subject-a", 1)?,
        finding_for(b"subject-z", 0)?,
    ];
    let shuffled_edges = [edges[1].clone(), edges[2].clone(), edges[0].clone()];
    let shuffled_facts = [facts[1], facts[2], facts[0]];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &facts))?;
    let shuffled = CanonicalGraph::from_snapshot(&graph_input(
        &nodes,
        &shuffled_edges,
        &shuffled_facts,
    ))?;
    assert_eq!(graph, shuffled);
    assert_eq!(graph.edges().len(), 3);
    assert_eq!(graph.edges()[0].evidence_keys(), &keys_a);
    assert_eq!(graph.edges()[1].evidence_keys(), &keys_b);
    assert_eq!(graph.edges()[2].evidence_keys(), &keys_c);
    assert_eq!(shuffled.edges(), graph.edges());
    assert_eq!(shuffled.evidence(), graph.evidence());

    let mut expected_facts = facts.iter().collect::<Vec<_>>();
    expected_facts.sort_unstable_by(|left, right| {
        left.stable_id()
            .as_bytes()
            .cmp(right.stable_id().as_bytes())
            .then_with(|| left.period().cmp(&right.period()))
    });
    assert_eq!(graph.evidence(), expected_facts.as_slice());

    let mut publication = GraphPublication::default();
    publication.replace(&graph_input(&nodes, &edges, &facts))?;
    let replacement_facts = [
        finding_for(b"replacement-z", 4)?,
        finding_for(b"replacement-a", 3)?,
    ];
    let mut expected_replacement_facts = replacement_facts.iter().collect::<Vec<_>>();
    expected_replacement_facts.sort_unstable_by(|left, right| {
        left.stable_id()
            .as_bytes()
            .cmp(right.stable_id().as_bytes())
            .then_with(|| left.period().cmp(&right.period()))
    });
    let replacement = CanonicalGraph::from_snapshot(&graph_input(
        &nodes,
        &shuffled_edges,
        &replacement_facts,
    ))?;
    publication.replace(&graph_input(
        &nodes,
        &shuffled_edges,
        &replacement_facts,
    ))?;
    let published = publication
        .get()
        .ok_or("replacement graph was not published")?;
    assert_eq!(published, &replacement);
    assert_ne!(published, &graph);
    for (actual, expected) in published
        .evidence()
        .iter()
        .zip(expected_replacement_facts.iter())
    {
        assert_eq!(actual.observation_key(), expected.observation_key());
    }
    Ok(())
}

#[test]
fn resolved_selected_fields_edges_order_by_present_endpoint_and_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?, key("r2")?, key("r3")?];
    let keys = ["e1"];
    let target = reference_with(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::SelectedFields,
        &[1],
        "same-target",
        &["aws::ec2::instance"],
    )?;
    let from = endpoint("r1")?;
    let edges = [
        ReferenceOutcome::resolved(
            from,
            "same",
            EdgeSource::Model,
            target.clone(),
            endpoint("r3")?,
            &keys,
        )?,
        ReferenceOutcome::resolved(
            from,
            "same",
            EdgeSource::Model,
            target,
            endpoint("r2")?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;

    assert_eq!(graph.edges()[0].claimed_resolution(), &Resolution::Resolved(endpoint("r2")?));
    assert_eq!(graph.edges()[1].claimed_resolution(), &Resolution::Resolved(endpoint("r3")?));

    let replayed_edges = [edges[1].clone(), edges[0].clone()];
    let replayed = CanonicalGraph::from_snapshot(&graph_input(&nodes, &replayed_edges, &[]))?;
    assert_eq!(replayed, graph);
    Ok(())
}

#[test]
fn resolution_kind_is_retained_and_canonicalized() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?, key("r2")?];
    let keys = ["e1"];
    let target = reference("r2")?;
    let from = endpoint("r1")?;
    let edges = [
        ReferenceOutcome::unresolved(from, "same", EdgeSource::Model, target.clone(), &keys)?,
        ReferenceOutcome::resolved(
            from,
            "same",
            EdgeSource::Model,
            target,
            endpoint("r2")?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(
        graph.edges()[0].claimed_resolution(),
        &Resolution::Resolved(endpoint("r2")?)
    );
    assert_eq!(graph.edges()[1].claimed_resolution(), &Resolution::Unresolved);
    Ok(())
}

#[test]
fn ambiguous_candidate_sets_order_edges_and_remain_intact()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let target = reference_with(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::SelectedFields,
        &[1],
        "target",
        &["aws::ec2::instance"],
    )?;
    let candidate_a = endpoint("candidate-a")?;
    let candidate_b = endpoint("candidate-b")?;
    let candidate_c = endpoint("candidate-c")?;
    let from = endpoint("r1")?;
    let edges = [
        ReferenceOutcome::ambiguous(
            from,
            "same",
            EdgeSource::Model,
            target.clone(),
            &[candidate_b, candidate_c],
            &keys,
        )?,
        ReferenceOutcome::ambiguous(
            from,
            "same",
            EdgeSource::Model,
            target,
            &[candidate_a, candidate_c],
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(
        graph.edges()[0].claimed_resolution(),
        &Resolution::Ambiguous(vec![candidate_a, candidate_c].into())
    );
    assert_eq!(
        graph.edges()[1].claimed_resolution(),
        &Resolution::Ambiguous(vec![candidate_b, candidate_c].into())
    );
    Ok(())
}

#[test]
fn target_identity_orders_by_account_region_and_kind() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let edges = [
        unresolved(
            EdgeSource::Model,
            reference_with(
                "111111111111",
                "us-west-2",
                "aws::ec2::volume",
                RelationTargetMode::CanonicalId,
                &[],
                "target",
                &["aws::ec2::volume"],
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::Model,
            reference_with(
                "222222222222",
                "us-west-2",
                "aws::ec2::instance",
                RelationTargetMode::CanonicalId,
                &[],
                "target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::Model,
            reference_with(
                "111111111111",
                "us-west-2",
                "aws::ec2::instance",
                RelationTargetMode::CanonicalId,
                &[],
                "target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
        unresolved(
            EdgeSource::Model,
            reference_with(
                "111111111111",
                "us-east-1",
                "aws::ec2::instance",
                RelationTargetMode::CanonicalId,
                &[],
                "target",
                &["aws::ec2::instance"],
            )?,
            &keys,
        )?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    let targets = graph
        .edges()
        .iter()
        .map(|edge| (edge.target().account(), edge.target().region(), edge.target().kind()))
        .collect::<Vec<_>>();
    assert_eq!(
        targets,
        [
            ("111111111111", "us-east-1", "aws::ec2::instance"),
            ("111111111111", "us-west-2", "aws::ec2::instance"),
            ("111111111111", "us-west-2", "aws::ec2::volume"),
            ("222222222222", "us-west-2", "aws::ec2::instance"),
        ]
    );
    Ok(())
}

#[test]
fn present_source_with_missing_resolved_target_returns_target_error()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let edge = observed_edge(
        endpoint("r1")?,
        endpoint("r2")?,
        "attaches",
        &["e1"],
    )?;

    assert_eq!(
        CanonicalGraph::from_snapshot(&graph_input(&nodes, &[edge], &[])),
        Err(GraphError::ResolvedTargetMissing)
    );
    Ok(())
}

#[test]
fn source_errors_precede_missing_targets_in_both_orders() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let mut edges = [
        observed_edge(endpoint("r1")?, endpoint("r2")?, "attaches", &keys)?,
        ReferenceOutcome::unresolved(
            endpoint("r3")?,
            "attaches",
            EdgeSource::Model,
            reference("target")?,
            &keys,
        )?,
    ];
    for _ in 0..2 {
        assert_eq!(
            CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[])),
            Err(GraphError::EdgeSourceMissing)
        );
        edges.reverse();
    }
    Ok(())
}

#[test]
fn relation_names_order_edges_after_shared_source() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("r1")?];
    let keys = ["e1"];
    let target = reference("target")?;
    let edges = [
        ReferenceOutcome::unresolved(endpoint("r1")?, "z-relation", EdgeSource::Model, target.clone(), &keys)?,
        ReferenceOutcome::unresolved(endpoint("r1")?, "a-relation", EdgeSource::Model, target, &keys)?,
    ];
    let graph = CanonicalGraph::from_snapshot(&graph_input(&nodes, &edges, &[]))?;
    assert_eq!(graph.edges()[0].relation(), "a-relation");
    assert_eq!(graph.edges()[1].relation(), "z-relation");
    Ok(())
}
