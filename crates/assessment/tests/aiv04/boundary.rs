use super::*;

#[test]
fn complete_empty_account_is_distinct_from_absent_account() -> Result<(), Box<dyn std::error::Error>>
{
    let account_id = account("123456789012")?;
    let empty = graph(SnapshotCoverage::Complete, &[], &[])?;
    let observed = evidence(&account_id, Some(ScopeOutcome::Complete), &empty, &[]);
    let snapshot = AccountSnapshot::from_evidence(&observed)?;
    assert_eq!(snapshot.coverage(), AccountCoverage::Complete);
    assert!(snapshot.resources().is_empty());
    assert!(snapshot.edges().is_empty());

    let absent = evidence(&account_id, None, &empty, &[]);
    assert_eq!(
        AccountSnapshot::from_evidence(&absent),
        Err(AccountError::AccountAbsent)
    );
    let absent_snapshot = inventory_assessment::maps::account::project_account_snapshot(
        &account_id,
        None,
        &SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &[],
            edges: &[],
            evidence: &[],
        },
        &[],
    );
    assert_eq!(absent_snapshot, Err(AccountError::AccountAbsent));

    let unknown = evidence(&account_id, Some(ScopeOutcome::Unobserved), &empty, &[]);
    let resolved_unknown = AccountSnapshot::from_evidence(&unknown)?;
    assert_eq!(resolved_unknown.coverage(), AccountCoverage::Unobserved);
    assert!(!resolved_unknown.is_complete());

    let foreign = account("999999999999")?;
    let mismatched = AccountEvidence {
        account: &account_id,
        outcome: Some(AccountOutcome {
            account: &foreign,
            status: ScopeOutcome::Complete,
        }),
        graph: &empty,
        scopes: &[],
    };
    assert_eq!(
        AccountSnapshot::from_evidence(&mismatched),
        Err(AccountError::OutcomeAccountMismatch)
    );
    Ok(())
}

#[test]
fn partial_graph_and_incomplete_child_are_preserved_as_unknown_coverage()
-> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let resources = [key(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "observed",
    )?];
    let edges = [unresolved_edge(
        "123456789012",
        "us-east-1",
        "observed",
        "unverified",
        &["edge-proof"],
    )?];
    let scopes = [(
        scope("123456789012", "us-east-1", "DescribeInstances")?,
        ScopeOutcome::Partial,
    )];
    let partial_graph = graph(SnapshotCoverage::Partial, &resources, &edges)?;
    let input = evidence(
        &account_id,
        Some(ScopeOutcome::Complete),
        &partial_graph,
        &scopes,
    );
    let snapshot = AccountSnapshot::from_evidence(&input)?;
    assert_eq!(snapshot.coverage(), AccountCoverage::Incomplete);
    assert!(!snapshot.is_complete());
    assert_eq!(snapshot.resources(), &[&resources[0]]);
    assert_eq!(snapshot.edges(), &[&edges[0]]);
    assert_eq!(snapshot.child_scopes()[0].1, ScopeOutcome::Partial);

    assert!(matches!(
        graph(SnapshotCoverage::Failed, &[], &[]),
        Err(
            inventory_assessment::maps::graph::GraphError::CoverageUnavailable(
                SnapshotCoverage::Failed
            )
        )
    ));
    let failed_source = SnapshotEvidence {
        coverage: SnapshotCoverage::Failed,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    assert!(matches!(
        inventory_assessment::maps::account::project_account_snapshot(
            &account_id,
            Some(AccountOutcome {
                account: &account_id,
                status: ScopeOutcome::Complete
            }),
            &failed_source,
            &[],
        ),
        Err(AccountError::Graph(
            inventory_assessment::maps::graph::GraphError::CoverageUnavailable(
                SnapshotCoverage::Failed
            )
        ))
    ));
    Ok(())
}

#[test]
fn every_incomplete_child_scope_status_is_preserved() -> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let canonical = graph(SnapshotCoverage::Complete, &[], &[])?;
    for (index, outcome) in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ]
    .into_iter()
    .enumerate()
    {
        let scopes = [(
            scope(
                "123456789012",
                "us-east-1",
                &format!("DescribeResource{index}"),
            )?,
            outcome,
        )];
        let snapshot = AccountSnapshot::from_evidence(&evidence(
            &account_id,
            Some(ScopeOutcome::Complete),
            &canonical,
            &scopes,
        ))?;
        assert_eq!(snapshot.coverage(), AccountCoverage::Incomplete);
        assert_eq!(
            snapshot.child_scopes().first().map(|scope| scope.1),
            Some(outcome)
        );
    }
    Ok(())
}

#[test]
fn an_isolated_observed_resource_is_not_dropped() -> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let resources = [key(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "isolated",
    )?];
    let canonical = graph(SnapshotCoverage::Complete, &resources, &[])?;
    let snapshot = AccountSnapshot::from_evidence(&evidence(
        &account_id,
        Some(ScopeOutcome::Complete),
        &canonical,
        &[],
    ))?;
    assert_eq!(snapshot.resources(), &[&resources[0]]);
    assert!(snapshot.edges().is_empty());
    assert_eq!(snapshot.coverage(), AccountCoverage::Complete);
    Ok(())
}

