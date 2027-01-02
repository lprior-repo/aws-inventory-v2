use super::*;
use inventory_assessment::snapshot::s05::ReferenceScope;

#[test]
fn unresolved_trigger_reference_is_retained_without_fabricated_target() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let nodes = [function.resource_key()?, queue.resource_key()?];
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, FUNCTION_KIND),
        RelationTargetMode::CanonicalId,
        &[],
        "missing-function",
        &[FUNCTION_KIND],
    )?;
    let keys = ["partial-trigger-observation"];
    let edges = [unresolved_relationship(queue, target, "TRIGGERS", &keys)?];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &edges))?;
    let trigger_evidence = view.trigger_evidence().collect::<Vec<_>>();
    let evidence = trigger_evidence
        .first()
        .ok_or("unresolved trigger evidence was lost")?;
    assert_eq!(trigger_evidence.len(), 1);
    assert_eq!(evidence.target().kind(), FUNCTION_KIND);
    assert_eq!(evidence.target().candidate_kinds(), &[FUNCTION_KIND]);
    assert_eq!(evidence.target().value(), "missing-function");
    assert_eq!(evidence.evidence_keys(), &keys);
    assert_eq!(evidence.provenance(), EdgeSource::Model);
    assert!(matches!(
        evidence.claimed_resolution(),
        Resolution::Unresolved
    ));
    assert_eq!(view.resolved_triggers().count(), 0);
    assert_eq!(view.functions().collect::<Vec<_>>(), vec![&nodes[0]]);
    let assessment = view.function_assessment(&nodes[0])?;
    assert_eq!(assessment.decision, NeighborhoodDecision::Indeterminate);
    assert_eq!(assessment.reference_state, ReferenceState::UnverifiedClaim);
    Ok(())
}

#[test]
fn function_without_observed_edges_is_indeterminate_not_isolated() -> TestResult {
    let function = lambda(ACCOUNT, "function-a")?;
    let nodes = [function.clone()];
    let complete = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &[]))?;
    let partial = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &[]))?;
    assert!(complete.trigger_evidence().next().is_none());
    assert_eq!(complete.trigger_state(&function)?, TriggerState::Unknown);
    assert_eq!(partial.trigger_state(&function)?, TriggerState::Unknown);
    assert_eq!(
        complete.function_assessment(&function)?.decision,
        NeighborhoodDecision::Indeterminate
    );
    assert_eq!(
        partial.function_assessment(&function)?.decision,
        NeighborhoodDecision::Indeterminate
    );
    assert_eq!(
        partial.function_assessment(&function)?.reference_state,
        ReferenceState::UnverifiedClaim
    );
    let endpoint = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let complete_coverage = [TriggerCoverageEvidence::new(
        endpoint,
        SnapshotCoverage::Complete,
    )];
    let partial_coverage = [TriggerCoverageEvidence::new(
        endpoint,
        SnapshotCoverage::Partial,
    )];
    let complete_with_scope = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Complete, &nodes, &[]),
        &complete_coverage,
    )?;
    let partial_with_scope = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Complete, &nodes, &[]),
        &partial_coverage,
    )?;
    assert_eq!(
        complete_with_scope.trigger_state(&function)?,
        TriggerState::CompleteNone
    );
    assert_eq!(
        partial_with_scope.trigger_state(&function)?,
        TriggerState::Unknown
    );
    assert!(matches!(
        ServerlessView::from_snapshot(&input(SnapshotCoverage::Failed, &nodes, &[])),
        Err(ServerlessError::Graph(GraphError::CoverageUnavailable(
            SnapshotCoverage::Failed
        )))
    ));
    assert!(matches!(
        ServerlessView::from_snapshot(&input(SnapshotCoverage::Unobserved, &nodes, &[])),
        Err(ServerlessError::Graph(GraphError::CoverageUnavailable(
            SnapshotCoverage::Unobserved
        )))
    ));
    Ok(())
}

