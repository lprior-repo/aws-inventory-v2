#[cfg(test)]
use super::shared;
use super::{
    AccountId, CallablePlan, CredentialSource, InventoryStore, OperationId, PlanPurpose, PlanScope,
    Region, RegionId, RuntimeCatalog, RuntimeContext, ScopeKey, ServiceId, SweepError, SweepId,
    WorkSpec, input, lambda, page, scheduler,
};
use inventory_core::catalog::runtime::ExecutionBranch;

#[derive(Default)]
pub(in crate::execution) struct RootCounts {
    pub(in crate::execution) scheduled: u64,
    pub(in crate::execution) unavailable: u64,
    pub(in crate::execution) retired: std::collections::BTreeMap<&'static str, u64>,
}

pub(in crate::execution) async fn seed_enumerations(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    regions: &[Region],
    admit: impl AsyncFnOnce(&[WorkSpec]) -> Result<(), SweepError>,
    resolve_ahead: impl FnOnce(std::collections::BTreeSet<String>),
) -> Result<RootCounts, SweepError> {
    let (work, hosts) = enumeration_work(context, sweep, regions)?;
    if context.bootstrap.config.endpoint.is_none() {
        resolve_ahead(hosts);
    }
    let counts = count_roots(&work)?;
    admit(&work).await?;
    context.store.seed_works(&work).await?;
    Ok(counts)
}

fn count_roots(work: &[WorkSpec]) -> Result<RootCounts, SweepError> {
    let mut counts = RootCounts::default();
    for root in work {
        let Some(counter) = root_counter(&mut counts, root) else {
            continue;
        };
        *counter = counter.checked_add(1).ok_or(SweepError::Operation(
            "root scope count exceeds progress range",
        ))?;
    }
    counts.unavailable = u64::try_from(work.len())
        .map_err(|_| SweepError::Operation("root scope count exceeds progress range"))?
        .checked_sub(counts.scheduled)
        .ok_or(SweepError::Operation(
            "scheduled roots exceed planned roots",
        ))?;
    Ok(counts)
}

fn root_counter<'a>(counts: &'a mut RootCounts, root: &WorkSpec) -> Option<&'a mut u64> {
    if !root.is_region_unavailable() {
        return Some(&mut counts.scheduled);
    }
    let service = super::super::availability::retired_service(root.scope().service().as_str())?;
    Some(counts.retired.entry(service).or_default())
}

struct EndpointHostContext<'a, 'catalog> {
    hosts: &'a mut std::collections::BTreeSet<String>,
    host_cache: &'a mut std::collections::HashMap<RegionId, bool>,
    catalog: &'a RuntimeCatalog<'catalog>,
    endpoints: &'a super::super::resolved_endpoints::ResolvedEndpoints,
    home: &'a RegionId,
    plan: &'a CallablePlan<'catalog>,
}

fn add_endpoint_host(context: &mut EndpointHostContext<'_, '_>, root: &WorkSpec) {
    if root.is_region_unavailable() {
        return;
    }
    let scope = root.scope();
    let Ok(region) = super::super::routing::request_region(
        context.plan,
        scope.region(),
        context.home,
        scope.branch(),
    ) else {
        return;
    };
    if context.host_cache.contains_key(&region) {
        return;
    }
    context.host_cache.insert(region.clone(), true);
    let Ok(endpoint) = context
        .endpoints
        .resolve(context.catalog, context.plan, &region)
    else {
        return;
    };
    let host = endpoint
        .url
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', ':']).next())
        .filter(|host| !host.is_empty());
    insert_host(context.hosts, host);
}

fn insert_host(hosts: &mut std::collections::BTreeSet<String>, host: Option<&str>) {
    let Some(present_host) = host else {
        return;
    };
    if hosts.contains(present_host) {
        return;
    }
    hosts.insert(present_host.to_owned());
}

