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
    new_from_fields!(pub const (
        time_limit: Duration,
        cost_limit_micros: u64,
        max_calls: usize,
        max_response_bytes: usize,
    ));

    #[must_use]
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
    #[must_use]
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
        let mut rule_needs =
            crate::try_vec_exact(targeted.source_rules.len(), NeedError::Allocation)?;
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
    #[must_use]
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
    new_from_fields!(pub (batches: Vec<ReadBatch<Q>>, consent: ReadConsent, budget: ReadBudget));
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

#[derive(Debug)]
pub struct PageRequest<'a, Q> {
    pub needs: &'a [ReadNeed<Q>],
    pub next_token: Option<&'a str>,
    pub max_bytes: usize,
    pub deadline: Instant,
    pub cancel: &'a CancellationToken,
}

impl<Q> Copy for PageRequest<'_, Q> {}

impl<Q> Clone for PageRequest<'_, Q> {
    fn clone(&self) -> Self {
        *self
    }
}

pub trait PageReader<Q> {
    type Value;

    fn read_page<'a>(
        &'a mut self,
        request: PageRequest<'a, Q>,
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

    fn can_charge(&self, budget: &ReadBudget, cost: u64) -> bool {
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
    let mut queries = crate::try_vec_exact(needs.len(), StopReason::Allocation)?;
    for need in needs {
        let mut rule_needs = crate::try_vec_exact(need.rule_needs.len(), StopReason::Allocation)?;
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

struct BatchContext<'a> {
    budget: ReadBudget,
    deadline: Instant,
    cancel: &'a CancellationToken,
}

fn batch_query_reports<Q: Clone>(
    needs: &[ReadNeed<Q>],
    state: &mut RunState,
) -> Result<Vec<QueryReport<Q>>, UnavailableReason> {
    match query_reports(needs) {
        Ok(queries) => Ok(queries),
        Err(stop) => {
            state.stop = Some(stop);
            Err(if stop == StopReason::Allocation {
                UnavailableReason::Allocation
            } else {
                UnavailableReason::InvalidResponse
            })
        }
    }
}

fn batch_stop_reason(stop: StopReason) -> UnavailableReason {
    match stop {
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
    }
}

struct BatchProgress<Q, V> {
    queries: Vec<QueryReport<Q>>,
    pages: Vec<PageReport<V>>,
    seen_tokens: Vec<String>,
    next_token: Option<String>,
    batch_failure: Option<UnavailableReason>,
    page_index: usize,
}

enum PageStep<Q, V> {
    Continue(String),
    Stopped,
    Complete(BatchReport<Q, V>),
}

fn pre_page_failure(
    context: &BatchContext<'_>,
    cost_per_page_micros: u64,
    state: &mut RunState,
) -> Option<UnavailableReason> {
    if context.cancel.is_cancelled() {
        state.stop = Some(StopReason::Cancelled);
        return Some(UnavailableReason::Cancelled);
    }
    if Instant::now() >= context.deadline {
        state.stop = Some(StopReason::DeadlineExceeded);
        return Some(UnavailableReason::DeadlineExceeded);
    }
    if !state.can_charge(&context.budget, cost_per_page_micros)
        || !state.charge(cost_per_page_micros)
    {
        state.stop = Some(StopReason::BudgetExceeded);
        return Some(UnavailableReason::BudgetExceeded);
    }
    None
}

async fn read_source_page<'a, Q, R: PageReader<Q>>(
    reader: &'a mut R,
    request: &PageRequest<'a, Q>,
) -> Result<SourcePage<R::Value>, StopReason> {
    let deadline = request.deadline;
    let cancel = request.cancel;
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(StopReason::Cancelled),
        () = tokio::time::sleep_until(deadline) => Err(StopReason::DeadlineExceeded),
        result = reader.read_page(*request) => {
            result.map_err(failure_stop)
        }
    }
}

fn source_page_valid<V>(
    page: &SourcePage<V>,
    response_bytes: usize,
    remaining_bytes: usize,
    max_response_bytes: usize,
) -> bool {
    let bytes_after = response_bytes.checked_add(page.response_bytes);
    page.response_bytes <= remaining_bytes
        && bytes_after.is_some_and(|total| total <= max_response_bytes)
        && page.provenance.is_valid()
        && page
            .next_token
            .as_ref()
            .is_none_or(|token| !token.is_empty() && token.len() <= MAX_TOKEN_BYTES)
}