#[test]
fn unsupported_target_kinds_remain_neighbors_not_isolated_functions() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let unknown = endpoint(ACCOUNT, REGION, "aws::custom::service", "custom-a")?;
    let nodes = [function.resource_key()?, unknown.resource_key()?];
    let edges = [relationship(
        function,
        unknown,
        "USES_EXTENSION",
        &["custom-edge"],
    )?];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &edges))?;
    let assessment = view.function_assessment(&nodes[0])?;
    assert_eq!(assessment.forward, &[&edges[0]]);
    assert_eq!(
        assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_eq!(assessment.reference_state, ReferenceState::Complete);
    assert_eq!(view.trigger_state(&nodes[0])?, TriggerState::Unknown);
    assert_eq!(
        view.function_topology(&nodes[0])?.neighborhood.forward,
        &[&edges[0]]
    );
    assert_eq!(
        view.function_topology(&nodes[0])?.neighborhood.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_eq!(view.downstream_evidence().count(), 0);
    assert_eq!(view.resolved_targets().count(), 0);
    Ok(())
}

#[test]
fn function_topology_keeps_unqualified_alias_and_version_targets_distinct() -> TestResult {
    let unqualified = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let alias = endpoint(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?;
    let version = endpoint(ACCOUNT, REGION, VERSION_KIND, "function-a:7")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let table = endpoint(ACCOUNT, REGION, TABLE_KIND, "table-a")?;
    let nodes = [
        unqualified.resource_key()?,
        alias.resource_key()?,
        version.resource_key()?,
        queue.resource_key()?,
        table.resource_key()?,
    ];
    let edges = [
        relationship(queue, alias, "TRIGGERS", &["alias-trigger"])?,
        relationship(queue, version, "TRIGGERS", &["version-trigger"])?,
        relationship(unqualified, table, "WRITES_TO", &["function-write"])?,
        relationship(alias, table, "DELIVERS_TO", &["alias-delivery"])?,
        relationship(version, table, "WRITES_TO", &["version-write"])?,
    ];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;
    assert_eq!(view.invocation_targets().count(), 3);
    assert_eq!(view.incoming_function_relationships().count(), 2);
    assert_eq!(view.resolved_incoming_function_relationships().count(), 2);
    let function = view.function_topology(&nodes[0])?;
    let function_targets = function.resolved_targets().collect::<Vec<_>>();
    assert_eq!(function_targets.len(), 1);
    assert_eq!(function_targets[0].from(), unqualified);
    assert_eq!(function_targets[0].to(), table);
    assert_eq!(function.trigger_evidence().count(), 0);
    let alias_topology = view.function_topology(&nodes[1])?;
    let triggers = alias_topology.resolved_triggers().collect::<Vec<_>>();
    assert_eq!(triggers.len(), 1);
    assert_eq!(triggers[0].to(), alias);
    assert_eq!(alias_topology.trigger_state, TriggerState::Observed);
    assert_eq!(alias_topology.resolved_targets().count(), 1);
    assert_eq!(
        alias_topology
            .resolved_targets()
            .next()
            .map(|edge| edge.from()),
        Some(alias)
    );
    let version_topology = view.function_topology(&nodes[2])?;
    assert_eq!(version_topology.trigger_state, TriggerState::Observed);
    assert_eq!(version_topology.resolved_triggers().count(), 1);
    assert_eq!(version_topology.resolved_targets().count(), 1);
    assert_eq!(
        version_topology
            .resolved_targets()
            .next()
            .map(|edge| edge.from()),
        Some(version)
    );
    assert!(matches!(
        view.function_topology(&nodes[3]),
        Err(ServerlessError::NotInvocationTarget)
    ));
    Ok(())
}

#[test]
fn unsupported_target_kinds_remain_unverified_neighbors() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let unknown = endpoint(ACCOUNT, REGION, "aws::custom::service", "custom-a")?;
    let nodes = [function.resource_key()?, unknown.resource_key()?];
    let edges = [unresolved_relationship(
        function,
        qualified_reference(ACCOUNT, REGION, "aws::custom::service", "custom-a")?,
        "USES_EXTENSION",
        &["custom-edge"],
    )?];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &edges))?;
    let assessment = view.function_assessment(&nodes[0])?;
    assert_eq!(assessment.forward, &[&edges[0]]);
    assert_eq!(
        assessment.decision,
        NeighborhoodDecision::ReferenceClaimsObserved
    );
    assert_eq!(assessment.reference_state, ReferenceState::Unresolved);
    assert_eq!(view.downstream_evidence().count(), 0);
    assert_eq!(view.resolved_targets().count(), 0);
    Ok(())
}

#[test]
fn complete_candidate_kinds_do_not_admit_an_unknown_endpoint_as_a_match() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let custom_id = "custom-a";
    let target = qualified_reference(ACCOUNT, REGION, "aws::custom::service", custom_id)?;
    let edge = unresolved_relationship(function, target, "TRIGGERS", &["custom-trigger"])?;
    let nodes = [function.resource_key()?];
    let edges = [edge];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &edges))?;
    assert_eq!(view.trigger_evidence().count(), 1);
    assert_eq!(
        view.function_topology(&nodes[0])?
            .trigger_evidence()
            .count(),
        0
    );
    assert_eq!(view.trigger_state(&nodes[0])?, TriggerState::Unknown);
    Ok(())
}

