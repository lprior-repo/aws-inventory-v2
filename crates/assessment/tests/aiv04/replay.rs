use super::*;

#[test]
fn adverse_call_after_success_publishes_no_stale_account_and_recovery_is_fresh()
-> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let resource = [key(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "good",
    )?];
    let complete_source = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &resource,
        edges: &[],
        evidence: &[],
    };
    let outcome = Some(AccountOutcome::new(&account_id, ScopeOutcome::Complete));
    let mut publication = AccountPublication::default();
    publication.replace_from_snapshot(&account_id, outcome, &complete_source, &[])?;
    assert_eq!(
        publication.get().map(AccountSnapshot::coverage),
        Some(AccountCoverage::Complete)
    );

    let partial_source = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &resource,
        edges: &[],
        evidence: &[],
    };
    let partial = Some(AccountOutcome::new(&account_id, ScopeOutcome::Complete));
    publication.replace_from_snapshot(&account_id, partial, &partial_source, &[])?;
    let incomplete = publication
        .get()
        .ok_or("incomplete account evidence should remain visible")?;
    assert_eq!(incomplete.coverage(), AccountCoverage::Incomplete);
    assert_eq!(incomplete.resources(), &[&resource[0]]);

    let failed_source = SnapshotEvidence {
        coverage: SnapshotCoverage::Failed,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    let failed = publication.replace_from_snapshot(&account_id, outcome, &failed_source, &[]);
    assert!(matches!(
        failed,
        Err(AccountError::Graph(
            inventory_assessment::maps::graph::GraphError::CoverageUnavailable(
                SnapshotCoverage::Failed
            )
        ))
    ));
    assert!(publication.get().is_none());

    let recovered_source = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    publication.replace_from_snapshot(&account_id, outcome, &recovered_source, &[])?;
    let current = publication
        .get()
        .ok_or("fresh empty result was not published")?;
    assert_eq!(current.coverage(), AccountCoverage::Complete);
    assert!(current.resources().is_empty());
    assert!(current.edges().is_empty());
    Ok(())
}
