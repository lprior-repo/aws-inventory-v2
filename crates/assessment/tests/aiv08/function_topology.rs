use super::*;
use inventory_assessment::maps::serverless::incoming_reference_admitted;
use inventory_assessment::snapshot::s05::ReferenceScope;

#[test]
fn unresolved_trigger_for_second_function_does_not_contaminate_first() -> TestResult {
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
    let first_write = relationship(first, table, "WRITES_TO", &["first-write"])?;
    let second_write = relationship(second, table, "DELIVERS_TO", &["second-write"])?;
    let coverage = [
        TriggerCoverageEvidence::new(first, SnapshotCoverage::Complete),
        TriggerCoverageEvidence::new(second, SnapshotCoverage::Complete),
    ];
    let no_triggers = [first_write.clone(), second_write.clone()];
    let empty = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Complete, &nodes, &no_triggers),
        &coverage,
    )?;
    assert_eq!(
        empty.function_topology(&nodes[0])?.trigger_state,
        TriggerState::CompleteNone
    );

    let observed = relationship(queue, first, "TRIGGERS", &["first-trigger"])?;
    let success_edges = [observed.clone(), first_write.clone(), second_write.clone()];
    let success = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Complete, &nodes, &success_edges),
        &coverage,
    )?;
    let first_success = success.function_topology(&nodes[0])?;
    assert_eq!(first_success.trigger_state, TriggerState::Observed);
    assert_eq!(first_success.resolved_triggers().count(), 1);
    assert_eq!(first_success.resolved_targets().count(), 1);

    let unresolved = unresolved_relationship(
        queue,
        qualified_reference(ACCOUNT, REGION, FUNCTION_KIND, "function-b")?,
        "TRIGGERS",
        &["second-trigger-unresolved"],
    )?;
    let partial_edges = [observed, first_write, second_write, unresolved];
    let partial = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Partial, &nodes, &partial_edges),
        &coverage,
    )?;
    let first_after = partial.function_topology(&nodes[0])?;
    let second_after = partial.function_topology(&nodes[1])?;
    assert_eq!(first_after.trigger_state, TriggerState::Observed);
    assert_eq!(first_after.trigger_evidence().count(), 1);
    assert_eq!(second_after.trigger_state, TriggerState::Unknown);
    let evidence = second_after.trigger_evidence().collect::<Vec<_>>();
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].evidence_keys(), &["second-trigger-unresolved"]);
    assert_eq!(second_after.resolved_triggers().count(), 0);
    Ok(())
}

#[test]
fn nonmatching_unresolved_candidate_does_not_make_another_function_uncertain() -> TestResult {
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
    let coverage = [
        TriggerCoverageEvidence::new(first, SnapshotCoverage::Complete),
        TriggerCoverageEvidence::new(second, SnapshotCoverage::Complete),
    ];
    let unrelated = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, FUNCTION_KIND),
        RelationTargetMode::CanonicalId,
        &[],
        "different-function-id",
        &[FUNCTION_KIND],
    )?;
    let first_write = relationship(first, table, "WRITES_TO", &["first-write"])?;
    let second_write = relationship(second, table, "DELIVERS_TO", &["second-write"])?;
    let unresolved = unresolved_relationship(
        queue,
        unrelated,
        "TRIGGERS",
        &["unrelated-function-candidate"],
    )?;
    let edges = [first_write, second_write, unresolved];
    let view = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Partial, &nodes, &edges),
        &coverage,
    )?;
    let topology = view.function_topology(&nodes[1])?;
    assert_eq!(topology.trigger_evidence().count(), 0);
    assert_eq!(topology.trigger_state, TriggerState::CompleteNone);
    Ok(())
}

