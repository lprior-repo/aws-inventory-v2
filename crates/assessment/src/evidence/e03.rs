use std::{future::Future, time::Duration};

use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

pub mod decision;
use self::decision::cost_admitted;

pub const MAX_NEEDS: usize = 256;
pub const MAX_PAGES_PER_BATCH: usize = 64;
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_CALLS: usize = 256;
pub const MAX_TIME: Duration = Duration::from_secs(300);
pub const MAX_TOKEN_BYTES: usize = 4096;
pub const MAX_PROVENANCE_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadBudget {
    pub time_limit: Duration,
    pub cost_limit_micros: u64,
    pub max_calls: usize,
    pub max_response_bytes: usize,
}

impl ReadBudget {
    pub const fn new(
        time_limit: Duration,
        cost_limit_micros: u64,
        max_calls: usize,
        max_response_bytes: usize,
    ) -> Self {
        Self {
            time_limit,
            cost_limit_micros,
            max_calls,
            max_response_bytes,
        }
    }

    pub fn is_valid(self) -> bool {
        self.time_limit <= MAX_TIME
            && self.max_calls <= MAX_CALLS
            && self.max_response_bytes <= MAX_RESPONSE_BYTES
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadConsent {
    Denied,
    Granted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleNeed {
    pub rule_id: String,
}

impl RuleNeed {
    pub fn new(rule_id: String) -> Self {
        Self { rule_id }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadNeed<Q> {
    pub query: Q,
    pub rule_needs: Vec<RuleNeed>,
}

impl<Q> ReadNeed<Q> {
    pub fn new(query: Q, rule_needs: Vec<RuleNeed>) -> Self {
        Self { query, rule_needs }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeedError {
    TooManyRules,
    InvalidRuleId,
    Allocation,
}

impl<Q> ReadNeed<Q> {
    pub fn try_from_targeted(
        query: Q,
        targeted: &super::e02::TargetedRequest<'_>,
    ) -> Result<Self, NeedError> {
        if targeted.source_rules.len() > MAX_NEEDS {
            return Err(NeedError::TooManyRules);
        }
        let mut rule_needs = Vec::new();
        rule_needs
            .try_reserve_exact(targeted.source_rules.len())
            .map_err(|_| NeedError::Allocation)?;
        for rule_id in &targeted.source_rules {
            if rule_id.is_empty() || rule_id.len() > 256 {
                return Err(NeedError::InvalidRuleId);
            }
            rule_needs.push(RuleNeed {
                rule_id: String::from(*rule_id),
            });
        }
        Ok(Self { query, rule_needs })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadBatch<Q> {
    pub needs: Vec<ReadNeed<Q>>,
    pub cost_per_page_micros: u64,
}

impl<Q> ReadBatch<Q> {
    pub fn new(needs: Vec<ReadNeed<Q>>, cost_per_page_micros: u64) -> Self {
        Self {
            needs,
            cost_per_page_micros,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrichmentRequest<Q> {
    pub batches: Vec<ReadBatch<Q>>,
    pub consent: ReadConsent,
    pub budget: ReadBudget,
}

impl<Q> EnrichmentRequest<Q> {
    pub fn new(batches: Vec<ReadBatch<Q>>, consent: ReadConsent, budget: ReadBudget) -> Self {
        Self {
            batches,
            consent,
            budget,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceProvenance {
    pub source_id: String,
    pub evidence_id: String,
    pub observed_at_ms: Option<i64>,
    pub scope_id: String,
}

impl SourceProvenance {
    fn is_valid(&self) -> bool {
        !self.source_id.is_empty()
            && !self.evidence_id.is_empty()
            && !self.scope_id.is_empty()
            && self.source_id.len() <= MAX_PROVENANCE_BYTES
            && self.evidence_id.len() <= MAX_PROVENANCE_BYTES
            && self.scope_id.len() <= MAX_PROVENANCE_BYTES
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageQueryStatus {
    Complete,
    Partial,
    Denied,
    Throttled,
    Unsupported,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageQuery<V> {
    pub query_index: usize,
    pub status: PageQueryStatus,
    pub values: Vec<V>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePage<V> {
    pub queries: Vec<PageQuery<V>>,
    pub next_token: Option<String>,
    pub response_bytes: usize,
    pub provenance: SourceProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceFailure {
    Denied,
    Throttled,
    Unsupported,
    Failed,
}

pub trait PageReader<Q> {
    type Value;

    fn read_page<'a>(
        &'a mut self,
        needs: &'a [ReadNeed<Q>],
        next_token: Option<&'a str>,
        max_bytes: usize,
        deadline: Instant,
        cancel: &'a CancellationToken,
    ) -> impl Future<Output = Result<SourcePage<Self::Value>, SourceFailure>> + 'a;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnavailableReason {
    NotConsented,
    Denied,
    Throttled,
    Unsupported,
    Failed,
    Partial,
    Unobserved,
    BudgetExceeded,
    DeadlineExceeded,
    Cancelled,
    InvalidResponse,
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    InvalidRequest,
    BudgetExceeded,
    DeadlineExceeded,
    Cancelled,
    SourceDenied,
    SourceThrottled,
    SourceUnsupported,
    SourceFailed,
    InvalidResponse,
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryCompletion {
    Complete,
    Unavailable(UnavailableReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchCompletion {
    Complete,
    Unavailable(UnavailableReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryReport<Q> {
    pub query: Q,
    pub rule_needs: Vec<RuleNeed>,
    pub status: QueryCompletion,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageReport<V> {
    pub page_index: usize,
    pub queries: Vec<PageQuery<V>>,
    pub next_token: Option<String>,
    pub response_bytes: usize,
    pub provenance: SourceProvenance,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchReport<Q, V> {
    pub queries: Vec<QueryReport<Q>>,
    pub pages: Vec<PageReport<V>>,
    pub completion: BatchCompletion,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrichmentReport<Q, V> {
    pub batches: Vec<BatchReport<Q, V>>,
    pub stop: Option<StopReason>,
    pub calls_made: usize,
    pub response_bytes: usize,
    pub cost_spent_micros: u64,
}

struct RunState {
    calls: usize,
    response_bytes: usize,
    cost_spent_micros: u64,
    stop: Option<StopReason>,
}

impl RunState {
    fn new() -> Self {
        Self {
            calls: 0,
            response_bytes: 0,
            cost_spent_micros: 0,
            stop: None,
        }
    }

    fn can_charge(&self, budget: ReadBudget, cost: u64) -> bool {
        self.calls < budget.max_calls
            && self.response_bytes < budget.max_response_bytes
            && cost_admitted(self.cost_spent_micros, cost, budget.cost_limit_micros)
    }

    fn charge(&mut self, cost: u64) -> bool {
        let Some(calls) = self.calls.checked_add(1) else {
            return false;
        };
        let Some(cost_spent_micros) = self.cost_spent_micros.checked_add(cost) else {
            return false;
        };
        self.calls = calls;
        self.cost_spent_micros = cost_spent_micros;
        true
    }
}

fn request_is_valid<Q>(request: &EnrichmentRequest<Q>) -> bool {
    request.budget.is_valid()
        && request.batches.len() <= MAX_NEEDS
        && request
            .batches
            .iter()
            .try_fold(0usize, |total, batch| total.checked_add(batch.needs.len()))
            .is_some_and(|total| total <= MAX_NEEDS)
        && request.batches.iter().all(|batch| {
            !batch.needs.is_empty()
                && batch.needs.iter().all(|need| {
                    !need.rule_needs.is_empty()
                        && need.rule_needs.len() <= MAX_NEEDS
                        && need
                            .rule_needs
                            .iter()
                            .all(|rule| !rule.rule_id.is_empty() && rule.rule_id.len() <= 256)
                })
        })
}

fn query_reports<Q: Clone>(needs: &[ReadNeed<Q>]) -> Result<Vec<QueryReport<Q>>, StopReason> {
    let mut queries = Vec::new();
    queries
        .try_reserve_exact(needs.len())
        .map_err(|_| StopReason::Allocation)?;
    for need in needs {
        let mut rule_needs = Vec::new();
        rule_needs
            .try_reserve_exact(need.rule_needs.len())
            .map_err(|_| StopReason::Allocation)?;
        rule_needs.extend(need.rule_needs.iter().cloned());
        queries.push(QueryReport {
            query: need.query.clone(),
            rule_needs,
            status: QueryCompletion::Unavailable(UnavailableReason::Unobserved),
        });
    }
    Ok(queries)
}

fn finish_unavailable<Q>(
    queries: &mut [QueryReport<Q>],
    reason: UnavailableReason,
) -> BatchCompletion {
    for query in queries {
        if matches!(
            query.status,
            QueryCompletion::Unavailable(UnavailableReason::Unobserved)
        ) {
            query.status = QueryCompletion::Unavailable(reason);
        }
    }
    BatchCompletion::Unavailable(reason)
}

fn page_status_reason(status: PageQueryStatus) -> Option<UnavailableReason> {
    match status {
        PageQueryStatus::Complete => None,
        PageQueryStatus::Partial => Some(UnavailableReason::Partial),
        PageQueryStatus::Denied => Some(UnavailableReason::Denied),
        PageQueryStatus::Throttled => Some(UnavailableReason::Throttled),
        PageQueryStatus::Unsupported => Some(UnavailableReason::Unsupported),
        PageQueryStatus::Failed => Some(UnavailableReason::Failed),
    }
}

fn failure_stop(failure: SourceFailure) -> StopReason {
    match failure {
        SourceFailure::Denied => StopReason::SourceDenied,
        SourceFailure::Throttled => StopReason::SourceThrottled,
        SourceFailure::Unsupported => StopReason::SourceUnsupported,
        SourceFailure::Failed => StopReason::SourceFailed,
    }
}

fn stop_reason(reason: UnavailableReason) -> Option<StopReason> {
    match reason {
        UnavailableReason::NotConsented => None,
        UnavailableReason::Denied => Some(StopReason::SourceDenied),
        UnavailableReason::Throttled => Some(StopReason::SourceThrottled),
        UnavailableReason::Unsupported => Some(StopReason::SourceUnsupported),
        UnavailableReason::Failed => Some(StopReason::SourceFailed),
        UnavailableReason::BudgetExceeded => Some(StopReason::BudgetExceeded),
        UnavailableReason::DeadlineExceeded => Some(StopReason::DeadlineExceeded),
        UnavailableReason::Cancelled => Some(StopReason::Cancelled),
        UnavailableReason::InvalidResponse => Some(StopReason::InvalidResponse),
        UnavailableReason::Allocation => Some(StopReason::Allocation),
        UnavailableReason::Partial | UnavailableReason::Unobserved => None,
    }
}

async fn execute_batch<Q: Clone, R: PageReader<Q>>(
    reader: &mut R,
    batch: ReadBatch<Q>,
    budget: ReadBudget,
    deadline: Instant,
    cancel: &CancellationToken,
    state: &mut RunState,
) -> BatchReport<Q, R::Value> {
    let mut queries = match query_reports(&batch.needs) {
        Ok(queries) => queries,
        Err(stop) => {
            state.stop = Some(stop);
            return unavailable_batch(
                batch,
                if stop == StopReason::Allocation {
                    UnavailableReason::Allocation
                } else {
                    UnavailableReason::InvalidResponse
                },
            );
        }
    };
    let mut pages: Vec<PageReport<R::Value>> = Vec::new();
    let mut seen_tokens: Vec<String> = Vec::new();
    let mut next_token: Option<String> = None;
    let mut batch_failure = None;
    for page_index in 0..MAX_PAGES_PER_BATCH {
        if cancel.is_cancelled() {
            batch_failure = Some(UnavailableReason::Cancelled);
            state.stop = Some(StopReason::Cancelled);
            break;
        }
        if Instant::now() >= deadline {
            batch_failure = Some(UnavailableReason::DeadlineExceeded);
            state.stop = Some(StopReason::DeadlineExceeded);
            break;
        }
        if !state.can_charge(budget, batch.cost_per_page_micros) {
            batch_failure = Some(UnavailableReason::BudgetExceeded);
            state.stop = Some(StopReason::BudgetExceeded);
            break;
        }
        if !state.charge(batch.cost_per_page_micros) {
            batch_failure = Some(UnavailableReason::BudgetExceeded);
            state.stop = Some(StopReason::BudgetExceeded);
            break;
        }
        let remaining_bytes = budget
            .max_response_bytes
            .saturating_sub(state.response_bytes);
        let source_result = tokio::select! {
            biased;
            () = cancel.cancelled() => Err(StopReason::Cancelled),
            () = tokio::time::sleep_until(deadline) => Err(StopReason::DeadlineExceeded),
            result = reader.read_page(&batch.needs, next_token.as_deref(), remaining_bytes, deadline, cancel) => {
                result.map_err(failure_stop)
            }
        };
        let source_page = match source_result {
            Ok(page) => page,
            Err(stop) => {
                state.stop = Some(stop);
                batch_failure = Some(match stop {
                    StopReason::Cancelled => UnavailableReason::Cancelled,
                    StopReason::DeadlineExceeded => UnavailableReason::DeadlineExceeded,
                    StopReason::BudgetExceeded => UnavailableReason::BudgetExceeded,
                    StopReason::SourceDenied => UnavailableReason::Denied,
                    StopReason::SourceThrottled => UnavailableReason::Throttled,
                    StopReason::SourceUnsupported => UnavailableReason::Unsupported,
                    StopReason::SourceFailed => UnavailableReason::Failed,
                    StopReason::InvalidRequest | StopReason::InvalidResponse => {
                        UnavailableReason::InvalidResponse
                    }
                    StopReason::Allocation => UnavailableReason::Allocation,
                });
                break;
            }
        };
        let bytes_after = state.response_bytes.checked_add(source_page.response_bytes);
        if source_page.response_bytes > remaining_bytes
            || bytes_after.is_none_or(|total| total > budget.max_response_bytes)
            || !source_page.provenance.is_valid()
            || source_page
                .next_token
                .as_ref()
                .is_some_and(|token| token.is_empty() || token.len() > MAX_TOKEN_BYTES)
        {
            state.stop = Some(StopReason::InvalidResponse);
            batch_failure = Some(UnavailableReason::InvalidResponse);
            break;
        }
        let mut page_queries = Vec::new();
        if page_queries
            .try_reserve_exact(source_page.queries.len())
            .is_err()
        {
            state.stop = Some(StopReason::Allocation);
            batch_failure = Some(UnavailableReason::Allocation);
            break;
        }
        if source_page.queries.len() != batch.needs.len() {
            state.stop = Some(StopReason::InvalidResponse);
            batch_failure = Some(UnavailableReason::InvalidResponse);
            break;
        }
        for entry in source_page.queries {
            if entry.query_index >= batch.needs.len()
                || page_queries
                    .iter()
                    .any(|seen: &PageQuery<R::Value>| seen.query_index == entry.query_index)
            {
                state.stop = Some(StopReason::InvalidResponse);
                batch_failure = Some(UnavailableReason::InvalidResponse);
                break;
            }
            page_queries.push(entry);
        }
        if batch_failure.is_some() {
            break;
        }
        page_queries.sort_unstable_by_key(|entry| entry.query_index);
        let page_failure = page_queries
            .iter()
            .filter_map(|entry| page_status_reason(entry.status))
            .find(|reason| stop_reason(*reason).is_some())
            .or_else(|| {
                page_queries
                    .iter()
                    .find_map(|entry| page_status_reason(entry.status))
            });
        state.response_bytes = bytes_after.unwrap_or(state.response_bytes);
        let page_report = PageReport {
            page_index,
            queries: page_queries,
            next_token: source_page.next_token.clone(),
            response_bytes: source_page.response_bytes,
            provenance: source_page.provenance,
        };
        if pages.try_reserve(1).is_err() {
            state.stop = Some(StopReason::Allocation);
            batch_failure = Some(UnavailableReason::Allocation);
            break;
        }
        pages.push(page_report);
        for (index, query) in queries.iter_mut().enumerate() {
            let entry = pages
                .last()
                .and_then(|page| page.queries.get(index))
                .filter(|entry| entry.query_index == index);
            let complete = entry.is_some_and(|entry| entry.status == PageQueryStatus::Complete);
            if !complete {
                query.status = QueryCompletion::Unavailable(
                    entry
                        .and_then(|entry| page_status_reason(entry.status))
                        .unwrap_or(UnavailableReason::Unobserved),
                );
            }
        }
        if let Some(reason) = page_failure {
            batch_failure = Some(reason);
            if let Some(stop) = stop_reason(reason) {
                state.stop = Some(stop);
            }
            break;
        }
        match source_page.next_token {
            Some(token) => {
                if page_index == MAX_PAGES_PER_BATCH.saturating_sub(1)
                    || seen_tokens.iter().any(|seen| seen == &token)
                {
                    state.stop = Some(StopReason::InvalidResponse);
                    batch_failure = Some(UnavailableReason::InvalidResponse);
                    break;
                }
                if seen_tokens.try_reserve(1).is_err() {
                    state.stop = Some(StopReason::Allocation);
                    batch_failure = Some(UnavailableReason::Allocation);
                    break;
                }
                seen_tokens.push(token.clone());
                next_token = Some(token);
            }
            None => {
                for query in &mut queries {
                    if matches!(
                        query.status,
                        QueryCompletion::Unavailable(UnavailableReason::Unobserved)
                    ) {
                        query.status = QueryCompletion::Complete;
                    }
                }
                let completion = if queries
                    .iter()
                    .all(|query| query.status == QueryCompletion::Complete)
                {
                    BatchCompletion::Complete
                } else {
                    BatchCompletion::Unavailable(UnavailableReason::Partial)
                };
                return BatchReport {
                    queries,
                    pages,
                    completion,
                };
            }
        }
    }
    let reason = batch_failure.unwrap_or(UnavailableReason::BudgetExceeded);
    let completion = finish_unavailable(&mut queries, reason);
    let completion = if batch_failure.is_some() {
        completion
    } else {
        queries
            .iter()
            .map(|query| query.status)
            .find_map(|status| match status {
                QueryCompletion::Unavailable(reason) => Some(BatchCompletion::Unavailable(reason)),
                QueryCompletion::Complete => None,
            })
            .unwrap_or(BatchCompletion::Complete)
    };
    BatchReport {
        queries,
        pages,
        completion,
    }
}

fn unavailable_batch<Q, V>(batch: ReadBatch<Q>, reason: UnavailableReason) -> BatchReport<Q, V> {
    BatchReport {
        queries: batch
            .needs
            .into_iter()
            .map(|need| QueryReport {
                query: need.query,
                rule_needs: need.rule_needs,
                status: QueryCompletion::Unavailable(reason),
            })
            .collect(),
        pages: Vec::new(),
        completion: BatchCompletion::Unavailable(reason),
    }
}

pub async fn execute<Q: Clone, R: PageReader<Q>>(
    reader: &mut R,
    request: EnrichmentRequest<Q>,
    cancel: &CancellationToken,
) -> EnrichmentReport<Q, R::Value> {
    let mut state = RunState::new();
    let mut reports = Vec::new();
    if !request_is_valid(&request) {
        return EnrichmentReport {
            batches: Vec::new(),
            stop: Some(StopReason::InvalidRequest),
            calls_made: 0,
            response_bytes: 0,
            cost_spent_micros: 0,
        };
    }
    if reports.try_reserve_exact(request.batches.len()).is_err() {
        return EnrichmentReport {
            batches: Vec::new(),
            stop: Some(StopReason::Allocation),
            calls_made: 0,
            response_bytes: 0,
            cost_spent_micros: 0,
        };
    }
    if request.consent == ReadConsent::Denied {
        reports.extend(
            request
                .batches
                .into_iter()
                .map(|batch| unavailable_batch(batch, UnavailableReason::NotConsented)),
        );
        return EnrichmentReport {
            batches: reports,
            stop: None,
            calls_made: 0,
            response_bytes: 0,
            cost_spent_micros: 0,
        };
    }
    let Some(deadline) = Instant::now().checked_add(request.budget.time_limit) else {
        return EnrichmentReport {
            batches: Vec::new(),
            stop: Some(StopReason::InvalidRequest),
            calls_made: 0,
            response_bytes: 0,
            cost_spent_micros: 0,
        };
    };
    for batch in request.batches {
        if state.stop.is_some() {
            reports.push(unavailable_batch(
                batch,
                match state.stop {
                    Some(StopReason::BudgetExceeded) => UnavailableReason::BudgetExceeded,
                    Some(StopReason::DeadlineExceeded) => UnavailableReason::DeadlineExceeded,
                    Some(StopReason::Cancelled) => UnavailableReason::Cancelled,
                    Some(StopReason::SourceDenied) => UnavailableReason::Denied,
                    Some(StopReason::SourceThrottled) => UnavailableReason::Throttled,
                    Some(StopReason::SourceUnsupported) => UnavailableReason::Unsupported,
                    Some(StopReason::InvalidResponse) => UnavailableReason::InvalidResponse,
                    Some(StopReason::Allocation) => UnavailableReason::Allocation,
                    Some(StopReason::SourceFailed) => UnavailableReason::Failed,
                    Some(StopReason::InvalidRequest) | None => UnavailableReason::Unobserved,
                },
            ));
            continue;
        }
        reports
            .push(execute_batch(reader, batch, request.budget, deadline, cancel, &mut state).await);
    }
    EnrichmentReport {
        batches: reports,
        stop: state.stop,
        calls_made: state.calls,
        response_bytes: state.response_bytes,
        cost_spent_micros: state.cost_spent_micros,
    }
}