fn enumeration_work(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    regions: &[Region],
) -> Result<(Vec<WorkSpec>, std::collections::BTreeSet<String>), SweepError> {
    let standalone = context.page_slots.is_none_or(|slots| slots.standalone);
    let cooling = context.bootstrap.executor.cooling_buckets()?;
    let aws_endpoint = context.bootstrap.config.endpoint.is_none();
    let mut hosts = std::collections::BTreeSet::new();
    let mut plan = plan_enumerations(
        RootPlanningInput {
            catalog: context.bootstrap.catalog,
            scope: RootScopeInput {
                account: &context.account,
                home: context.bootstrap.home,
                sweep,
                regions,
            },
            consumers: &context.consumers,
            standalone,
            cooling: &cooling,
        },
        |plan, start, work| {
            prepare_roots(
                context,
                plan,
                (start, &mut work[..]),
                aws_endpoint,
                &mut hosts,
            )
        },
    )?;
    let leads = prioritize_roots(
        &mut plan.work,
        plan.priorities,
        context.page_slots.is_none(),
    )?;
    context.lead_roots.get_or_init(|| leads);
    Ok((plan.work, hosts))
}

fn prepare_roots<C: CredentialSource, S: InventoryStore>(
    context: &RuntimeContext<'_, '_, C, S>,
    plan: &CallablePlan<'_>,
    (start, work): (usize, &mut [WorkSpec]),
    aws_endpoint: bool,
    hosts: &mut std::collections::BTreeSet<String>,
) -> Result<(), SweepError> {
    if let Some(field) = context.bulk_lambda
        && lambda::is_listing(plan)
    {
        work.iter_mut()
            .skip(start)
            .try_for_each(|root| lambda::bind_all(root, field))?;
    }
    let mut host_cache = std::collections::HashMap::new();
    let mut branch_owners: std::collections::HashMap<&str, ServiceId> =
        std::collections::HashMap::new();
    if aws_endpoint {
        for branch in plan.branches() {
            if let Some(owner) = branch.owner_service.as_deref() {
                branch_owners.insert(
                    branch.discriminator.as_str(),
                    ServiceId::parse(owner).map_err(SweepError::from)?,
                );
            }
        }
    }
    let mut endpoint_hosts = EndpointHostContext {
        hosts,
        host_cache: &mut host_cache,
        catalog: context.bootstrap.catalog,
        endpoints: context.bootstrap.resolved_endpoints,
        home: context.bootstrap.home,
        plan,
    };
    for root in work.iter_mut().skip(start) {
        if aws_endpoint {
            mark_work_availability(root, plan, &branch_owners)?;
            add_endpoint_host(&mut endpoint_hosts, root);
        }
    }
    Ok(())
}

pub(in crate::execution) struct RootScopeInput<'plan> {
    pub(in crate::execution) account: &'plan AccountId,
    pub(in crate::execution) home: &'plan RegionId,
    pub(in crate::execution) sweep: &'plan SweepId,
    pub(in crate::execution) regions: &'plan [Region],
}

pub(in crate::execution) struct RootPlanningInput<'plan, 'catalog, 'index> {
    catalog: &'plan RuntimeCatalog<'catalog>,
    scope: RootScopeInput<'plan>,
    consumers: &'plan page::consumer_index::ConsumerIndex<'index, 'catalog>,
    standalone: bool,
    cooling: &'plan std::collections::HashSet<String>,
}

