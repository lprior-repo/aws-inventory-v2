use super::*;

fn multi_region_sweep(
    history: &TagHistory<'_>,
    sweep_id: &str,
    failed_region: &Region,
) -> TestResult<Vec<u8>> {
    let resource = history.resource();
    let account = resource.account.clone();
    let home = resource.region.clone();
    let other = if home == Region::parse("us-east-1")? {
        Region::parse("us-west-2")?
    } else {
        Region::parse("us-east-1")?
    };
    let service_a = ServiceId::parse("ec2")?;
    let service_b = ServiceId::parse("s3")?;
    let operation_a = OperationId::parse("DescribeInstances")?;
    let operation_b = OperationId::parse("ListBuckets")?;
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: vec![home.clone(), other.clone()],
        services: vec![service_a.clone(), service_b.clone()],
        operations: vec![operation_a.clone(), operation_b.clone()],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(30)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse(sweep_id)?,
    })?;
    let mut coverage = Vec::new();
    for region in [&home, &other] {
        for service in [&service_a, &service_b] {
            for operation in [&operation_a, &operation_b] {
                let outcome = if region == failed_region {
                    ScopeOutcome::Failed
                } else {
                    ScopeOutcome::Complete
                };
                coverage.push(ScopeCoverage::new(
                    account.clone(),
                    region.clone(),
                    service.clone(),
                    operation.clone(),
                    outcome,
                ));
            }
        }
    }
    Ok(SweepSnapshot::new(identity, coverage)?.to_bytes()?)
}

#[test]
fn local_region_completeness_is_independent_of_overall_sweep_completion() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        30,
        Some(30),
        &[("team", "listing")],
    )?;
    let remote = Region::parse("us-west-2")?;
    let complete_local = multi_region_sweep(&listing, "scope-local-complete", &remote)?;
    let accepted = snapshot_file_with_sweep(std::slice::from_ref(&listing), complete_local)?;
    check_eq!(
        read_snapshot(&accepted)?.sweep_id().as_str(),
        "scope-local-complete"
    );

    let incomplete_global = sweep_record_with_outcome(
        &listing,
        "scope-incomplete-global",
        30,
        "ec2",
        "DescribeInstances",
        ScopeOutcome::Complete,
        SweepCompletion::Incomplete,
    )?;
    let resolved_accepted =
        snapshot_file_with_sweep(std::slice::from_ref(&listing), incomplete_global)?;
    check_eq!(
        read_snapshot(&resolved_accepted)?.sweep_id().as_str(),
        "scope-incomplete-global",
    );

    let failed_tuple = sweep_record_with_failed_tuple(&listing, "scope-failed-tuple", 30)?;
    let rejected = snapshot_file_with_sweep(std::slice::from_ref(&listing), failed_tuple)?;
    check!(matches!(
        read_snapshot(&rejected),
        Err(SnapshotError::Payload(FrameValidationError::InvalidPayload))
    ));

    let foreign = AccountId::parse("210987654321")?;
    let foreign_sweep = sweep_record_for_account(&listing, "scope-foreign", 30, foreign)?;
    let resolved_rejected =
        snapshot_file_with_sweep(std::slice::from_ref(&listing), foreign_sweep)?;
    check!(matches!(
        read_snapshot(&resolved_rejected),
        Err(SnapshotError::Payload(FrameValidationError::InvalidPayload))
    ));

    let remote_resource = ResourceKey {
        region: remote.clone(),
        ..resource
    };
    let remote_listing = history(
        &remote_resource,
        TagCoverage::Complete,
        TagSource::Inline,
        30,
        Some(30),
        &[("team", "listing")],
    )?;
    let failed_local = multi_region_sweep(&remote_listing, "scope-local-failed", &remote)?;
    let resolved_rejected =
        snapshot_file_with_sweep(std::slice::from_ref(&remote_listing), failed_local)?;
    check!(matches!(
        read_snapshot(&resolved_rejected),
        Err(SnapshotError::Payload(FrameValidationError::InvalidPayload))
    ));
    Ok(())
}

#[test]
fn other_invalid_scope_axes_do_not_poison_valid_open() -> TestResult {
    let resource = resource()?;
    let listing = history(
        &resource,
        TagCoverage::Complete,
        TagSource::Inline,
        30,
        Some(30),
        &[("team", "listing")],
    )?;
    let valid = snapshot_file_from_history(&listing, "scope-valid")?;
    check_eq!(read_snapshot(&valid)?.sweep_id().as_str(), "scope-valid");

    for (outcome, id) in [
        (ScopeOutcome::Partial, "scope-partial"),
        (ScopeOutcome::Failed, "scope-failed"),
    ] {
        let sweep = sweep_record_with_outcome(
            &listing,
            id,
            30,
            "ec2",
            "DescribeInstances",
            outcome,
            SweepCompletion::Incomplete,
        )?;
        let invalid = snapshot_file_with_sweep(std::slice::from_ref(&listing), sweep)?;
        check!(matches!(
            read_snapshot(&invalid),
            Err(SnapshotError::Payload(FrameValidationError::InvalidPayload))
        ));
        check_eq!(read_snapshot(&valid)?.sweep_id().as_str(), "scope-valid");
    }
    Ok(())
}
