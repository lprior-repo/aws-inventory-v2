use super::support::*;
use super::*;

#[test]
fn complete_inventory_boundary_uses_live_evidence_for_capacity_totals() -> Result<(), Box<dyn Error>>
{
    let observations = [capacity_observation("cr-boundary", 3, 1)?];
    let entries = [EndpointEvidence::new(
        observations.first().ok_or("missing capacity observation")?,
        &[],
    )];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-boundary")?])],
        &entries,
    )?;
    let references = ReferenceSection::new(Vec::new())?;
    let sweep = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let file = inventory_file(
        &entries,
        &authority,
        &references,
        &sweep,
        catalog.source_digest(),
    )?;
    let complete = CompleteInventory::open(&identity, &catalog, &file, &entries)?;
    let inventory = derive_capacity_inventory_for_inventory(&complete)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("missing inventory-bound EC2 total")?;
    check_eq!(inventory.resources().len(), 1);
    check_eq!(
        inventory.resources().first().map(|resource| resource.key()),
        Some(&key(EC2_KIND, "cr-boundary")?)
    );
    check_eq!(total.observed(), Some(3));
    check_eq!(total.known_resources(), 1);
    check_eq!(total.state(), CapacityTotalState::Complete);
    check!(inventory.is_capacity_complete());
    check_eq!(inventory.unresolved().len(), 0);
    Ok(())
}

#[test]
fn ec2_native_census_deduplicates_supported_capacity_and_ignores_other_kinds()
-> Result<(), Box<dyn Error>> {
    let instances = capacity_observation("cr-1", 3, 1)?;
    check_eq!(instances.key().kind.as_str(), EC2_KIND);
    let duplicate = capacity_observation("cr-1", 3, 1)?;
    let unrelated = observation(
        key(TARGET_KIND, "vpc-unrelated")?,
        &[(101, ValueRef::Text("vpc-unrelated"))],
    )?;
    let observations = [instances, duplicate, unrelated];
    let resolved_instances = observations.first().ok_or("missing EC2 observation")?;
    let mut entries = vec![EndpointEvidence::new(resolved_instances, &[])];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let ec2_scope = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(ec2_scope.as_slice(), vec![key(EC2_KIND, "cr-1")?])],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let instance_endpoint = endpoint(EC2_KIND, "cr-1")?;
    let instance_scope =
        ScopeEvidence::for_empty_target_from_native_census(instance_endpoint, &native, 0)?;
    check_eq!(instance_scope.state(), ScopeState::Complete);
    let scopes = [instance_scope];
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory =
        derive_capacity_inventory_with_census(&observations, &[], &scopes, &census, &snapshot)?;
    check!(!inventory.is_complete());
    check!(!inventory.is_capacity_complete());
    check!(inventory.are_relationships_complete());
    check!(inventory.has_unsupported_scope());
    check_eq!(inventory.resources().len(), 1);
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total_instances = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("missing EC2 capacity total")?;
    check_eq!(total_instances.state(), CapacityTotalState::Partial);
    check_eq!(total_instances.observed(), Some(3));
    check_eq!(total_instances.known_resources(), 1);
    check_eq!(
        inventory
            .coverage()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances)
            .map(|row| row.state()),
        Some(CapacityCoverageState::Partial)
    );
    let target_dpus = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Dpus,
            CapacityMeasure::TargetDpus,
        )
        .ok_or("missing unsupported DPU scope total")?;
    check_eq!(target_dpus.state(), CapacityTotalState::Unsupported);
    check_eq!(target_dpus.observed(), None);
    check_eq!(target_dpus.known_resources(), 0);
    check_eq!(
        inventory
            .coverage()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Dpus)
            .map(|row| row.state()),
        Some(CapacityCoverageState::Unsupported)
    );
    check_eq!(
        inventory
            .total(
                &account,
                &region,
                CapacityUnit::Dpus,
                CapacityMeasure::TargetDpus
            )
            .map(|total| total.state()),
        Some(CapacityTotalState::Unsupported)
    );
    check_eq!(inventory.relationships().len(), 0);
    let report = inventory.report()?;
    check!(!report.is_complete());
    check!(!report.is_capacity_complete());
    check!(report.are_relationships_complete());
    check!(report.has_unsupported_scope());
    check_eq!(report.rows().len(), 4);
    check_eq!(report.resources().len(), 1);
    check!(report.unresolved().is_empty());
    check_eq!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Instances)
            .count(),
        2
    );
    check!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Instances)
            .all(|row| {
                row.state() == CapacityReportState::Partial
                    && row.scope() == CapacityCoverageState::Partial
            })
    );
    check!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Dpus)
            .all(|row| row.state() == CapacityReportState::Unsupported
                && row.scope() == CapacityCoverageState::Unsupported
                && row.observed().is_none())
    );
    check!(
        report
            .rows()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances)
            .is_some_and(|row| row
                .semantics()
                .contains("not interchangeable compute capacity"))
    );
    check_eq!(
        report
            .rows()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances
                && row.measure() == CapacityMeasure::TotalInstances)
            .map(|row| (row.observed(), row.known_resources())),
        Some((Some(3), 1))
    );
    check_eq!(
        report
            .rows()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances
                && row.measure() == CapacityMeasure::AvailableInstances)
            .map(|row| (row.observed(), row.known_resources())),
        Some((Some(1), 1))
    );
    check_eq!(
        report
            .rows()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Dpus
                && row.measure() == CapacityMeasure::TargetDpus)
            .map(|row| (row.observed(), row.known_resources())),
        Some((None, 0))
    );
    check_eq!(
        report
            .rows()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Dpus
                && row.measure() == CapacityMeasure::TargetDpus)
            .map(|row| row.state()),
        Some(CapacityReportState::Unsupported)
    );
    check!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Instances)
            .all(|row| row.resource_count() == 1 && row.unresolved_count() == 0)
    );
    check!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Dpus)
            .all(|row| row.resource_count() == 0 && row.unresolved_count() == 0)
    );
    check_eq!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Dpus)
            .count(),
        2
    );
    Ok(())
}