#[test]
fn ambiguous_candidates_remain_non_authoritative_in_account_view()
-> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let resources = [key(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "source",
    )?];
    let edge = ambiguous_edge(
        "123456789012",
        "us-east-1",
        "source",
        ["candidate-a", "candidate-b"],
        &["ambiguity-proof"],
    )?;
    let edges = [edge];
    let source = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &resources,
        edges: &edges,
        evidence: &[],
    };
    let mut publication = AccountPublication::default();
    publication.replace_from_snapshot(
        &account_id,
        Some(AccountOutcome::new(&account_id, ScopeOutcome::Complete)),
        &source,
        &[],
    )?;
    let view = publication
        .get()
        .ok_or("ambiguous account relation was not published")?;
    assert_eq!(view.edges().len(), 1);
    assert!(
        view.resources()
            .iter()
            .all(|resource| resource.id.as_str() != "candidate-a"
                && resource.id.as_str() != "candidate-b")
    );
    let candidate_a = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "candidate-a",
    )?;
    let candidate_b = endpoint(
        "123456789012",
        "us-east-1",
        "aws::ec2::volume",
        "candidate-b",
    )?;
    let projected = view
        .edges()
        .first()
        .ok_or("ambiguous relation was not retained")?;
    assert_eq!(projected.resolution(), ResolutionStatus::UnverifiedClaim);
    assert_eq!(projected.evidence_keys(), &["ambiguity-proof"]);
    assert!(projected.edge().is_none());
    assert!(matches!(
        projected.claimed_resolution(),
        Resolution::Ambiguous(candidates) if candidates.as_ref() == [candidate_a, candidate_b]
    ));
    Ok(())
}

#[test]
fn identical_resource_ids_in_distinct_accounts_do_not_collide_or_leak()
-> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let resources = [
        key("123456789012", "us-east-1", "aws::ec2::instance", "shared")?,
        key("999999999999", "us-east-1", "aws::ec2::instance", "shared")?,
    ];
    let canonical = graph(SnapshotCoverage::Complete, &resources, &[])?;
    let snapshot = AccountSnapshot::from_evidence(&evidence(
        &account_id,
        Some(ScopeOutcome::Complete),
        &canonical,
        &[],
    ))?;
    assert_eq!(snapshot.resources(), &[&resources[0]]);
    assert_eq!(snapshot.resources()[0].account, account_id);
    Ok(())
}

#[test]
fn account_scope_bound_accepts_exact_limit_rejects_one_over_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let canonical = graph(SnapshotCoverage::Complete, &[], &[])?;
    let scopes = (0..inventory_assessment::maps::account::MAX_ACCOUNT_SCOPES)
        .map(|index| {
            Ok((
                scope(
                    "123456789012",
                    "us-east-1",
                    &format!("DescribeResource{index}"),
                )?,
                ScopeOutcome::Complete,
            ))
        })
        .collect::<Result<Vec<_>, InventoryError>>()?;
    let at_limit = evidence(
        &account_id,
        Some(ScopeOutcome::Complete),
        &canonical,
        &scopes,
    );
    let mut publication = AccountPublication::default();
    publication.replace(&at_limit)?;
    let published = publication
        .get()
        .ok_or("at-limit scope result was not published")?;
    assert_eq!(
        published.child_scopes().len(),
        inventory_assessment::maps::account::MAX_ACCOUNT_SCOPES
    );
    assert_eq!(published.coverage(), AccountCoverage::Complete);

    let mut over_scopes = scopes.clone();
    over_scopes.push((
        scope("123456789012", "us-east-1", "DescribeResourceOver")?,
        ScopeOutcome::Complete,
    ));
    let over_limit = evidence(
        &account_id,
        Some(ScopeOutcome::Complete),
        &canonical,
        &over_scopes,
    );
    assert_eq!(
        publication.replace(&over_limit),
        Err(AccountError::ScopeLimitExceeded {
            actual: inventory_assessment::maps::account::MAX_ACCOUNT_SCOPES + 1,
            limit: inventory_assessment::maps::account::MAX_ACCOUNT_SCOPES,
        })
    );
    assert!(publication.get().is_none());

    let recovered = evidence(
        &account_id,
        Some(ScopeOutcome::Complete),
        &canonical,
        &scopes,
    );
    publication.replace(&recovered)?;
    let next_recovered = publication
        .get()
        .ok_or("at-limit scope recovery was not published")?;
    assert_eq!(
        next_recovered.child_scopes().len(),
        inventory_assessment::maps::account::MAX_ACCOUNT_SCOPES
    );
    assert_eq!(next_recovered.coverage(), AccountCoverage::Complete);
    Ok(())
}
