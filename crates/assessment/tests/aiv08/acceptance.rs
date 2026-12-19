use super::*;

#[test]
fn observed_trigger_and_downstream_paths_preserve_direction_scope_and_exact_relations() -> TestResult
{
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let table = endpoint("210987654321", REGION, TABLE_KIND, "table-a")?;
    let nodes = [
        function.resource_key()?,
        queue.resource_key()?,
        table.resource_key()?,
    ];
    let trigger_keys = ["sqs-trigger-rule"];
    let target_keys = ["cross-account-write-rule"];
    let edges = [
        verified_relationship(queue, function, "TRIGGERS", &trigger_keys)?,
        verified_relationship(function, table, "WRITES_TO", &target_keys)?,
    ];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;

    assert_eq!(view.coverage(), SnapshotCoverage::Complete);
    assert_eq!(view.functions().collect::<Vec<_>>(), vec![&nodes[0]]);
    assert_eq!(view.trigger_evidence().collect::<Vec<_>>(), vec![&edges[0]]);
    assert_eq!(
        view.downstream_evidence().collect::<Vec<_>>(),
        vec![&edges[1]]
    );
    let triggers = view.resolved_triggers().collect::<Vec<_>>();
    let trigger = triggers.first().ok_or("trigger edge was not projected")?;
    assert_eq!(triggers.len(), 1);
    assert_eq!(trigger.from(), queue);
    assert_eq!(trigger.to(), function);
    assert_eq!(trigger.relation(), "TRIGGERS");
    assert_eq!(trigger.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(trigger.evidence_keys(), &trigger_keys);
    let targets = view.resolved_targets().collect::<Vec<_>>();
    let target = targets.first().ok_or("downstream edge was not projected")?;
    assert_eq!(targets.len(), 1);
    assert_eq!(target.from(), function);
    assert_eq!(target.to(), table);
    assert_eq!(target.relation(), "WRITES_TO");
    assert_eq!(target.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(target.evidence_keys(), &target_keys);
    assert_eq!(target.to().account(), "210987654321");
    assert_eq!(target.to().region(), REGION);
    let assessment = view.function_assessment(&nodes[0])?;
    let topology = view.function_topology(&nodes[0])?;
    assert_eq!(
        topology.trigger_evidence().collect::<Vec<_>>(),
        vec![&edges[0]]
    );
    assert_eq!(
        topology.downstream_evidence().collect::<Vec<_>>(),
        vec![&edges[1]]
    );
    assert_eq!(topology.neighborhood.reverse.len(), 1);
    assert_eq!(topology.neighborhood.forward, &[&edges[1]]);
    assert_eq!(topology.resolved_triggers().count(), 1);
    assert_eq!(topology.resolved_targets().count(), 1);
    assert_eq!(assessment.identity.account(), ACCOUNT);
    assert_eq!(assessment.forward, &[&edges[1]]);
    assert_eq!(assessment.reverse.len(), 1);
    assert!(
        assessment
            .reverse
            .first()
            .is_some_and(|reference| { std::ptr::eq(reference.outcome(), &edges[0]) })
    );
    assert_eq!(
        assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    Ok(())
}

#[test]
fn only_explicit_trigger_and_downstream_relationships_are_projected() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let topic = endpoint(ACCOUNT, REGION, TOPIC_KIND, "topic-a")?;
    let nodes = [
        function.resource_key()?,
        queue.resource_key()?,
        topic.resource_key()?,
    ];
    let edges = [
        relationship(function, queue, "ASSUMES_ROLE", &["role-edge"])?,
        relationship(queue, function, "ASSOCIATED_WITH", &["association-edge"])?,
        verified_relationship(function, topic, "DELIVERS_TO", &["delivery-edge"])?,
        verified_relationship(topic, function, "DELIVERS_TO", &["reverse-delivery-edge"])?,
    ];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;
    assert_eq!(view.edges().len(), edges.len());
    assert_eq!(view.trigger_evidence().count(), 0);
    assert_eq!(view.resolved_triggers().count(), 0);
    assert_eq!(
        view.downstream_evidence().collect::<Vec<_>>(),
        vec![&edges[2]]
    );
    let targets = view.resolved_targets().collect::<Vec<_>>();
    let target = targets
        .first()
        .ok_or("explicit downstream edge was not projected")?;
    assert_eq!(targets.len(), 1);
    assert_eq!(target.from(), function);
    assert_eq!(target.to(), topic);
    assert_eq!(target.relation(), "DELIVERS_TO");
    assert_eq!(target.evidence_keys(), &["delivery-edge"]);
    Ok(())
}