pub(in crate::execution) struct RootPlan {
    work: Vec<WorkSpec>,
    priorities: Vec<PriorityCandidate>,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct PriorityCandidate {
    cost: std::cmp::Reverse<u64>,
    root_index: usize,
}

pub(in crate::execution) fn plan_enumerations<'catalog>(
    input: RootPlanningInput<'_, 'catalog, '_>,
    mut prepare: impl FnMut(&CallablePlan<'catalog>, usize, &mut [WorkSpec]) -> Result<(), SweepError>,
) -> Result<RootPlan, SweepError> {
    let mut planned = RootPlan {
        work: Vec::new(),
        priorities: Vec::new(),
    };
    for plan in input
        .catalog
        .plans()
        .iter()
        .filter(|plan| matches!(plan.purpose(), PlanPurpose::Enumeration))
    {
        let start = planned.work.len();
        append_plan_work(&input.scope, plan, &mut planned.work)?;
        prepare(plan, start, &mut planned.work)?;
        append_priority_candidates(
            (plan, start),
            &planned.work,
            input.consumers,
            input.standalone,
            (input.cooling, &mut planned.priorities),
        )?;
    }
    Ok(planned)
}

fn mark_work_availability(
    work: &mut WorkSpec,
    plan: &CallablePlan<'_>,
    branch_owners: &std::collections::HashMap<&str, ServiceId>,
) -> Result<(), SweepError> {
    super::super::availability::mark(work, plan);
    if work.is_region_unavailable() {
        return Ok(());
    }
    let Some(owner_service) = work
        .scope()
        .branch()
        .and_then(|branch| branch_owners.get(branch))
    else {
        return Ok(());
    };
    let scope = work.scope();
    let owner_scope = ScopeKey::new(
        scope.account().clone(),
        scope.region().clone(),
        owner_service.clone(),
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

struct RootOperation<'plan> {
    account: &'plan AccountId,
    home: &'plan RegionId,
    service: &'plan ServiceId,
    operation: &'plan OperationId,
}

pub(in crate::execution) fn append_plan_work(
    input: &RootScopeInput<'_>,
    plan: &CallablePlan<'_>,
    work: &mut Vec<WorkSpec>,
) -> Result<(), SweepError> {
    let service = ServiceId::parse(plan.service_name()).map_err(SweepError::from)?;
    let operation_id = OperationId::parse(plan.operation_name()).map_err(SweepError::from)?;
    let operation = RootOperation {
        account: input.account,
        home: input.home,
        service: &service,
        operation: &operation_id,
    };
    for branch in plan
        .branches()
        .iter()
        .map(Some)
        .chain(std::iter::once(None).filter(|_| plan.branches().is_empty()))
    {
        append_branch(input, plan, &operation, branch, work)?;
    }
    Ok(())
}

fn append_branch(
    input: &RootScopeInput<'_>,
    plan: &CallablePlan<'_>,
    operation: &RootOperation<'_>,
    branch: Option<&ExecutionBranch>,
    work: &mut Vec<WorkSpec>,
) -> Result<(), SweepError> {
    if input::requires_parent_branch(plan, branch) {
        return Ok(());
    }
    let scope = match branch {
        Some(present_branch) => present_branch.scope,
        None => plan.scope(),
    };
    for region in plan_regions(scope, input.regions, input.home) {
        if work.len() >= MAX_ROOT_SCOPES {
            return Err(SweepError::Operation(
                "root enumeration scope count exceeds bound",
            ));
        }
        let (next_scope, bindings) = root_input(operation, plan, branch, region.scope)?;
        work.try_reserve(1)?;
        work.push(WorkSpec::new(
            input.sweep.clone(),
            next_scope,
            None,
            bindings,
        )?);
    }
    Ok(())
}

fn append_priority_candidates(
    (plan, start): (&CallablePlan<'_>, usize),
    work: &[WorkSpec],
    index: &page::consumer_index::ConsumerIndex<'_, '_>,
    standalone: bool,
    (cooling, priorities): (
        &std::collections::HashSet<String>,
        &mut Vec<PriorityCandidate>,
    ),
) -> Result<(), SweepError> {
    priorities.try_reserve(work.len().saturating_sub(start))?;
    for (ordinal, root) in work.iter().enumerate().skip(start) {
        if root.is_region_unavailable() {
            continue;
        }
        let cost = priority_root(plan, root.scope(), index, standalone, cooling);
        if cost != 0 {
            priorities.push(PriorityCandidate {
                cost: std::cmp::Reverse(cost),
                root_index: ordinal,
            });
        }
    }
    Ok(())
}

fn prioritize_roots(
    work: &mut [WorkSpec],
    mut priorities: Vec<PriorityCandidate>,
    dispatch_leads: bool,
) -> Result<std::collections::HashSet<ScopeKey>, SweepError> {
    if priorities.len() > scheduler::MAX_CLAIM {
        priorities.select_nth_unstable(scheduler::MAX_CLAIM);
        priorities.truncate(scheduler::MAX_CLAIM);
    }
    let mut leads = std::collections::HashSet::new();
    if dispatch_leads {
        leads.try_reserve(priorities.len())?;
    }
    for candidate in priorities {
        let root = work
            .get_mut(candidate.root_index)
            .ok_or(SweepError::Operation(
                "priority root index exceeds planned work",
            ))?;
        root.prioritize_cold_start();
        if dispatch_leads {
            leads.insert(root.scope().clone());
        }
    }
    Ok(leads)
}

fn priority_root(
    plan: &CallablePlan<'_>,
    scope: &ScopeKey,
    index: &page::consumer_index::ConsumerIndex<'_, '_>,
    standalone: bool,
    cooling: &std::collections::HashSet<String>,
) -> u64 {
    let dependents = downstream_count(plan, scope.branch(), index);
    let cost = crate::cold_start_cost(plan, dependents);
    if cost < crate::cold_start::COLD_START_PRIORITY_THRESHOLD || (!standalone && dependents < 2) {
        return 0;
    }
    if !cooling.is_empty()
        && cooling.contains(&crate::bucket::plan_key(
            scope.account().as_str(),
            scope.region(),
            plan,
        ))
    {
        return 0;
    }
    cost
}

pub(in crate::execution) fn downstream_count(
    plan: &CallablePlan<'_>,
    branch: Option<&str>,
    index: &page::consumer_index::ConsumerIndex<'_, '_>,
) -> usize {
    index
        .stage_id(plan.service_name(), plan.operation_name(), branch)
        .map_or(0, |stage| index.downstream_count(stage))
}

fn root_input(
    operation: &RootOperation<'_>,
    plan: &CallablePlan<'_>,
    branch: Option<&ExecutionBranch>,
    region: Region,
) -> Result<(ScopeKey, Vec<u8>), SweepError> {
    let mut scope = ScopeKey::new(
        operation.account.clone(),
        region,
        operation.service.clone(),
        operation.operation.clone(),
        None,
    )
    .map_err(SweepError::from)?;
    if let Some(present_branch) = branch {
        scope = scope.with_branch(present_branch.discriminator.clone())?;
    }
    let request_region = super::super::routing::request_region(
        plan,
        scope.region(),
        operation.home,
        scope.branch(),
    )?;
    let regional_request_region = Region::Regional(request_region);
    let bindings = input::root_bindings_branch(
        plan,
        branch,
        Some(operation.account),
        Some(&regional_request_region),
    )?
    .into_bytes();
    Ok((scope, bindings))
}

pub(in crate::execution) struct PlannedRegion {
    pub(in crate::execution) scope: Region,
    #[cfg(test)]
    pub(in crate::execution) request: Region,
}

pub(in crate::execution) fn plan_regions<'a>(
    scope: PlanScope,
    regions: &'a [Region],
    home: &RegionId,
) -> impl Iterator<Item = PlannedRegion> + 'a {
    let regional = if scope == PlanScope::Region {
        regions
    } else {
        &[]
    };
    regional
        .iter()
        .map(planned_region_ref)
        .chain(single_planned_region(scope, home))
}

#[cfg(test)]
fn single_planned_region(scope: PlanScope, home: &RegionId) -> Option<PlannedRegion> {
    match scope {
        PlanScope::Region => None,
        PlanScope::Account => Some(PlannedRegion {
            scope: Region::Global,
            request: Region::Regional(home.clone()),
        }),
        PlanScope::HomeRegion => {
            let regional_home = Region::Regional(home.clone());
            Some(PlannedRegion {
                scope: regional_home.clone(),
                request: regional_home,
            })
        }
    }
}

#[cfg(not(test))]
fn single_planned_region(scope: PlanScope, home: &RegionId) -> Option<PlannedRegion> {
    match scope {
        PlanScope::Region => None,
        PlanScope::Account => Some(PlannedRegion {
            scope: Region::Global,
        }),
        PlanScope::HomeRegion => Some(PlannedRegion {
            scope: Region::Regional(home.clone()),
        }),
    }
}

#[cfg(test)]
fn planned_region_ref(region: &Region) -> PlannedRegion {
    PlannedRegion {
        scope: region.clone(),
        request: region.clone(),
    }
}

#[cfg(not(test))]
fn planned_region_ref(region: &Region) -> PlannedRegion {
    PlannedRegion {
        scope: region.clone(),
    }
}

#[cfg(test)]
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
#[path = "retired.rs"]
mod retired;

#[cfg(test)]
pub(in crate::execution) fn ec2_catalog() -> crate::execution::test_transport::TestResult<Vec<u8>> {
    let operations = [
        "DescribeVpcs",
        "GetVpcResourcesBlockingEncryptionEnforcement",
        "DescribeSecurityGroupRules",
        "DescribeCoipPools",
        "DescribeAccountAttributes",
        "DescribeReservedInstances",
    ];
    crate::execution::test_catalog::compile("ec2", "2016-11-15", &operations, None, |_, _| Ok(()))
}

#[cfg(test)]
#[path = "seeding/tests.rs"]
mod seeding_tests;

#[cfg(test)]
pub(in crate::execution) mod tests {
    use super::*;

