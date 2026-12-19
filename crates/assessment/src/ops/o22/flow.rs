use crate::evidence::e03::{
    self, EnrichmentRequest, PageQueryStatus, PageReader, QueryCompletion, ReadBatch, ReadBudget,
    ReadConsent, ReadNeed, RuleNeed, SourceProvenance, StopReason, UnavailableReason,
};
use crate::ops::health_change::{
    HealthEventCategory, HealthEventRecord, ScheduledChange, parse_health_batch_report,
};
use crate::snapshot::s02::{MAX_SWEEP_ACCOUNTS, MAX_SWEEP_REGIONS, SweepSnapshot};
use inventory_core::inventory::{ResourceKey, ScopeOutcome};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::decision::{OrganizationHealthStatus, OrganizationHealthUnknownReason};
use super::decision::{
    bounded_total, later_event_index, next_page_count, page_report_consistent, scope_count_admitted,
};
use super::model::{
    OrganizationHealthError, OrganizationHealthOperation, OrganizationHealthPage,
    OrganizationHealthQuery, OrganizationHealthResult, OrganizationHealthScope,
    OrganizationHealthValue, OrganizationScheduledEvent,
};
use super::{
    ENTITIES_RULE_ID, HEALTH_SOURCE_ID, MAX_ORGANIZATION_HEALTH_ENTITIES,
    MAX_ORGANIZATION_HEALTH_EVENTS, MAX_ORGANIZATION_HEALTH_PAGE_COST_MICROS,
    MAX_ORGANIZATION_HEALTH_SCOPES,
};

#[derive(Debug)]
struct EventCollection {
    events: Vec<Vec<HealthEventRecord>>,
    statuses: Vec<QueryCompletion>,
    pages: Vec<OrganizationHealthPage>,
    stop: Option<StopReason>,
    calls: usize,
    response_bytes: usize,
    cost: u64,
}

#[derive(Debug)]
struct EntityCollection {
    entities: Vec<Vec<ResourceKey>>,
    statuses: Vec<QueryCompletion>,
    pages: Vec<OrganizationHealthPage>,
    stop: Option<StopReason>,
    calls: usize,
    response_bytes: usize,
    cost: u64,
}

struct EventBatchState<'a> {
    statuses: &'a mut [QueryCompletion],
    events: &'a mut [Vec<HealthEventRecord>],
    seen: &'a mut [bool],
    counts: &'a mut [usize],
    retained_events: &'a mut usize,
    pages: &'a mut Vec<OrganizationHealthPage>,
}

struct EntityQueryPlan {
    queries: Vec<OrganizationHealthQuery>,
    needs: Vec<ReadNeed<OrganizationHealthQuery>>,
    changes_by_scope: Vec<Vec<ScheduledChange>>,
}

pub fn organization_scope_count_admitted(accounts: usize, regions: usize) -> bool {
    scope_count_admitted(
        accounts,
        regions,
        MAX_SWEEP_ACCOUNTS,
        MAX_SWEEP_REGIONS,
        MAX_ORGANIZATION_HEALTH_SCOPES,
    )
}

pub fn organization_health_scopes(
    snapshot: &SweepSnapshot,
) -> Result<Vec<OrganizationHealthScope>, OrganizationHealthError> {
    super::scope::assess(snapshot)
}

fn validate_budget(budget: ReadBudget) -> bool {
    budget.time_limit <= e03::MAX_TIME
        && budget.max_calls <= e03::MAX_CALLS
        && budget.max_response_bytes <= e03::MAX_RESPONSE_BYTES
}

fn unknown_for_unavailable(reason: UnavailableReason) -> OrganizationHealthUnknownReason {
    match reason {
        UnavailableReason::NotConsented | UnavailableReason::Denied => {
            OrganizationHealthUnknownReason::Denied
        }
        UnavailableReason::Throttled | UnavailableReason::Failed => {
            OrganizationHealthUnknownReason::Failed
        }
        UnavailableReason::Unsupported => OrganizationHealthUnknownReason::Unsupported,
        UnavailableReason::Partial => OrganizationHealthUnknownReason::Partial,
        UnavailableReason::Unobserved => OrganizationHealthUnknownReason::Unobserved,
        UnavailableReason::BudgetExceeded => OrganizationHealthUnknownReason::BudgetExceeded,
        UnavailableReason::DeadlineExceeded => OrganizationHealthUnknownReason::DeadlineExceeded,
        UnavailableReason::Cancelled => OrganizationHealthUnknownReason::Cancelled,
        UnavailableReason::InvalidResponse => OrganizationHealthUnknownReason::InvalidResponse,
        UnavailableReason::Allocation => OrganizationHealthUnknownReason::Allocation,
    }
}

