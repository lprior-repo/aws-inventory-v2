#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per Lambda cost signal. Never renumbered.
#[path = "flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Retried invocations with proven monthly GB-second spend.
    HighRetrySpend,
    /// Lambda recursion telemetry observed recursive cycles with proven
    /// recursive monthly GB-second spend.
    RecursiveInvocationCost,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::HighRetrySpend => "wlambda04.high_retry_spend",
            CheckId::RecursiveInvocationCost => "wlambda04.recursive_invocation_cost",
        }
    }

    /// AWS source and billable unit described by the check.
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::HighRetrySpend => ("lambda:GetFunctionConfiguration+CloudWatch", "GB-second"),
            CheckId::RecursiveInvocationCost => {
                ("lambda:GetFunctionRecursionConfig+CloudWatch", "GB-second")
            }
        }
    }
}

/// Eligible kinds this slice distinguishes. Only a deployed function is
/// eligible; anything else is an active counterexample for both checks.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionClass {
    DeployedFunction,
    Other,
}

/// Per-subject typed policy evidence. Absent observations are unknown, never
/// zero. Fields remain internal until a production telemetry adapter can bind
/// each value to its source observation and the canonical finding.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub(super) function_class: FunctionClass,
    /// Whether retry telemetry observed retried invocations in the interval.
    pub(super) retries_observed: bool,
    /// Proven retried invocation count (meaningful only when `retries_observed`).
    pub(super) retry_count: i128,
    /// Whether recursion telemetry observed recursive invocation cycles.
    pub(super) recursion_observed: bool,
    /// Proven recursive cycle count (meaningful only when `recursion_observed`).
    pub(super) recursive_cycles: i128,
    /// Proven monthly GB-second quantity attributable to retries. `None` means
    /// the quantity is not evidenced — the subject is not-assessed, never zero.
    pub(super) retry_gb_seconds: Option<i128>,
    /// Proven monthly GB-second quantity attributable to recursive cycles.
    pub(super) recursive_gb_seconds: Option<i128>,
    /// Proven observation interval length in days backing both quantities.
    pub(super) lookback_days: Option<i128>,
    /// Digest binding the evidence to the deployed function identity.
    pub(super) deployed_identity: Option<[u8; 32]>,
}

/// Why a public constructor could not bind evidence to a Lambda finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LambdaEvidenceBindingError {
    #[error("finding resource is not an AWS Lambda function")]
    WrongResourceKind,
    #[error("finding rule does not match the requested Lambda check")]
    WrongFindingRule,
    #[error("finding subject does not match the resource ID")]
    WrongSubject,
    #[error("finding has no evidence source")]
    MissingSource,
}

#[cfg(not(inventory_verus))]
impl LambdaEvidence {
    /// Build a conservative no-observation value only for a finding whose
    /// check, Lambda resource and subject identity agree. Telemetry and cost
    /// quantities remain absent; this constructor cannot assert them.
    pub fn from_finding(
        check: CheckId,
        finding: crate::evidence::view::FindingView<'_>,
    ) -> Result<Self, LambdaEvidenceBindingError> {
        if finding.resource().kind.as_str() != "AWS::Lambda::Function" {
            return Err(LambdaEvidenceBindingError::WrongResourceKind);
        }
        if finding.finding().rule_id() != check.as_str().as_bytes() {
            return Err(LambdaEvidenceBindingError::WrongFindingRule);
        }
        if finding.finding().subject_key() != finding.resource().id.as_str().as_bytes() {
            return Err(LambdaEvidenceBindingError::WrongSubject);
        }
        if finding.finding().evidence_source().is_empty() {
            return Err(LambdaEvidenceBindingError::MissingSource);
        }
        Ok(Self {
            function_class: FunctionClass::DeployedFunction,
            retries_observed: false,
            retry_count: 0,
            recursion_observed: false,
            recursive_cycles: 0,
            retry_gb_seconds: None,
            recursive_gb_seconds: None,
            lookback_days: None,
            deployed_identity: Some(*finding.resource().digest().as_bytes()),
        })
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn deployed_identity_matches_spec(
    evidence: LambdaEvidence,
    resource_digest: [u8; 32],
) -> bool {
    evidence.deployed_identity == Some(resource_digest)
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == deployed_identity_matches_spec(evidence, resource_digest),
))]
pub fn deployed_identity_matches(evidence: LambdaEvidence, resource_digest: [u8; 32]) -> bool {
    let result = evidence.deployed_identity == Some(resource_digest);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == deployed_identity_matches_spec(evidence, resource_digest)) by {
            reveal(deployed_identity_matches_spec);
        }
    }
    result
}

