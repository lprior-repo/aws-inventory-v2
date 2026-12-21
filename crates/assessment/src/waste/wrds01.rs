//! wrds01 — RDS waste checks: zero connection instance and low CPU plus
//! memory headroom.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the resolved per-unit rate and the proven monthly billable
//! quantity (db instance-months). Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero or a savings claim. A hygiene
//! flag alone (zero connections, low CPU, memory headroom) never produces a
//! billing claim without a proven quantity and resolved rate.
//!
//! Each check ID is isolated: a subject only matches the check whose signal it
//! satisfies, and only that ID's evidence and priced component are emitted.
//! Zero connections and low CPU plus memory headroom are distinct signals, so
//! a subject satisfying one never qualifies for the other. Retention (idle age
//! below the configured days) blocks cleanup guidance for both IDs.
//!
//! Production-facing projection: `recommendations` joins each assessed result
//! to the real evidence `FindingView` for its full resource key, account,
//! source, stable identity and exact observation. It produces a
//! [`wrds01::SavingsRecommendation`] carrying that bound evidence.
//! `current_recommendations` restricts the join to the current (non-historical)
//! sections of a view, so historical recommendations are never priced. Amounts
//! stay `None` unless the check actually priced the subject with a proven
//! quantity and resolved rate; the existing report::csv::savings consumer
//! gates them behind cost consent.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per RDS waste signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// RDS instance with a proven zero-connection observation interval.
    ZeroConnectionInstance,
    /// RDS instance whose observed CPU stays low while memory usage leaves
    /// headroom over the whole observation interval.
    LowCpuMemoryHeadroom,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ZeroConnectionInstance => "wrds01.zero_connection_instance",
            CheckId::LowCpuMemoryHeadroom => "wrds01.low_cpu_memory_headroom",
        }
    }

    /// Input-specific CloudWatch source. `DatabaseConnections` is a gauge
    /// reported by RDS and requires a complete observation window.
    pub const fn metric_source(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            CheckId::ZeroConnectionInstance => (
                "AWS::RDS::DBInstance",
                "AWS/RDS:DatabaseConnections",
                "connections",
            ),
            CheckId::LowCpuMemoryHeadroom => (
                "AWS::RDS::DBInstance",
                "AWS/RDS:CPUUtilization+FreeableMemory",
                "percent+bytes",
            ),
        }
    }

    /// AWS source and billable unit described by the check.
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::ZeroConnectionInstance => {
                ("rds:DescribeDBInstances+CloudWatch", "db instance-month")
            }
            CheckId::LowCpuMemoryHeadroom => {
                ("rds:DescribeDBInstances+CloudWatch", "db instance-month")
            }
        }
    }
}

/// Proven per-subject evidence. Absent observations are never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    /// Whether a database-connections observation interval was available.
    pub connections_observed: bool,
    /// Observed interval duration in days. Missing or non-positive intervals are
    /// unknown, not evidence that the metric is zero.
    pub lookback_days: i128,
    /// Observed connections (meaningful only when `connections_observed`).
    pub connections: i128,
    /// Whether a CPU-utilization observation interval was available.
    pub cpu_observed: bool,
    /// Observed maximum CPU percent over the interval (meaningful only when
    /// `cpu_observed`).
    pub cpu_max_pct: i128,
    /// Whether a memory-utilization observation interval was available.
    pub memory_observed: bool,
    /// Observed maximum memory-used percent over the interval (meaningful only
    /// when `memory_observed`).
    pub memory_used_pct: i128,
    /// Proven monthly billable quantity: db instance-months. This value must
    /// originate from an exact current finding/pricing join; raw metric flags
    /// are not a billable quantity.
    pub quantity: i128,
    /// Proven age in days of the idle/undersized state.
    pub age_days: i128,
}

