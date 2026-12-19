use super::{
    BatchCompletion, BatchReport, EnrichmentReport, EnrichmentRequest, MAX_PAGES_PER_BATCH,
    PageQuery, PageQueryStatus, PageReport, PageReader, QueryCompletion, QueryReport,
    ReadBatch, ReadBudget, ReadConsent, ReadNeed, SourceFailure, SourcePage, StopReason,
    UnavailableReason,
};
use std::time::Duration;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct RunState {
    calls_made: usize,
    response_bytes: usize,
    cost_spent_micros: u64,
    stop: Option<StopReason>,
}

impl RunState {
    fn can_charge(&self, budget: ReadBudget, cost: u64) -> bool {
        self.calls_made < budget.max_calls
            && self.response_bytes <= budget.max_response_bytes
            && super::decision::cost_admitted(
                self.cost_spent_micros,
                cost,
                budget.cost_limit_micros,
            )
    }

    fn charge(&mut self, cost: u64, limit: u64) -> bool {
        let Some(calls) = self.calls_made.checked_add(1) else {
            return false;
        };
        if !super::decision::cost_admitted(self.cost_spent_micros, cost, limit) {
            return false;
        }
        let total_cost = super::decision::admitted_cost_total(
            limit,
            self.cost_spent_micros,
            cost,
        );
        self.calls_made = calls;
        self.cost_spent_micros = total_cost;
        true
    }

    fn record_bytes(&mut self, page_bytes: usize) -> bool {
        let Some(total) = self.response_bytes.checked_add(page_bytes) else {
            return false;
        };
        self.response_bytes = total;
        true
    }
}

fn request_is_valid<Q>(request: &EnrichmentRequest<Q>) -> bool {
    if !request.budget.is_valid() || request.batches.len() > super::MAX_NEEDS {
        return false;
    }
    let Some((need_count, rule_count)) = request.batches.iter().try_fold(
        (0usize, 0usize),
        |(needs, rules), batch| {
            let rules = batch.needs.iter().try_fold(rules, |total, need| {
                total.checked_add(need.rule_needs.len())
            })?;
            Some((needs.checked_add(batch.needs.len())?, rules))
        },
    ) else {
        return false;
    };
    need_count <= super::MAX_NEEDS
        && rule_count <= super::MAX_NEEDS
        && request.batches.iter().all(|batch| batch_is_valid(batch))
}

fn batch_is_valid<Q>(batch: &ReadBatch<Q>) -> bool {
    !batch.needs.is_empty()
        && batch.needs.len() <= super::MAX_NEEDS
        && batch.needs.iter().all(|need| need_is_valid(need))
}

fn need_is_valid<Q>(need: &ReadNeed<Q>) -> bool {
    !need.rule_needs.is_empty()
        && need.rule_needs.len() <= super::MAX_NEEDS
        && need.rule_needs.iter().all(|rule| {
            !rule.rule_id.is_empty() && rule.rule_id.len() <= super::MAX_RULE_ID_BYTES
        })
}

fn unavailable_batch<Q, V>(
    batch: ReadBatch<Q>,
    reason: UnavailableReason,
) -> Result<BatchReport<Q, V>, StopReason> {
    let mut queries = Vec::new();
    queries
        .try_reserve_exact(batch.needs.len())
        .map_err(|_| StopReason::Allocation)?;
    for need in batch.needs {
        queries.push(QueryReport {
            query: need.query,
            rule_needs: need.rule_needs,
            status: QueryCompletion::Unavailable(reason),
        });
    }
    Ok(BatchReport {
        queries,
        pages: Vec::new(),
        completion: BatchCompletion::Unavailable(reason),
    })
}

fn failure_stop(failure: SourceFailure) -> StopReason {
    match failure {
        SourceFailure::Denied => StopReason::SourceDenied,
        SourceFailure::Throttled => StopReason::SourceThrottled,
        SourceFailure::Unsupported => StopReason::SourceUnsupported,
        SourceFailure::Failed => StopReason::SourceFailed,
    }
}

