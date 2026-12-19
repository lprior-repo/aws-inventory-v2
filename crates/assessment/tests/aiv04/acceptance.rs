use super::*;

#[test]
fn complete_snapshot_projects_account_resources_edges_and_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let account_id = account("123456789012")?;
    let resources = [
        key("123456789012", "us-west-2", "aws::ec2::instance", "same-id")?,
        key("123456789012", "us-east-1", "aws::ec2::instance", "same-id")?,
        key("999999999999", "us-west-2", "aws::ec2::instance", "same-id")?,
        key("123456789012", "us-east-1", "aws::ec2::volume", "disk")?,
        key("999999999999", "us-east-1", "aws::ec2::volume", "remote")?,
    ];
    let edges = [
        unresolved_edge(
            "123456789012",
            "us-west-2",
            "same-id",
            "missing",
            &["local-edge-proof"],
        )?,
        resolved_edge(
            "123456789012",
            "us-west-2",
            "same-id",
            "999999999999",
            "us-east-1",
            "remote",
            &["cross-account-proof"],
        )?,
        unresolved_edge(
            "999999999999",
            "us-west-2",
            "same-id",
            "other",
            &["foreign-proof"],
        )?,
    ];
    let scopes = [
        (
            scope("123456789012", "us-west-2", "DescribeInstances")?,
            ScopeOutcome::Partial,
        ),
        (
            scope("123456789012", "us-east-1", "DescribeInstances")?,
            ScopeOutcome::Complete,
        ),
        (
            ScopeKey::new(
                account_id.clone(),
                Region::parse("global")?,
                ServiceId::parse("iam")?,
                OperationId::parse("ListUsers")?,
                None,
            )?,
            ScopeOutcome::Inaccessible,
        ),
        (
            scope("123456789012", "us-west-2", "DescribeVolumes")?,
            ScopeOutcome::Unsupported,
        ),
        (
            scope("999999999999", "us-west-2", "DescribeInstances")?,
            ScopeOutcome::Failed,
        ),
    ];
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
        &scopes,
    )?;
    let snapshot = publication
        .get()
        .ok_or("complete account snapshot was not published")?;

    assert_account_membership(snapshot, &account_id);
    assert_account_resources(snapshot);
    assert_eq!(snapshot.edges().len(), 2);
    assert!(
        snapshot
            .edges()
            .iter()
            .all(|edge| edge.from().account() == "123456789012")
    );
    let cross = snapshot
        .edges()
        .iter()
        .find(|edge| edge.target().account() == "999999999999")
        .ok_or("cross-account relation was dropped")?;
    assert_eq!(cross.relation(), "attaches");
    assert_eq!(cross.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(cross.evidence_keys(), &["cross-account-proof"]);
    let unresolved = snapshot
        .edges()
        .iter()
        .find(|edge| matches!(edge.resolution(), ResolutionStatus::Unresolved))
        .ok_or("unresolved relation was dropped")?;
    assert_eq!(unresolved.evidence_keys(), &["local-edge-proof"]);
    let expected_scopes = [
        (
            ScopeKey::new(
                account_id.clone(),
                Region::parse("global")?,
                ServiceId::parse("iam")?,
                OperationId::parse("ListUsers")?,
                None,
            )?,
            ScopeOutcome::Inaccessible,
        ),
        (
            ScopeKey::new(
                account_id.clone(),
                Region::parse("us-east-1")?,
                ServiceId::parse("ec2")?,
                OperationId::parse("DescribeInstances")?,
                None,
            )?,
            ScopeOutcome::Complete,
        ),
        (
            ScopeKey::new(
                account_id.clone(),
                Region::parse("us-west-2")?,
                ServiceId::parse("ec2")?,
                OperationId::parse("DescribeInstances")?,
                None,
            )?,
            ScopeOutcome::Partial,
        ),
        (
            ScopeKey::new(
                account_id.clone(),
                Region::parse("us-west-2")?,
                ServiceId::parse("ec2")?,
                OperationId::parse("DescribeVolumes")?,
                None,
            )?,
            ScopeOutcome::Unsupported,
        ),
    ];
    let actual_scopes: Vec<_> = snapshot
        .child_scopes()
        .iter()
        .map(|(key, outcome)| ((*key).clone(), *outcome))
        .collect();
    assert_eq!(actual_scopes, expected_scopes);
    assert_eq!(snapshot.child_scopes().len(), 4);
    Ok(())
}

fn assert_account_membership(snapshot: &AccountSnapshot<'_>, account_id: &AccountId) {
    assert_eq!(snapshot.account(), account_id);
    assert_eq!(snapshot.coverage(), AccountCoverage::Incomplete);
    assert!(
        snapshot
            .resources()
            .iter()
            .all(|resource| resource.account.as_str() == account_id.as_str())
    );
}

fn assert_account_resources(snapshot: &AccountSnapshot<'_>) {
    assert_eq!(snapshot.resources().len(), 3);
    assert_eq!(
        snapshot
            .resources()
            .iter()
            .filter(|resource| resource.id.as_str() == "same-id")
            .count(),
        2
    );
    assert!(snapshot.resources().iter().any(
        |resource| resource.id.as_str() == "same-id" && resource.region.as_str() == "us-east-1"
    ));
    assert!(snapshot.resources().iter().any(
        |resource| resource.id.as_str() == "same-id" && resource.region.as_str() == "us-west-2"
    ));
    assert!(
        snapshot
            .resources()
            .iter()
            .any(|resource| resource.id.as_str() == "disk")
    );
}