    use crate::execution::test_transport::{Resources, TestResult};
    use inventory_engine::inventory::SchemaRegistry;

    #[test]
    fn planned_regions_preserve_order_and_scope_routing() -> TestResult {
        let regions = [Region::parse("us-east-1")?, Region::parse("us-west-2")?];
        let home = RegionId::parse("us-east-1")?;
        let planned = |scope| {
            plan_regions(scope, &regions, &home)
                .map(|region| (region.scope, region.request))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            planned(PlanScope::Region),
            regions.clone().map(|region| (region.clone(), region))
        );
        let home_region = Region::Regional(home.clone());
        assert_eq!(
            planned(PlanScope::Account),
            [(Region::Global, home_region.clone())]
        );
        assert_eq!(
            planned(PlanScope::HomeRegion),
            [(home_region.clone(), home_region)]
        );
        Ok(())
    }

    #[test]
    fn resolve_ahead_names_each_scheduled_endpoint_once() -> TestResult {
        let bytes = ec2_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let account = AccountId::parse("111111111111")?;
        let home = RegionId::parse("us-east-1")?;
        let sweep = SweepId::new("resolve-ahead".to_owned())?;
        let regions = [Region::parse("us-east-1")?, Region::parse("us-west-2")?];
        let mut work = Vec::new();
        let endpoints = Default::default();
        let mut hosts = std::collections::BTreeSet::new();
        let mut unavailable_hosts = std::collections::BTreeSet::new();
        for plan in catalog.plans() {
            let start = work.len();
            let mut host_cache = std::collections::HashMap::new();
            let mut unavailable_cache = std::collections::HashMap::new();
            append_plan_work(
                &RootScopeInput {
                    account: &account,
                    home: &home,
                    sweep: &sweep,
                    regions: &regions,
                },
                plan,
                &mut work,
            )?;
            for root in work.iter_mut().skip(start) {
                add_endpoint_host(
                    &mut EndpointHostContext {
                        hosts: &mut hosts,
                        host_cache: &mut host_cache,
                        catalog: &catalog,
                        endpoints: &endpoints,
                        home: &home,
                        plan,
                    },
                    root,
                );
                root.mark_region_unavailable();
                add_endpoint_host(
                    &mut EndpointHostContext {
                        hosts: &mut unavailable_hosts,
                        host_cache: &mut unavailable_cache,
                        catalog: &catalog,
                        endpoints: &endpoints,
                        home: &home,
                        plan,
                    },
                    root,
                );
            }
        }
        assert!(work.len() > 1);
        assert_eq!(
            hosts.iter().map(String::as_str).collect::<Vec<_>>(),
            ["regional.example.test"]
        );
        assert!(unavailable_hosts.is_empty());
        Ok(())
    }