#[test]
fn native_census_prevents_omitted_capacity_member_from_publishing_complete_totals()
-> Result<(), Box<dyn Error>> {
    let first = capacity_observation("cr-census-a", 7, 4)?;
    let omitted = capacity_observation("cr-census-b", 9, 6)?;
    let observations = [
        capacity_observation("cr-census-a", 7, 4)?,
        capacity_observation("cr-census-b", 9, 6)?,
    ];
    let entries = [
        EndpointEvidence::new(&first, &[]),
        EndpointEvidence::new(&omitted, &[]),
    ];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(
            scope_bytes.as_slice(),
            vec![key(EC2_KIND, "cr-census-a")?, key(EC2_KIND, "cr-census-b")?],
        )],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let partial = derive_capacity_inventory_with_census(
        std::slice::from_ref(&first),
        &[],
        &[],
        &census,
        &snapshot,
    )?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let partial_total = partial
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("missing partial census total")?;
    check_eq!(partial_total.state(), CapacityTotalState::Partial);
    check_eq!(partial_total.observed(), Some(7));
    check!(!partial.is_capacity_complete());
    let partial_report = partial.report()?;
    check!(!partial_report.is_capacity_complete());
    check!(
        partial_report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Instances)
            .all(|row| row.state() == CapacityReportState::Partial)
    );
    check!(partial.unresolved().iter().any(|row| {
        row.resource() == omitted.key()
            && row.reason() == CapacityUnknownReason::IncompleteCapacityCensus
    }));
    let recovered =
        derive_capacity_inventory_with_census(&observations, &[], &[], &census, &snapshot)?;
    check_eq!(
        recovered
            .total(
                &account,
                &region,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| (total.state(), total.observed())),
        Some((CapacityTotalState::Complete, Some(16)))
    );
    check!(recovered.is_capacity_complete());
    let recovered_report = recovered.report()?;
    check!(recovered_report.is_capacity_complete());
    check_eq!(
        recovered_report
            .rows()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances
                && row.measure() == CapacityMeasure::TotalInstances)
            .map(|row| (row.state(), row.observed(), row.known_resources())),
        Some((CapacityReportState::Complete, Some(16), 2))
    );
    Ok(())
}

