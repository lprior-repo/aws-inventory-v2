mod assembly;
pub(crate) mod child;
pub(crate) mod consumer_index;
pub(crate) mod cursor;
mod preparation;
mod resource_emissions;
pub(crate) mod rows;
mod tag_endpoint;

mod settlement;
use inventory_core::{
    catalog::{
        Target,
        runtime::{CallablePlan, PlanPurpose},
    },
    inventory::{DiscoveryContext, ScopeKey, ScopeOutcome as StoredOutcome},
    record::Record,
};
use inventory_engine::inventory::{InventoryStore, PageCommit, StoreError, WorkLease, WorkSpec};
use settlement::{finalize, finish_error, summary};

use super::{RuntimeContext, discovery, now_ms};
use crate::{CredentialSource, ScopeOutcomes, SweepError, SweepSummary, call, input};

pub(super) struct Paged {
    pub(super) summary: SweepSummary,
    pub(super) next: Option<WorkLease>,
    pub(super) work_available: bool,
}

impl Paged {
    pub(super) fn committed(
        summary: SweepSummary,
        next: Option<WorkLease>,
        done: bool,
        children: bool,
    ) -> Self {
        let work_available = children || (!done && next.is_none());
        Self {
            summary,
            next,
            work_available,
        }
    }

    fn last(summary: SweepSummary) -> Self {
        Self {
            summary,
            next: None,
            work_available: false,
        }
    }
}

#[cfg(test)]
pub(super) async fn process(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
) -> Result<Paged, SweepError> {
    let result = process_owned(context, lease, keep).await;
    if let Ok(paged) = &result {
        context.progress.scope(&paged.summary);
    }
    result
}

#[cfg(test)]
async fn process_owned(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
) -> Result<Paged, SweepError> {
    let stage = stage_page(context, lease.clone(), keep).await;
    commit_stage(context, stage, lease).await
}

fn settled(result: Result<SweepSummary, SweepError>) -> Result<Paged, SweepError> {
    result.map(Paged::last)
}

pub(super) async fn stage_page(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
) -> PageStage {
    if context.bootstrap.executor.is_cancelled() {
        return PageStage::Failure {
            error: inventory_engine::limiter::ApiError::Cancelled.into(),
            output_shape: None,
        };
    }
    if lease.scope().account() != &context.account {
        return PageStage::Failure {
            error: SweepError::Operation("resume account does not match stored scope"),
            output_shape: None,
        };
    }
    stage_lease(context, lease, keep).await
}

async fn stage_lease(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
) -> PageStage {
    let setup = match preflight(context, &lease) {
        Ok(setup) => setup,
        Err(error) => {
            return PageStage::Failure {
                error,
                output_shape: None,
            };
        }
    };
    let plan = setup.plan;
    if context.bootstrap.config.endpoint.is_none()
        && super::availability::excludes(plan, lease.scope())
    {
        return PageStage::Finalize {
            outcome: StoredOutcome::Unobserved,
            detail: Some(WorkSpec::REGION_UNAVAILABLE_DETAIL),
        };
    }
    let cursor = &setup.cursor;
    if cursor.partial || cursor.pages >= context.bootstrap.config.max_pages {
        return PageStage::Finalize {
            outcome: StoredOutcome::Partial,
            detail: None,
        };
    }
    let prepared = match preparation::prepare(context, &lease, plan, cursor).await {
        Ok(prepared) => prepared,
        Err(error) => {
            return PageStage::Failure {
                error,
                output_shape: output_shape(plan).map(str::to_owned),
            };
        }
    };
    if let Some((outcome, detail)) = endpoint_absent_skip(
        &context.bootstrap.metrics.known_absent_endpoints,
        lease.scope(),
        endpoint_identity(
            &prepared.endpoint,
            context.bootstrap.config.endpoint.as_deref(),
        ),
    )
    .await
    {
        return PageStage::Finalize {
            outcome,
            detail: Some(detail),
        };
    }
    let (response, request) = match execute_page(context, plan, &lease, prepared).await {
        Ok(response) => response,
        Err(error) => {
            return PageStage::Failure {
                error,
                output_shape: output_shape(plan).map(str::to_owned),
            };
        }
    };
    stage_response(context, lease, keep, setup, response, request).await
}