    #[cfg(feature = "memory-shadow")]
    #[tokio::test]
    async fn cold_starts_include_dependency_producers_and_paged_tail() -> TestResult {
        let bytes = ec2_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = page::consumer_index::ConsumerIndex::build(&catalog)?;
        let account = AccountId::parse("111111111111")?;
        let region = Region::parse("us-east-1")?;
        let sweep = SweepId::new("cold-root-order".to_owned())?;
        let mut roots = Vec::new();
        for operation in [
            "DescribeVpcs",
            "DescribeSecurityGroupRules",
            "DescribeCoipPools",
            "DescribeAccountAttributes",
        ] {
            let plan = catalog.lookup("ec2", operation).ok_or(operation)?;
            let dependents = downstream_count(plan, None, &index);
            let expected = match operation {
                "DescribeVpcs" | "DescribeSecurityGroupRules" | "DescribeCoipPools" => true,
                "DescribeAccountAttributes" => false,
                _ => return Err("unexpected cold fixture root".into()),
            };
            assert_eq!(
                crate::cold_start_cost(plan, dependents)
                    >= crate::cold_start::COLD_START_PRIORITY_THRESHOLD,
                expected,
                "{operation}"
            );
            let scope = scope_key(plan, &account, region.clone())?;
            let promoted = priority_root(
                plan,
                &scope,
                &index,
                true,
                &std::collections::HashSet::new(),
            ) > 0;
            assert_eq!(promoted, expected, "dispatch eligibility for {operation}");
            let mut root = WorkSpec::new(sweep.clone(), scope, None, Vec::new())?;
            if promoted {
                root.prioritize_cold_start();
            }
            roots.push(root);
        }
        let (store, scope_set) = memory_queue(roots, &catalog).await?;
        let leases = store.claim_batch(&sweep, 1, 100, 4).await?;
        let claimed = leases
            .iter()
            .map(|lease| lease.scope().operation().as_str())
            .collect::<Vec<_>>();
        let prioritized = claimed
            .iter()
            .take(3)
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            prioritized,
            std::collections::BTreeSet::from([
                "DescribeSecurityGroupRules",
                "DescribeVpcs",
                "DescribeCoipPools",
            ]),
            "all eligible chain producers must precede independent leaves"
        );
        assert_eq!(claimed.get(3).copied(), Some("DescribeAccountAttributes"));
        assert_eq!(scope_set.len(), 4);
        Ok(())
    }

