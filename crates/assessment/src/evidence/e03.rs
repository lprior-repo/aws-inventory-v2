use std::{future::Future, time::Duration};

use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

pub mod decision;
mod runner;
pub use runner::execute;

pub const MAX_NEEDS: usize = 256;
pub const MAX_RULE_ID_BYTES: usize = 256;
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
            if rule_id.is_empty() || rule_id.len() > MAX_RULE_ID_BYTES {
                return Err(NeedError::InvalidRuleId);
            }
            let mut owned_rule = String::new();
            owned_rule
                .try_reserve_exact(rule_id.len())
                .map_err(|_| NeedError::Allocation)?;
            owned_rule.push_str(rule_id);
            rule_needs.push(RuleNeed { rule_id: owned_rule });
        }
        Ok(Self { query, rule_needs })
    }

    pub fn try_from_plan<F>(
        plan: &super::e02::EvidenceRequestPlan<'_>,
        mut query_for: F,
    ) -> Result<Vec<Self>, NeedError>
    where
        F: FnMut(&super::e02::TargetedRequest<'_>) -> Q,
    {
        let rule_count = plan
            .targeted
            .iter()
            .try_fold(0usize, |total, targeted| {
                total.checked_add(targeted.source_rules.len())
            })
            .ok_or(NeedError::TooManyRules)?;
        if plan.targeted.len() > MAX_NEEDS || rule_count > MAX_NEEDS {
            return Err(NeedError::TooManyRules);
        }
        let mut needs = Vec::new();
        needs
            .try_reserve_exact(plan.targeted.len())
            .map_err(|_| NeedError::Allocation)?;
        for targeted in &plan.targeted {
            needs.push(Self::try_from_targeted(query_for(targeted), targeted)?);
        }
        Ok(needs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeedError {
    TooManyRules,
    InvalidRuleId,
    Allocation,
    Planning(super::e02::PlanError),
}

impl From<super::e02::PlanError> for NeedError {
    fn from(error: super::e02::PlanError) -> Self {
        match error {
            super::e02::PlanError::Allocation => Self::Allocation,
            _ => Self::Planning(error),
        }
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
            && self.observed_at_ms.is_none_or(|observed| observed >= 0)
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