#[test]
fn event_source_mapping_projects_its_real_function_and_event_source_arn_edges() -> TestResult {
    let alias = endpoint(
        ACCOUNT,
        REGION,
        ALIAS_KIND,
        "arn:aws:lambda:us-east-1:123456789012:function:function-a:prod",
    )?;
    let stream = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Kinesis::Stream",
        "arn:aws:kinesis:us-east-1:123456789012:stream/orders",
    )?;
    let mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "arn:aws:lambda:us-east-1:123456789012:event-source-mapping:12345678-1234-1234-1234-123456789012",
    )?;
    let nodes = [
        alias.resource_key()?,
        stream.resource_key()?,
        mapping.resource_key()?,
    ];
    let edges = [
        verified_relationship(mapping, alias, "TRIGGERS", &["mapping-function-arn"])?,
        verified_relationship(
            mapping,
            stream,
            "CONSUMES_FROM",
            &["mapping-event-source-arn"],
        )?,
        verified_relationship(mapping, stream, "ASSOCIATED_WITH", &["unrelated-relation"])?,
    ];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;
    let topology = view.function_topology(&nodes[0])?;
    let triggers = topology.resolved_triggers().collect::<Vec<_>>();
    assert_eq!(triggers.len(), 1);
    assert_eq!(triggers[0].from(), mapping);
    assert_eq!(triggers[0].to(), alias);
    assert_eq!(triggers[0].relation(), "TRIGGERS");
    assert_eq!(triggers[0].evidence_keys(), &["mapping-function-arn"]);
    assert_eq!(topology.trigger_state, TriggerState::Observed);
    assert_eq!(view.edges().len(), 3);
    let event_source = view
        .edges()
        .iter()
        .copied()
        .find(|edge| edge.relation() == "CONSUMES_FROM")
        .ok_or("event source edge was not retained")?;
    assert_eq!(event_source.target().value(), stream.id());
    assert!(
        matches!(event_source.claimed_resolution(), Resolution::Resolved(target) if *target == stream)
    );
    assert_eq!(
        topology.event_source_evidence().collect::<Vec<_>>(),
        vec![&edges[1]]
    );
    assert_eq!(topology.downstream_evidence().count(), 0);
    let event_sources = topology.resolved_event_sources().collect::<Vec<_>>();
    assert_eq!(event_sources.len(), 1);
    assert_eq!(event_sources[0].from(), mapping);
    assert_eq!(event_sources[0].to(), stream);
    assert_eq!(event_sources[0].relation(), "CONSUMES_FROM");
    assert_eq!(
        event_sources[0].evidence_keys(),
        &["mapping-event-source-arn"]
    );
    assert_eq!(
        topology.topology_evidence().collect::<Vec<_>>(),
        vec![&edges[0], &edges[1]]
    );
    Ok(())
}

#[test]
fn event_source_evidence_is_joined_only_to_the_mapping_for_the_queried_function() -> TestResult {
    let alias = endpoint(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?;
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-b")?;
    let version = endpoint(ACCOUNT, REGION, VERSION_KIND, "function-c:7")?;
    let alias_source = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let function_source = endpoint(ACCOUNT, REGION, TABLE_KIND, "table-b")?;
    let version_source = endpoint(ACCOUNT, REGION, TOPIC_KIND, "topic-c")?;
    let alias_mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "mapping-alias",
    )?;
    let function_mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "mapping-function",
    )?;
    let version_mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "mapping-version",
    )?;
    let unrelated_mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "mapping-unrelated",
    )?;
    let nodes = [
        alias.resource_key()?,
        function.resource_key()?,
        version.resource_key()?,
        alias_source.resource_key()?,
        function_source.resource_key()?,
        version_source.resource_key()?,
        alias_mapping.resource_key()?,
        function_mapping.resource_key()?,
        version_mapping.resource_key()?,
        unrelated_mapping.resource_key()?,
    ];
    let edges = [
        verified_relationship(alias_mapping, alias, "TRIGGERS", &["alias-mapping-trigger"])?,
        verified_relationship(
            alias_mapping,
            alias_source,
            "CONSUMES_FROM",
            &["alias-event-source"],
        )?,
        verified_relationship(
            function_mapping,
            function,
            "TRIGGERS",
            &["function-mapping-trigger"],
        )?,
        verified_relationship(
            function_mapping,
            function_source,
            "CONSUMES_FROM",
            &["function-event-source"],
        )?,
        verified_relationship(
            version_mapping,
            version,
            "TRIGGERS",
            &["version-mapping-trigger"],
        )?,
        verified_relationship(
            version_mapping,
            version_source,
            "CONSUMES_FROM",
            &["version-event-source"],
        )?,
        verified_relationship(
            unrelated_mapping,
            alias_source,
            "CONSUMES_FROM",
            &["unrelated-event-source"],
        )?,
    ];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Complete, &nodes, &edges))?;
    let alias_topology = view.function_topology(&nodes[0])?;
    let alias_sources = alias_topology.resolved_event_sources().collect::<Vec<_>>();
    assert_eq!(alias_sources.len(), 1);
    assert_eq!(alias_sources[0].from(), alias_mapping);
    assert_eq!(alias_sources[0].to(), alias_source);
    assert_eq!(alias_sources[0].evidence_keys(), &["alias-event-source"]);
    assert_eq!(
        alias_topology.event_source_evidence().collect::<Vec<_>>(),
        vec![&edges[1]]
    );
    let function_topology = view.function_topology(&nodes[1])?;
    let function_sources = function_topology
        .resolved_event_sources()
        .collect::<Vec<_>>();
    assert_eq!(function_sources.len(), 1);
    assert_eq!(function_sources[0].from(), function_mapping);
    assert_eq!(function_sources[0].to(), function_source);
    assert_eq!(
        function_sources[0].evidence_keys(),
        &["function-event-source"]
    );
    assert_eq!(
        function_topology
            .event_source_evidence()
            .collect::<Vec<_>>(),
        vec![&edges[3]]
    );
    let version_topology = view.function_topology(&nodes[2])?;
    let version_sources = version_topology
        .resolved_event_sources()
        .collect::<Vec<_>>();
    assert_eq!(version_sources.len(), 1);
    assert_eq!(version_sources[0].from(), version_mapping);
    assert_eq!(version_sources[0].to(), version_source);
    assert_eq!(
        version_sources[0].evidence_keys(),
        &["version-event-source"]
    );
    Ok(())
}