    #[cfg(feature = "memory-shadow")]
    async fn memory_queue(
        roots: Vec<WorkSpec>,
        catalog: &RuntimeCatalog<'_>,
    ) -> TestResult<(
        inventory_engine::inventory::MemorySweep,
        std::collections::BTreeSet<ScopeKey>,
    )> {
        use inventory_engine::inventory::{MemorySweep, MemorySweepLimits, StageLimits};
        use std::num::NonZeroUsize;
        use tokio_util::sync::CancellationToken;
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let account = AccountId::parse("111111111111")?;
        let sweep = roots
            .first()
            .ok_or("cold fixture roots absent")?
            .sweep()
            .clone();
        let limits = MemorySweepLimits {
            queue_scopes: NonZeroUsize::new(16).ok_or("zero queue scope limit")?,
            queue_tokens: NonZeroUsize::new(16).ok_or("zero queue token limit")?,
            queue_bytes: NonZeroUsize::new(65_536).ok_or("zero queue byte limit")?,
            stage: StageLimits {
                items: NonZeroUsize::new(16).ok_or("zero stage item limit")?,
                payload_bytes: NonZeroUsize::new(65_536).ok_or("zero stage byte limit")?,
            },
            seed_items: NonZeroUsize::new(16).ok_or("zero seed item limit")?,
            seed_bytes: NonZeroUsize::new(65_536).ok_or("zero seed byte limit")?,
        };
        let store = MemorySweep::new(account.clone(), registry, limits, CancellationToken::new());
        store.create_sweep_manifest(&sweep, &account).await?;
        store.seed_works(&roots).await?;
        let scopes = roots.iter().map(|root| root.scope().clone()).collect();
        Ok((store, scopes))
    }