fn stop_for(reason: UnavailableReason) -> Option<StopReason> {
    match reason {
        UnavailableReason::Denied => Some(StopReason::SourceDenied),
        UnavailableReason::Throttled => Some(StopReason::SourceThrottled),
        UnavailableReason::Unsupported => Some(StopReason::SourceUnsupported),
        UnavailableReason::Failed => Some(StopReason::SourceFailed),
        UnavailableReason::BudgetExceeded => Some(StopReason::BudgetExceeded),
        UnavailableReason::DeadlineExceeded => Some(StopReason::DeadlineExceeded),
        UnavailableReason::Cancelled => Some(StopReason::Cancelled),
        UnavailableReason::InvalidResponse => Some(StopReason::InvalidResponse),
        UnavailableReason::Allocation => Some(StopReason::Allocation),
        UnavailableReason::NotConsented | UnavailableReason::Partial | UnavailableReason::Unobserved => None,
    }
}

fn unavailable_from_stop(stop: StopReason) -> UnavailableReason {
    match stop {
        StopReason::BudgetExceeded => UnavailableReason::BudgetExceeded,
        StopReason::DeadlineExceeded => UnavailableReason::DeadlineExceeded,
        StopReason::Cancelled => UnavailableReason::Cancelled,
        StopReason::SourceDenied => UnavailableReason::Denied,
        StopReason::SourceThrottled => UnavailableReason::Throttled,
        StopReason::SourceUnsupported => UnavailableReason::Unsupported,
        StopReason::SourceFailed => UnavailableReason::Failed,
        StopReason::InvalidResponse => UnavailableReason::InvalidResponse,
        StopReason::Allocation => UnavailableReason::Allocation,
        StopReason::InvalidRequest => UnavailableReason::Unobserved,
    }
}

fn page_status_reason(status: PageQueryStatus) -> Option<UnavailableReason> {
    match status {
        PageQueryStatus::Complete => match super::decision::page_decision(true) {
            super::decision::PageDecision::Complete => None,
            super::decision::PageDecision::Unavailable => {
                Some(UnavailableReason::InvalidResponse)
            }
        },
        PageQueryStatus::Partial => Some(UnavailableReason::Partial),
        PageQueryStatus::Denied => Some(UnavailableReason::Denied),
        PageQueryStatus::Throttled => Some(UnavailableReason::Throttled),
        PageQueryStatus::Unsupported => Some(UnavailableReason::Unsupported),
        PageQueryStatus::Failed => Some(UnavailableReason::Failed),
    }
}

fn query_rows_valid<V>(queries: &[PageQuery<V>], expected: usize) -> bool {
    if queries.len() != expected {
        return false;
    }
    for (position, query) in queries.iter().enumerate() {
        if query.query_index >= expected
            || queries
                .iter()
                .take(position)
                .any(|prior| prior.query_index == query.query_index)
        {
            return false;
        }
    }
    true
}

fn validate_page<V>(
    page: SourcePage<V>,
    query_count: usize,
    remaining_bytes: usize,
) -> Result<PageReport<V>, UnavailableReason> {
    let token_valid = page.next_token.as_ref().is_none_or(|token| {
        !token.is_empty() && token.len() <= super::MAX_TOKEN_BYTES
    });
    let metadata_valid = super::decision::page_response_valid(
        page.response_bytes,
        remaining_bytes,
        page.next_token.is_some(),
        page.next_token.as_ref().map_or(0, String::len),
        page.provenance.is_valid(),
    );
    if !metadata_valid || !token_valid || !query_rows_valid(&page.queries, query_count) {
        return Err(UnavailableReason::InvalidResponse);
    }
    let mut queries = page.queries;
    queries.sort_unstable_by_key(|query| query.query_index);
    Ok(PageReport {
        page_index: 0,
        queries,
        next_token: page.next_token,
        response_bytes: page.response_bytes,
        provenance: page.provenance,
    })
}