fn endpoint_identity<'a>(
    endpoint: &'a discovery::RequestEndpoint,
    override_url: Option<&'a str>,
) -> &'a str {
    match override_url {
        Some(url) => url,
        None => match endpoint.discovered_url() {
            Some(url) => url,
            None => &endpoint.modeled.url,
        },
    }
}

async fn endpoint_absent_skip(
    known: &super::availability::KnownAbsentEndpoints,
    scope: &ScopeKey,
    endpoint: &str,
) -> Option<(StoredOutcome, &'static str)> {
    if known.contains(scope, endpoint).await {
        known.skipped_scope();
        Some((
            StoredOutcome::Unobserved,
            super::availability::ENDPOINT_ABSENT_DETAIL,
        ))
    } else {
        None
    }
}
fn output_shape<'catalog>(plan: &CallablePlan<'catalog>) -> Option<&'catalog str> {
    match plan.operation().output() {
        Ok(Target::Shape(index)) => plan
            .service()
            .shape(index)
            .ok()
            .flatten()
            .and_then(|shape| shape.name().ok()),
        _ => None,
    }
}

struct PageSetup<'a, 'catalog> {
    plan: &'a CallablePlan<'catalog>,
    ancestry: DiscoveryContext,
    cursor: cursor::Cursor,
}

fn preflight<'a, 'catalog, S: InventoryStore>(
    context: &'a RuntimeContext<'_, 'catalog, impl CredentialSource, S>,
    lease: &WorkLease,
) -> Result<PageSetup<'a, 'catalog>, SweepError> {
    let plan = lookup_plan(context, lease)?;
    let ancestry = preparation::ancestry(lease.context(), lease.scope().context())?;
    let cursor = if matches!(plan.purpose(), PlanPurpose::TagEndpoint(_)) {
        tag_endpoint::decode_cursor(lease.token())
    } else {
        cursor::Cursor::decode(lease.token())
    }?;
    Ok(PageSetup {
        plan,
        ancestry,
        cursor,
    })
}

async fn execute_page(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
    prepared: preparation::Prepared,
) -> Result<(call::DecodedResponse, PageRequest), SweepError> {
    let request = input::merge_input(&prepared.base, &prepared.fields)?;
    let endpoint = endpoint_identity(
        &prepared.endpoint,
        context.bootstrap.config.endpoint.as_deref(),
    );
    let response = match prepared.send(context, plan).await {
        Ok(response) => response,
        Err(error) => {
            if matches!(
                &error,
                SweepError::Api(inventory_engine::limiter::ApiError::EndpointAbsent)
            ) {
                context
                    .bootstrap
                    .metrics
                    .known_absent_endpoints
                    .insert(lease.scope(), endpoint)
                    .await;
            }
            return Err(error);
        }
    };
    let request = PageRequest {
        record: request,
        region: prepared.region,
    };
    Ok((response, request))
}

fn lookup_plan<'a, 'catalog, S: InventoryStore>(
    context: &'a RuntimeContext<'_, 'catalog, impl CredentialSource, S>,
    lease: &WorkLease,
) -> Result<&'a CallablePlan<'catalog>, SweepError> {
    let scope = lease.scope();
    let plan = context
        .bootstrap
        .catalog
        .lookup(scope.service().as_str(), scope.operation().as_str())
        .ok_or(SweepError::Operation(
            "persisted work refers to an unknown reviewed operation",
        ))?;
    if !matches!(
        plan.purpose(),
        PlanPurpose::Enumeration | PlanPurpose::TagEndpoint(_)
    ) {
        return Err(SweepError::Operation(
            "persisted work is not a reviewed enumeration",
        ));
    }
    super::routing::execution_branch(plan, scope.branch())?;
    Ok(plan)
}