fn validated_page_queries<V>(
    queries: Vec<PageQuery<V>>,
    needs_len: usize,
) -> Result<Vec<PageQuery<V>>, StopReason> {
    let mut page_queries: Vec<PageQuery<V>> = Vec::new();
    if page_queries.try_reserve_exact(queries.len()).is_err() {
        return Err(StopReason::Allocation);
    }
    if queries.len() != needs_len {
        return Err(StopReason::InvalidResponse);
    }
    for entry in queries {
        if entry.query_index >= needs_len
            || page_queries
                .iter()
                .any(|seen| seen.query_index == entry.query_index)
        {
            return Err(StopReason::InvalidResponse);
        }
        page_queries.push(entry);
    }
    page_queries.sort_unstable_by_key(|entry| entry.query_index);
    Ok(page_queries)
}

fn page_failure_reason<V>(page_queries: &[PageQuery<V>]) -> Option<UnavailableReason> {
    page_queries
        .iter()
        .filter_map(|entry| page_status_reason(entry.status))
        .find(|reason| stop_reason(*reason).is_some())
        .or_else(|| {
            page_queries
                .iter()
                .find_map(|entry| page_status_reason(entry.status))
        })
}

fn apply_page_results<Q, V>(queries: &mut [QueryReport<Q>], page_queries: &[PageQuery<V>]) {
    for (index, query) in queries.iter_mut().enumerate() {
        let entry = page_queries
            .get(index)
            .filter(|entry| entry.query_index == index);
        let complete =
            entry.is_some_and(|inner_entry| inner_entry.status == PageQueryStatus::Complete);
        if !complete {
            let reason = page_status_reason_for(entry);
            query.status = QueryCompletion::Unavailable(reason);
        }
    }
}

fn page_status_reason_for<V>(entry: Option<&PageQuery<V>>) -> UnavailableReason {
    match entry.and_then(|item_entry| page_status_reason(item_entry.status)) {
        Some(reason) => reason,
        None => UnavailableReason::Unobserved,
    }
}

fn advance_token(
    token: String,
    page_index: usize,
    seen_tokens: &mut Vec<String>,
) -> Result<String, StopReason> {
    if page_index == MAX_PAGES_PER_BATCH.saturating_sub(1)
        || seen_tokens.iter().any(|seen| seen == &token)
    {
        return Err(StopReason::InvalidResponse);
    }
    if seen_tokens.try_reserve(1).is_err() {
        return Err(StopReason::Allocation);
    }
    seen_tokens.push(token.clone());
    Ok(token)
}

fn complete_batch_report<Q, V>(
    mut queries: Vec<QueryReport<Q>>,
    pages: Vec<PageReport<V>>,
) -> BatchReport<Q, V> {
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
    BatchReport {
        queries,
        pages,
        completion,
    }
}

fn stopped_batch_report<Q, V>(
    mut queries: Vec<QueryReport<Q>>,
    pages: Vec<PageReport<V>>,
    batch_failure: Option<UnavailableReason>,
) -> BatchReport<Q, V> {
    let reason = match batch_failure {
        Some(reason) => reason,
        None => UnavailableReason::BudgetExceeded,
    };
    let completion = finish_unavailable(&mut queries, reason);
    let inner_completion = if batch_failure.is_some() {
        completion
    } else {
        let first_unavailable =
            queries
                .iter()
                .map(|query| query.status)
                .find_map(|status| match status {
                    QueryCompletion::Unavailable(unavailable_reason) => {
                        Some(BatchCompletion::Unavailable(unavailable_reason))
                    }
                    QueryCompletion::Complete => None,
                });
        match first_unavailable {
            Some(unavailable) => unavailable,
            None => BatchCompletion::Complete,
        }
    };
    BatchReport {
        queries,
        pages,
        completion: inner_completion,
    }
}

struct PageIngest<V> {
    page_queries: Vec<PageQuery<V>>,
    next_token: Option<String>,
    response_bytes: usize,
    provenance: SourceProvenance,
    page_failure: Option<UnavailableReason>,
}

fn ingest_page<V>(
    source_page: SourcePage<V>,
    needs_len: usize,
    state: &mut RunState,
    remaining_bytes: usize,
    max_response_bytes: usize,
) -> Result<PageIngest<V>, StopReason> {
    if !source_page_valid(
        &source_page,
        state.response_bytes,
        remaining_bytes,
        max_response_bytes,
    ) {
        return Err(StopReason::InvalidResponse);
    }
    let page_queries = validated_page_queries(source_page.queries, needs_len)?;
    let page_failure = page_failure_reason(&page_queries);
    let bytes_after = state.response_bytes.checked_add(source_page.response_bytes);
    state.response_bytes = match bytes_after {
        Some(total) => total,
        None => state.response_bytes,
    };
    Ok(PageIngest {
        page_queries,
        next_token: source_page.next_token,
        response_bytes: source_page.response_bytes,
        provenance: source_page.provenance,
        page_failure,
    })
}

