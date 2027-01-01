use super::*;
use inventory_assessment::snapshot::s18::{CompleteInventory, InventoryMembership};
use inventory_core::catalog::runtime::RuntimeCatalog;

pub(crate) fn catalog_scope_sweep_bytes(
    end: i64,
    catalog: &RuntimeCatalog<'_>,
    kind: &Kind,
) -> TestResult<Vec<u8>> {
    let regions = [Region::parse("us-east-1")?];
    catalog_scope_sweep_bytes_for_regions(end, catalog, kind, &regions)
}

pub(crate) fn catalog_scope_sweep_bytes_for_regions(
    end: i64,
    catalog: &RuntimeCatalog<'_>,
    kind: &Kind,
    regions: &[Region],
) -> TestResult<Vec<u8>> {
    catalog_scope_sweep_bytes_with_completion(
        end,
        SweepCompletion::Complete,
        catalog,
        kind,
        regions,
    )
}

pub(crate) fn catalog_scope_sweep_bytes_with_completion(
    end: i64,
    completion: SweepCompletion,
    catalog: &RuntimeCatalog<'_>,
    kind: &Kind,
    regions: &[Region],
) -> TestResult<Vec<u8>> {
    let sources = catalog_enumeration_sources(catalog, kind)?;
    let mut services = sources
        .iter()
        .map(|source| source.0.clone())
        .collect::<Vec<_>>();
    services.sort_unstable();
    services.dedup();
    let mut operations = sources
        .iter()
        .map(|source| source.1.clone())
        .collect::<Vec<_>>();
    operations.sort_unstable();
    operations.dedup();
    let resolved_regions = canonical_regions(regions)?;
    let scope_count = resolved_regions
        .len()
        .checked_mul(services.len())
        .and_then(|count| count.checked_mul(operations.len()))
        .filter(|count| *count <= inventory_assessment::snapshot::s02::MAX_SWEEP_COVERAGE)
        .ok_or("catalog sweep exceeds the bounded coverage fixture")?;
    let account = AccountId::parse("123456789012")?;
    let mut coverage = Vec::new();
    coverage.try_reserve_exact(scope_count)?;
    for region in &resolved_regions {
        for service in &services {
            for operation in &operations {
                coverage.push(ScopeCoverage::new(
                    account.clone(),
                    region.clone(),
                    service.clone(),
                    operation.clone(),
                    ScopeOutcome::Complete,
                ));
            }
        }
    }
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account],
        regions: resolved_regions,
        services,
        operations,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(end)?,
        completion,
        sweep_id: ResourceId::parse("miss2")?,
    })?;
    Ok(SweepSnapshot::new(identity, coverage)?.to_bytes()?)
}

fn catalog_enumeration_sources(
    catalog: &RuntimeCatalog<'_>,
    kind: &Kind,
) -> TestResult<Vec<(InventoryServiceId, OperationId)>> {
    use inventory_core::catalog::runtime::{Emission, PlanPurpose, PlanScope};

    let mut sources = Vec::new();
    for plan in catalog.plans() {
        if !matches!(plan.purpose(), PlanPurpose::Enumeration)
            || plan.scope() != PlanScope::Region
            || plan.effective_emission(None) != Emission::EmitMetadata
            || plan
                .branches()
                .iter()
                .any(|branch| plan.effective_emission(Some(branch)) != Emission::EmitMetadata)
            || !plan
                .resource_emissions()
                .iter()
                .any(|emission| emission.emits_kind(kind))
        {
            continue;
        }
        let source = (
            InventoryServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
        );
        if !sources.contains(&source) {
            sources.try_reserve(1)?;
            sources.push(source);
        }
    }
    if sources.is_empty() {
        return Err("catalog has no supported enumerator for requested kind".into());
    }
    Ok(sources)
}

fn canonical_regions(regions: &[Region]) -> TestResult<Vec<Region>> {
    if regions.is_empty() || regions.len() > inventory_assessment::snapshot::s02::MAX_SWEEP_REGIONS
    {
        return Err("catalog sweep region fixture is empty or exceeds its bound".into());
    }
    let mut canonical = regions.to_vec();
    canonical.sort_unstable();
    canonical.dedup();
    Ok(canonical)
}

pub(crate) fn catalog_instance_key(
    id: &str,
    account: &str,
    region: &str,
) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