/// Policy knobs: monthly cost gates per check, the CPU and memory bounds and
/// the idle-age lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsPolicy {
    pub zero_connection_threshold: i128,
    pub low_cpu_threshold: i128,
    /// Maximum CPU percent still considered low; at or above it the instance
    /// is actively used.
    pub cpu_max_pct_threshold: i128,
    /// Maximum memory-used percent still leaving headroom; above it the
    /// instance is actively used.
    pub memory_used_pct_limit: i128,
    /// Minimum complete CloudWatch observation window in days.
    pub lookback_days: i128,
    /// Minimum idle age in days before cleanup guidance applies.
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl RdsPolicy {
    /// Conservative starting policy: monthly cost gates of 10 for both checks,
    /// CPU low below 15 percent, memory headroom up to 60 percent used, with a
    /// 30-day idle lookback.
    pub const fn default_policy() -> Self {
        Self {
            zero_connection_threshold: 10,
            low_cpu_threshold: 10,
            cpu_max_pct_threshold: 15,
            memory_used_pct_limit: 60,
            lookback_days: 30,
            retention_days: 30,
        }
    }
}

/// Monthly USD-micros charge for one db instance-month. Production values can
/// only be created by resolving an exact RDS database-instance SKU from the
/// current regional AWS Price List. The 730-hour month conversion is explicit;
/// SKU, complete dimensions, currency, unit, rate/index dates, digest and
/// resource scope remain attached to the resulting rate. Resource scope must
/// match the assessed subject before classification; unbound scalars are
/// test-only.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsRates {
    pub rate_per_unit: Option<i128>,
    #[cfg(not(inventory_verus))]
    authority: Option<RdsPriceAuthority>,
}

#[path = "wrds01/flux_core.rs"]
mod flux_core;
#[cfg(not(inventory_verus))]
mod pricing;
#[cfg(not(inventory_verus))]
pub use pricing::{RdsPriceAuthority, RdsPriceError};

#[cfg(any(test, kani, inventory_verus))]
impl RdsRates {
    /// Unbound scalar fixture confined to tests and verification harnesses.
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn resolved(rate_per_unit: i128) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
            #[cfg(not(inventory_verus))]
            authority: None,
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidAge,
    InvalidRate,
    InvalidObservation,
    InvalidBinding,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn rate_per_unit_spec(rates: RdsRates) -> Option<i128> {
        rates.rate_per_unit
    }

    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced {
                monthly_savings: cost,
            }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn priced_gate_spec(
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
        threshold: i128,
    ) -> Classification {
        if ev.age_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidAge)
        } else if ev.quantity <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if policy.retention_days < 0 || threshold < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else {
            match rate_per_unit_spec(rates) {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(rate) => {
                    if rate < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    } else {
                        let product = ev.quantity as int * rate as int;
                        if product < i128::MIN as int || product > i128::MAX as int {
                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                        } else if ev.age_days < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification_spec(product as i128, threshold)
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_zero_connection_spec(
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
    ) -> Classification {
        if policy.retention_days < 0 || policy.lookback_days <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if !ev.connections_observed || ev.lookback_days < policy.lookback_days {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        } else if ev.connections < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        } else if ev.connections != 0 {
            Classification::NotEligible
        } else {
            priced_gate_spec(ev, policy, rates, policy.zero_connection_threshold)
        }
    }

    pub open spec fn classify_low_cpu_spec(
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
    ) -> Classification {
        if policy.retention_days < 0 || policy.lookback_days <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if !ev.cpu_observed || !ev.memory_observed || ev.lookback_days < policy.lookback_days {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        } else if ev.cpu_max_pct < 0
            || ev.cpu_max_pct > 100
            || ev.memory_used_pct < 0
            || ev.memory_used_pct > 100
        {
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        } else if policy.cpu_max_pct_threshold < 0
            || policy.cpu_max_pct_threshold > 100
            || policy.memory_used_pct_limit < 0
            || policy.memory_used_pct_limit > 100
        {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if ev.cpu_max_pct >= policy.cpu_max_pct_threshold
            || ev.memory_used_pct > policy.memory_used_pct_limit
        {
            Classification::NotEligible
        } else {
            priced_gate_spec(ev, policy, rates, policy.low_cpu_threshold)
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
    ) -> Classification {
        match check {
            CheckId::ZeroConnectionInstance => classify_zero_connection_spec(ev, policy, rates),
            CheckId::LowCpuMemoryHeadroom => classify_low_cpu_spec(ev, policy, rates),
        }
    }
}

/// Full resource and exact evidence identity bound to one assessment row.
/// `ResourceKey` equality includes account, region, kind and resource ID; the
/// assessment view separately validates the finding's account scope and source
/// link for that key.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl RdsBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsInput {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
}

/// One bound subject/check result carrying its evidence and outcome.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsResult {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub classification: Classification,
}

/// Request consumed by the assessment boundary.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsRequest {
    pub inputs: Vec<RdsInput>,
    pub rates: RdsRates,
    pub policy: RdsPolicy,
}