#[derive(Default)]
struct PageParts {
    observations: Vec<inventory_core::inventory::Observation>,
    references: Vec<inventory_core::inventory::UnresolvedReference>,
    tags: Vec<inventory_core::inventory::TagObservation>,
    children: Vec<inventory_engine::inventory::WorkSpec>,
    next: Option<cursor::Advance>,
    rows: u64,
    skipped_child_requests: u64,
}
pub(super) enum PageStage {
    Commit {
        commit: Box<PageCommit>,
        keep: bool,
        rows: u64,
        skipped: u64,
    },
    Finalize {
        outcome: StoredOutcome,
        detail: Option<&'static str>,
    },
    Failure {
        error: SweepError,
        output_shape: Option<String>,
    },
}

impl PageStage {
    pub(super) fn provisional_next(&self, lease: &WorkLease) -> Option<WorkLease> {
        match self {
            Self::Commit {
                commit, keep: true, ..
            } => commit
                .next_token
                .as_ref()
                .map(|token| lease.provisional_continuation(token.clone())),
            _ => None,
        }
    }
}

struct PageRequest {
    record: Record,
    region: inventory_core::inventory::RegionId,
}

#[cfg(test)]
async fn commit_response(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
    setup: PageSetup<'_, '_>,
    response: call::DecodedResponse,
    request: PageRequest,
) -> Result<Paged, SweepError> {
    let stage = stage_response(context, lease.clone(), keep, setup, response, request).await;
    commit_stage(context, stage, lease).await
}

async fn stage_response(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
    setup: PageSetup<'_, '_>,
    response: call::DecodedResponse,
    request: PageRequest,
) -> PageStage {
    let assembly = assembly_context(context);
    let plan = setup.plan;
    let parts = match assembly::prepare(
        &assembly,
        &lease,
        setup.plan,
        setup.cursor,
        response,
        &request,
        &setup.ancestry,
    )
    .await
    {
        Ok(parts) => parts,
        Err(error) => {
            return PageStage::Failure {
                error,
                output_shape: output_shape(plan).map(str::to_owned),
            };
        }
    };
    stage_parts(context, lease, keep, parts).await
}

fn assembly_context<'a, 'catalog>(
    context: &'a RuntimeContext<'a, 'catalog, impl CredentialSource, impl InventoryStore>,
) -> assembly::Context<'a, 'catalog> {
    assembly::Context {
        catalog: context.bootstrap.catalog,
        account: &context.account,
        home: context.bootstrap.home,
        executor: context.bootstrap.executor,
        consumers: &context.consumers,
        max_pages: context.bootstrap.config.max_pages,
    }
}

async fn stage_parts(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
    mut parts: PageParts,
) -> PageStage {
    if let Err(error) = assembly::checkpoint(context.bootstrap.executor).await {
        return PageStage::Failure {
            error,
            output_shape: None,
        };
    }
    if context.bootstrap.config.endpoint.is_none() {
        for work in &mut parts.children {
            let scope = work.scope();
            if super::availability::unavailable_pair(scope)
                && let Some(plan) = context
                    .bootstrap
                    .catalog
                    .lookup(scope.service().as_str(), scope.operation().as_str())
            {
                super::availability::mark(work, plan);
            }
        }
    }
    let done = parts.next.is_none();
    let rows = parts.rows;
    let skipped = parts.skipped_child_requests;
    match page_commit(lease, parts, done) {
        Ok(commit) => PageStage::Commit {
            commit: Box::new(commit),
            keep,
            rows,
            skipped,
        },
        Err(error) => PageStage::Failure {
            error,
            output_shape: None,
        },
    }
}

pub(super) async fn commit_stage(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    stage: PageStage,
    lease: WorkLease,
) -> Result<Paged, SweepError> {
    match stage {
        PageStage::Commit {
            mut commit,
            keep,
            rows,
            skipped,
        } => {
            commit.lease = lease;
            commit_page(context, *commit, keep, rows, skipped).await
        }
        PageStage::Finalize { outcome, detail } => {
            settled(finalize(context.store, lease, outcome, detail).await)
        }
        PageStage::Failure {
            error,
            output_shape,
        } => settled(finish_error(context.store, lease, error, output_shape.as_deref()).await),
    }
}