#[test]
fn event_source_is_not_a_resolved_path_without_verified_mapping_trigger_and_recovers() -> TestResult
{
    let alias = endpoint(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "mapping-alias",
    )?;
    let nodes = [
        alias.resource_key()?,
        queue.resource_key()?,
        mapping.resource_key()?,
    ];
    let trigger_keys = ["mapping-trigger"];
    let source_keys = ["mapping-source"];
    let trigger = verified_relationship(mapping, alias, "TRIGGERS", &trigger_keys)?;
    let event_source = verified_relationship(mapping, queue, "CONSUMES_FROM", &source_keys)?;
    let accepted_edges = [trigger, event_source.clone()];
    let unresolved_trigger = unresolved_relationship(
        mapping,
        qualified_reference(ACCOUNT, REGION, ALIAS_KIND, alias.id())?,
        "TRIGGERS",
        &trigger_keys,
    )?;
    let adverse_edges = [unresolved_trigger, event_source];
    let accepted = input(SnapshotCoverage::Complete, &nodes, &accepted_edges);
    let adverse = input(SnapshotCoverage::Partial, &nodes, &adverse_edges);
    let mut publication = ServerlessPublication::default();

    publication.replace(&accepted)?;
    let before = publication
        .get()
        .ok_or("accepted mapping topology missing")?;
    assert_eq!(
        before
            .function_topology(&nodes[0])?
            .resolved_event_sources()
            .count(),
        1
    );
    publication.replace(&adverse)?;
    let current = publication
        .get()
        .ok_or("uncertain mapping evidence missing")?;
    let topology = current.function_topology(&nodes[0])?;
    assert_eq!(topology.trigger_state, TriggerState::Unknown);
    assert_eq!(
        topology.event_source_evidence().collect::<Vec<_>>(),
        vec![&adverse_edges[1]]
    );
    assert_eq!(topology.resolved_event_sources().count(), 0);
    assert_eq!(topology.resolved_triggers().count(), 0);

    publication.replace(&accepted)?;
    let recovered = publication
        .get()
        .ok_or("recovered mapping topology missing")?;
    let sources = recovered
        .function_topology(&nodes[0])?
        .resolved_event_sources()
        .collect::<Vec<_>>();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].from(), mapping);
    assert_eq!(sources[0].to(), queue);
    assert_eq!(sources[0].evidence_keys(), &source_keys);
    Ok(())
}