/// Published assessment boundary output.
///
/// Its state is private: consumers read it through accessors and must obtain it
/// from [`assess_rds`], so a projection cannot mint a priced result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsAssessment {
    items: Vec<RdsResult>,
    priced_total_monthly_savings: i128,
    /// Only priced results are published; unpriced reasons are never savings.
    publication: Vec<RdsResult>,
}

#[cfg(not(inventory_verus))]
impl RdsAssessment {
    /// All assessed subject/check results, including explicit unpriced reasons.
    pub fn items(&self) -> &[RdsResult] {
        &self.items
    }

    /// Sum of the authentic priced components in this assessment.
    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    /// Only the priced results eligible for publication.
    pub fn publication(&self) -> &[RdsResult] {
        &self.publication
    }
}

/// Classify one subject against one check. Active counterexamples return
/// `NotEligible`; required evidence is validated before retention can block
/// cleanup, so an unobserved interval or unresolved rate remains `NotAssessed`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == classify_spec(check, ev, policy, rates),
    ))]
pub fn classify(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
) -> Classification {
    #[cfg(not(inventory_verus))]
    if rates.authority.is_some() {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    }
    classify_impl(check, ev, policy, rates)
}

#[cfg(not(inventory_verus))]
fn classify_for_resource(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
    resource: &ResourceKey,
) -> Classification {
    if !rates.applies_to(resource) {
        let reason = if rates.authority.is_some() {
            NotAssessedReason::InvalidBinding
        } else {
            NotAssessedReason::MissingRate
        };
        return Classification::NotAssessed(reason);
    }
    classify_impl(check, ev, policy, rates)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates),
))]
fn classify_impl(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
) -> Classification {
    let result = match check {
        CheckId::ZeroConnectionInstance => classify_zero_connection(ev, policy, rates),
        CheckId::LowCpuMemoryHeadroom => classify_low_cpu(ev, policy, rates),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, ev, policy, rates));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_zero_connection_spec(ev, policy, rates),
))]
fn classify_zero_connection(ev: RdsEvidence, policy: RdsPolicy, rates: RdsRates) -> Classification {
    if policy.retention_days < 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if policy.lookback_days <= 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if !flux_core::zero_connection_window_observed(
        ev.connections_observed,
        ev.lookback_days,
        policy.lookback_days,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingObservation)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if ev.connections < 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if flux_core::connections_nonzero(ev.connections) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotEligible == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotEligible
    } else {
        let result = priced_gate(ev, policy, rates, policy.zero_connection_threshold);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == classify_zero_connection_spec(ev, policy, rates));
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_low_cpu_spec(ev, policy, rates),
))]
fn classify_low_cpu(ev: RdsEvidence, policy: RdsPolicy, rates: RdsRates) -> Classification {
    if policy.retention_days < 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if policy.lookback_days <= 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if !flux_core::low_cpu_memory_window_observed(
        ev.cpu_observed && ev.memory_observed,
        ev.lookback_days,
        policy.lookback_days,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingObservation)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !flux_core::cpu_memory_percentages_valid(ev.cpu_max_pct, ev.memory_used_pct) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if policy.cpu_max_pct_threshold < 0
        || policy.cpu_max_pct_threshold > 100
        || policy.memory_used_pct_limit < 0
        || policy.memory_used_pct_limit > 100
    {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if flux_core::cpu_memory_is_active(
        ev.cpu_max_pct,
        ev.memory_used_pct,
        policy.cpu_max_pct_threshold,
        policy.memory_used_pct_limit,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotEligible == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotEligible
    } else {
        let result = priced_gate(ev, policy, rates, policy.low_cpu_threshold);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == classify_low_cpu_spec(ev, policy, rates));
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(ev, policy, rates, threshold),
))]
fn priced_gate(
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
    threshold: i128,
) -> Classification {
    let result = if ev.age_days < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    } else if ev.quantity <= 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0 || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match rates.rate_per_unit {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(rate) => match ev.quantity.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(monthly_cost) => {
                    if ev.age_days < policy.retention_days {
                        Classification::NotEligible
                    } else {
                        threshold_classification(monthly_cost, threshold)
                    }
                }
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(ev, policy, rates, threshold)) by {
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
    left.connections_observed != right.connections_observed
        || left.lookback_days != right.lookback_days
        || left.connections != right.connections
        || left.cpu_observed != right.cpu_observed
        || left.cpu_max_pct != right.cpu_max_pct
        || left.memory_observed != right.memory_observed
        || left.memory_used_pct != right.memory_used_pct
        || left.quantity != right.quantity
        || left.age_days != right.age_days
),))]
pub(crate) fn evidence_conflicts(left: RdsEvidence, right: RdsEvidence) -> bool {
    left.connections_observed != right.connections_observed
        || left.lookback_days != right.lookback_days
        || left.connections != right.connections
        || left.cpu_observed != right.cpu_observed
        || left.cpu_max_pct != right.cpu_max_pct
        || left.memory_observed != right.memory_observed
        || left.memory_used_pct != right.memory_used_pct
        || left.quantity != right.quantity
        || left.age_days != right.age_days
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero into a savings claim.

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if flux_core::positive_cost_meets_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold));
    }
    result
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct BatchBindingState {
    authentic: bool,
    conflicted: bool,
}