/// Reviewable policy contract for each stable Lambda cost signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDescriptor {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// The table is the single human-reviewable policy definition for this slice.
pub const POLICY_TABLE: [PolicyDescriptor; 2] = [
    PolicyDescriptor {
        id: CheckId::HighRetrySpend,
        eligible_kind: "AWS::Lambda::Function (deployed)",
        aws_source: "Lambda function configuration and CloudWatch retry telemetry",
        units: "retry-attributable GB-seconds per month; USD micros per GB-second",
        signal: "Observed retries with evidenced monthly GB-second quantity priced at the bound rate",
        threshold: "Positive monthly priced quantity >= USD 10 per month",
        lookback: "At least 7 evidenced days; quantity normalized to monthly GB-seconds",
        exclusions: "Missing function identity, retries, quantity, interval or resolved rate; non-deployed function",
        remediation: "Review retry behavior, destinations and invocation fan-out; no automatic change",
    },
    PolicyDescriptor {
        id: CheckId::RecursiveInvocationCost,
        eligible_kind: "AWS::Lambda::Function (deployed)",
        aws_source: "Lambda recursion configuration and CloudWatch recursive-cycle telemetry",
        units: "recursion-attributable GB-seconds per month; USD micros per GB-second",
        signal: "Observed recursive cycles with evidenced monthly GB-second quantity priced at the bound rate",
        threshold: "Positive monthly priced quantity >= USD 10 per month",
        lookback: "At least 7 evidenced days; quantity normalized to monthly GB-seconds",
        exclusions: "Missing function identity, recursion observation, quantity, interval or resolved rate; non-deployed function",
        remediation: "Review recursive triggers and invocation depth; protect data before changing triggers",
    },
];

/// Policy knobs: monthly spend gates per check, the minimum observation
/// interval, and the retention grace window that blocks cleanup guidance.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub retry_threshold: i128,
    pub recursion_threshold: i128,
    /// Minimum observation interval in days for any quantity to be proven.
    pub min_lookback_days: i128,
    /// Minimum age in days before cleanup guidance applies.
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    /// Conservative starting policy: USD 10 (micros: 10_000_000) monthly gates
    /// per check, a 7-day minimum observation interval and a 30-day grace
    /// window.
    pub const fn default_policy() -> Self {
        Self {
            retry_threshold: 10_000_000,
            recursion_threshold: 10_000_000,
            min_lookback_days: 7,
            retention_days: 30,
        }
    }
}

/// Optional USD-micros-per-GB-second rate. Production exposes only
/// [`LambdaRates::unresolved`] until a rate can be resolved from the authoritative
/// price index; resolved scalar fixtures are test/proof-only.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    usd_micros_per_gb_second: Option<i128>,
}

impl LambdaRates {
    /// No authoritative price-index rate has been resolved for this assessment.
    pub const fn unresolved() -> Self {
        Self {
            usd_micros_per_gb_second: None,
        }
    }
}