struct PageReadContext<'a> {
    budget: ReadBudget,
    cost: u64,
    deadline: Instant,
    cancel: &'a CancellationToken,
}

async fn read_one_page<Q, R: PageReader<Q>>(
    reader: &mut R,
    needs: &[ReadNeed<Q>],
    next_token: Option<&str>,
    context: PageReadContext<'_>,
    state: &mut RunState,
) -> Result<SourcePage<R::Value>, StopReason> {
    if context.cancel.is_cancelled() {
        return Err(StopReason::Cancelled);
    }
    if Instant::now() >= context.deadline {
        return Err(StopReason::DeadlineExceeded);
    }
    if !state.can_charge(context.budget, context.cost) {
        return Err(StopReason::BudgetExceeded);
    }
    let max_bytes = super::decision::remaining_bytes(
        context.budget.max_response_bytes,
        state.response_bytes,
        0,
    );
    tokio::select! {
        biased;
        () = context.cancel.cancelled() => Err(StopReason::Cancelled),
        () = tokio::time::sleep_until(context.deadline) => Err(StopReason::DeadlineExceeded),
        result = async {
            if !state.charge(context.cost, context.budget.cost_limit_micros) {
                return Err(StopReason::BudgetExceeded);
            }
            reader.read_page(needs, next_token, max_bytes, context.deadline, context.cancel)
                .await
                .map_err(failure_stop)
        } => result,
    }
}

struct BatchProgress<Q, V> {
    queries: Vec<QueryReport<Q>>,
    pages: Vec<PageReport<V>>,
}

impl<Q, V> BatchProgress<Q, V> {
    fn new(batch: &ReadBatch<Q>) -> Result<Self, StopReason> {
        let mut queries = Vec::new();
        queries
            .try_reserve_exact(batch.needs.len())
            .map_err(|_| StopReason::Allocation)?;
        let mut pages = Vec::new();
        pages
            .try_reserve_exact(MAX_PAGES_PER_BATCH)
            .map_err(|_| StopReason::Allocation)?;
        Ok(Self { queries, pages })
    }

    fn push_page(&mut self, mut page: PageReport<V>, index: usize) {
        page.page_index = index;
        self.pages.push(page);
    }

    fn next_token_is_fresh(&self, token: &str) -> bool {
        self.pages.split_last().is_some_and(|(_, prior_pages)| {
            prior_pages
                .iter()
                .all(|page| page.next_token.as_deref() != Some(token))
        })
    }

    fn finish(mut self, needs: Vec<ReadNeed<Q>>, reason: Option<UnavailableReason>) -> BatchReport<Q, V> {
        for (index, need) in needs.into_iter().enumerate() {
            let (prior_pages_complete, current_page_complete, has_next) =
                self.pages.split_last().map_or((false, false, false), |(current, prior)| {
                    let prior_complete = prior.iter().all(|page| {
                        page.queries.get(index).is_some_and(|entry| {
                            entry.query_index == index
                                && entry.status == PageQueryStatus::Complete
                        })
                    });
                    let current_complete = current.queries.get(index).is_some_and(|entry| {
                        entry.query_index == index && entry.status == PageQueryStatus::Complete
                    });
                    (prior_complete, current_complete, current.next_token.is_some())
                });
            let complete = super::decision::published_after_page(
                reason.is_none(),
                prior_pages_complete,
                current_page_complete,
                has_next,
            );
            let status = if complete {
                QueryCompletion::Complete
            } else {
                let unavailable = match query_page_failure(&self.pages, index).or(reason) {
                    Some(reason) => reason,
                    None => UnavailableReason::Unobserved,
                };
                QueryCompletion::Unavailable(unavailable)
            };
            self.queries.push(QueryReport {
                query: need.query,
                rule_needs: need.rule_needs,
                status,
            });
        }
        let all_complete = self
            .queries
            .iter()
            .all(|query| query.status == QueryCompletion::Complete);
        let completion = match (all_complete, reason) {
            (true, _) => BatchCompletion::Complete,
            (false, Some(reason)) => BatchCompletion::Unavailable(reason),
            (false, None) => BatchCompletion::Unavailable(UnavailableReason::Partial),
        };
        BatchReport {
            queries: self.queries,
            pages: self.pages,
            completion,
        }
    }
}