    #[test]
    fn fleet_promotes_multi_stage_chains_only_in_regions_ready_to_run() -> TestResult {
        let bytes = crate::execution::test_catalog::compile(
            "qconnect",
            "2020-10-19",
            &["ListAssistants", "ListAIPrompts", "ListAIPromptVersions"],
            None,
            |_, _| Ok(()),
        )?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = page::consumer_index::ConsumerIndex::build(&catalog)?;
        let account = AccountId::parse("111111111111")?;
        let root = catalog
            .lookup("qconnect", "ListAssistants")
            .ok_or("missing producer")?;
        let east = scope_key(root, &account, Region::parse("us-east-1")?)?;
        let west = scope_key(root, &account, Region::parse("us-west-2")?)?;
        let mut cooling = std::collections::HashSet::new();
        assert!(priority_root(root, &east, &index, false, &cooling) > 0);
        cooling.insert(crate::bucket::plan_key(
            account.as_str(),
            east.region(),
            root,
        ));
        assert_eq!(priority_root(root, &east, &index, false, &cooling), 0);
        assert!(priority_root(root, &west, &index, false, &cooling) > 0);
        Ok(())
    }

    #[test]
    fn retained_cooldown_moves_only_eligible_chains_ahead_of_independent_leaves() -> TestResult {
        let bytes = ec2_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = page::consumer_index::ConsumerIndex::build(&catalog)?;
        let account = AccountId::parse("111111111111")?;
        let region = Region::parse("us-east-1")?;
        let cooled = catalog
            .lookup("ec2", "DescribeSecurityGroupRules")
            .ok_or("missing paged root")?;
        let cooling = std::collections::HashSet::from([crate::bucket::plan_key(
            account.as_str(),
            &region,
            cooled,
        )]);
        for (operation, early) in [
            ("DescribeVpcs", true),
            ("DescribeSecurityGroupRules", false),
            ("DescribeCoipPools", true),
            ("DescribeAccountAttributes", false),
        ] {
            let plan = catalog.lookup("ec2", operation).ok_or(operation)?;
            let scope = scope_key(plan, &account, region.clone())?;
            for standalone in [false, true] {
                assert_eq!(
                    priority_root(plan, &scope, &index, standalone, &cooling) > 0,
                    early && standalone,
                    "{operation}"
                );
            }
        }
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn large_standalone_seed_advances_regional_chains_without_changing_roots() -> TestResult {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../catalog/aws-api.catalog"
        ))?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let resources = Resources::new("us-east-1").await?;
        let progress = crate::control::Progress::new(None);
        let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
        let regions = [Region::parse("us-east-1")?, Region::parse("us-west-2")?];
        let mut baseline = None;
        for (name, slots) in [("bounded", Some(&bounded)), ("standalone", None)] {
            let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
            let (database, store) = crate::test_store::create(registry).await?;
            let pool = crate::test_store::reader(&database).await?;
            let mut context = resources.runtime(&catalog, &store, &progress)?;
            context.page_slots = slots;
            let sweep = SweepId::new(name.to_owned())?;
            let counts =
                seed_enumerations(&context, &sweep, &regions, async |_| Ok(()), drop).await?;
            let roots: Vec<(Vec<u8>, bool)> = sqlx::query_as(
                "SELECT scope_key,state=0 FROM work_queue WHERE sweep_id=$1 ORDER BY scope_key",
            )
            .bind(name)
            .fetch_all(&pool)
            .await?;
            let ready = roots.iter().filter(|(_, ready)| *ready).count();
            if u64::try_from(ready)? != counts.scheduled
                || u64::try_from(roots.len().saturating_sub(ready))? != counts.unavailable
            {
                return Err("seed counts differ from persisted queue states".into());
            }
            let early: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND early_start",
            )
            .bind(name)
            .fetch_one(&pool)
            .await?;
            if slots.is_some() {
                if early == 0 {
                    return Err("expected cost-qualified shared-sweep roots".into());
                }
                baseline = Some(roots);
            } else {
                if baseline.as_ref() != Some(&roots) {
                    return Err("root set or states changed".into());
                }
                if early == 0 {
                    return Err("expected cost-qualified cold-start roots".into());
                }
                let first = store.claim_batch(&sweep, 1, 60_000, 256).await?;
                if first.len() != 256 {
                    return Err("first claim left room for more independent work".into());
                }
                let leads = context
                    .lead_roots
                    .get()
                    .ok_or("missing dispatch priorities")?;
                assert_eq!(leads.len(), usize::try_from(early)?);
                assert!(first.iter().all(|lease| leads.contains(lease.scope())));
            }
            pool.close().await;
            store.close().await;
            database.finish().await?;
        }
        Ok(())
    }
}