#[cfg(not(inventory_verus))]
fn evidence_order_key(
    evidence: RdsEvidence,
) -> (bool, i128, i128, bool, i128, bool, i128, i128, i128) {
    (
        evidence.connections_observed,
        evidence.lookback_days,
        evidence.connections,
        evidence.cpu_observed,
        evidence.cpu_max_pct,
        evidence.memory_observed,
        evidence.memory_used_pct,
        evidence.quantity,
        evidence.age_days,
    )
}
/// Evaluate a batch of inputs against the authoritative current view,
/// validating each binding before deduplicating by full resource, check, source
/// and stable identity. Identical authentic evidence replays are idempotent;
/// conflicting authentic evidence for one identity becomes invalid-binding,
/// regardless of order. An invalid duplicate cannot suppress a later authentic
/// one. Without an authentic observation, the first invalid result is retained.
/// The same bare ID in another account or source is distinct. A priced,
/// below-threshold, or rate-unresolved result whose identity or observation does
/// not exactly match that view is invalid-binding and never reaches totals.
#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[RdsInput],
    policy: RdsPolicy,
    rates: RdsRates,
) -> Vec<RdsResult> {
    let mut results: Vec<RdsResult> = Vec::new();
    let mut binding_states: Vec<BatchBindingState> = Vec::new();
    for input in inputs {
        let scoped_classification = classify_for_resource(
            input.check,
            input.evidence,
            policy,
            rates.clone(),
            &input.binding.resource,
        );
        let mut result = RdsResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: scoped_classification,
        };
        let is_instance = input.binding.resource.kind.as_str() == "AWS::RDS::DBInstance";
        let rate_scope_valid = rates.applies_to(&input.binding.resource);
        let binding_valid = is_instance && finding_for_result(view, &result).is_some();
        if !is_instance
            || (rates.authority.is_some() && !rate_scope_valid)
            || (rate_scope_valid
                && !binding_valid
                && matches!(
                    result.classification,
                    Classification::Priced { .. } | Classification::BelowThreshold { .. }
                ))
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, state)) =
            results
                .iter_mut()
                .zip(binding_states.iter_mut())
                .find(|(existing, _)| {
                    existing.check == input.check
                        && existing.binding.resource == input.binding.resource
                        && existing.binding.source == input.binding.source
                        && existing.binding.stable_id == input.binding.stable_id
                })
        {
            if !state.conflicted {
                if binding_valid && !state.authentic {
                    *existing = result;
                    state.authentic = true;
                } else if binding_valid
                    && state.authentic
                    && evidence_conflicts(existing.evidence, result.evidence)
                {
                    if evidence_order_key(result.evidence) < evidence_order_key(existing.evidence) {
                        existing.evidence = result.evidence;
                    }
                    existing.classification =
                        Classification::NotAssessed(NotAssessedReason::InvalidBinding);
                    state.authentic = false;
                    state.conflicted = true;
                }
            }
            continue;
        }
        results.push(result);
        binding_states.push(BatchBindingState {
            authentic: binding_valid,
            conflicted: false,
        });
    }
    results
}