fn page_failure<V>(page: &PageReport<V>) -> Option<UnavailableReason> {
    page.queries
        .iter()
        .find_map(|query| page_status_reason(query.status))
}

fn batch_report_after_failure<Q, V>(
    batch: ReadBatch<Q>,
    reason: UnavailableReason,
) -> BatchReport<Q, V> {
    match unavailable_batch(batch, reason) {
        Ok(report) => report,
        Err(_) => BatchReport {
            queries: Vec::new(),
            pages: Vec::new(),
            completion: BatchCompletion::Unavailable(UnavailableReason::Allocation),
        },
    }
}

fn record_page_bytes(state: &mut RunState, page_bytes: usize, limit: usize) -> bool {
    state.record_bytes(page_bytes)
        && state.response_bytes <= limit
}

async fn read_next_page<Q, R: PageReader<Q>>(
    reader: &mut R,
    batch: &ReadBatch<Q>,
    next_token: Option<&str>,
    budget: ReadBudget,
    deadline: Instant,
    cancel: &CancellationToken,
    state: &mut RunState,
) -> Result<(PageReport<R::Value>, Option<UnavailableReason>), StopReason> {
    let source = read_one_page(
        reader,
        &batch.needs,
        next_token,
        PageReadContext {
            budget,
            cost: batch.cost_per_page_micros,
            deadline,
            cancel,
        },
        state,
    )
    .await?;
    let remaining = super::decision::remaining_bytes(
        budget.max_response_bytes,
        state.response_bytes,
        0,
    );
    let page_bytes = source.response_bytes;
    let report = validate_page(source, batch.needs.len(), remaining)
        .map_err(|_| StopReason::InvalidResponse)?;
    if !record_page_bytes(state, page_bytes, budget.max_response_bytes) {
        return Err(StopReason::InvalidResponse);
    }
    let failure = page_failure(&report);
    Ok((report, failure))
}

fn query_page_failure<V>(pages: &[PageReport<V>], index: usize) -> Option<UnavailableReason> {
    pages
        .last()
        .and_then(|page| page.queries.get(index))
        .filter(|entry| entry.query_index == index)
        .and_then(|entry| page_status_reason(entry.status))
}

fn finish_progress<Q, V>(
    progress: BatchProgress<Q, V>,
    batch: ReadBatch<Q>,
    reason: Option<UnavailableReason>,
) -> BatchReport<Q, V> {
    progress.finish(batch.needs, reason)
}

async fn execute_batch<Q, R: PageReader<Q>>(
    reader: &mut R,
    batch: ReadBatch<Q>,
    budget: ReadBudget,
    deadline: Instant,
    cancel: &CancellationToken,
    state: &mut RunState,
) -> BatchReport<Q, R::Value> {
    let mut progress = match BatchProgress::new(&batch) {
        Ok(progress) => progress,
        Err(stop) => {
            state.stop = Some(stop);
            return batch_report_after_failure(batch, unavailable_from_stop(stop));
        }
    };
    for page_index in 0..MAX_PAGES_PER_BATCH {
        let next_token = progress
            .pages
            .last()
            .and_then(|page| page.next_token.as_deref());
        let (page, failure) = match read_next_page(
            reader, &batch, next_token, budget, deadline, cancel, state,
        )
        .await
        {
            Ok(result) => result,
            Err(stop) => {
                state.stop = Some(stop);
                return finish_progress(progress, batch, Some(unavailable_from_stop(stop)));
            }
        };
        progress.push_page(page, page_index);
        if let Some(reason) = failure {
            state.stop = stop_for(reason);
            return finish_progress(progress, batch, Some(reason));
        }
        match progress.pages.last().and_then(|page| page.next_token.as_deref()) {
            None => return finish_progress(progress, batch, None),
            Some(_next_token) if page_index == MAX_PAGES_PER_BATCH.saturating_sub(1) => {
                state.stop = Some(StopReason::BudgetExceeded);
                return finish_progress(
                    progress,
                    batch,
                    Some(UnavailableReason::BudgetExceeded),
                );
            }
            Some(next_token) if !progress.next_token_is_fresh(next_token) => {
                state.stop = Some(StopReason::InvalidResponse);
                return finish_progress(
                    progress,
                    batch,
                    Some(UnavailableReason::InvalidResponse),
                );
            }
            Some(_) => {}
        }
    }
    state.stop = Some(StopReason::BudgetExceeded);
    finish_progress(progress, batch, Some(UnavailableReason::BudgetExceeded))
}

