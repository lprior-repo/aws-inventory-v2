mod admission_timing;
mod assembly;
pub(crate) mod child;
pub(crate) mod consumer_index;
pub(crate) mod cursor;
#[cfg(test)]
mod iam_collection_tests;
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
    inventory::{DiscoveryContext, Region, ScopeKey, ScopeOutcome as StoredOutcome},
    record::Record,
};
use inventory_engine::inventory::{InventoryStore, PageCommit, StoreError, WorkLease, WorkSpec};
use inventory_sdk_runtime::dispatch;
use settlement::{finalize, finalize_at, finish_error, summary};

use super::{RuntimeContext, discovery, now_ms};
use crate::{CredentialSource, ScopeOutcomes, SweepError, SweepSummary, call};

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

fn settled(
    metrics: &crate::metrics::Accumulators,
    result: Result<SweepSummary, SweepError>,
) -> Result<Paged, SweepError> {
    if result.as_ref().is_ok_and(|summary| summary.scopes != 0) {
        metrics.durable_acknowledgement();
    }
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
    Box::pin(stage_lease(context, lease, keep)).await
}

async fn stage_lease(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: WorkLease,
    keep: bool,
) -> PageStage {
    let trace_start = tracing::enabled!(target: "inventory_timing", tracing::Level::TRACE)
        .then(std::time::Instant::now);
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
    if let Some(stage) = excluded_stage(context, &lease, plan, &setup.cursor) {
        return stage;
    }
    if let Some(stage) = crate::repeat_scan::stage::repeat_scan_stage(context, &lease, plan).await {
        return stage;
    }
    if let Some(stage) = derived_empty_stage(context, &lease, plan).await {
        return stage;
    }
    let prepare_start = trace_start.map(|_| std::time::Instant::now());
    let prepared = match Box::pin(preparation::prepare(context, &lease, plan, &setup.cursor)).await
    {
        Ok(prepared) => prepared,
        Err(error) => {
            return PageStage::Failure {
                error,
                output_shape: output_shape(plan).map(str::to_owned),
            };
        }
    };
    let inner_setup = if let Some(record) = context.evidence.take(&lease, plan) {
        let request = PageRequest {
            record: prepared.base.clone(),
            region: prepared.region.clone(),
        };
        let response = call::DecodedResponse {
            record,
            headers: http::HeaderMap::new(),
            http_version: None,
        };
        let stage = stage_response(context, lease.clone(), keep, setup, response, request).await;
        if matches!(&stage, PageStage::Commit { commit, rows: 1, .. } if commit.done
            && commit.observations.first().is_some_and(|o| lease.scope().parent().is_some_and(|p| p.id == o.key().id)))
        {
            context.bootstrap.metrics.skipped_children(1);
            tracing::trace!(target: "inventory_timing", kind = "listed_batch",
                service = plan.service_name(), operation = plan.operation_name(),
                region = lease.scope().region().as_str());
            return stage;
        }
        match preflight(context, &lease) {
            Ok(resolved_setup) => resolved_setup,
            Err(error) => {
                return PageStage::Failure {
                    error,
                    output_shape: None,
                };
            }
        }
    } else {
        setup
    };
    let prepared_at = trace_start.map(|_| std::time::Instant::now());
    let live = context.bootstrap.config.endpoint.is_none();
    let mut schedule = prepared.schedule(context, plan);
    let ticket = if live && context.bootstrap.dispatch.paces() {
        let queued = admission_timing::queue(
            &mut schedule,
            context.bootstrap.executor,
            plan,
            lease.scope().region(),
        )
        .await;
        if let Err(error) = queued {
            return PageStage::Failure {
                error: error.into(),
                output_shape: output_shape(plan).map(str::to_owned),
            };
        }
        let ticket = admit(context, plan, &lease).await;
        Some(ticket)
    } else {
        None
    };
    let cache_start = trace_start.map(|_| std::time::Instant::now());
    let base = request_base(
        &prepared.endpoint,
        context.bootstrap.config.endpoint.as_deref(),
    );
    if let Some((outcome, detail)) = endpoint_absent_skip(
        &context.bootstrap.metrics.known_absent_endpoints,
        lease.scope(),
        known_absence_identity(plan, base),
    ) {
        return PageStage::Finalize {
            outcome,
            detail: Some(detail),
        };
    }
    if let (Some(start), Some(prepare), Some(ready), Some(cache)) =
        (trace_start, prepare_start, prepared_at, cache_start)
    {
        tracing::trace!(target: "inventory_timing", kind = "page_ready",
            service = plan.service_name(), operation = plan.operation_name(),
            region = lease.scope().region().as_str(), generation = lease.generation(),
            start_us = context.bootstrap.metrics.offset_us(start),
            elapsed_us = ready.saturating_duration_since(start).as_micros(),
            prepare_us = ready.saturating_duration_since(prepare).as_micros(),
            cache_check_us = cache.elapsed().as_micros(), ok = true);
    }
    let (response, request) = match execute_page(context, plan, &lease, prepared, schedule).await {
        Ok(response) => response,
        Err(error) => {
            return PageStage::Failure {
                error,
                output_shape: output_shape(plan).map(str::to_owned),
            };
        }
    };
    let stage = stage_response(context, lease, keep, inner_setup, response, request).await;
    if let (Some(present_ticket), PageStage::Commit { commit, rows, .. }) = (ticket, &stage) {
        present_ticket.settle(if *rows > 0 || !commit.children.is_empty() {
            dispatch::Outcome::Yielded
        } else {
            dispatch::Outcome::Empty
        });
    }
    stage
}