#[test]
fn native_census_requires_the_projected_payload_to_match_and_recovers_after_rejection()
-> Result<(), Box<dyn Error>> {
    let authoritative = capacity_observation("cr-payload-bound", 7, 4)?;
    let substituted = capacity_observation("cr-payload-bound", 99, 4)?;
    let entries = [EndpointEvidence::new(&authoritative, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![authoritative.key().clone()])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let rejected = derive_capacity_inventory_with_census(
        std::slice::from_ref(&substituted),
        &[],
        &[],
        &census,
        &snapshot,
    )?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = rejected
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("missing payload-mismatch total")?;
    check_eq!(total.state(), CapacityTotalState::Partial);
    check_eq!(total.observed(), Some(99));
    check!(rejected.unresolved().iter().any(|row| {
        row.resource() == authoritative.key()
            && row.reason() == CapacityUnknownReason::IncompleteCapacityCensus
    }));
    let recovered = derive_capacity_inventory_with_census(
        std::slice::from_ref(&authoritative),
        &[],
        &[],
        &census,
        &snapshot,
    )?;
    check_eq!(
        recovered
            .total(
                &account,
                &region,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|item_total| (item_total.state(), item_total.observed())),
        Some((CapacityTotalState::Complete, Some(7)))
    );
    check!(recovered.is_capacity_complete());
    Ok(())
}

#[test]
fn native_operation_census_rejects_a_stale_sweep_identity() -> Result<(), Box<dyn Error>> {
    let resource = capacity_observation("cr-stale-sweep", 5, 2)?;
    let stale_resource = capacity_observation("cr-stale-sweep", 5, 2)?;
    let entries = [EndpointEvidence::new(&resource, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![resource.key().clone()])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse(ACCOUNT)?],
        regions: vec![Region::parse(REGION)?],
        services: vec![ServiceId::parse("ec2")?],
        operations: vec![OperationId::parse("DescribeCapacityReservations")?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse("different-sweep")?,
    })?;
    let stale = SweepSnapshot::new(
        identity,
        vec![ScopeCoverage::new(
            AccountId::parse(ACCOUNT)?,
            Region::parse(REGION)?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeCapacityReservations")?,
            ScopeOutcome::Complete,
        )],
    )?;
    let stale_inventory =
        derive_capacity_inventory_with_census(&[stale_resource], &[], &[], &census, &stale)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    check!(!stale_inventory.is_capacity_complete());
    check_eq!(
        stale_inventory
            .total(
                &account,
                &region,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| total.state()),
        Some(CapacityTotalState::Partial)
    );
    let current = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let current_inventory = derive_capacity_inventory_with_census(
        std::slice::from_ref(&resource),
        &[],
        &[],
        &census,
        &current,
    )?;
    check!(current_inventory.is_capacity_complete());
    check_eq!(
        current_inventory
            .total(
                &account,
                &region,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| total.state()),
        Some(CapacityTotalState::Complete)
    );
    Ok(())
}

#[test]
fn complete_empty_native_census_is_distinct_from_an_unbound_empty_subset()
-> Result<(), Box<dyn Error>> {
    let entries: [EndpointEvidence<'_>; 0] = [];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), Vec::new())];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let complete_empty = derive_capacity_inventory_with_census(&[], &[], &[], &census, &snapshot)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    check_eq!(
        complete_empty
            .total(
                &account,
                &region,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| (total.state(), total.observed(), total.known_resources())),
        Some((CapacityTotalState::Complete, Some(0), 0))
    );
    check!(complete_empty.is_capacity_complete());
    let unbound_empty = derive_capacity_inventory(&[], &[], &[], &snapshot)?;
    check_eq!(
        unbound_empty
            .total(
                &account,
                &region,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| (total.state(), total.observed(), total.known_resources())),
        Some((CapacityTotalState::Partial, None, 0))
    );
    check!(!unbound_empty.is_capacity_complete());
    check!(!unbound_empty.is_complete());
    Ok(())
}