#[test]
fn ambiguous_function_target_is_scoped_as_uncertain_not_a_success() -> TestResult {
    let first = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let second = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-b")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let table = endpoint(ACCOUNT, REGION, TABLE_KIND, "table-a")?;
    let nodes = [
        first.resource_key()?,
        second.resource_key()?,
        queue.resource_key()?,
        table.resource_key()?,
    ];
    let trigger_keys = ["ambiguous-trigger"];
    let edges = [
        ambiguous_relationship(queue, first, second, "TRIGGERS", &trigger_keys)?,
        relationship(first, table, "WRITES_TO", &["first-write"])?,
        relationship(second, table, "DELIVERS_TO", &["second-delivery"])?,
    ];
    let coverage = [
        TriggerCoverageEvidence::new(first, SnapshotCoverage::Complete),
        TriggerCoverageEvidence::new(second, SnapshotCoverage::Complete),
    ];
    let view = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Complete, &nodes, &edges),
        &coverage,
    )?;
    for (key, endpoint) in [(&nodes[0], first), (&nodes[1], second)] {
        let topology = view.function_topology(key)?;
        let evidence = topology.trigger_evidence().collect::<Vec<_>>();
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].evidence_keys(), &trigger_keys);
        assert_eq!(
            evidence[0].resolution(),
            ResolutionStatus::VerifiedAmbiguous
        );
        assert_eq!(topology.resolved_triggers().count(), 0);
        assert_eq!(topology.trigger_state, TriggerState::Unknown);
        assert!(topology.neighborhood.reverse.iter().any(|reference| {
            matches!(
                reference.outcome().claimed_resolution(),
                Resolution::Ambiguous(_)
            )
        }));
        assert_eq!(topology.resolved_targets().count(), 1);
        assert_eq!(
            topology.resolved_targets().next().map(|edge| edge.from()),
            Some(endpoint)
        );
    }
    Ok(())
}
#[test]
fn cross_account_function_with_same_id_does_not_receive_another_accounts_trigger() -> TestResult {
    let local = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let remote = endpoint("210987654321", REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let nodes = [
        local.resource_key()?,
        remote.resource_key()?,
        queue.resource_key()?,
    ];
    let edges = [relationship(
        queue,
        remote,
        "TRIGGERS",
        &["remote-trigger"],
    )?];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;

    let local_topology = view.function_topology(&nodes[0])?;
    assert_eq!(local_topology.trigger_evidence().count(), 0);
    assert_eq!(local_topology.trigger_state, TriggerState::Unknown);
    let remote_topology = view.function_topology(&nodes[1])?;
    assert_eq!(
        remote_topology.trigger_evidence().collect::<Vec<_>>(),
        vec![&edges[0]]
    );
    let resolved = remote_topology.resolved_triggers().collect::<Vec<_>>();
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].to(), remote);
    assert_eq!(resolved[0].from(), queue);
    Ok(())
}

#[test]
fn lambda_function_versions_and_qualified_ids_remain_distinct() -> TestResult {
    let unqualified = lambda(ACCOUNT, "function-a")?;
    let alias = key(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?;
    let version = key(ACCOUNT, REGION, VERSION_KIND, "function-a:7")?;
    let nodes = [unqualified.clone(), alias.clone(), version.clone()];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &[]))?;
    assert_eq!(view.functions().collect::<Vec<_>>(), vec![&nodes[0]]);
    assert_eq!(
        view.invocation_targets()
            .collect::<std::collections::BTreeSet<_>>(),
        nodes.iter().collect(),
    );
    assert_ne!(nodes[0].id, nodes[1].id);
    assert_eq!(nodes[0].id.as_str(), "function-a");
    assert_eq!(nodes[1].kind.as_str(), ALIAS_KIND);
    assert_eq!(nodes[1].id.as_str(), "function-a:prod");
    assert_eq!(nodes[2].kind.as_str(), VERSION_KIND);
    assert_eq!(nodes[2].id.as_str(), "function-a:7");
    assert!(matches!(
        view.function_assessment(&alias),
        Err(ServerlessError::NotFunction)
    ));
    assert!(matches!(
        view.function_assessment(&version),
        Err(ServerlessError::NotFunction)
    ));
    assert_eq!(
        view.function_topology(&alias)?.function(),
        endpoint(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?
    );
    assert_eq!(
        view.function_topology(&version)?.function(),
        endpoint(ACCOUNT, REGION, VERSION_KIND, "function-a:7")?
    );
    let target = qualified_reference(ACCOUNT, REGION, VERSION_KIND, "function-a:7")?;
    let source = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let edge = unresolved_relationship(source, target, "TRIGGERS", &["version-trigger"])?;
    let version_nodes = [version, key(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?];
    let version_edges = [edge];
    let version_view = ServerlessView::from_snapshot(&input(
        SnapshotCoverage::Partial,
        &version_nodes,
        &version_edges,
    ))?;
    assert_eq!(version_view.trigger_evidence().count(), 1);
    assert_eq!(version_view.invocation_targets().count(), 1);
    let version_topology = version_view.function_topology(&version_nodes[0])?;
    assert_eq!(version_topology.trigger_state, TriggerState::Unknown);
    assert_eq!(version_topology.trigger_evidence().count(), 1);
    assert_eq!(version_view.resolved_triggers().count(), 0);
    assert_eq!(version_view.incoming_function_relationships().count(), 1);
    Ok(())
}
