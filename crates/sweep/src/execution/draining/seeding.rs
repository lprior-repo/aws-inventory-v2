use super::*;
use inventory_core::catalog::runtime::ExecutionBranch;
pub(in crate::execution) async fn seed_enumerations(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    regions: &[Region],
) -> Result<u64, SweepError> {
    let work = enumeration_work(context, sweep, regions)?;
    let scheduled = work
        .iter()
        .filter(|work| !work.is_region_unavailable())
        .count();
    let count = u64::try_from(scheduled)
        .map_err(|_| SweepError::Operation("root scope count exceeds progress range"))?;
    context.store.seed_works(&work).await?;
    Ok(count)
}

fn enumeration_work(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    regions: &[Region],
) -> Result<Vec<WorkSpec>, SweepError> {
    let mut work = Vec::new();
    let standalone = context.page_slots.is_none();
    let aws_endpoint = context.bootstrap.config.endpoint.is_none();
    for plan in context
        .bootstrap
        .catalog
        .plans()
        .iter()
        .filter(|plan| matches!(plan.purpose(), PlanPurpose::Enumeration))
    {
        let start = work.len();
        append_plan_work(
            &context.account,
            context.bootstrap.home,
            sweep,
            plan,
            regions,
            &mut work,
        )?;
        for root in work.iter_mut().skip(start) {
            if aws_endpoint {
                mark_work_availability(root, plan)?;
            }
            if standalone
                && !root.is_region_unavailable()
                && starts_serial_chain(plan, root.scope().branch(), &context.consumers)
            {
                root.prioritize_cold_start();
            }
        }
    }
    Ok(work)
}
fn mark_work_availability(work: &mut WorkSpec, plan: &CallablePlan<'_>) -> Result<(), SweepError> {
    super::super::availability::mark(work, plan);
    if work.is_region_unavailable() {
        return Ok(());
    }
    let owner_service = plan
        .branches()
        .iter()
        .find(|branch| Some(branch.discriminator.as_str()) == work.scope().branch())
        .and_then(|branch| branch.owner_service.as_deref());
    let Some(owner_service) = owner_service else {
        return Ok(());
    };
    let scope = work.scope();
    let owner_scope = ScopeKey::new(
        scope.account().clone(),
        scope.region().clone(),
        ServiceId::parse(owner_service).map_err(SweepError::from)?,
        scope.operation().clone(),
        scope.parent().cloned(),
    )
    .map_err(SweepError::from)?;
    if super::super::availability::unavailable_pair(&owner_scope) {
        work.mark_region_unavailable();
    }
    Ok(())
}

pub(in crate::execution) const MAX_ROOT_SCOPES: usize = 100_000;

pub(in crate::execution) fn append_plan_work(
    account: &AccountId,
    home: &RegionId,
    sweep: &SweepId,
    plan: &CallablePlan<'_>,
    regions: &[Region],
    work: &mut Vec<WorkSpec>,
) -> Result<(), SweepError> {
    for branch in plan
        .branches()
        .iter()
        .map(Some)
        .chain(std::iter::once(None).filter(|_| plan.branches().is_empty()))
    {
        append_branch(account, home, sweep, plan, regions, branch, work)?;
    }
    Ok(())
}

fn append_branch(
    account: &AccountId,
    home: &RegionId,
    sweep: &SweepId,
    plan: &CallablePlan<'_>,
    regions: &[Region],
    branch: Option<&ExecutionBranch>,
    work: &mut Vec<WorkSpec>,
) -> Result<(), SweepError> {
    if input::requires_parent_branch(plan, branch) {
        return Ok(());
    }
    let scope = branch.map_or(plan.scope(), |branch| branch.scope);
    for region in plan_regions(scope, regions, home) {
        if work.len() >= MAX_ROOT_SCOPES {
            return Err(SweepError::Operation(
                "root enumeration scope count exceeds bound",
            ));
        }
        let (scope, bindings) = root_input(account, home, plan, branch, region.scope)?;
        work.try_reserve(1)?;
        work.push(WorkSpec::new(sweep.clone(), scope, None, bindings)?);
    }
    Ok(())
}

// Start producers early so dependent calls can overlap independent work.
// The explicit leaf hint is a scheduling hypothesis from the saved sweeps:
// this paged operation finished last in four of five full-account attempts.
fn starts_serial_chain(
    plan: &CallablePlan<'_>,
    branch: Option<&str>,
    index: &page::consumer_index::ConsumerIndex<'_, '_>,
) -> bool {
    let service = plan.service_name();
    let operation = plan.operation_name();
    (service == "ec2"
        && operation == "DescribeReplaceRootVolumeTasks"
        && !plan.pagination().tokens.is_empty())
        || index
            .stage_id(service, operation, branch)
            .is_some_and(|stage| !index.dependents(stage).is_empty())
}