#[test]
fn unrelated_snapshot_operation_does_not_authorize_ec2_capacity_measurements()
-> Result<(), Box<dyn Error>> {
    let observation = capacity_observation("cr-unselected", 11, 6)?;
    let snapshot = SweepSnapshot::new(
        SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![AccountId::parse(ACCOUNT)?],
            regions: vec![Region::parse(REGION)?],
            services: vec![ServiceId::parse("ec2")?],
            operations: vec![OperationId::parse("DescribeInstances")?],
            mode: SweepMode::Full,
            started_at: EpochMillis::new(0)?,
            finished_at: EpochMillis::new(1)?,
            completion: SweepCompletion::Complete,
            sweep_id: ResourceId::parse("other-sweep")?,
        })?,
        vec![ScopeCoverage::new(
            AccountId::parse(ACCOUNT)?,
            Region::parse(REGION)?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            ScopeOutcome::Complete,
        )],
    )?;
    let inventory =
        derive_capacity_inventory(std::slice::from_ref(&observation), &[], &[], &snapshot)?;
    check!(inventory.resources().is_empty());
    check!(inventory.unresolved().iter().any(|row| {
        row.resource() == observation.key()
            && row.reason() == CapacityUnknownReason::UnselectedCapacityScope
    }));
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("unobserved EC2 total missing")?;
    check_eq!(total.state(), CapacityTotalState::Unobserved);
    check_eq!(total.observed(), None);
    check!(!inventory.is_complete());
    Ok(())
}

#[test]
fn unsupported_athena_observation_remains_unknown_and_blocks_full_completion()
-> Result<(), Box<dyn Error>> {
    let athena = observation(key(ATHENA_KIND, "athena-capacity")?, &[])?;
    let entries: [EndpointEvidence<'_>; 0] = [];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), Vec::new())];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory = derive_capacity_inventory_with_census(
        std::slice::from_ref(&athena),
        &[],
        &[],
        &census,
        &snapshot,
    )?;
    check!(!inventory.is_complete());
    check!(inventory.is_capacity_complete());
    let unresolved = inventory
        .unresolved()
        .first()
        .ok_or("unsupported DPU observation was dropped")?;
    check_eq!(
        unresolved.reason(),
        CapacityUnknownReason::UnsupportedCapacityKind
    );
    check_eq!(unresolved.unit(), Some(CapacityUnit::Dpus));
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let dpu_total = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Dpus,
            CapacityMeasure::TargetDpus,
        )
        .ok_or("unsupported DPU total was dropped")?;
    check_eq!(dpu_total.state(), CapacityTotalState::Unsupported);
    check_eq!(dpu_total.observed(), None);
    let report = inventory.report()?;
    check!(!report.is_complete());
    check!(report.has_unsupported_scope());
    check!(
        report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Dpus)
            .all(|row| row.observed().is_none()
                && row.state() == CapacityReportState::Unsupported
                && row.unresolved_count() == 1)
    );
    Ok(())
}