pub(crate) fn scoped_sweep_bytes(
    end: i64,
    completion: SweepCompletion,
    mode: SweepMode,
    operation: &str,
    outcome: ScopeOutcome,
) -> TestResult<Vec<u8>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let service = InventoryServiceId::parse("ec2")?;
    let parsed_operation = OperationId::parse(operation)?;
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: vec![region.clone()],
        services: vec![service.clone()],
        operations: vec![parsed_operation.clone()],
        mode,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(end)?,
        completion,
        sweep_id: ResourceId::parse("miss2")?,
    })?;
    let coverage = ScopeCoverage::new(account, region, service, parsed_operation, outcome);
    Ok(SweepSnapshot::new(identity, vec![coverage])?.to_bytes()?)
}

#[test]
fn complete_catalog_scope_proves_absence_only_for_its_account_and_region() -> TestResult {
    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &runtime_catalog);
    let source = catalog_observation_in_region("i-source", "us-east-1")?;
    let target = catalog_observation_in_region("i-target", "us-east-1")?;
    let evidence = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let exact_scope = catalog_instance_key("i-missing", "123456789012", "us-east-1")?;
    let mut payloads =
        catalog_typed_payloads(&runtime_catalog, 205, SweepCompletion::Complete, None)?;
    *payloads.get_mut(1).ok_or("missing sweep payload")? =
        catalog_scope_sweep_bytes(205, &runtime_catalog, &exact_scope.kind)?;
    let (file, _) = seal_payloads(payloads)?;
    let inventory = CompleteInventory::open(&identity, &runtime_catalog, &file, &evidence)?;
    assert!(inventory.has_complete_enumeration(
        &exact_scope.account,
        &exact_scope.region,
        &exact_scope.kind,
    ));
    assert_eq!(inventory.sweep_finished_at(), EpochMillis::new(205)?);
    assert_eq!(
        inventory.membership(&exact_scope),
        InventoryMembership::Absent
    );

    let other_account = catalog_instance_key("i-missing", "210987654321", "us-east-1")?;
    assert_eq!(
        inventory.membership(&other_account),
        InventoryMembership::Unobserved
    );
    let other_region = catalog_instance_key("i-missing", "123456789012", "us-west-2")?;
    assert_eq!(
        inventory.membership(&other_region),
        InventoryMembership::Unobserved
    );
    let unrelated_kind = fixture_key("i-missing")?;
    assert_eq!(
        inventory.membership(&unrelated_kind),
        InventoryMembership::Unobserved
    );
    let subnet = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Subnet")?,
        id: ResourceId::parse("subnet-0123456789abcdef0")?,
    };
    assert_eq!(
        inventory.membership(&subnet),
        InventoryMembership::Unobserved
    );
    Ok(())
}

#[test]
fn selected_failed_or_other_enumeration_keeps_absence_unobserved() -> TestResult {
    let catalog_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let runtime_catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &runtime_catalog);
    let source = catalog_observation_in_region("i-source", "us-east-1")?;
    let target = catalog_observation_in_region("i-target", "us-east-1")?;
    let evidence = [
        EndpointEvidence::unknown_context(&source),
        EndpointEvidence::unknown_context(&target),
    ];
    let exact_scope = catalog_instance_key("i-missing", "123456789012", "us-east-1")?;

    for (end, completion, mode, operation, outcome) in [
        (
            206,
            SweepCompletion::Complete,
            SweepMode::Selected,
            "DescribeInstances",
            ScopeOutcome::Complete,
        ),
        (
            207,
            SweepCompletion::Complete,
            SweepMode::Full,
            "DescribeSubnets",
            ScopeOutcome::Complete,
        ),
        (
            208,
            SweepCompletion::Incomplete,
            SweepMode::Full,
            "DescribeInstances",
            ScopeOutcome::Failed,
        ),
    ] {
        let mut payloads = catalog_typed_payloads(&runtime_catalog, end, completion, None)?;
        if completion == SweepCompletion::Complete {
            *payloads.get_mut(1).ok_or("missing sweep payload")? =
                scoped_sweep_bytes(end, completion, mode, operation, outcome)?;
        }
        let (file, _) = seal_payloads(payloads)?;
        let inventory = CompleteInventory::open(&identity, &runtime_catalog, &file, &evidence)?;
        assert!(!inventory.has_complete_enumeration(
            &exact_scope.account,
            &exact_scope.region,
            &exact_scope.kind,
        ));
        assert_eq!(
            inventory.membership(&exact_scope),
            InventoryMembership::Unobserved
        );
    }
    Ok(())
}
