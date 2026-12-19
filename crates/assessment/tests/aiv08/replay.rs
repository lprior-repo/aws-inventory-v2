use super::*;

#[test]
fn invalid_snapshot_after_success_clears_publication_and_valid_replay_recovers() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let table = endpoint(ACCOUNT, REGION, TABLE_KIND, "table-a")?;
    let nodes = [
        function.resource_key()?,
        queue.resource_key()?,
        table.resource_key()?,
    ];
    let accepted_edges = [
        verified_relationship(queue, function, "TRIGGERS", &["trigger-a"])?,
        verified_relationship(function, table, "WRITES_TO", &["write-a"])?,
    ];
    let accepted = input(SnapshotCoverage::Complete, &nodes, &accepted_edges);
    let invalid_source = endpoint(ACCOUNT, REGION, QUEUE_KIND, "outside-snapshot")?;
    let invalid_edges = [relationship(
        invalid_source,
        function,
        "TRIGGERS",
        &["invalid-trigger"],
    )?];
    let invalid = input(SnapshotCoverage::Complete, &nodes, &invalid_edges);
    let mut publication = ServerlessPublication::default();

    publication.replace(&accepted)?;
    let before = publication.get().ok_or("accepted projection missing")?;
    let topology = before.function_topology(&nodes[0])?;
    assert_eq!(topology.resolved_triggers().count(), 1);
    assert_eq!(topology.resolved_targets().count(), 1);
    assert_eq!(topology.neighborhood.reverse.len(), 1);
    assert_eq!(before.resolved_triggers().count(), 1);
    assert_eq!(before.resolved_targets().count(), 1);
    assert!(matches!(
        publication.replace(&invalid),
        Err(ServerlessError::Graph(GraphError::EdgeSourceMissing))
    ));
    assert!(publication.get().is_none());

    publication.replace(&accepted)?;
    let recovered = publication.get().ok_or("recovered projection missing")?;
    assert_eq!(
        recovered.trigger_evidence().collect::<Vec<_>>(),
        vec![&accepted_edges[0]]
    );
    assert_eq!(
        recovered.downstream_evidence().collect::<Vec<_>>(),
        vec![&accepted_edges[1]]
    );
    let assessment = recovered.function_assessment(&nodes[0])?;
    assert_eq!(
        assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_eq!(assessment.reverse.len(), 1);
    assert!(
        assessment
            .reverse
            .first()
            .is_some_and(|reference| reference.outcome() == &accepted_edges[0])
    );
    Ok(())
}

#[test]
fn duplicate_relationship_outcome_rejects_replacement_and_clears_prior_publication() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let nodes = [function.resource_key()?, queue.resource_key()?];
    let accepted_edges = [verified_relationship(
        queue,
        function,
        "TRIGGERS",
        &["trigger-a"],
    )?];
    let accepted = input(SnapshotCoverage::Complete, &nodes, &accepted_edges);
    let duplicate_edges = [
        verified_relationship(queue, function, "TRIGGERS", &["duplicate-trigger"])?,
        verified_relationship(queue, function, "TRIGGERS", &["duplicate-trigger"])?,
    ];
    let duplicate = input(SnapshotCoverage::Complete, &nodes, &duplicate_edges);
    let mut publication = ServerlessPublication::default();

    publication.replace(&accepted)?;
    assert_eq!(
        publication
            .get()
            .map(|view| view.resolved_triggers().count()),
        Some(1)
    );
    assert!(matches!(
        publication.replace(&duplicate),
        Err(ServerlessError::DuplicateOutcome)
    ));
    assert!(publication.get().is_none());
    Ok(())
}

#[test]
fn partial_unresolved_trigger_replaces_prior_success_and_keeps_no_stale_target() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let nodes = [function.resource_key()?, queue.resource_key()?];
    let success_edges = [verified_relationship(
        queue,
        function,
        "TRIGGERS",
        &["success-trigger"],
    )?];
    let target = qualified_reference(ACCOUNT, REGION, FUNCTION_KIND, "missing-function")?;
    let unresolved_edges = [unresolved_relationship(
        queue,
        target,
        "TRIGGERS",
        &["unresolved-trigger"],
    )?];
    let success = input(SnapshotCoverage::Complete, &nodes, &success_edges);
    let unresolved = input(SnapshotCoverage::Partial, &nodes, &unresolved_edges);
    let mut publication = ServerlessPublication::default();

    publication.replace(&success)?;
    assert_eq!(
        publication
            .get()
            .map(|view| view.resolved_triggers().count()),
        Some(1)
    );
    publication.replace(&unresolved)?;
    let current = publication
        .get()
        .ok_or("unresolved evidence was not retained")?;
    assert_eq!(current.coverage(), SnapshotCoverage::Partial);
    assert_eq!(
        current.trigger_evidence().collect::<Vec<_>>(),
        vec![&unresolved_edges[0]]
    );
    assert_eq!(current.resolved_triggers().count(), 0);
    assert_eq!(current.resolved_targets().count(), 0);
    assert_eq!(
        current.function_assessment(&nodes[0])?.decision,
        NeighborhoodDecision::Indeterminate
    );
    Ok(())
}