#[cfg(any(test, inventory_verus))]
impl LambdaRates {
    /// Resolved rate fixture; test and proof builds only.
    pub const fn resolved(usd_micros_per_gb_second: i128) -> Self {
        Self {
            usd_micros_per_gb_second: Some(usd_micros_per_gb_second),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeployedIdentity,
    InvalidBinding,
    InvalidPeriod,
    InvalidIdentity,
    MissingLookback,
    InvalidLookback,
    MissingQuantity,
    InvalidQuantity,
    InvalidRetryCount,
    InvalidRecursionCount,
    MissingRate,
    InvalidRate,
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

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    e.retry_count >= 0 && e.recursive_cycles >= 0 && opt_nonneg_spec(e.retry_gb_seconds)
        && opt_nonneg_spec(e.recursive_gb_seconds)
}

pub open spec fn resolved_rate_spec(rates: LambdaRates) -> Option<i128> {
    match rates.usd_micros_per_gb_second {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero into a savings claim.
pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

pub open spec fn either_side_spec(cost: i128, threshold: i128) -> bool {
    match threshold_classification_spec(cost, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == cost && cost > 0 && cost >= threshold
        },
        Classification::BelowThreshold { monthly_cost } => {
            monthly_cost == cost && (cost <= 0 || cost < threshold)
        },
        _ => false,
    }
}

#[verifier::opaque]
pub open spec fn priced_cost_spec(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

pub open spec fn signal_gate_spec(
    quantity: Option<i128>,
    lookback: Option<i128>,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match lookback {
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookback),
        Some(days) if days < 0 => return Classification::NotAssessed(
            NotAssessedReason::InvalidLookback,
        ),
        Some(days) if days < policy.min_lookback_days => return Classification::NotAssessed(
            NotAssessedReason::InvalidLookback,
        ),
        _ => {},
    }
    match quantity {
        None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(qty) if qty < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(qty) => match resolved_rate_spec(rates) {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) => match priced_cost_spec(qty, rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(cost) => Classification::Priced { monthly_savings: cost },
            },
        },
    }
}

pub open spec fn classify_retry_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match e.function_class {
        FunctionClass::DeployedFunction => {
            if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if !quantities_valid_spec(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if match e.lookback_days {
                Some(days) => days < 0 || days < policy.min_lookback_days,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else if !e.retries_observed {
                Classification::NotEligible
            } else if e.retry_count <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRetryCount)
            } else {
                match signal_gate_spec(e.retry_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { monthly_savings } => {
                        if e.lookback_days.unwrap() < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification_spec(monthly_savings, policy.retry_threshold)
                        }
                    },
                    other => other,
                }
            }
        },
        FunctionClass::Other => Classification::NotEligible,
    }
}

pub open spec fn classify_recursion_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match e.function_class {
        FunctionClass::DeployedFunction => {
            if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if !quantities_valid_spec(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if match e.lookback_days {
                Some(days) => days < 0 || days < policy.min_lookback_days,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else if !e.recursion_observed {
                Classification::NotEligible
            } else if e.recursive_cycles <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
            } else {
                match signal_gate_spec(e.recursive_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { monthly_savings } => {
                        if e.lookback_days.unwrap() < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification_spec(
                                monthly_savings,
                                policy.recursion_threshold,
                            )
                        }
                    },
                    other => other,
                }
            }
        },
        FunctionClass::Other => Classification::NotEligible,
    }
}

pub open spec fn policy_is_valid_spec(policy: LambdaPolicy) -> bool {
    policy.retry_threshold > 0 && policy.recursion_threshold > 0 && policy.min_lookback_days >= 0
        && policy.retention_days >= 0
}

pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    if !policy_is_valid_spec(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match check {
            CheckId::HighRetrySpend => classify_retry_spec(e, policy, rates),
            CheckId::RecursiveInvocationCost => classify_recursion_spec(e, policy, rates),
        }
    }
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if flux_core::threshold_met(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid_spec(e),
))]
fn quantities_are_valid(e: LambdaEvidence) -> bool {
    let result = e.retry_count >= 0
        && e.recursive_cycles >= 0
        && e.retry_gb_seconds.map_or(true, |q| q >= 0)
        && e.recursive_gb_seconds.map_or(true, |q| q >= 0);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == quantities_valid_spec(e)) by {
            reveal(quantities_valid_spec);
            reveal(opt_nonneg_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(rates),
))]
fn resolved_rate(rates: LambdaRates) -> Option<i128> {
    let result = match rates.usd_micros_per_gb_second {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == resolved_rate_spec(rates)) by {
            reveal(resolved_rate_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_cost_spec(quantity, rate),
))]
fn priced_cost(quantity: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(priced_cost_spec); }
    quantity.checked_mul(rate)
}