fn finish_page<Q, V>(
    ingest: PageIngest<V>,
    progress: &mut BatchProgress<Q, V>,
) -> Result<(Option<UnavailableReason>, Option<String>), StopReason> {
    let PageIngest {
        page_queries,
        next_token,
        response_bytes,
        provenance,
        page_failure,
    } = ingest;
    if progress.pages.try_reserve(1).is_err() {
        return Err(StopReason::Allocation);
    }
    progress.pages.push(PageReport {
        page_index: progress.page_index,
        queries: page_queries,
        next_token: next_token.clone(),
        response_bytes,
        provenance,
    });
    if let Some(page) = progress.pages.last() {
        apply_page_results(&mut progress.queries, &page.queries);
    }
    Ok((page_failure, next_token))
}

fn complete_page<Q, V>(progress: &mut BatchProgress<Q, V>) -> PageStep<Q, V> {
    PageStep::Complete(complete_batch_report(
        std::mem::take(&mut progress.queries),
        std::mem::take(&mut progress.pages),
    ))
}

fn stop_page<Q, V>(
    state: &mut RunState,
    progress: &mut BatchProgress<Q, V>,
    stop: StopReason,
) -> PageStep<Q, V> {
    state.stop = Some(stop);
    progress.batch_failure = Some(batch_stop_reason(stop));
    PageStep::Stopped
}

async fn execute_page<Q, R: PageReader<Q>>(
    reader: &mut R,
    batch: &ReadBatch<Q>,
    context: &BatchContext<'_>,
    state: &mut RunState,
    progress: &mut BatchProgress<Q, R::Value>,
) -> PageStep<Q, R::Value> {
    if let Some(failure) = pre_page_failure(context, batch.cost_per_page_micros, state) {
        progress.batch_failure = Some(failure);
        return PageStep::Stopped;
    }
    let remaining_bytes = context
        .budget
        .max_response_bytes
        .saturating_sub(state.response_bytes);
    let request = PageRequest {
        needs: &batch.needs,
        next_token: progress.next_token.as_deref(),
        max_bytes: remaining_bytes,
        deadline: context.deadline,
        cancel: context.cancel,
    };
    let source_page = match read_source_page(reader, &request).await {
        Ok(page) => page,
        Err(stop) => return stop_page(state, progress, stop),
    };
    let ingest = match ingest_page(
        source_page,
        batch.needs.len(),
        state,
        remaining_bytes,
        context.budget.max_response_bytes,
    ) {
        Ok(ingest) => ingest,
        Err(stop) => return stop_page(state, progress, stop),
    };
    let (page_failure, next_token) = match finish_page(ingest, progress) {
        Ok(result) => result,
        Err(stop) => return stop_page(state, progress, stop),
    };
    if let Some(reason) = page_failure {
        progress.batch_failure = Some(reason);
        if let Some(stop) = stop_reason(reason) {
            state.stop = Some(stop);
        }
        return PageStep::Stopped;
    }
    match next_token {
        Some(token) => match advance_token(token, progress.page_index, &mut progress.seen_tokens) {
            Ok(next) => PageStep::Continue(next),
            Err(stop) => stop_page(state, progress, stop),
        },
        None => complete_page(progress),
    }
}