fn unavailable_for_stop(stop: Option<StopReason>) -> UnavailableReason {
    match stop {
        Some(StopReason::BudgetExceeded) => UnavailableReason::BudgetExceeded,
        Some(StopReason::DeadlineExceeded) => UnavailableReason::DeadlineExceeded,
        Some(StopReason::Cancelled) => UnavailableReason::Cancelled,
        Some(StopReason::SourceDenied) => UnavailableReason::Denied,
        Some(StopReason::SourceThrottled) => UnavailableReason::Throttled,
        Some(StopReason::SourceUnsupported) => UnavailableReason::Unsupported,
        Some(StopReason::SourceFailed) => UnavailableReason::Failed,
        Some(StopReason::InvalidRequest | StopReason::InvalidResponse) => {
            UnavailableReason::InvalidResponse
        }
        Some(StopReason::Allocation) => UnavailableReason::Allocation,
        None => UnavailableReason::Unobserved,
    }
}

fn event_queries(
    scopes: &[OrganizationHealthScope],
) -> Result<
    (
        Vec<OrganizationHealthQuery>,
        Vec<ReadNeed<OrganizationHealthQuery>>,
    ),
    OrganizationHealthError,
> {
    build_queries(scopes, OrganizationHealthOperation::Events)
}

fn build_queries(
    scopes: &[OrganizationHealthScope],
    operation: OrganizationHealthOperation,
) -> Result<
    (
        Vec<OrganizationHealthQuery>,
        Vec<ReadNeed<OrganizationHealthQuery>>,
    ),
    OrganizationHealthError,
> {
    let eligible = scopes
        .iter()
        .filter(|scope| scope.outcome == ScopeOutcome::Complete)
        .count();
    if eligible > e03::MAX_NEEDS {
        return Err(OrganizationHealthError::QueryLimit);
    }
    let mut queries = Vec::new();
    let mut needs = Vec::new();
    queries
        .try_reserve_exact(eligible)
        .map_err(|_| OrganizationHealthError::Allocation)?;
    needs
        .try_reserve_exact(eligible)
        .map_err(|_| OrganizationHealthError::Allocation)?;
    for (scope_index, scope) in scopes.iter().enumerate() {
        if scope.outcome != ScopeOutcome::Complete {
            continue;
        }
        let query = OrganizationHealthQuery {
            scope_index,
            account: scope.account.clone(),
            region: scope.region.clone(),
            operation,
            event_arn: None,
        };
        let mut rule_needs = Vec::new();
        rule_needs
            .try_reserve_exact(1)
            .map_err(|_| OrganizationHealthError::Allocation)?;
        rule_needs.push(RuleNeed::new(String::from(operation.rule_id())));
        needs.push(ReadNeed::new(query.clone(), rule_needs));
        queries.push(query);
    }
    Ok((queries, needs))
}