fn excluded_stage(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
    cursor: &cursor::Cursor,
) -> Option<PageStage> {
    if context.bootstrap.config.endpoint.is_none()
        && super::availability::excludes(plan, lease.scope())
    {
        return Some(PageStage::Finalize {
            outcome: StoredOutcome::Unobserved,
            detail: Some(WorkSpec::REGION_UNAVAILABLE_DETAIL),
        });
    }
    if cursor.partial || cursor.pages >= context.bootstrap.config.max_pages {
        return Some(PageStage::Finalize {
            outcome: StoredOutcome::Partial,
            detail: None,
        });
    }
    None
}

async fn derived_empty_stage(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
) -> Option<PageStage> {
    if plan.service_name() == "sfn"
        && context
            .evidence
            .excludes_aliases(lease, context.bootstrap.executor)
            .await
    {
        context.bootstrap.metrics.skipped_children(1);
        tracing::trace!(
            target: "inventory_timing",
            kind = "derived_empty",
            service = plan.service_name(),
            operation = plan.operation_name(),
            region = lease.scope().region().as_str(),
            reason = "no_state_machine_version"
        );
        return Some(PageStage::Finalize {
            outcome: StoredOutcome::Complete,
            detail: Some("No published version in complete ListStateMachineVersions inventory"),
        });
    }
    if plan.service_name() == "lambda"
        && let Some(versions) = &context.lambda_versions
        && versions
            .excludes_provisioned(lease, context.bootstrap.executor)
            .await
    {
        context.bootstrap.metrics.skipped_children(1);
        tracing::trace!(
            target: "inventory_timing",
            kind = "derived_empty",
            service = plan.service_name(),
            operation = plan.operation_name(),
            region = lease.scope().region().as_str(),
            reason = "no_published_version"
        );
        return Some(PageStage::Finalize {
            outcome: StoredOutcome::Complete,
            detail: Some("No published version in complete regional ListFunctions inventory"),
        });
    }
    None
}

async fn admit<'gate>(
    context: &RuntimeContext<'gate, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
) -> dispatch::Ticket<'gate> {
    let region = lease.scope().region();
    let lane = lease_lane(context, lease);
    admission_timing::admit(context.bootstrap.dispatch, plan, region, lane).await
}

fn lease_lane(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: &WorkLease,
) -> dispatch::Lane {
    if lease.token().is_some() {
        return dispatch::Lane::Continuation;
    }
    let leads = context.lead_roots.get();
    if !lease.context().is_empty() || leads.is_some_and(|leads| leads.contains(lease.scope())) {
        return dispatch::Lane::Lead;
    }
    let region = lease.scope().region();
    if matches!(region, Region::Global) || region.as_str() == context.bootstrap.home.as_str() {
        return dispatch::Lane::Home;
    }
    dispatch::Lane::Normal
}

fn request_base<'a>(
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