/// Shared signal gate for both checks: validates the observation interval, the
/// proven quantity and the resolved rate, then prices the proven quantity.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == signal_gate_spec(quantity, lookback, policy, rates),
))]
fn signal_gate(
    quantity: Option<i128>,
    lookback: Option<i128>,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    let result = match lookback {
        None => Classification::NotAssessed(NotAssessedReason::MissingLookback),
        Some(days) if days < 0 => Classification::NotAssessed(NotAssessedReason::InvalidLookback),
        Some(days) if days < policy.min_lookback_days => {
            Classification::NotAssessed(NotAssessedReason::InvalidLookback)
        }
        Some(_) => match quantity {
            None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
            Some(qty) if qty < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(qty) => match resolved_rate(rates) {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(rate) => match priced_cost(qty, rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(cost) => Classification::Priced {
                        monthly_savings: cost,
                    },
                },
            },
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == signal_gate_spec(quantity, lookback, policy, rates)) by {
            reveal(signal_gate_spec);
            reveal(resolved_rate_spec);
            reveal(priced_cost_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_retry_spec(e, policy, rates),
))]
fn classify_retry(e: LambdaEvidence, policy: LambdaPolicy, rates: LambdaRates) -> Classification {
    let result = match e.function_class {
        FunctionClass::DeployedFunction => {
            if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if !quantities_are_valid(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if e
                .lookback_days
                .is_some_and(|days| days < 0 || days < policy.min_lookback_days)
            {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else if !e.retries_observed {
                Classification::NotEligible
            } else if e.retry_count <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRetryCount)
            } else {
                match signal_gate(e.retry_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { monthly_savings }
                        if e.lookback_days.unwrap_or(0) < policy.retention_days =>
                    {
                        Classification::NotEligible
                    }
                    Classification::Priced { monthly_savings } => {
                        threshold_classification(monthly_savings, policy.retry_threshold)
                    }
                    other => other,
                }
            }
        }
        FunctionClass::Other => Classification::NotEligible,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_retry_spec(e, policy, rates)) by {
            reveal(classify_retry_spec);
            reveal(signal_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_recursion_spec(e, policy, rates),
))]
fn classify_recursion(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    let result = match e.function_class {
        FunctionClass::DeployedFunction => {
            if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if !quantities_are_valid(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if e
                .lookback_days
                .is_some_and(|days| days < 0 || days < policy.min_lookback_days)
            {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else if !e.recursion_observed {
                Classification::NotEligible
            } else if e.recursive_cycles <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
            } else {
                match signal_gate(e.recursive_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { monthly_savings }
                        if e.lookback_days.unwrap_or(0) < policy.retention_days =>
                    {
                        Classification::NotEligible
                    }
                    Classification::Priced { monthly_savings } => {
                        threshold_classification(monthly_savings, policy.recursion_threshold)
                    }
                    other => other,
                }
            }
        }
        FunctionClass::Other => Classification::NotEligible,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_recursion_spec(e, policy, rates)) by {
            reveal(classify_recursion_spec);
            reveal(signal_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

/// Classify one subject against one check. A non-deployed kind or an absent
/// signal is an active counterexample (`NotEligible`); required evidence is
/// validated before retention can block cleanup, so an unobserved interval,
/// quantity or rate stays `NotAssessed`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, policy, rates),
))]
fn policy_is_valid(policy: LambdaPolicy) -> bool {
    policy.retry_threshold > 0
        && policy.recursion_threshold > 0
        && policy.min_lookback_days >= 0
        && policy.retention_days >= 0
}

pub fn classify(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    let result = if !policy_is_valid(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match check {
            CheckId::HighRetrySpend => classify_retry(e, policy, rates),
            CheckId::RecursiveInvocationCost => classify_recursion(e, policy, rates),
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, e, policy, rates)) by {
            reveal(classify_spec);
            reveal(classify_retry_spec);
            reveal(classify_recursion_spec);
        }
    }
    result
}
