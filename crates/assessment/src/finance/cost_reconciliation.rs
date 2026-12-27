use crate::finance::cost_explorer_adapter::{
    CeMetric, CeObservation, CePeriod, CostPoint, CoverageStatus, DimensionKind,
};
use crate::finance::cost_explorer_query::{CostExplorerQuery, PageCoverage, RangeCoverage};
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use crate::prices::p01::{Currency, Money, PriceDate, PriceError};
use thiserror::Error;

mod decision;
use decision::{ComparisonGate, decide_comparison_gate};
pub use decision::{DeltaDecision, DeltaError, decide_delta};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComparisonPeriod {
    year: u16,
    month: u8,
}

impl ComparisonPeriod {
    pub fn new(year: u16, month: u8) -> Result<Self, ScopeError> {
        PriceDate::new(year, month, 1).map_err(|_| ScopeError::InvalidPeriod)?;
        if year == 9999 && month == 12 {
            return Err(ScopeError::InvalidPeriod);
        }
        Ok(Self { year, month })
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }

    fn next_month(self) -> Option<(u16, u8)> {
        if self.month == 12 {
            self.year.checked_add(1).map(|year| (year, 1))
        } else {
            self.month.checked_add(1).map(|month| (self.year, month))
        }
    }

    fn bounds(self) -> Option<(PriceDate, PriceDate)> {
        let (end_year, end_month) = self.next_month()?;
        Some((
            PriceDate::new(self.year, self.month, 1).ok()?,
            PriceDate::new(end_year, end_month, 1).ok()?,
        ))
    }

    fn contains(self, period: CePeriod) -> bool {
        let start = period.start();
        let end = period.end();
        start.year() == self.year
            && start.month() == self.month
            && start.day() == 1
            && self.next_month().is_some_and(|(year, month)| {
                end.year() == year && end.month() == month && end.day() == 1
            })
    }

    fn is_covered_by(self, start: PriceDate, end: PriceDate) -> bool {
        let Some((period_start, period_end)) = self.bounds() else {
            return false;
        };
        start <= period_start && end >= period_end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComparisonScope<'a> {
    payer_account: &'a str,
    usage_account: &'a str,
    period: ComparisonPeriod,
    metric: CeMetric,
    currency: Currency,
}

impl<'a> ComparisonScope<'a> {
    pub fn new(
        payer_account: &'a str,
        usage_account: &'a str,
        period: ComparisonPeriod,
        metric: CeMetric,
        currency: Currency,
    ) -> Result<Self, ScopeError> {
        if !valid_identity(payer_account) || !valid_identity(usage_account) {
            return Err(ScopeError::InvalidAccount);
        }
        Ok(Self {
            payer_account,
            usage_account,
            period,
            metric,
            currency,
        })
    }