fn known_absence_identity<'a>(plan: &CallablePlan<'_>, base: &'a str) -> Option<&'a str> {
    match plan.operation().host_prefix() {
        Ok(None | Some("")) => Some(base),
        Ok(Some(_)) | Err(_) => None,
    }
}

fn endpoint_absent_skip(
    known: &super::availability::KnownAbsentEndpoints,
    scope: &ScopeKey,
    endpoint: Option<&str>,
) -> Option<(StoredOutcome, &'static str)> {
    let resolved_endpoint = endpoint?;
    if known.contains(scope, resolved_endpoint) {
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
    schedule: call::Schedule,
) -> Result<(call::DecodedResponse, PageRequest), SweepError> {
    let (response, request) = match prepared.send(context, plan, schedule).await {
        Ok(response) => response,
        Err(error) => {
            if matches!(
                &error,
                SweepError::Api(inventory_engine::limiter::ApiError::EndpointAbsent)
            ) && let Some(identity) = known_absence_identity(
                plan,
                request_base(
                    &prepared.endpoint,
                    context.bootstrap.config.endpoint.as_deref(),
                ),
            ) {
                context
                    .bootstrap
                    .metrics
                    .known_absent_endpoints
                    .insert(lease.scope(), identity);
            }
            return Err(error);
        }
    };
    let inner_request = PageRequest {
        record: request,
        region: prepared.region,
    };
    Ok((response, inner_request))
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
    expected_children: Vec<ScopeKey>,
    next: Option<cursor::Advance>,
    rows: u64,
    skipped_child_requests: u64,
}
pub(crate) enum PageStage {
    Commit {
        commit: Box<PageCommit>,
        keep: bool,
        rows: u64,
        skipped: u64,
        expected_children: Vec<ScopeKey>,
    },
    Finalize {
        outcome: StoredOutcome,
        detail: Option<&'static str>,
    },
    FinalizeAt {
        outcome: StoredOutcome,
        detail: Option<&'static str>,
        observed_at_ms: i64,
    },
    CarryForward {
        previous_sweep: inventory_engine::inventory::SweepId,
        observed_at_ms: i64,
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
            Self::Commit { .. }
            | Self::Finalize { .. }
            | Self::FinalizeAt { .. }
            | Self::CarryForward { .. }
            | Self::Failure { .. } => None,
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
    context
        .evidence
        .check_versions(&lease, plan, &response.record);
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
    if let Err(error) = assembly::checkpoint(context.bootstrap.executor) {
        return PageStage::Failure {
            error,
            output_shape: None,
        };
    }
    if let Err(error) = child::reconcile_scopes(&parts.expected_children, &parts.children) {
        return PageStage::Failure {
            error,
            output_shape: None,
        };
    }
    if context.bootstrap.config.endpoint.is_none() {
        mark_unavailable_children(context, &mut parts.children);
    }
    let done = parts.next.is_none();
    let rows = parts.rows;
    let skipped = parts.skipped_child_requests;
    let expected_children = std::mem::take(&mut parts.expected_children);
    match page_commit(lease, parts, done) {
        Ok(commit) => PageStage::Commit {
            commit: Box::new(commit),
            keep,
            rows,
            skipped,
            expected_children,
        },
        Err(error) => PageStage::Failure {
            error,
            output_shape: None,
        },
    }
}

fn mark_unavailable_children(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    children: &mut [inventory_engine::inventory::WorkSpec],
) {
    for work in children {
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

fn finish_failed_listing(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: &WorkLease,
    stage: &PageStage,
) {
    if let Some(versions) = &context.lambda_versions
        && lease.scope().service().as_str() == "lambda"
        && lease.scope().operation().as_str() == "ListFunctions"
        && !matches!(stage, PageStage::Commit { .. })
    {
        versions.finish(lease.scope().region(), false);
    }
}

pub(super) async fn commit_stage(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    stage: PageStage,
    lease: WorkLease,
) -> Result<Paged, SweepError> {
    let pending = context.evidence.pending(&lease, &stage);
    finish_failed_listing(context, &lease, &stage);
    match stage {
        PageStage::Commit {
            mut commit,
            keep,
            rows,
            skipped,
            expected_children,
        } => {
            commit.lease = lease;
            let result =
                commit_page(context, *commit, keep, (rows, skipped), expected_children).await;
            if let Some(signal) = pending {
                signal.send_replace(Some(
                    result
                        .as_ref()
                        .is_ok_and(|page| page.summary.outcomes.complete == 1),
                ));
            }
            result
        }
        PageStage::Finalize { outcome, detail } => settled(
            context.bootstrap.metrics,
            finalize(context.store, lease, outcome, detail).await,
        ),
        PageStage::FinalizeAt {
            outcome,
            detail,
            observed_at_ms,
        } => settled(
            context.bootstrap.metrics,
            finalize_at(context.store, lease, outcome, detail, observed_at_ms).await,
        ),
        PageStage::CarryForward {
            previous_sweep,
            observed_at_ms,
            detail,
        } => {
            let result = settlement::carry_forward(
                context.store,
                lease.clone(),
                &previous_sweep,
                observed_at_ms,
                detail,
            )
            .await;
            if matches!(result, Err(SweepError::Store(inventory_engine::inventory::StoreError::CarryStaleLease))) {
                return settled(context.bootstrap.metrics, Ok(SweepSummary::default()));
            }
            if result.is_err() {
                context.repeat_scan.bypass_scope(lease.scope());
                let stage = Box::pin(stage_lease(context, lease.clone(), false)).await;
                return Box::pin(commit_stage(context, stage, lease)).await;
            }
            settled(context.bootstrap.metrics, result)
        }
        PageStage::Failure {
            error: SweepError::Api(inventory_engine::limiter::ApiError::BucketSaturated),
            ..
        } if !context.bootstrap.executor.is_cancelled() => {
            let scope = lease.scope();
            tracing::trace!(target: "inventory_sched", kind = "scope_recovery",
                service = scope.service().as_str(), operation = scope.operation().as_str(),
                region = scope.region().as_str(), reason = "bucket_saturated");
            match context.store.release_lease(lease).await {
                Ok(()) => Ok(Paged::committed(
                    SweepSummary::default(),
                    None,
                    false,
                    false,
                )),
                Err(StoreError::StaleLease) => Ok(Paged::last(SweepSummary::default())),
                Err(error) => Err(SweepError::Store(error)),
            }
        }
        PageStage::Failure {
            error: SweepError::Api(inventory_engine::limiter::ApiError::RetryExhausted { kind, .. }),
            ..
        } if lease.generation() == 1 && !context.bootstrap.executor.is_cancelled() => {
            let scope = lease.scope();
            tracing::trace!(target: "inventory_sched", kind = "scope_recovery",
                service = scope.service().as_str(), operation = scope.operation().as_str(),
                region = scope.region().as_str(), reason = ?kind);
            match context.store.release_lease(lease).await {
                Ok(()) => Ok(Paged::committed(
                    SweepSummary::default(),
                    None,
                    false,
                    false,
                )),
                Err(StoreError::StaleLease) => Ok(Paged::last(SweepSummary::default())),
                Err(error) => Err(SweepError::Store(error)),
            }
        }
        PageStage::Failure {
            error,
            output_shape,
        } => settled(
            context.bootstrap.metrics,
            finish_error(context.store, lease, error, output_shape.as_deref()).await,
        ),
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
    (rows, skipped): (u64, u64),
    expected_children: Vec<ScopeKey>,
) -> Result<Paged, SweepError> {
    let done = commit.done;
    let children = !commit.children.is_empty();
    let lease = commit.lease.clone();
    let started = std::time::Instant::now();
    let traced = tracing::enabled!(target: "inventory_timing", tracing::Level::TRACE)
        || tracing::enabled!(target: "inventory_sched", tracing::Level::TRACE);
    let batch = context.evidence.collect(&commit);
    let admitted_children: std::collections::BTreeSet<_> = expected_children
        .iter()
        .filter(|scope| scope.parent().is_some())
        .cloned()
        .collect();
    let listing = context
        .lambda_versions
        .as_ref()
        .zip(context.bulk_lambda)
        .filter(|_| {
            commit.lease.scope().service().as_str() == "lambda"
                && commit.lease.scope().operation().as_str() == "ListFunctions"
        })
        .map(|(versions, field)| {
            versions.record(&commit, field);
            (versions, commit.lease.scope().region().clone())
        });
    let result = store_commit(context, commit, keep, expected_children).await;
    if let Some(present_rows) = batch
        && result.as_ref().is_ok_and(|(page, _)| !page.repeated_token)
    {
        context.evidence.publish(present_rows);
    }
    if let Some((versions, region)) = listing {
        let committed = result.as_ref().is_ok_and(|(page, _)| !page.repeated_token);
        if done || !committed {
            versions.finish(&region, done && committed);
        }
    }
    record_commit_timing(
        context,
        &lease,
        &result,
        (started, traced),
        (keep, rows, done),
    );
    match result {
        Ok((matched_result, next)) => {
            context.bootstrap.metrics.skipped_children(skipped);
            context
                .child_scope_census
                .lock()
                .map_err(|_| SweepError::Operation("child scope census lock poisoned"))?
                .extend(admitted_children);
            let paged = report_commit(matched_result, next, done, children, rows)?;
            context.progress.emit(|| crate::ProgressEvent::Page {
                rows: paged.summary.rows,
                resource_writes: paged.summary.resource_writes,
            });
            Ok(paged)
        }
        Err(StoreError::StaleLease) => Ok(Paged::last(SweepSummary::default())),
        Err(error) => Err(SweepError::Store(error)),
    }
}

fn record_commit_timing(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: &WorkLease,
    result: &Result<(inventory_engine::inventory::CommitResult, Option<WorkLease>), StoreError>,
    (started, traced): (std::time::Instant, bool),
    (keep, rows, done): (bool, u64, bool),
) {
    if let (true, Ok((committed, None))) = (traced, result)
        && !done
    {
        let scope = lease.scope();
        tracing::trace!(target: "inventory_sched", kind = "requeued",
            service = scope.service().as_str(), operation = scope.operation().as_str(),
            region = scope.region().as_str(), generation = lease.generation(),
            asked_to_keep = keep, repeated_token = committed.repeated_token);
    }
    context.bootstrap.metrics.committed_scope(
        &crate::lookup::Key(
            lease.scope().service().as_str(),
            lease.scope().operation().as_str(),
            lease.scope().region().as_str(),
        ),
        started,
        result.is_ok(),
    );
    if traced {
        let scope = lease.scope();
        tracing::trace!(target: "inventory_timing", kind = "page_commit",
            service = scope.service().as_str(), operation = scope.operation().as_str(),
            region = scope.region().as_str(), generation = lease.generation(),
            start_us = context.bootstrap.metrics.offset_us(started),
            elapsed_us = started.elapsed().as_micros(), rows, done, ok = result.is_ok());
    }
}

async fn store_commit(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    commit: PageCommit,
    keep: bool,
    expected_children: Vec<ScopeKey>,
) -> Result<(inventory_engine::inventory::CommitResult, Option<WorkLease>), StoreError> {
    context
        .store
        .commit_page_with_expected_children(
            commit,
            expected_children,
            keep.then_some(context.lease_ms),
        )
        .await
}

fn report_commit(
    result: inventory_engine::inventory::CommitResult,
    next: Option<WorkLease>,
    done: bool,
    children: bool,
    rows: u64,
) -> Result<Paged, SweepError> {
    let writes = result
        .stats
        .resources_inserted
        .checked_add(result.stats.resources_changed)
        .and_then(|value| value.checked_add(result.stats.resources_deleted))
        .ok_or(SweepError::Operation("resource write count overflow"))?;
    let summary = if result.repeated_token {
        summary(StoredOutcome::Partial, rows, writes)
    } else if done {
        summary(StoredOutcome::Complete, rows, writes)
    } else {
        SweepSummary {
            resource_writes: writes,
            rows,
            ..SweepSummary::default()
        }
    };
    let settled = done || result.repeated_token;
    Ok(Paged::committed(summary, next, settled, children))
}
#[cfg(test)]
mod commit_report_tests {
    use super::*;
    use inventory_engine::inventory::{ChangeStats, CommitResult};

    #[test]
    fn a_repeated_token_settles_the_scope_and_wakes_no_claimer()
    -> Result<(), Box<dyn std::error::Error>> {
        let committed = |repeated_token| CommitResult {
            stats: ChangeStats::default(),
            next_generation: None,
            repeated_token,
        };
        let settled = report_commit(committed(true), None, false, false, 4)?;
        assert_eq!(settled.summary.outcomes.partial, 1);
        assert!(!settled.work_available);

        let requeued = report_commit(committed(false), None, false, false, 4)?;
        assert_eq!(requeued.summary.scopes, 0);
        assert!(requeued.work_available);
        Ok(())
    }
}
#[cfg(test)]
mod database_catalog_tests;
#[cfg(test)]
mod ecs_status_product_tests;
#[cfg(test)]
mod endpoint_absence_tests {
    use super::*;
    use crate::execution::test_catalog;
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use inventory_core::inventory::{
        AccountId, OperationId, Region, RegionId, ScopeKey, ServiceId,
    };

    const EC2_BASE: &str = "https://ec2.us-east-1.amazonaws.com";
    const OMICS_BASE: &str = "https://omics.us-east-1.amazonaws.com";

    fn scope(service: &str, operation: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
        Ok(ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Regional(RegionId::parse("us-east-1")?),
            ServiceId::parse(service)?,
            OperationId::parse(operation)?,
            None,
        )?)
    }

    #[test]
    fn prefixed_omics_plans_have_no_known_absence_identity()
    -> Result<(), Box<dyn std::error::Error>> {
        let bytes = test_catalog::compile(
            "omics",
            "2022-11-28",
            &["ListAnnotationStores", "ListRunGroups"],
            None,
            |_, _| Ok(()),
        )?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        for operation in ["ListAnnotationStores", "ListRunGroups"] {
            let plan = catalog.lookup("omics", operation).ok_or("plan absent")?;
            assert!(plan.operation().host_prefix()?.is_some());
            assert_eq!(known_absence_identity(plan, OMICS_BASE), None);
        }
        Ok(())
    }

    #[test]
    fn unprefixed_ec2_plan_keeps_base_identity() -> Result<(), Box<dyn std::error::Error>> {
        let bytes =
            test_catalog::compile("ec2", "2016-11-15", &["DescribeInstances"], None, |_, _| {
                Ok(())
            })?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let plan = catalog
            .lookup("ec2", "DescribeInstances")
            .ok_or("plan absent")?;
        assert!(plan.operation().host_prefix()?.is_none());
        assert_eq!(known_absence_identity(plan, EC2_BASE), Some(EC2_BASE));
        Ok(())
    }

    #[test]
    fn unprefixed_absence_settles_sibling_and_prefixed_identity_settles_nothing()
    -> Result<(), Box<dyn std::error::Error>> {
        let ec2_bytes = test_catalog::compile(
            "ec2",
            "2016-11-15",
            &["DescribeInstances", "DescribeVpcs"],
            None,
            |_, _| Ok(()),
        )?;
        let ec2 = RuntimeCatalog::from_bytes(&ec2_bytes)?;
        let omics_bytes = test_catalog::compile(
            "omics",
            "2022-11-28",
            &["ListAnnotationStores", "ListRunGroups"],
            None,
            |_, _| Ok(()),
        )?;
        let omics = RuntimeCatalog::from_bytes(&omics_bytes)?;
        let known = super::super::availability::KnownAbsentEndpoints::default();

        let describe = ec2
            .lookup("ec2", "DescribeInstances")
            .ok_or("plan absent")?;
        let identity = known_absence_identity(describe, EC2_BASE).ok_or("ec2 identity")?;
        known.insert(&scope("ec2", "DescribeInstances")?, identity);
        assert_eq!(
            endpoint_absent_skip(&known, &scope("ec2", "DescribeVpcs")?, Some(identity)),
            Some((
                StoredOutcome::Unobserved,
                "Skipped after an earlier lookup returned no address for this AWS service endpoint",
            ))
        );
        assert_eq!(known.skipped_scopes(), 1);

        let list = omics
            .lookup("omics", "ListAnnotationStores")
            .ok_or("plan absent")?;
        let omics_identity = known_absence_identity(list, OMICS_BASE);
        assert_eq!(omics_identity, None);
        assert_eq!(
            endpoint_absent_skip(&known, &scope("omics", "ListRunGroups")?, omics_identity),
            None
        );
        assert_eq!(known.skipped_scopes(), 1);
        Ok(())
    }
}