fn root_input(
    account: &AccountId,
    home: &RegionId,
    plan: &CallablePlan<'_>,
    branch: Option<&ExecutionBranch>,
    region: Region,
) -> Result<(ScopeKey, Vec<u8>), SweepError> {
    let mut scope = scope_key(plan, account, region)?;
    if let Some(branch) = branch {
        scope = scope.with_branch(branch.discriminator.clone())?;
    }
    let request_region =
        super::super::routing::request_region(plan, scope.region(), home, scope.branch())?;
    let request_region = Region::Regional(request_region);
    let bindings = input::root_bindings_branch(plan, branch, Some(account), Some(&request_region))?
        .into_bytes();
    Ok((scope, bindings))
}

pub(in crate::execution) struct PlannedRegion {
    pub(in crate::execution) scope: Region,
    #[cfg(test)]
    pub(in crate::execution) request: Region,
}

#[cfg(test)]
fn planned_region(scope: Region, request: Region) -> PlannedRegion {
    PlannedRegion { scope, request }
}
#[cfg(not(test))]
fn planned_region(scope: Region, _request: Region) -> PlannedRegion {
    PlannedRegion { scope }
}

pub(in crate::execution) fn plan_regions(
    scope: PlanScope,
    regions: &[Region],
    home: &RegionId,
) -> Vec<PlannedRegion> {
    match scope {
        PlanScope::Region => regions
            .iter()
            .cloned()
            .map(|region| planned_region(region.clone(), region))
            .collect(),
        PlanScope::Account => vec![planned_region(
            Region::Global,
            Region::Regional(home.clone()),
        )],
        PlanScope::HomeRegion => vec![planned_region(
            Region::Regional(home.clone()),
            Region::Regional(home.clone()),
        )],
    }
}

pub(in crate::execution) fn scope_key(
    plan: &CallablePlan<'_>,
    account: &AccountId,
    region: Region,
) -> Result<ScopeKey, SweepError> {
    let service = ServiceId::parse(plan.service_name()).map_err(SweepError::from)?;
    let operation = OperationId::parse(plan.operation_name()).map_err(SweepError::from)?;
    ScopeKey::new(account.clone(), region, service, operation, None).map_err(SweepError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::execution::test_transport::{Resources, TestResult};
    use inventory_engine::inventory::SchemaRegistry;

    fn cold_catalog() -> TestResult<Vec<u8>> {
        let operations = [
            "DescribeVpcs",
            "GetVpcResourcesBlockingEncryptionEnforcement",
            "DescribeReplaceRootVolumeTasks",
            "DescribeCoipPools",
        ];
        let bytes = crate::execution::test_catalog::compile(
            "ec2",
            "2016-11-15",
            &operations,
            None,
            |_, _| Ok(()),
        )?;
        Ok(bytes)
    }

    #[test]
    fn cold_starts_include_dependency_producers_and_paged_tail() -> TestResult {
        let bytes = cold_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = page::consumer_index::ConsumerIndex::build(&catalog)?;
        for (operation, early) in [
            ("DescribeVpcs", true),
            ("DescribeReplaceRootVolumeTasks", true),
            ("DescribeCoipPools", false),
        ] {
            let plan = catalog.lookup("ec2", operation).ok_or(operation)?;
            assert_eq!(
                starts_serial_chain(plan, None, &index),
                early,
                "{operation}"
            );
        }
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn only_standalone_seeds_prioritize_producers_and_paged_tail() -> TestResult {
        let bytes = cold_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let resources = Resources::new("us-east-1").await?;
        let progress = crate::control::Progress::new(None);
        let slots = shared::PageSlots::new(4);
        let regions = [Region::parse("us-east-1")?];
        for (name, pages, expected) in [("standalone", None, 2_i64), ("shared", Some(&slots), 0)] {
            // Each mode must start with a fresh queue and no active sweep.
            let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
            let (database, store) = crate::test_store::create(registry).await?;
            let pool = crate::test_store::reader(&database).await?;
            let mut context = resources.runtime(&catalog, &store, &progress)?;
            context.page_slots = pages;
            let sweep = SweepId::new(name.to_owned())?;
            assert_eq!(seed_enumerations(&context, &sweep, &regions).await?, 3);
            let priority_count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND early_start",
            )
            .bind(name)
            .fetch_one(&pool)
            .await?;
            assert_eq!(priority_count, expected, "{name}");
            if name == "standalone" {
                let mut claimed = Vec::new();
                for _ in 0..3 {
                    let lease = store
                        .claim(&sweep, 1, 60_000)
                        .await?
                        .ok_or("missing root")?;
                    claimed.push(lease.scope().operation().as_str().to_owned());
                }
                assert_eq!(claimed.pop().as_deref(), Some("DescribeCoipPools"));
                claimed.sort();
                assert_eq!(claimed, ["DescribeReplaceRootVolumeTasks", "DescribeVpcs"]);
            }
            pool.close().await;
            store.close().await;
            database.finish().await?;
        }
        Ok(())
    }
}