fn append_unavailable<Q, V>(
    reports: &mut Vec<BatchReport<Q, V>>,
    batch: ReadBatch<Q>,
    reason: UnavailableReason,
) -> Result<(), StopReason> {
    if reports.len() >= reports.capacity() {
        return Err(StopReason::Allocation);
    }
    reports.push(unavailable_batch(batch, reason)?);
    Ok(())
}

fn report_after_stop<Q, V>(
    batches: Vec<ReadBatch<Q>>,
    reason: UnavailableReason,
) -> Result<Vec<BatchReport<Q, V>>, StopReason> {
    let mut reports = Vec::new();
    reports
        .try_reserve_exact(batches.len())
        .map_err(|_| StopReason::Allocation)?;
    for batch in batches {
        reports.push(unavailable_batch(batch, reason)?);
    }
    Ok(reports)
}

fn empty_report<Q, V>(stop: StopReason) -> EnrichmentReport<Q, V> {
    EnrichmentReport {
        batches: Vec::new(),
        stop: Some(stop),
        calls_made: 0,
        response_bytes: 0,
        cost_spent_micros: 0,
    }
}

fn deadline_after(limit: Duration) -> Option<Instant> {
    Instant::now().checked_add(limit)
}

fn not_consented<Q, V>(batches: Vec<ReadBatch<Q>>) -> Result<Vec<BatchReport<Q, V>>, StopReason> {
    report_after_stop(batches, UnavailableReason::NotConsented)
}

pub async fn execute<Q, R: PageReader<Q>>(
    reader: &mut R,
    request: EnrichmentRequest<Q>,
    cancel: &CancellationToken,
) -> EnrichmentReport<Q, R::Value> {
    if !request_is_valid(&request) {
        return empty_report(StopReason::InvalidRequest);
    }
    let batch_count = request.batches.len();
    let mut state = RunState::default();
    let mut reports = Vec::new();
    if reports.try_reserve_exact(batch_count).is_err() {
        return empty_report(StopReason::Allocation);
    }
    if request.consent == ReadConsent::Denied {
        return match not_consented(request.batches) {
            Ok(batches) => EnrichmentReport {
                batches,
                stop: None,
                calls_made: 0,
                response_bytes: 0,
                cost_spent_micros: 0,
            },
            Err(stop) => empty_report(stop),
        };
    }
    let Some(deadline) = deadline_after(request.budget.time_limit) else {
        return empty_report(StopReason::InvalidRequest);
    };
    for batch in request.batches {
        if let Some(stop) = state.stop {
            if let Err(error) = append_unavailable(
                &mut reports,
                batch,
                unavailable_from_stop(stop),
            ) {
                return empty_report(error);
            }
            continue;
        }
        if reports.len() >= reports.capacity() {
            return empty_report(StopReason::Allocation);
        }
        reports.push(
            execute_batch(reader, batch, request.budget, deadline, cancel, &mut state).await,
        );
    }
    EnrichmentReport {
        batches: reports,
        stop: state.stop,
        calls_made: state.calls_made,
        response_bytes: state.response_bytes,
        cost_spent_micros: state.cost_spent_micros,
    }
}