    read_fields! {
        const_take payer_account: &'a str;
        const_take usage_account: &'a str;
        const_take period: ComparisonPeriod;
        const_take metric: CeMetric;
        const_take currency: Currency;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ScopeError {
    #[error("comparison period is not a valid calendar month")]
    InvalidPeriod,
    #[error("comparison account identity is empty, too long, or contains controls")]
    InvalidAccount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourcePrecision {
    fractional_digits: u8,
}

impl SourcePrecision {
    pub fn new(fractional_digits: u8) -> Result<Self, PolicyError> {
        if fractional_digits > 10 {
            return Err(PolicyError::InvalidPrecision);
        }
        Ok(Self { fractional_digits })
    }

    pub const fn exact() -> Self {
        Self {
            fractional_digits: 10,
        }
    }

    pub const fn fractional_digits(self) -> u8 {
        self.fractional_digits
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceCoverage {
    Complete,
    Partial,
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurTotal<'a> {
    scope: ComparisonScope<'a>,
    amount: Option<Money>,
    coverage: SourceCoverage,
    precision: SourcePrecision,
    precision_mismatch: bool,
    max_value_precision: u8,
}

impl<'a> CurTotal<'a> {
    pub const fn scope(self) -> ComparisonScope<'a> {
        self.scope
    }

    pub fn from_lines(
        lines: &[Cur2Line<'a>],
        scope: ComparisonScope<'a>,
        coverage: SourceCoverage,
        precision: SourcePrecision,
    ) -> Result<Self, ReconciliationError> {
        if lines.len() > MAX_CUR2_ROWS {
            return Err(ReconciliationError::TooManyCurRows);
        }
        if coverage == SourceCoverage::Unobserved && !lines.is_empty() {
            return Err(ReconciliationError::UnobservedCurHasRows);
        }
        let mut precision_observation = PrecisionObservation::new(precision)?;
        let mut amount = Money::new(0, scope.currency);
        for line in lines {
            if !line_matches_scope(line, scope) {
                return Err(ReconciliationError::CurScopeMismatch);
            }
            if line.currency() != scope.currency {
                return Err(ReconciliationError::CurCurrencyMismatch);
            }
            precision_observation.observe(line.amount());
            amount = amount.checked_add(line.amount())?;
        }
        let PrecisionObservation {
            mismatch: precision_mismatch,
            max_value_precision,
            ..
        } = precision_observation;
        let amount = (coverage == SourceCoverage::Complete
            || coverage == SourceCoverage::Partial && !lines.is_empty())
        .then_some(amount);
        Ok(Self {
            scope,
            amount,
            coverage,
            precision,
            precision_mismatch,
            max_value_precision,
        })
    }

    read_fields! {
        const_take amount: Option<Money>;
        const_take coverage: SourceCoverage;
        const_take precision: SourcePrecision;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeTotal<'a> {
    scope: ComparisonScope<'a>,
    amount: Option<Money>,
    coverage: SourceCoverage,
    estimated: bool,
    precision: SourcePrecision,
    currency_mismatch: bool,
    scope_mismatch: bool,
    precision_mismatch: bool,
    max_value_precision: u8,
}

impl<'a> CeTotal<'a> {
    pub const fn scope(self) -> ComparisonScope<'a> {
        self.scope
    }

    fn from_observation(
        observation: &CeObservation<'_>,
        scope: ComparisonScope<'a>,
        precision: SourcePrecision,
    ) -> Result<Self, ReconciliationError> {
        let mut amount = None;
        let mut found_account = false;
        let mut matched_account = false;
        let mut estimated = false;
        let mut currency_mismatch = false;
        let mut scope_mismatch = false;
        let mut precision_observation = PrecisionObservation::new(precision)?;
        for point in observation.points() {
            if !scope.period.contains(point.period()) {
                continue;
            }
            if point.metric() != scope.metric {
                scope_mismatch = true;
                continue;
            }
            let Some(account) = linked_account(point) else {
                scope_mismatch = true;
                continue;
            };
            found_account = true;
            if account != scope.usage_account {
                continue;
            }
            if point.amount().currency() != scope.currency {
                currency_mismatch = true;
                continue;
            }
            matched_account = true;
            estimated |= point.estimated();
            precision_observation.observe(point.amount());
            amount = Some(add_optional_money(amount, point.amount())?);
        }
        let PrecisionObservation {
            mismatch: precision_mismatch,
            max_value_precision,
            ..
        } = precision_observation;
        if found_account
            && !matched_account
            && !currency_mismatch
            && observation.coverage().status() != CoverageStatus::Partial
        {
            scope_mismatch = true;
        }
        let coverage = observation_coverage(observation, matched_account);
        Ok(Self {
            scope,
            amount,
            coverage,
            estimated,
            precision,
            currency_mismatch,
            scope_mismatch,
            precision_mismatch,
            max_value_precision,
        })
    }

    pub fn from_query(
        query: &CostExplorerQuery<'_>,
        scope: ComparisonScope<'a>,
        precision: SourcePrecision,
    ) -> Result<Self, ReconciliationError> {
        let mut total = Self::from_observation(query.observation(), scope, precision)?;
        let requested = query.requested_range();
        if !scope
            .period
            .is_covered_by(requested.start(), requested.end())
        {
            total.scope_mismatch = true;
        }
        if query.page_coverage() == PageCoverage::MorePages
            || query.range_coverage() == RangeCoverage::Incomplete
        {
            total.coverage = SourceCoverage::Partial;
        }
        Ok(total)
    }

    read_fields! {
        const_take amount: Option<Money>;
        const_take coverage: SourceCoverage;
        const_take estimated: bool;
        const_take precision: SourcePrecision;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComparisonPolicy {
    fractional_digits: u8,
    tolerance: Money,
}

impl ComparisonPolicy {
    pub fn new(tolerance: Money, fractional_digits: u8) -> Result<Self, PolicyError> {
        let quantum = precision_quantum(fractional_digits).ok_or(PolicyError::InvalidPrecision)?;
        if tolerance.scaled_units() < 0 {
            return Err(PolicyError::NegativeTolerance);
        }
        if !is_quantized(tolerance.scaled_units(), quantum) {
            return Err(PolicyError::ToleranceNotRepresentable);
        }
        Ok(Self {
            fractional_digits,
            tolerance,
        })
    }

    pub const fn fractional_digits(self) -> u8 {
        self.fractional_digits
    }

    pub const fn tolerance(self) -> Money {
        self.tolerance
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum PolicyError {
    #[error("comparison precision must be between zero and ten fractional digits")]
    InvalidPrecision,
    #[error("comparison tolerance cannot be negative")]
    NegativeTolerance,
    #[error("comparison tolerance cannot be represented at the selected precision")]
    ToleranceNotRepresentable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToleranceResult {
    Within,
    Exceeded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncompleteReason {
    CurCoverage,
    CostExplorerCoverage,
    CostExplorerEstimated,
    CostExplorerPeriodUnobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncomparableReason {
    ScopeMismatch,
    CurrencyMismatch,
    PrecisionMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reconciliation {
    Comparable {
        delta: Money,
        tolerance: Money,
        tolerance_result: ToleranceResult,
    },
    Incomparable(IncomparableReason),
    Incomplete {
        reason: IncompleteReason,
        cur_amount: Option<Money>,
        ce_amount: Option<Money>,
        observed_delta: Option<Money>,
    },
}

pub fn reconcile(
    cur: &CurTotal<'_>,
    cost_explorer: &CeTotal<'_>,
    policy: ComparisonPolicy,
) -> Result<Reconciliation, ReconciliationError> {
    match decide_comparison_gate(
        cur.scope.currency == cost_explorer.scope.currency
            && cur.scope.currency == policy.tolerance.currency(),
        same_scope(cur.scope, cost_explorer.scope) && !cost_explorer.scope_mismatch,
        !cost_explorer.currency_mismatch,
        !cur.precision_mismatch
            && !cost_explorer.precision_mismatch
            && cur.max_value_precision <= policy.fractional_digits
            && cost_explorer.max_value_precision <= policy.fractional_digits,
    ) {
        ComparisonGate::Comparable => reconcile_amounts(cur, cost_explorer, policy),
        ComparisonGate::ScopeMismatch => Ok(Reconciliation::Incomparable(
            IncomparableReason::ScopeMismatch,
        )),
        ComparisonGate::CurrencyMismatch => Ok(Reconciliation::Incomparable(
            IncomparableReason::CurrencyMismatch,
        )),
        ComparisonGate::PrecisionMismatch => Ok(Reconciliation::Incomparable(
            IncomparableReason::PrecisionMismatch,
        )),
    }
}

fn reconcile_amounts(
    cur: &CurTotal<'_>,
    ce: &CeTotal<'_>,
    policy: ComparisonPolicy,
) -> Result<Reconciliation, ReconciliationError> {
    if cur.coverage != SourceCoverage::Complete {
        let (Some(cur_amount), Some(ce_amount)) = (cur.amount, ce.amount) else {
            return incomplete(IncompleteReason::CurCoverage, cur.amount, ce.amount);
        };
        return incomplete_delta(
            cur_amount,
            ce_amount,
            cur.scope.currency,
            IncompleteReason::CurCoverage,
        );
    }
    let Some(cur_amount) = cur.amount else {
        return incomplete(IncompleteReason::CurCoverage, cur.amount, ce.amount);
    };
    let Some(ce_amount) = ce.amount else {
        return incomplete(missing_ce_reason(ce.coverage), cur.amount, ce.amount);
    };
    let delta = decide_delta(
        cur_amount.scaled_units(),
        ce_amount.scaled_units(),
        policy.tolerance.scaled_units(),
    )
    .map_err(ReconciliationError::Delta)?;
    let Some(reason) = incomplete_reason(cur, ce) else {
        return Ok(Reconciliation::Comparable {
            delta: Money::new(delta.delta(), cur.scope.currency),
            tolerance: policy.tolerance,
            tolerance_result: if delta.within_tolerance() {
                ToleranceResult::Within
            } else {
                ToleranceResult::Exceeded
            },
        });
    };
    incomplete_with_delta(
        reason,
        cur_amount,
        ce_amount,
        delta.delta(),
        cur.scope.currency,
    )
}

fn incomplete_delta(
    cur_amount: Money,
    ce_amount: Money,
    currency: Currency,
    reason: IncompleteReason,
) -> Result<Reconciliation, ReconciliationError> {
    let decision = decide_delta(cur_amount.scaled_units(), ce_amount.scaled_units(), 0)
        .map_err(ReconciliationError::Delta)?;
    incomplete_with_delta(reason, cur_amount, ce_amount, decision.delta(), currency)
}

fn incomplete_reason(cur: &CurTotal<'_>, ce: &CeTotal<'_>) -> Option<IncompleteReason> {
    if cur.coverage != SourceCoverage::Complete {
        Some(IncompleteReason::CurCoverage)
    } else if ce.coverage != SourceCoverage::Complete {
        Some(IncompleteReason::CostExplorerCoverage)
    } else if ce.estimated {
        Some(IncompleteReason::CostExplorerEstimated)
    } else {
        None
    }
}

fn missing_ce_reason(coverage: SourceCoverage) -> IncompleteReason {
    match coverage {
        SourceCoverage::Partial => IncompleteReason::CostExplorerCoverage,
        SourceCoverage::Complete | SourceCoverage::Unobserved => {
            IncompleteReason::CostExplorerPeriodUnobserved
        }
    }
}

fn incomplete(
    reason: IncompleteReason,
    cur_amount: Option<Money>,
    ce_amount: Option<Money>,
) -> Result<Reconciliation, ReconciliationError> {
    Ok(Reconciliation::Incomplete {
        reason,
        cur_amount,
        ce_amount,
        observed_delta: None,
    })
}

fn incomplete_with_delta(
    reason: IncompleteReason,
    cur_amount: Money,
    ce_amount: Money,
    delta: i128,
    currency: Currency,
) -> Result<Reconciliation, ReconciliationError> {
    Ok(Reconciliation::Incomplete {
        reason,
        cur_amount: Some(cur_amount),
        ce_amount: Some(ce_amount),
        observed_delta: Some(Money::new(delta, currency)),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReconciliationRequest<'a> {
    cur_scope: ComparisonScope<'a>,
    ce_scope: ComparisonScope<'a>,
    cur_coverage: SourceCoverage,
    cur_precision: SourcePrecision,
    ce_precision: SourcePrecision,
    policy: ComparisonPolicy,
}

impl<'a> ReconciliationRequest<'a> {
    pub const fn new(
        cur_scope: ComparisonScope<'a>,
        ce_scope: ComparisonScope<'a>,
        cur_coverage: SourceCoverage,
        cur_precision: SourcePrecision,
        ce_precision: SourcePrecision,
        policy: ComparisonPolicy,
    ) -> Self {
        Self {
            cur_scope,
            ce_scope,
            cur_coverage,
            cur_precision,
            ce_precision,
            policy,
        }
    }
}

pub fn reconcile_cur_and_cost_explorer(
    lines: &[Cur2Line<'_>],
    query: &CostExplorerQuery<'_>,
    request: ReconciliationRequest<'_>,
) -> Result<Reconciliation, ReconciliationError> {
    let cur = CurTotal::from_lines(
        lines,
        request.cur_scope,
        request.cur_coverage,
        request.cur_precision,
    )?;
    let ce = CeTotal::from_query(query, request.ce_scope, request.ce_precision)?;
    reconcile(&cur, &ce, request.policy)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ReconciliationError {
    #[error("CUR input has more than {MAX_CUR2_ROWS} rows")]
    TooManyCurRows,
    #[error("CUR rows cannot be supplied for unobserved coverage")]
    UnobservedCurHasRows,
    #[error("CUR rows do not match their immutable payer, account, and period scope")]
    CurScopeMismatch,
    #[error("CUR row currency differs from its declared scope")]
    CurCurrencyMismatch,
    #[error("source amount aggregation overflowed")]
    Amount(#[from] PriceError),
    #[error("delta calculation failed: {0:?}")]
    Delta(DeltaError),
    #[error("comparison precision must be between zero and ten fractional digits")]
    InvalidPrecision,
}

impl From<DeltaError> for ReconciliationError {
    fn from(error: DeltaError) -> Self {
        Self::Delta(error)
    }
}

fn observation_coverage(observation: &CeObservation<'_>, matched_account: bool) -> SourceCoverage {
    match observation.coverage().status() {
        CoverageStatus::ResponseComplete if matched_account => SourceCoverage::Complete,
        CoverageStatus::Partial => SourceCoverage::Partial,
        CoverageStatus::ResponseComplete | CoverageStatus::ObservedEmpty => {
            SourceCoverage::Unobserved
        }
    }
}

fn add_optional_money(current: Option<Money>, amount: Money) -> Result<Money, PriceError> {
    match current {
        Some(total) => total.checked_add(amount),
        None => Ok(amount),
    }
}

struct PrecisionObservation {
    source_quantum: i128,
    mismatch: bool,
    max_value_precision: u8,
}

impl PrecisionObservation {
    fn new(precision: SourcePrecision) -> Result<Self, ReconciliationError> {
        Ok(Self {
            source_quantum: precision_quantum(precision.fractional_digits)
                .ok_or(ReconciliationError::InvalidPrecision)?,
            mismatch: false,
            max_value_precision: 0,
        })
    }

    fn observe(&mut self, amount: Money) {
        self.mismatch |= !is_quantized(amount.scaled_units(), self.source_quantum);
        self.max_value_precision = self.max_value_precision.max(value_precision(amount));
    }
}

fn value_precision(amount: Money) -> u8 {
    for digits in 0..=10 {
        if precision_quantum(digits)
            .is_some_and(|quantum| is_quantized(amount.scaled_units(), quantum))
        {
            return digits;
        }
    }
    10
}

fn line_matches_scope(line: &Cur2Line<'_>, scope: ComparisonScope<'_>) -> bool {
    let normalized = line.normalized();
    let period = normalized.billing_period();
    normalized.payer_account() == scope.payer_account
        && normalized.usage_account() == Some(scope.usage_account)
        && period.year() == scope.period.year
        && period.month() == scope.period.month
}

fn linked_account<'a>(point: &CostPoint<'a>) -> Option<&'a str> {
    let mut account = None;
    for (dimension, value) in point.key().ordered() {
        if dimension.kind() == DimensionKind::LinkedAccount {
            if account.is_some() {
                return None;
            }
            account = Some(value);
        }
    }
    account
}

fn same_scope(left: ComparisonScope<'_>, right: ComparisonScope<'_>) -> bool {
    left.payer_account == right.payer_account
        && left.usage_account == right.usage_account
        && left.period == right.period
        && left.metric == right.metric
        && left.currency == right.currency
}

fn valid_identity(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= crate::finance::cur2_adapter::MAX_CUR2_IDENTITY_BYTES
        && !value.chars().any(char::is_control)
}

fn is_quantized(value: i128, quantum: i128) -> bool {
    value.checked_rem(quantum) == Some(0)
}
fn precision_quantum(fractional_digits: u8) -> Option<i128> {
    if fractional_digits > 10 {
        return None;
    }
    10_i128.checked_pow(u32::from(10_u8.checked_sub(fractional_digits)?))
}