fn enrichment_request(
    needs: Vec<ReadNeed<OrganizationHealthQuery>>,
    consent: ReadConsent,
    budget: ReadBudget,
) -> Result<EnrichmentRequest<OrganizationHealthQuery>, OrganizationHealthError> {
    let mut batches = Vec::new();
    batches
        .try_reserve_exact(needs.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    for need in needs {
        let mut batch_needs = Vec::new();
        batch_needs
            .try_reserve_exact(1)
            .map_err(|_| OrganizationHealthError::Allocation)?;
        batch_needs.push(need);
        batches.push(ReadBatch::new(
            batch_needs,
            MAX_ORGANIZATION_HEALTH_PAGE_COST_MICROS,
        ));
    }
    Ok(EnrichmentRequest::new(batches, consent, budget))
}

fn query_status(
    report: &e03::EnrichmentReport<OrganizationHealthQuery, OrganizationHealthValue>,
    query: &OrganizationHealthQuery,
) -> QueryCompletion {
    report
        .batches
        .iter()
        .flat_map(|batch| batch.queries.iter())
        .find(|entry| &entry.query == query)
        .map_or_else(
            || QueryCompletion::Unavailable(unavailable_for_stop(report.stop)),
            |entry| entry.status,
        )
}

fn query_statuses(
    report: &e03::EnrichmentReport<OrganizationHealthQuery, OrganizationHealthValue>,
    queries: &[OrganizationHealthQuery],
) -> Result<Vec<QueryCompletion>, OrganizationHealthError> {
    let mut statuses = Vec::new();
    statuses
        .try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    for query in queries {
        statuses.push(query_status(report, query));
    }
    Ok(statuses)
}

fn query_index(
    queries: &[OrganizationHealthQuery],
    query: &OrganizationHealthQuery,
) -> Result<usize, OrganizationHealthError> {
    queries
        .iter()
        .position(|candidate| candidate == query)
        .ok_or(OrganizationHealthError::InvalidResponse)
}

fn valid_source_scope(provenance: &SourceProvenance, query: &OrganizationHealthQuery) -> bool {
    let Some(suffix) = provenance.scope_id.strip_prefix(query.account.as_str()) else {
        return false;
    };
    provenance.source_id == HEALTH_SOURCE_ID
        && suffix
            .strip_prefix('/')
            .is_some_and(|value| value == query.region.as_str())
}

fn collect_event_batch(
    batch: e03::BatchReport<OrganizationHealthQuery, OrganizationHealthValue>,
    queries: &[OrganizationHealthQuery],
    state: &mut EventBatchState<'_>,
) -> Result<(), OrganizationHealthError> {
    if batch.queries.len() != 1 {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    let query = batch
        .queries
        .first()
        .map(|entry| &entry.query)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    let index = query_index(queries, query)?;
    let status = batch
        .queries
        .first()
        .map(|entry| entry.status)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    let marker = state
        .seen
        .get_mut(index)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    if *marker || state.statuses.get(index).copied() != Some(status) {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    *marker = true;
    let target = state
        .events
        .get_mut(index)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    let count = state
        .counts
        .get_mut(index)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    let mut last_status = None;
    for page in batch.pages {
        if page.queries.len() != 1 || !valid_source_scope(&page.provenance, query) {
            return Err(OrganizationHealthError::InvalidResponse);
        }

        let Some(next) = next_page_count(*count, page.page_index) else {
            *state
                .statuses
                .get_mut(index)
                .ok_or(OrganizationHealthError::InvalidResponse)? =
                QueryCompletion::Unavailable(UnavailableReason::InvalidResponse);
            target.clear();
            return Ok(());
        };
        *count = next;
        let entry = page
            .queries
            .into_iter()
            .next()
            .ok_or(OrganizationHealthError::InvalidResponse)?;
        if entry.query_index != 0 {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        last_status = Some(entry.status);
        state
            .pages
            .try_reserve(1)
            .map_err(|_| OrganizationHealthError::Allocation)?;
        state.pages.push(OrganizationHealthPage {
            scope_index: query.scope_index,
            query_index: index,
            operation: OrganizationHealthOperation::Events,
            page_index: page.page_index,
            response_bytes: page.response_bytes,
            status: entry.status,
            provenance: page.provenance,
        });
        if status == QueryCompletion::Complete && entry.status == PageQueryStatus::Complete {
            retain_event_values(entry.values, query, target, state.retained_events)?;
        }
    }
    let effective_status = state
        .statuses
        .get(index)
        .copied()
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    if effective_status == QueryCompletion::Complete
        && (batch.completion != e03::BatchCompletion::Complete
            || last_status != Some(PageQueryStatus::Complete))
    {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    if effective_status != QueryCompletion::Complete
        && status != QueryCompletion::Complete
        && batch.completion == e03::BatchCompletion::Complete
    {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    Ok(())
}

async fn collect_events<R: PageReader<OrganizationHealthQuery, Value = OrganizationHealthValue>>(
    reader: &mut R,
    queries: &[OrganizationHealthQuery],
    needs: Vec<ReadNeed<OrganizationHealthQuery>>,
    consent: ReadConsent,
    budget: ReadBudget,
    cancel: &CancellationToken,
) -> Result<EventCollection, OrganizationHealthError> {
    if queries.len() != needs.len() {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    if queries.is_empty() {
        return Ok(EventCollection {
            events: Vec::new(),
            statuses: Vec::new(),
            pages: Vec::new(),
            stop: None,
            calls: 0,
            response_bytes: 0,
            cost: 0,
        });
    }
    let report = e03::execute(reader, enrichment_request(needs, consent, budget)?, cancel).await;
    if report.batches.len() > queries.len() {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    let mut statuses = query_statuses(&report, queries)?;
    let mut events = Vec::new();
    events
        .try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    events.resize_with(queries.len(), Vec::new);
    let mut batch_seen = Vec::new();
    batch_seen
        .try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    batch_seen.resize(queries.len(), false);
    let mut page_counts = Vec::new();
    page_counts
        .try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    page_counts.resize(queries.len(), 0usize);
    let mut pages = Vec::new();
    pages
        .try_reserve_exact(report.calls_made)
        .map_err(|_| OrganizationHealthError::Allocation)?;
    let mut retained_events = 0usize;
    for batch in report.batches {
        collect_event_batch(
            batch,
            queries,
            &mut EventBatchState {
                statuses: &mut statuses,
                events: &mut events,
                seen: &mut batch_seen,
                counts: &mut page_counts,
                retained_events: &mut retained_events,
                pages: &mut pages,
            },
        )?;
    }
    for (index, status) in statuses.iter().enumerate() {
        if *status == QueryCompletion::Complete
            && !batch_seen
                .get(index)
                .copied()
                .ok_or(OrganizationHealthError::InvalidResponse)?
        {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        if !page_report_consistent(
            *status == QueryCompletion::Complete,
            *page_counts
                .get(index)
                .ok_or(OrganizationHealthError::InvalidResponse)?,
        ) {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        if *status != QueryCompletion::Complete {
            events
                .get_mut(index)
                .ok_or(OrganizationHealthError::InvalidResponse)?
                .clear();
        }
    }
    Ok(EventCollection {
        events,
        statuses,
        pages,
        stop: report.stop,
        calls: report.calls_made,
        response_bytes: report.response_bytes,
        cost: report.cost_spent_micros,
    })
}

fn retain_event_values(
    values: Vec<OrganizationHealthValue>,
    query: &OrganizationHealthQuery,
    events: &mut Vec<HealthEventRecord>,
    retained_events: &mut usize,
) -> Result<(), OrganizationHealthError> {
    for value in values {
        let OrganizationHealthValue::Event(record) = value else {
            return Err(OrganizationHealthError::InvalidResponse);
        };
        if record.region() != &query.region {
            return Err(OrganizationHealthError::InvalidEventBatch);
        }
        if record.category() != HealthEventCategory::ScheduledChange {
            continue;
        }
        if record.event_arn().split(':').nth(3) != Some(query.region.as_str()) {
            return Err(OrganizationHealthError::InvalidEventBatch);
        }
        let total = bounded_total(*retained_events, 1, MAX_ORGANIZATION_HEALTH_EVENTS)
            .ok_or(OrganizationHealthError::EventLimit)?;
        events
            .try_reserve(1)
            .map_err(|_| OrganizationHealthError::Allocation)?;
        events.push(record);
        *retained_events = total;
    }
    Ok(())
}

fn entity_queries(
    scopes: &[OrganizationHealthScope],
    events_by_query: Vec<Vec<HealthEventRecord>>,
    event_queries: &[OrganizationHealthQuery],
    event_statuses: &[QueryCompletion],
) -> Result<EntityQueryPlan, OrganizationHealthError> {
    if events_by_query.len() != event_queries.len() || events_by_query.len() != event_statuses.len()
    {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    let mut changes_by_scope = Vec::new();
    changes_by_scope
        .try_reserve_exact(scopes.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    changes_by_scope.resize_with(scopes.len(), Vec::new);
    let mut queries = Vec::new();
    let mut needs = Vec::new();
    let mut total_events = 0usize;
    for (index, records) in events_by_query.into_iter().enumerate() {
        if event_statuses.get(index).copied() != Some(QueryCompletion::Complete) {
            continue;
        }
        let event_query = event_queries
            .get(index)
            .ok_or(OrganizationHealthError::InvalidResponse)?;
        let parsed = parse_health_batch_report(records)
            .map_err(|_| OrganizationHealthError::InvalidEventBatch)?;
        total_events = bounded_total(total_events, parsed.len(), MAX_ORGANIZATION_HEALTH_EVENTS)
            .ok_or(OrganizationHealthError::EventLimit)?;
        let scope = scopes
            .get(event_query.scope_index)
            .ok_or(OrganizationHealthError::InvalidResponse)?;
        let latest = supersede_changes(parsed)?;
        bounded_total(queries.len(), latest.len(), e03::MAX_NEEDS)
            .filter(|count| *count <= e03::MAX_CALLS)
            .ok_or(OrganizationHealthError::QueryLimit)?;
        let mut changes = Vec::new();
        changes
            .try_reserve_exact(latest.len())
            .map_err(|_| OrganizationHealthError::Allocation)?;
        for change in latest {
            let query = OrganizationHealthQuery {
                scope_index: event_query.scope_index,
                account: scope.account.clone(),
                region: scope.region.clone(),
                operation: OrganizationHealthOperation::AffectedEntities,
                event_arn: Some(String::from(change.event_arn())),
            };
            let mut rule_needs = Vec::new();
            rule_needs
                .try_reserve_exact(1)
                .map_err(|_| OrganizationHealthError::Allocation)?;
            rule_needs.push(RuleNeed::new(String::from(ENTITIES_RULE_ID)));
            queries
                .try_reserve(1)
                .map_err(|_| OrganizationHealthError::Allocation)?;
            needs
                .try_reserve(1)
                .map_err(|_| OrganizationHealthError::Allocation)?;
            changes
                .try_reserve(1)
                .map_err(|_| OrganizationHealthError::Allocation)?;
            needs.push(ReadNeed::new(query.clone(), rule_needs));
            queries.push(query);
            changes.push(change);
        }
        changes_by_scope
            .get_mut(event_query.scope_index)
            .ok_or(OrganizationHealthError::InvalidResponse)?
            .extend(changes);
    }
    Ok(EntityQueryPlan {
        queries,
        needs,
        changes_by_scope,
    })
}

fn supersede_changes(
    changes: Vec<ScheduledChange>,
) -> Result<Vec<ScheduledChange>, OrganizationHealthError> {
    let mut order = Vec::new();
    order
        .try_reserve_exact(changes.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    for (index, change) in changes.iter().enumerate() {
        order.push((index, change.event_arn()));
    }
    order.sort_unstable_by(|left, right| left.1.cmp(right.1).then_with(|| left.0.cmp(&right.0)));
    let mut kept = Vec::new();
    kept.try_reserve_exact(changes.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    let mut position = 0usize;
    while position < order.len() {
        let first = order
            .get(position)
            .ok_or(OrganizationHealthError::InvalidEventBatch)?;
        let mut end = position
            .checked_add(1)
            .ok_or(OrganizationHealthError::InvalidEventBatch)?;
        while order.get(end).is_some_and(|next| next.1 == first.1) {
            end = end
                .checked_add(1)
                .ok_or(OrganizationHealthError::InvalidEventBatch)?;
        }
        let latest = order
            .get(position..end)
            .ok_or(OrganizationHealthError::InvalidEventBatch)?
            .iter()
            .map(|(index, _)| *index)
            .reduce(later_event_index)
            .ok_or(OrganizationHealthError::InvalidEventBatch)?;
        kept.push(
            changes
                .get(latest)
                .ok_or(OrganizationHealthError::InvalidEventBatch)?
                .clone(),
        );
        position = end;
    }
    Ok(kept)
}

fn collect_entity_batch(
    batch: e03::BatchReport<OrganizationHealthQuery, OrganizationHealthValue>,
    queries: &[OrganizationHealthQuery],
    statuses: &mut [QueryCompletion],
    entities: &mut [Vec<ResourceKey>],
    seen: &mut [bool],
    counts: &mut [usize],
    pages: &mut Vec<OrganizationHealthPage>,
) -> Result<(), OrganizationHealthError> {
    if batch.queries.len() != 1 {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    let query = batch
        .queries
        .first()
        .map(|entry| &entry.query)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    let index = query_index(queries, query)?;
    let status = batch
        .queries
        .first()
        .map(|entry| entry.status)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    let marker = seen
        .get_mut(index)
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    if *marker || statuses.get(index).copied() != Some(status) {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    *marker = true;
    let mut last_status = None;
    for page in batch.pages {
        if page.queries.len() != 1 || !valid_source_scope(&page.provenance, query) {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        let retained = counts
            .get(index)
            .copied()
            .ok_or(OrganizationHealthError::InvalidResponse)?;
        let Some(next) = next_page_count(retained, page.page_index) else {
            *statuses
                .get_mut(index)
                .ok_or(OrganizationHealthError::InvalidResponse)? =
                QueryCompletion::Unavailable(UnavailableReason::InvalidResponse);
            entities
                .get_mut(index)
                .ok_or(OrganizationHealthError::InvalidResponse)?
                .clear();
            return Ok(());
        };
        *counts
            .get_mut(index)
            .ok_or(OrganizationHealthError::InvalidResponse)? = next;
        let entry = page
            .queries
            .into_iter()
            .next()
            .ok_or(OrganizationHealthError::InvalidResponse)?;
        if entry.query_index != 0 {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        last_status = Some(entry.status);
        pages
            .try_reserve(1)
            .map_err(|_| OrganizationHealthError::Allocation)?;
        pages.push(OrganizationHealthPage {
            scope_index: query.scope_index,
            query_index: index,
            operation: OrganizationHealthOperation::AffectedEntities,
            page_index: page.page_index,
            response_bytes: page.response_bytes,
            status: entry.status,
            provenance: page.provenance,
        });
        if status == QueryCompletion::Complete && entry.status == PageQueryStatus::Complete {
            collect_entity_values(
                entry.values,
                query,
                entities
                    .get_mut(index)
                    .ok_or(OrganizationHealthError::InvalidResponse)?,
                statuses
                    .get_mut(index)
                    .ok_or(OrganizationHealthError::InvalidResponse)?,
            )?;
        }
    }
    let effective_status = statuses
        .get(index)
        .copied()
        .ok_or(OrganizationHealthError::InvalidResponse)?;
    if effective_status == QueryCompletion::Complete
        && (batch.completion != e03::BatchCompletion::Complete
            || last_status != Some(PageQueryStatus::Complete))
    {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    if effective_status != QueryCompletion::Complete
        && batch.completion == e03::BatchCompletion::Complete
        && status != QueryCompletion::Complete
    {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    Ok(())
}

async fn collect_entities<
    R: PageReader<OrganizationHealthQuery, Value = OrganizationHealthValue>,
>(
    reader: &mut R,
    queries: &[OrganizationHealthQuery],
    needs: Vec<ReadNeed<OrganizationHealthQuery>>,
    consent: ReadConsent,
    budget: ReadBudget,
    cancel: &CancellationToken,
) -> Result<EntityCollection, OrganizationHealthError> {
    if queries.len() != needs.len() {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    if queries.is_empty() {
        return Ok(EntityCollection {
            entities: Vec::new(),
            statuses: Vec::new(),
            pages: Vec::new(),
            stop: None,
            calls: 0,
            response_bytes: 0,
            cost: 0,
        });
    }
    let report = e03::execute(reader, enrichment_request(needs, consent, budget)?, cancel).await;
    if report.batches.len() > queries.len() {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    let mut statuses = query_statuses(&report, queries)?;
    let mut entities = Vec::new();
    entities
        .try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    entities.resize_with(queries.len(), Vec::new);
    let mut seen = Vec::new();
    seen.try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    seen.resize(queries.len(), false);
    let mut counts = Vec::new();
    counts
        .try_reserve_exact(queries.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    counts.resize(queries.len(), 0usize);
    let mut pages = Vec::new();
    pages
        .try_reserve_exact(report.calls_made)
        .map_err(|_| OrganizationHealthError::Allocation)?;
    for batch in report.batches {
        collect_entity_batch(
            batch,
            queries,
            &mut statuses,
            &mut entities,
            &mut seen,
            &mut counts,
            &mut pages,
        )?;
    }
    for (index, status) in statuses.iter().enumerate() {
        if *status == QueryCompletion::Complete
            && !seen
                .get(index)
                .copied()
                .ok_or(OrganizationHealthError::InvalidResponse)?
        {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        if !page_report_consistent(
            *status == QueryCompletion::Complete,
            *counts
                .get(index)
                .ok_or(OrganizationHealthError::InvalidResponse)?,
        ) {
            return Err(OrganizationHealthError::InvalidResponse);
        }
        if *status != QueryCompletion::Complete {
            entities
                .get_mut(index)
                .ok_or(OrganizationHealthError::InvalidResponse)?
                .clear();
        }
    }
    Ok(EntityCollection {
        entities,
        statuses,
        pages,
        stop: report.stop,
        calls: report.calls_made,
        response_bytes: report.response_bytes,
        cost: report.cost_spent_micros,
    })
}

fn collect_entity_values(
    values: Vec<OrganizationHealthValue>,
    query: &OrganizationHealthQuery,
    target: &mut Vec<ResourceKey>,
    status: &mut QueryCompletion,
) -> Result<(), OrganizationHealthError> {
    for value in values {
        let OrganizationHealthValue::Entity(entity) = value else {
            *status = QueryCompletion::Unavailable(UnavailableReason::InvalidResponse);
            target.clear();
            return Ok(());
        };
        if entity.account != query.account || entity.region != query.region {
            *status = QueryCompletion::Unavailable(UnavailableReason::InvalidResponse);
            target.clear();
            return Ok(());
        }
        if target.iter().any(|known| known == &entity) {
            continue;
        }
        if target.len() == MAX_ORGANIZATION_HEALTH_ENTITIES {
            *status = QueryCompletion::Unavailable(UnavailableReason::InvalidResponse);
            target.clear();
            return Ok(());
        }
        target
            .try_reserve(1)
            .map_err(|_| OrganizationHealthError::Allocation)?;
        target.push(entity);
    }
    Ok(())
}

fn remaining_budget(
    budget: ReadBudget,
    started: Instant,
    calls: usize,
    bytes: usize,
    cost: u64,
) -> ReadBudget {
    ReadBudget::new(
        budget.time_limit.saturating_sub(started.elapsed()),
        budget.cost_limit_micros.saturating_sub(cost),
        budget.max_calls.saturating_sub(calls),
        budget.max_response_bytes.saturating_sub(bytes),
    )
}

fn publish(
    scopes: &mut [OrganizationHealthScope],
    changes_by_scope: Vec<Vec<ScheduledChange>>,
    queries: &[OrganizationHealthQuery],
    statuses: &[QueryCompletion],
    entity_values: Vec<Vec<ResourceKey>>,
) -> Result<Vec<OrganizationScheduledEvent>, OrganizationHealthError> {
    let total = changes_by_scope
        .iter()
        .try_fold(0usize, |sum, changes| {
            bounded_total(sum, changes.len(), e03::MAX_NEEDS)
        })
        .ok_or(OrganizationHealthError::QueryLimit)?;
    if scopes.len() != changes_by_scope.len()
        || queries.len() != total
        || statuses.len() != total
        || entity_values.len() != total
    {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    let mut events = Vec::new();
    events
        .try_reserve_exact(total)
        .map_err(|_| OrganizationHealthError::Allocation)?;
    let mut position = 0usize;
    let mut entity_values = entity_values.into_iter();
    for (scope_index, scope) in scopes.iter_mut().enumerate() {
        let changes = changes_by_scope
            .get(scope_index)
            .ok_or(OrganizationHealthError::InvalidResponse)?;
        if scope.outcome != ScopeOutcome::Complete {
            continue;
        }
        let start = events.len();
        let mut failure = None;
        for change in changes {
            let query = queries
                .get(position)
                .ok_or(OrganizationHealthError::InvalidResponse)?;
            if query.scope_index != scope_index
                || query.operation != OrganizationHealthOperation::AffectedEntities
                || query.account != scope.account
                || query.region != scope.region
                || query.event_arn.as_deref() != Some(change.event_arn())
            {
                return Err(OrganizationHealthError::InvalidResponse);
            }
            let status = statuses
                .get(position)
                .copied()
                .ok_or(OrganizationHealthError::InvalidResponse)?;
            let entities = entity_values
                .next()
                .ok_or(OrganizationHealthError::InvalidResponse)?;
            position = position
                .checked_add(1)
                .ok_or(OrganizationHealthError::QueryLimit)?;
            match status {
                QueryCompletion::Complete if failure.is_none() => {
                    events.push(OrganizationScheduledEvent {
                        account: scope.account.clone(),
                        region: scope.region.clone(),
                        change: change.clone(),
                        entities,
                    })
                }
                QueryCompletion::Unavailable(reason) if failure.is_none() => failure = Some(reason),
                _ => {}
            }
        }
        if let Some(reason) = failure {
            events.truncate(start);
            scope.status = OrganizationHealthStatus::Unknown(unknown_for_unavailable(reason));
        } else if !changes.is_empty() {
            scope.status = OrganizationHealthStatus::EventsObserved;
        } else if scope.status
            == OrganizationHealthStatus::Unknown(OrganizationHealthUnknownReason::Unobserved)
        {
            scope.status = OrganizationHealthStatus::NoEventsObserved;
        }
    }
    if position != total {
        return Err(OrganizationHealthError::InvalidResponse);
    }
    Ok(events)
}

pub async fn fetch_organization_health<R>(
    reader: &mut R,
    snapshot: &SweepSnapshot,
    consent: ReadConsent,
    budget: ReadBudget,
    cancel: &CancellationToken,
) -> Result<OrganizationHealthResult, OrganizationHealthError>
where
    R: PageReader<OrganizationHealthQuery, Value = OrganizationHealthValue>,
{
    if !validate_budget(budget) {
        return Err(OrganizationHealthError::InvalidBudget);
    }
    let started = Instant::now();
    let mut scopes = organization_health_scopes(snapshot)?;
    let (event_queries, event_needs) = event_queries(&scopes)?;
    let event_report =
        collect_events(reader, &event_queries, event_needs, consent, budget, cancel).await?;
    for (index, status) in event_report.statuses.iter().copied().enumerate() {
        if let QueryCompletion::Unavailable(reason) = status {
            let scope_index = event_queries
                .get(index)
                .ok_or(OrganizationHealthError::InvalidResponse)?
                .scope_index;
            let scope = scopes
                .get_mut(scope_index)
                .ok_or(OrganizationHealthError::InvalidResponse)?;
            scope.status = OrganizationHealthStatus::Unknown(unknown_for_unavailable(reason));
        }
    }
    let entity_plan = entity_queries(
        &scopes,
        event_report.events,
        &event_queries,
        &event_report.statuses,
    )?;
    let remaining = remaining_budget(
        budget,
        started,
        event_report.calls,
        event_report.response_bytes,
        event_report.cost,
    );
    let entity_report = collect_entities(
        reader,
        &entity_plan.queries,
        entity_plan.needs,
        consent,
        remaining,
        cancel,
    )
    .await?;
    let events = publish(
        &mut scopes,
        entity_plan.changes_by_scope,
        &entity_plan.queries,
        &entity_report.statuses,
        entity_report.entities,
    )?;
    let mut pages = event_report.pages;
    pages
        .try_reserve(entity_report.pages.len())
        .map_err(|_| OrganizationHealthError::Allocation)?;
    pages.extend(entity_report.pages);
    Ok(OrganizationHealthResult {
        scopes,
        events,
        pages,
        stop: entity_report.stop.or(event_report.stop),
        calls_made: event_report
            .calls
            .checked_add(entity_report.calls)
            .ok_or(OrganizationHealthError::QueryLimit)?,
        response_bytes: event_report
            .response_bytes
            .checked_add(entity_report.response_bytes)
            .ok_or(OrganizationHealthError::QueryLimit)?,
        cost_spent_micros: event_report
            .cost
            .checked_add(entity_report.cost)
            .ok_or(OrganizationHealthError::QueryLimit)?,
    })
}