/// Consuming boundary: validates every input against the current view before
/// evaluating publication and publishes only authentic priced items.
#[cfg(not(inventory_verus))]
pub fn assess_rds(view: &AssessmentView<'_>, request: &RdsRequest) -> RdsAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rates.clone());
    let mut priced_total_monthly_savings: i128 = 0;
    let mut publication: Vec<RdsResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    RdsAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// An RDS projection bound to an evidence finding.
///
/// Authentic values come from [`recommendations`] and an assessment returned by
/// [`assess_rds`]. These public fields are only a projection claim:
/// [`savings_input`] rederives the finding, outcome and amount from the private
/// assessment instead of trusting them. `NotPriced` carries an explicit unpriced
/// reason and never an amount.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

/// The projected pricing outcome. Authentic `Priced` values carry a proven,
/// strictly positive monthly savings figure; the consumer rejects nonpositive
/// or assessment-mismatched public projections.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
fn outcome_from_classification(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    /// The resource ID from the bound finding, never a separate projection claim.
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    /// Stable check registration key, matching the finding's rule.
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// The selected provenance's exact evidence reference.
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    /// The exact period the finding was observed in.
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    /// The exact rule ID bytes the finding carries for this check.
    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    /// The positive priced component, present only for priced outcomes. Zero
    /// and negative public projections return `None`; authentic pricing requires
    /// a positive proven cost at or above the check's threshold.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            SavingsOutcome::Priced { .. }
            | SavingsOutcome::NotPriced { .. }
            | SavingsOutcome::NotEligible
            | SavingsOutcome::BelowThreshold => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        // Rank is section-local and can change when a finding is copied into
        // another current section. The underlying observation is the stable
        // historical identity; comparing the whole view would let that old
        // observation back in solely because its rank changed.
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &RdsResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    // One current observation per full identity/source/stable ID is required;
    // its exact evidence reference and period must also match the result.
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Join each assessed RDS result to its exact current-view finding. Active
/// counterexamples (`NotEligible`) produce no recommendation. Priced results
/// carry their proven component; not-assessed and below-threshold results
/// retain an explicit unpriced outcome. A subject with no matching current
/// finding is skipped, never priced at a guess.
#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
        .filter_map(|result| {
            let finding = finding_for_result(view, result)?;
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome: outcome_from_classification(result.classification),
            })
        })
        .collect()
}

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome. The savings consumer must
/// still validate the originating assessment through [`savings_input`].
#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{:06}", fraction)
    }
}

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0 => Err(SavingsInputError::InvalidAmount),
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } => Ok(Some(format_priced_amount(monthly_savings_micros))),
        SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => Ok(None),
    }
}

/// Build a report::csv::savings recommendation from an authentic RDS
/// assessment and its current finding. `amount` must be the current proven
/// amount so the borrowed text outlives the input.
///
/// The assessment must come from [`assess_rds`]; its private results are
/// the sole source of the expected outcome and amount. The public recommendation
/// is only a projection claim: its finding, subject, check and outcome must all
/// match that assessment, and nonpositive priced outcomes are rejected. A
/// finding in any historical section is rejected even if an identical finding
/// also remains current; historical identity deliberately ignores section-local
/// rank changes. Unpriced outcomes are never projected.
#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &RdsAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && source_link_matches(
                bound_section,
                &recommendation.finding,
                result.binding.source.as_bytes(),
            )
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding {
        return Err(SavingsInputError::InvalidAmount);
    }
    let actual_outcome = outcome_from_classification(result.classification);
    if recommendation.outcome != actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

/// Current-only recommendations for the existing report::csv::savings consumer.
/// Exact historical findings are excluded individually; a new observation with
/// the same stable subject ID remains eligible after replacing an older one.
#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wrds01/tests.rs");
    mod consumer_tests {
        include!("wrds01/consumer_tests.rs");
    }
}