#[test]
fn ec2_reservation_count_overflow_is_not_published_as_a_number() -> Result<(), Box<dyn Error>> {
    let first = capacity_observation("cr-large-a", i64::MAX, 2)?;
    let second = capacity_observation("cr-large-b", i64::MAX, 3)?;
    let third = capacity_observation("cr-next", 2, 4)?;
    let observations = [
        capacity_observation("cr-large-a", i64::MAX, 2)?,
        capacity_observation("cr-large-b", i64::MAX, 3)?,
        capacity_observation("cr-next", 2, 4)?,
    ];
    let mut entries = vec![
        EndpointEvidence::new(&first, &[]),
        EndpointEvidence::new(&second, &[]),
        EndpointEvidence::new(&third, &[]),
    ];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(
            scope_bytes.as_slice(),
            vec![
                key(EC2_KIND, "cr-large-a")?,
                key(EC2_KIND, "cr-large-b")?,
                key(EC2_KIND, "cr-next")?,
            ],
        )],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let scopes = [
        ScopeEvidence::for_empty_target_from_native_census(
            endpoint(EC2_KIND, "cr-large-a")?,
            &native,
            0,
        )?,
        ScopeEvidence::for_empty_target_from_native_census(
            endpoint(EC2_KIND, "cr-large-b")?,
            &native,
            0,
        )?,
        ScopeEvidence::for_empty_target_from_native_census(
            endpoint(EC2_KIND, "cr-next")?,
            &native,
            0,
        )?,
    ];
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory =
        derive_capacity_inventory_with_census(&observations, &[], &scopes, &census, &snapshot)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let total = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("overflowing EC2 total missing")?;
    check_eq!(total.state(), CapacityTotalState::Overflow);
    check_eq!(total.observed(), None);
    let available = inventory
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::AvailableInstances,
        )
        .ok_or("non-overflowing EC2 total missing")?;
    check_eq!(available.state(), CapacityTotalState::Complete);
    check_eq!(available.observed(), Some(9));
    Ok(())
}

#[test]
fn incomplete_and_missing_capacity_coverage_never_publish_complete_totals()
-> Result<(), Box<dyn Error>> {
    let resource = capacity_observation("cr-partial", 7, 3)?;
    let observations = [capacity_observation("cr-partial", 7, 3)?];
    let entries = [EndpointEvidence::new(&resource, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-partial")?])];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let scoped = ScopeEvidence::for_empty_target_from_native_census(
        endpoint(EC2_KIND, "cr-partial")?,
        &native,
        0,
    )?;
    let edge_scopes = [scoped];
    let partial_snapshot = sweep_snapshot(SweepCompletion::Incomplete, ScopeOutcome::Partial)?;
    let partial = derive_capacity_inventory_with_census(
        &observations,
        &[],
        &edge_scopes,
        &census,
        &partial_snapshot,
    )?;
    check!(!partial.is_complete());
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let partial_total = partial
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("missing partial instance total")?;
    check_eq!(partial_total.state(), CapacityTotalState::Partial);
    check_eq!(partial_total.observed(), Some(7));
    check_eq!(
        partial
            .coverage()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances)
            .map(|row| row.state()),
        Some(CapacityCoverageState::Partial)
    );
    let unobserved_snapshot =
        sweep_snapshot(SweepCompletion::Incomplete, ScopeOutcome::Unobserved)?;
    let unobserved = derive_capacity_inventory_with_census(
        &observations,
        &[],
        &edge_scopes,
        &census,
        &unobserved_snapshot,
    )?;
    check!(!unobserved.is_complete());
    let unobserved_total = unobserved
        .total(
            &account,
            &region,
            CapacityUnit::Instances,
            CapacityMeasure::TotalInstances,
        )
        .ok_or("missing unobserved instance total")?;
    check_eq!(unobserved_total.state(), CapacityTotalState::Unobserved);
    check_eq!(unobserved_total.observed(), None);
    check_eq!(
        unobserved
            .coverage()
            .iter()
            .find(|row| row.unit() == CapacityUnit::Instances)
            .map(|row| row.state()),
        Some(CapacityCoverageState::Unobserved)
    );
    let report = partial.report()?;
    check!(!report.is_complete());
    let partial_row = report
        .rows()
        .iter()
        .find(|row| {
            row.unit() == CapacityUnit::Instances
                && row.measure() == CapacityMeasure::TotalInstances
        })
        .ok_or("missing partial report row")?;
    check_eq!(partial_row.state(), CapacityReportState::Partial);
    check_eq!(partial_row.observed(), Some(7));
    let unobserved_report = unobserved.report()?;
    check!(!unobserved_report.is_complete());
    check!(
        unobserved_report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Instances)
            .all(|row| row.observed().is_none() && row.state() == CapacityReportState::Unobserved)
    );
    Ok(())
}