#[test]
fn unresolved_event_source_keeps_evidence_without_a_resolved_path() -> TestResult {
    let alias = endpoint(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let mapping = endpoint(
        ACCOUNT,
        REGION,
        "AWS::Lambda::EventSourceMapping",
        "mapping-alias",
    )?;
    let nodes = [
        alias.resource_key()?,
        queue.resource_key()?,
        mapping.resource_key()?,
    ];
    let trigger = unresolved_relationship(
        mapping,
        qualified_reference(ACCOUNT, REGION, ALIAS_KIND, alias.id())?,
        "TRIGGERS",
        &["mapping-trigger"],
    )?;
    let source = verified_relationship(mapping, queue, "CONSUMES_FROM", &["mapping-source"])?;
    let edges = [trigger, source];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &edges))?;
    let topology = view.function_topology(&nodes[0])?;
    assert_eq!(topology.trigger_state, TriggerState::Unknown);
    assert_eq!(
        topology.event_source_evidence().collect::<Vec<_>>(),
        vec![&edges[1]]
    );
    assert_eq!(topology.resolved_event_sources().count(), 0);
    assert_eq!(topology.resolved_triggers().count(), 0);
    Ok(())
}

#[test]
fn explicit_trigger_with_missing_target_kinds_stays_uncertain_evidence() -> TestResult {
    let first = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let alias = endpoint(ACCOUNT, REGION, ALIAS_KIND, "function-a:prod")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let nodes = [
        first.resource_key()?,
        alias.resource_key()?,
        queue.resource_key()?,
    ];
    let unknown_target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, "aws::custom::unknown"),
        RelationTargetMode::SelectedRootText,
        &[],
        "function-a",
        &["aws::custom::unknown"],
    )?;
    let trigger = unresolved_relationship(
        queue,
        unknown_target,
        "TRIGGERS",
        &["unknown-target-kind-trigger"],
    )?;
    let edges = [trigger];
    let coverage = [
        TriggerCoverageEvidence::new(first, SnapshotCoverage::Complete),
        TriggerCoverageEvidence::new(alias, SnapshotCoverage::Complete),
    ];
    let view = ServerlessView::from_snapshot_with_trigger_coverage(
        &input(SnapshotCoverage::Complete, &nodes, &edges),
        &coverage,
    )?;
    assert_eq!(view.trigger_evidence().collect::<Vec<_>>(), vec![&edges[0]]);
    assert_eq!(view.resolved_triggers().count(), 0);
    assert_eq!(view.incoming_function_relationships().count(), 1);
    assert_eq!(
        view.function_topology(&nodes[0])?.trigger_state,
        TriggerState::Unknown
    );
    assert_eq!(
        view.function_topology(&nodes[1])?.trigger_state,
        TriggerState::Unknown
    );
    Ok(())
}

#[test]
fn incoming_relationship_projection_matches_proof_decision() -> TestResult {
    let function = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-a")?;
    let queue = endpoint(ACCOUNT, REGION, QUEUE_KIND, "queue-a")?;
    let unknown_target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, ALIAS_KIND),
        RelationTargetMode::CanonicalId,
        &[],
        function.id(),
        &[ALIAS_KIND],
    )?;
    let edge = unresolved_relationship(
        queue,
        unknown_target,
        "ASSOCIATED_WITH",
        &["unresolved-alias-candidate"],
    )?;
    let nodes = [function.resource_key()?, queue.resource_key()?];
    let edges = [edge];
    let view = ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &edges))?;
    let expected = incoming_reference_admitted(
        edges[0].relation(),
        edges[0].target().kind(),
        edges[0].target().candidate_kinds(),
    );
    assert!(expected);
    assert_eq!(
        view.incoming_function_relationships().collect::<Vec<_>>(),
        vec![&edges[0]]
    );

    let unrelated = unresolved_relationship(
        queue,
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, QUEUE_KIND),
            RelationTargetMode::CanonicalId,
            &[],
            "some-resource",
            &[QUEUE_KIND],
        )?,
        "ASSOCIATED_WITH",
        &["non-lambda-target"],
    )?;
    let unrelated_edges = [unrelated];
    let unrelated_view =
        ServerlessView::from_snapshot(&input(SnapshotCoverage::Partial, &nodes, &unrelated_edges))?;
    let excluded = incoming_reference_admitted(
        unrelated_edges[0].relation(),
        unrelated_edges[0].target().kind(),
        unrelated_edges[0].target().candidate_kinds(),
    );
    assert!(!excluded);
    assert!(
        unrelated_view
            .incoming_function_relationships()
            .next()
            .is_none()
    );
    Ok(())
}