fn page_commit(lease: WorkLease, parts: PageParts, done: bool) -> Result<PageCommit, SweepError> {
    let continuation_digest = parts
        .next
        .as_ref()
        .and_then(|advance| advance.continuation_digest);
    Ok(PageCommit {
        lease,
        observations: parts.observations,
        edges: Vec::new(),
        unresolved: parts.references,
        tags: parts.tags,
        next_token: parts.next.map(|advance| advance.cursor.into_bytes()),
        continuation_digest,
        children: parts.children,
        done,
        observed_at_ms: now_ms()?,
    })
}

async fn commit_page(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    commit: PageCommit,
    keep: bool,
    rows: u64,
    skipped: u64,
) -> Result<Paged, SweepError> {
    let done = commit.done;
    let children = !commit.children.is_empty();
    let started = std::time::Instant::now();
    let result = store_commit(context, commit, keep).await;
    context.bootstrap.metrics.committed(started, result.is_ok());
    match result {
        Ok((result, next)) => {
            context.bootstrap.metrics.skipped_children(skipped);
            let summary = report_commit(result, done, rows)?;
            context.progress.emit(|| crate::ProgressEvent::Page {
                rows: summary.rows,
                resource_writes: summary.resource_writes,
            });
            Ok(Paged::committed(summary, next, done, children))
        }
        Err(StoreError::StaleLease) => Ok(Paged::last(SweepSummary::default())),
        Err(error) => Err(SweepError::Store(error)),
    }
}

async fn store_commit(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    commit: PageCommit,
    keep: bool,
) -> Result<(inventory_engine::inventory::CommitResult, Option<WorkLease>), StoreError> {
    if keep {
        return context
            .store
            .commit_page_keeping(commit, context.lease_ms)
            .await;
    }
    Ok((context.store.commit_page(commit).await?, None))
}

fn report_commit(
    result: inventory_engine::inventory::CommitResult,
    done: bool,
    rows: u64,
) -> Result<SweepSummary, SweepError> {
    let writes = result
        .stats
        .resources_inserted
        .checked_add(result.stats.resources_changed)
        .and_then(|value| value.checked_add(result.stats.resources_deleted))
        .ok_or(SweepError::Operation("resource write count overflow"))?;
    if result.repeated_token {
        return Ok(summary(StoredOutcome::Partial, rows, writes));
    }
    if done {
        Ok(summary(StoredOutcome::Complete, rows, writes))
    } else {
        Ok(SweepSummary {
            resource_writes: writes,
            rows,
            ..SweepSummary::default()
        })
    }
}
#[cfg(test)]
mod database_catalog_tests;
#[cfg(test)]
mod ecs_status_product_tests;
#[cfg(test)]
mod endpoint_absence_tests {
    use super::*;
    use inventory_core::inventory::{
        AccountId, OperationId, Region, RegionId, ScopeKey, ServiceId,
    };

    fn scope(operation: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
        Ok(ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Regional(RegionId::parse("us-east-1")?),
            ServiceId::parse("ec2")?,
            OperationId::parse(operation)?,
            None,
        )?)
    }

    #[tokio::test]
    async fn known_absent_endpoint_settles_sibling_without_dispatch()
    -> Result<(), Box<dyn std::error::Error>> {
        let known = super::super::availability::KnownAbsentEndpoints::default();
        let absent = scope("DescribeInstances")?;
        let sibling = scope("DescribeVpcs")?;
        known
            .insert(&absent, "https://ec2.us-east-1.amazonaws.com")
            .await;
        let mut dispatched = false;
        let skip =
            endpoint_absent_skip(&known, &sibling, "https://ec2.us-east-1.amazonaws.com").await;
        if skip.is_none() {
            dispatched = true;
        }
        assert_eq!(
            skip,
            Some((
                StoredOutcome::Unobserved,
                super::super::availability::ENDPOINT_ABSENT_DETAIL,
            ))
        );
        assert!(!dispatched);
        assert_eq!(known.skipped_scopes(), 1);
        Ok(())
    }
}