async fn execute_batch<Q: Clone, R: PageReader<Q>>(
    reader: &mut R,
    batch: &ReadBatch<Q>,
    context: &BatchContext<'_>,
    state: &mut RunState,
) -> Result<BatchReport<Q, R::Value>, UnavailableReason> {
    let queries = batch_query_reports(&batch.needs, state)?;
    let mut progress = BatchProgress {
        queries,
        pages: Vec::new(),
        seen_tokens: Vec::new(),
        next_token: None,
        batch_failure: None,
        page_index: 0,
    };
    for page_index in 0..MAX_PAGES_PER_BATCH {
        progress.page_index = page_index;
        match execute_page(reader, batch, context, state, &mut progress).await {
            PageStep::Continue(token) => progress.next_token = Some(token),
            PageStep::Stopped => break,
            PageStep::Complete(report) => return Ok(report),
        }
    }
    Ok(stopped_batch_report(
        progress.queries,
        progress.pages,
        progress.batch_failure,
    ))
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

fn stopped_batch<Q, V>(batch: ReadBatch<Q>, stop: StopReason) -> BatchReport<Q, V> {
    let reason = if stop == StopReason::InvalidRequest {
        UnavailableReason::Unobserved
    } else {
        batch_stop_reason(stop)
    };
    unavailable_batch(batch, reason)
}

fn report_without_calls<Q, V>(
    batches: Vec<BatchReport<Q, V>>,
    stop: Option<StopReason>,
) -> EnrichmentReport<Q, V> {
    EnrichmentReport {
        batches,
        stop,
        calls_made: 0,
        response_bytes: 0,
        cost_spent_micros: 0,
    }
}

fn denied_reports<Q, V>(batches: Vec<ReadBatch<Q>>) -> Result<Vec<BatchReport<Q, V>>, StopReason> {
    let mut reports = Vec::new();
    reports
        .try_reserve_exact(batches.len())
        .map_err(|_| StopReason::Allocation)?;
    reports.extend(
        batches
            .into_iter()
            .map(|batch| unavailable_batch(batch, UnavailableReason::NotConsented)),
    );
    Ok(reports)
}

async fn execute_batches<Q: Clone, R: PageReader<Q>>(
    reader: &mut R,
    batches: Vec<ReadBatch<Q>>,
    context: &BatchContext<'_>,
    state: &mut RunState,
) -> Result<Vec<BatchReport<Q, R::Value>>, StopReason> {
    let mut reports = Vec::new();
    reports
        .try_reserve_exact(batches.len())
        .map_err(|_| StopReason::Allocation)?;
    for batch in batches {
        if let Some(stop) = state.stop {
            reports.push(stopped_batch(batch, stop));
            continue;
        }
        reports.push(match execute_batch(reader, &batch, context, state).await {
            Ok(report) => report,
            Err(reason) => unavailable_batch(batch, reason),
        });
    }
    Ok(reports)
}

pub async fn execute<Q: Clone, R: PageReader<Q>>(
    reader: &mut R,
    request: EnrichmentRequest<Q>,
    cancel: &CancellationToken,
) -> EnrichmentReport<Q, R::Value> {
    let mut state = RunState::new();
    if !request_is_valid(&request) {
        return report_without_calls(Vec::new(), Some(StopReason::InvalidRequest));
    }
    if request.consent == ReadConsent::Denied {
        return match denied_reports(request.batches) {
            Ok(reports) => report_without_calls(reports, None),
            Err(stop) => report_without_calls(Vec::new(), Some(stop)),
        };
    }
    let Some(deadline) = Instant::now().checked_add(request.budget.time_limit) else {
        return report_without_calls(Vec::new(), Some(StopReason::InvalidRequest));
    };
    let context = BatchContext {
        budget: request.budget,
        deadline,
        cancel,
    };
    let reports = match execute_batches(reader, request.batches, &context, &mut state).await {
        Ok(reports) => reports,
        Err(stop) => return report_without_calls(Vec::new(), Some(stop)),
    };
    EnrichmentReport {
        batches: reports,
        stop: state.stop,
        calls_made: state.calls,
        response_bytes: state.response_bytes,
        cost_spent_micros: state.cost_spent_micros,
    }
}
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio_util::sync::CancellationToken;

    struct CountingReader {
        calls: usize,
        first_deny: bool,
    }

    impl PageReader<&'static str> for CountingReader {
        type Value = &'static str;

        async fn read_page(
            &mut self,
            request: PageRequest<'_, &'static str>,
        ) -> Result<SourcePage<Self::Value>, SourceFailure> {
            self.calls += 1;
            if self.first_deny && self.calls == 1 {
                return Err(SourceFailure::Denied);
            }
            let queries = request
                .needs
                .iter()
                .enumerate()
                .map(|(query_index, _)| PageQuery {
                    query_index,
                    status: PageQueryStatus::Complete,
                    values: vec!["value"],
                })
                .collect();
            Ok(SourcePage {
                queries,
                next_token: None,
                response_bytes: 8,
                provenance: SourceProvenance {
                    source_id: String::from("test"),
                    evidence_id: String::from("test-1"),
                    observed_at_ms: Some(1),
                    scope_id: String::from("test:1"),
                },
            })
        }
    }

    fn two_batch_request() -> EnrichmentRequest<&'static str> {
        let needs = vec![ReadNeed::new(
            "metric-a",
            vec![RuleNeed::new(String::from("rule-a"))],
        )];
        EnrichmentRequest::new(
            vec![
                ReadBatch::new(needs.clone(), 1),
                ReadBatch::new(needs, 1),
            ],
            ReadConsent::Granted,
            ReadBudget::new(Duration::from_secs(5), 10, 10, 64),
        )
    }

    #[tokio::test]
    async fn first_batch_stop_prevents_second_batch_dispatch() {
        let mut reader = CountingReader {
            calls: 0,
            first_deny: true,
        };
        let report = execute(
            &mut reader,
            two_batch_request(),
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(reader.calls, 1);
        assert_eq!(report.calls_made, 1);
        assert_eq!(report.stop, Some(StopReason::SourceDenied));
        assert_eq!(report.batches.len(), 2);
        assert_eq!(
            report.batches[1].completion,
            BatchCompletion::Unavailable(UnavailableReason::Denied)
        );
        assert!(report.batches[1].pages.is_empty());
    }
}
