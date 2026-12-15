use super::*;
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
    resolve_ahead: impl FnOnce(std::collections::BTreeSet<String>),
) -> Result<RootCounts, SweepError> {
    let (work, hosts) = enumeration_work(context, sweep, regions)?;
    if context.bootstrap.config.endpoint.is_none() {
        resolve_ahead(hosts);
    }
    let mut counts = RootCounts::default();
    for root in &work {
        let counter = if !root.is_region_unavailable() {
            &mut counts.scheduled
        } else if let Some(service) =
            super::super::availability::retired_service(root.scope().service().as_str())
        {
            counts.retired.entry(service).or_default()
        } else {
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
    // Persist excluded scopes too. They never grant deletion authority.
    context.store.seed_works(&work).await?;
    Ok(counts)
}

fn add_endpoint_host(
    hosts: &mut std::collections::BTreeSet<String>,
    catalog: &RuntimeCatalog<'_>,
    endpoints: &super::super::resolved_endpoints::ResolvedEndpoints,
    home: &RegionId,
    plan: &CallablePlan<'_>,
    root: &WorkSpec,
) {
    if root.is_region_unavailable() {
        return;
    }
    let scope = root.scope();
    let Ok(region) =
        super::super::routing::request_region(plan, scope.region(), home, scope.branch())
    else {
        return;
    };
    let Ok(endpoint) = endpoints.resolve(catalog, plan, &region) else {
        return;
    };
    let host = endpoint
        .url
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', ':']).next())
        .filter(|host| !host.is_empty());
    if let Some(host) = host
        && !hosts.contains(host)
    {
        hosts.insert(host.to_owned());
    }
}

fn enumeration_work(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    regions: &[Region],
) -> Result<(Vec<WorkSpec>, std::collections::BTreeSet<String>), SweepError> {
    let mut work = Vec::new();
    let mut priorities = Vec::new();
    let mut hosts = std::collections::BTreeSet::new();
    let standalone = context.page_slots.is_none_or(|slots| slots.standalone);
    let cooling = context.bootstrap.executor.cooling_buckets()?;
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
        priorities.try_reserve(work.len().saturating_sub(start))?;
        for root in work.iter_mut().skip(start) {
            if aws_endpoint {
                mark_work_availability(root, plan)?;
                add_endpoint_host(
                    &mut hosts,
                    context.bootstrap.catalog,
                    context.bootstrap.resolved_endpoints,
                    context.bootstrap.home,
                    plan,
                    root,
                );
            }
            let priority = if root.is_region_unavailable()
                || !priority_root(plan, root.scope(), &context.consumers, standalone, &cooling)
            {
                ColdStart::Ordinary
            } else if is_long_chain(plan) {
                ColdStart::LongChain
            } else {
                ColdStart::Producer
            };
            priorities.push(priority);
        }
    }
    let focus = focus_long_chains(context.page_slots.is_none(), &priorities);
    for (root, priority) in work.iter_mut().zip(priorities) {
        if priority == ColdStart::LongChain || (!focus && priority == ColdStart::Producer) {
            root.prioritize_cold_start();
        }
    }
    Ok((work, hosts))
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ColdStart {
    Ordinary,
    Producer,
    LongChain,
}

// There is one scheduling hint in the durable queue. When thousands of
// producers share it, a long serial chain can land many claims into a cold
// start. Reserve the hint for those chains in oversubscribed standalone
// sweeps. All roots remain eligible and completion history still sorts first.
fn focus_long_chains(unbounded: bool, priorities: &[ColdStart]) -> bool {
    unbounded
        && priorities.contains(&ColdStart::LongChain)
        && priorities
            .iter()
            .filter(|p| **p != ColdStart::Ordinary)
            .count()
            > scheduler::MAX_CLAIM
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

// Keep all roots eligible and leave retries under the executor. The existing
// early-start bit breaks equal-freshness ties only. A retained cooldown should
// not put a blocked chain ahead of producers that can run immediately.
fn priority_root(
    plan: &CallablePlan<'_>,
    scope: &ScopeKey,
    index: &page::consumer_index::ConsumerIndex<'_, '_>,
    standalone: bool,
    cooling: &std::collections::HashSet<String>,
) -> bool {
    if !starts_serial_chain(plan, scope.branch(), index) {
        return false;
    }
    if !cooling.is_empty()
        && cooling.contains(&crate::bucket::plan_key(
            scope.account().as_str(),
            scope.region(),
            plan,
        ))
    {
        return false;
    }
    // Fleet accounts normally share capacity evenly. Only advance producers
    // with at least two downstream stages along a single dependency path.
    standalone
        || index
            .stage_id(plan.service_name(), plan.operation_name(), scope.branch())
            .is_some_and(|stage| {
                index
                    .dependents(stage)
                    .iter()
                    .any(|child| !index.dependents(*child).is_empty())
            })
}

// Start producers early so dependent calls can overlap independent work.
// These paginated roots repeatedly settled near the end of account sweeps.
// Give their page chains and provider retries the same cold-start head start
// as producers. The queue still orders completion history before this hint.
fn starts_serial_chain(
    plan: &CallablePlan<'_>,
    branch: Option<&str>,
    index: &page::consumer_index::ConsumerIndex<'_, '_>,
) -> bool {
    let service = plan.service_name();
    let operation = plan.operation_name();
    is_long_chain(plan)
        || index
            .stage_id(service, operation, branch)
            .is_some_and(|stage| !index.dependents(stage).is_empty())
}

fn is_long_chain(plan: &CallablePlan<'_>) -> bool {
    matches!(
        (plan.service_name(), plan.operation_name()),
        (
            "ec2",
            "DescribeSecurityGroupVpcAssociations" | "DescribeSecurityGroupRules" | "DescribeVpcs"
        ) | ("sagemaker", "ListCapacityReservations" | "ListPartnerApps")
    ) && !plan.pagination().tokens.is_empty()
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
            let home = Region::Regional(home.clone());
            Some(PlannedRegion {
                scope: home.clone(),
                request: home,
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
mod tests {
    use super::*;

    use crate::execution::test_transport::{Resources, TestResult};
    use inventory_engine::inventory::SchemaRegistry;

    fn cold_catalog() -> TestResult<Vec<u8>> {
        let operations = [
            "DescribeVpcs",
            "GetVpcResourcesBlockingEncryptionEnforcement",
            "DescribeSecurityGroupRules",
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
        let bytes = cold_catalog()?;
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
            append_plan_work(&account, &home, &sweep, plan, &regions, &mut work)?;
            for root in work.iter_mut().skip(start) {
                add_endpoint_host(&mut hosts, &catalog, &endpoints, &home, plan, root);
                root.mark_region_unavailable();
                add_endpoint_host(
                    &mut unavailable_hosts,
                    &catalog,
                    &endpoints,
                    &home,
                    plan,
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

    #[test]
    fn cold_starts_include_dependency_producers_and_paged_tail() -> TestResult {
        let bytes = cold_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = page::consumer_index::ConsumerIndex::build(&catalog)?;
        for (operation, early) in [
            ("DescribeVpcs", true),
            ("DescribeSecurityGroupRules", true),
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
        assert!(priority_root(root, &east, &index, false, &cooling));
        cooling.insert(crate::bucket::plan_key(
            account.as_str(),
            east.region(),
            root,
        ));
        assert!(!priority_root(root, &east, &index, false, &cooling));
        assert!(priority_root(root, &west, &index, false, &cooling));
        Ok(())
    }

    #[test]
    fn retained_cooldown_moves_only_eligible_chains_ahead_of_independent_leaves() -> TestResult {
        let bytes = cold_catalog()?;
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
            ("DescribeCoipPools", false),
        ] {
            let plan = catalog.lookup("ec2", operation).ok_or(operation)?;
            let scope = scope_key(plan, &account, region.clone())?;
            for standalone in [false, true] {
                assert_eq!(
                    priority_root(plan, &scope, &index, standalone, &cooling),
                    early && standalone,
                    "{operation}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn release_catalog_prioritizes_only_reviewed_paged_leaves_beyond_producers() -> TestResult {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../catalog/aws-api.catalog"
        ))?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = page::consumer_index::ConsumerIndex::build(&catalog)?;
        let mut leaves = std::collections::BTreeSet::new();
        for plan in catalog
            .plans()
            .iter()
            .filter(|plan| matches!(plan.purpose(), PlanPurpose::Enumeration))
        {
            let service = plan.service_name();
            let operation = plan.operation_name();
            let producer = index
                .stage_id(service, operation, None)
                .is_some_and(|stage| !index.dependents(stage).is_empty());
            if starts_serial_chain(plan, None, &index) && !producer {
                if plan.pagination().tokens.is_empty() {
                    return Err(
                        format!("unpaged leaf {service}/{operation} was prioritized").into(),
                    );
                }
                leaves.insert((service, operation));
            }
        }
        let expected = std::collections::BTreeSet::from([
            ("ec2", "DescribeSecurityGroupVpcAssociations"),
            ("ec2", "DescribeSecurityGroupRules"),
            ("sagemaker", "ListCapacityReservations"),
            ("sagemaker", "ListPartnerApps"),
        ]);
        if leaves != expected {
            return Err(format!("unexpected paged leaf priorities {leaves:?}").into());
        }
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn single_hop_producers_and_paged_tail_keep_standalone_priority() -> TestResult {
        let bytes = cold_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let resources = Resources::new("us-east-1").await?;
        let progress = crate::control::Progress::new(None);
        let slots = shared::PageSlots::new(4);
        let regions = [Region::parse("us-east-1")?];
        let bounded = shared::PageSlots::standalone(std::num::NonZeroU16::MIN);
        for (name, pages, expected) in [
            ("standalone", None, 2_i64),
            ("bounded", Some(&bounded), 2),
            ("shared", Some(&slots), 0),
        ] {
            // Each mode must start with a fresh queue and no active sweep.
            let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
            let (database, store) = crate::test_store::create(registry).await?;
            let pool = crate::test_store::reader(&database).await?;
            let mut context = resources.runtime(&catalog, &store, &progress)?;
            context.page_slots = pages;
            let sweep = SweepId::new(name.to_owned())?;
            let counts = seed_enumerations(&context, &sweep, &regions, drop).await?;
            assert_eq!(counts.scheduled, 3);
            assert_eq!(counts.unavailable, 0);
            assert!(counts.retired.is_empty());
            let priority_count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND early_start",
            )
            .bind(name)
            .fetch_one(&pool)
            .await?;
            assert_eq!(priority_count, expected, "{name}");
            if name != "shared" {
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
                assert_eq!(claimed, ["DescribeSecurityGroupRules", "DescribeVpcs"]);
            }
            pool.close().await;
            store.close().await;
            database.finish().await?;
        }
        Ok(())
    }

    #[test]
    fn first_claim_focus_requires_overflow_and_a_ready_long_chain() -> TestResult {
        use ColdStart::{LongChain, Ordinary, Producer};
        for (producers, other, long, unbounded, expected) in [
            (255, 1000, 1, true, false),
            (256, 0, 1, true, true),
            (257, 1000, 0, true, false),
            (256, 0, 1, false, false),
            (0, 0, 257, true, true),
            (0, 0, 0, true, false),
        ] {
            let priorities: Vec<_> = std::iter::repeat_n(Ordinary, other)
                .chain(std::iter::repeat_n(Producer, producers))
                .chain(std::iter::repeat_n(LongChain, long))
                .collect();
            if focus_long_chains(unbounded, &priorities) != expected {
                return Err(format!(
                    "unexpected first-claim policy for {producers} producers, {other} ordinary, {long} chains, unbounded={unbounded}"
                ).into());
            }
        }
        Ok(())
    }

    proptest::proptest! {
        #[test]
        fn cold_focus_is_independent_of_catalog_order(
            ordinary in 0_usize..512,
            producers in 0_usize..512,
            long in 0_usize..32,
            unbounded in proptest::bool::ANY,
            rotation in 0_usize..1024,
        ) {
            let mut choices: Vec<_> = std::iter::repeat_n(ColdStart::Ordinary, ordinary)
                .chain(std::iter::repeat_n(ColdStart::Producer, producers))
                .chain(std::iter::repeat_n(ColdStart::LongChain, long))
                .collect();
            let expected = unbounded && long > 0 && producers.saturating_add(long) > 256;
            proptest::prop_assert_eq!(focus_long_chains(unbounded, &choices), expected);
            if let Some(shift) = rotation.checked_rem(choices.len()) {
                choices.rotate_left(shift);
                proptest::prop_assert_eq!(focus_long_chains(unbounded, &choices), expected);
            }
        }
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
            let counts = seed_enumerations(&context, &sweep, &regions, drop).await?;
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
                if early <= 256 {
                    return Err(
                        format!("expected more than one claim of producers, got {early}").into(),
                    );
                }
                baseline = Some(roots);
            } else {
                if baseline.as_ref() != Some(&roots) {
                    return Err("root set or states changed".into());
                }
                let priority = [
                    ("ec2", "DescribeVpcs"),
                    ("ec2", "DescribeSecurityGroupRules"),
                    ("ec2", "DescribeSecurityGroupVpcAssociations"),
                    ("sagemaker", "ListCapacityReservations"),
                    ("sagemaker", "ListPartnerApps"),
                ];
                if usize::try_from(early)? != priority.len().saturating_mul(regions.len()) {
                    return Err(format!("unexpected number of early roots: {early}").into());
                }
                let first = store.claim_batch(&sweep, 1, 60_000, 256).await?;
                if first.len() != 256 {
                    return Err("first claim left room for more independent work".into());
                }
                for region in &regions {
                    for (service, operation) in priority {
                        if !first.iter().any(|lease| {
                            let scope = lease.scope();
                            scope.region() == region
                                && scope.service().as_str() == service
                                && scope.operation().as_str() == operation
                        }) {
                            return Err(format!(
                                "first claim missed {service}/{operation} in {}",
                                region.as_str()
                            )
                            .into());
                        }
                    }
                }
            }
            pool.close().await;
            store.close().await;
            database.finish().await?;
        }
        Ok(())
    }
}
