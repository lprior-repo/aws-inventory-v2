#[cfg(inventory_verus)]
use crate::verus_verify;
#[cfg(inventory_verus)]
use verus_builtin_macros::verus_spec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "flux_core.rs"]
mod flux_core;
#[cfg(not(inventory_verus))]
#[path = "flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
/// The one complete evidenced window, in days, that both checks price.
pub const WINDOW_DAYS: i128 = 1;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    HighRetrySpend,
    RecursiveInvocationCost,
}

impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::HighRetrySpend => "wlambda04.high_retry_spend",
            CheckId::RecursiveInvocationCost => "wlambda04.recursive_invocation_cost_signal",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::HighRetrySpend => ("lambda:GetFunctionConfiguration+CloudWatch", "GB-second"),
            CheckId::RecursiveInvocationCost => (
                "lambda:GetFunctionRecursionConfig+correlated invocation records",
                "Count (same-ARN chain depth)",
            ),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionClass {
    DeployedFunction,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub(crate) function_class: FunctionClass,
    pub(crate) retries_observed: Option<bool>,
    pub(crate) retry_count: i128,
    pub(crate) dlq_async_complete: Option<bool>,
    pub(crate) recursion_observed: Option<bool>,
    pub(crate) recursive_chain_depth: i128,
    pub(crate) recursion_guard_complete: Option<bool>,
    pub(crate) retry_gb_seconds: Option<i128>,
    pub(crate) recursive_gb_seconds: Option<i128>,
    pub(crate) lookback_days: Option<i128>,
    pub(crate) deployed_identity: Option<[u8; 32]>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaEvidenceBindingError {
    WrongResourceKind,
    WrongFindingRule,
    WrongSubject,
    MissingSource,
}

#[cfg(not(inventory_verus))]
impl std::fmt::Display for LambdaEvidenceBindingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::WrongResourceKind => "finding resource is not an AWS Lambda function",
            Self::WrongFindingRule => "finding rule does not match the requested Lambda check",
            Self::WrongSubject => "finding subject does not match the resource ID",
            Self::MissingSource => "finding has no evidence source",
        };
        formatter.write_str(message)
    }
}

#[cfg(not(inventory_verus))]
impl std::error::Error for LambdaEvidenceBindingError {}

#[cfg(not(inventory_verus))]
impl LambdaEvidence {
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
            retries_observed: None,
            retry_count: 0,
            dlq_async_complete: None,
            recursion_observed: None,
            recursive_chain_depth: 0,
            recursion_guard_complete: None,
            retry_gb_seconds: None,
            recursive_gb_seconds: None,
            lookback_days: None,
            deployed_identity: Some(*finding.resource().digest().as_bytes()),
        })
    }
}

#[cfg(inventory_verus)]
verus! {

pub const WINDOW_DAYS: i128 = 1;

pub(super) open spec fn deployed_identity_matches_spec(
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
pub(super) fn deployed_identity_matches_inner(
    evidence: LambdaEvidence,
    resource_digest: [u8; 32],
) -> bool {
    let result = evidence.deployed_identity == Some(resource_digest);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == deployed_identity_matches_spec(evidence, resource_digest)) by {
            reveal(deployed_identity_matches_spec);
        }
    }
    result
}

#[cfg(not(inventory_verus))]
pub fn deployed_identity_matches(evidence: LambdaEvidence, resource_digest: [u8; 32]) -> bool {
    deployed_identity_matches_inner(evidence, resource_digest)
}

#[cfg(inventory_verus)]
pub(super) use deployed_identity_matches_inner as deployed_identity_matches;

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

pub const POLICY_TABLE: [PolicyDescriptor; 2] = [
    PolicyDescriptor {
        id: CheckId::HighRetrySpend,
        eligible_kind: "AWS::Lambda::Function (deployed)",
        aws_source: "Lambda function configuration, CloudWatch retry telemetry and DLQ/async metrics",
        units: "billed GB-seconds of the one evidenced 24h window; USD micros per GB-second",
        signal: "At least 100 retry attempts in the window with complete DLQ/async metrics; savings are billed GB-seconds of that window times the resolved rate",
        threshold: "At least 100 retry attempts in the window; a positive priced amount is published, with no minimum dollar threshold",
        lookback: "Exactly one complete 24h window (WINDOW_DAYS = 1); the amount is not projected to any other period",
        exclusions: "Fewer than 100 retries (NotEligible); missing identity, retry count, DLQ/async completeness, billed GB-seconds, window or resolved rate (NotAssessed); non-deployed function",
        remediation: "Review retry behavior, destinations and invocation fan-out; no automatic change",
    },
    PolicyDescriptor {
        id: CheckId::RecursiveInvocationCost,
        eligible_kind: "AWS::Lambda::Function (deployed)",
        aws_source: "Lambda recursion guard state and correlated invocation records for same-ARN request chains",
        units: "same-ARN recursive chain depth (Count) and billed GB-seconds of the same one 24h window; USD micros per GB-second",
        signal: "Same-ARN chain depth of at least 10 in one request chain with recursion-guard state evidenced; savings are billed GB-seconds of that window times the resolved rate",
        threshold: "Chain depth of at least 10 in one request chain; a positive priced amount is published, with no minimum dollar threshold; chain depth alone is never priced",
        lookback: "Exactly one complete 24h window (WINDOW_DAYS = 1) of correlated invocation records and billed-quantity intervals",
        exclusions: "Chain depth below 10 (NotEligible); uncorrelated or incomplete records and missing identity, recursion-guard state, billed quantity, window or resolved rate (NotAssessed); non-deployed function",
        remediation: "Review recursive triggers and invocation depth; protect data before changing triggers",
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub retry_count_min: i128,
    pub recursion_depth_min: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    pub const fn default_policy() -> Self {
        Self {
            retry_count_min: 100,
            recursion_depth_min: 10,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub(crate) usd_scaled_per_gb_second: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl LambdaRates {
    #[cfg(not(inventory_verus))]
    pub const fn unresolved() -> Self {
        Self {
            usd_scaled_per_gb_second: None,
        }
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_scaled_per_gb_second == None,
    ))]
    pub(super) const fn unresolved() -> Self {
        Self {
            usd_scaled_per_gb_second: None,
        }
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_scaled_per_gb_second == Some(usd_scaled_per_gb_second),
    ))]
    pub(super) const fn resolved(usd_scaled_per_gb_second: i128) -> Self {
        Self {
            usd_scaled_per_gb_second: Some(usd_scaled_per_gb_second),
        }
    }
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    /// Resolved billed rate per GB-second in `MONEY_SCALE` units (`10^-10` USD).
    /// Only `resolve_published_rate` builds one from a published quote.
    pub(super) const fn resolved(usd_scaled_per_gb_second: i128) -> Self {
        Self {
            usd_scaled_per_gb_second: Some(usd_scaled_per_gb_second),
        }
    }
}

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
    MissingObservation,
    MissingRate,
    InvalidRate,
    InvalidPolicy,
    ArithmeticOverflow,
    ConflictingDuplicate,
}

/// `Priced` carries the billed amount of the evidenced window in USD micros.
/// `BelowThreshold` carries a non-positive window cost, which publishes nothing.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { window_savings: i128 },
    BelowThreshold { window_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {

pub(super) open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub(super) open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    e.retry_count >= 0 && e.recursive_chain_depth >= 0
        && opt_nonneg_spec(e.retry_gb_seconds) && opt_nonneg_spec(e.recursive_gb_seconds)
}

pub(super) open spec fn resolved_rate_spec(rates: LambdaRates) -> Result<i128, NotAssessedReason> {
    match rates.usd_scaled_per_gb_second {
        None => Err(NotAssessedReason::MissingRate),
        Some(r) if r < 0 => Err(NotAssessedReason::InvalidRate),
        Some(r) => Ok(r),
    }
}

pub open spec fn savings_classification_spec(cost: i128) -> Classification {
    if cost > 0 {
        Classification::Priced { window_savings: cost }
    } else {
        Classification::BelowThreshold { window_cost: cost }
    }
}

/// Truncates toward zero, matching the exec `/` in `priced_cost`.
pub open spec fn truncated_div_10000(product: i128) -> i128 {
    let q = product as int;
    (if q >= 0 { q / 10_000 } else { -((-q) / 10_000) }) as i128
}

/// Multiply at full scaled precision, then round down to whole USD micros
/// (`10_000` scaled units per micro at `MONEY_SCALE` 10). Zero rounds to zero.
#[verifier::opaque]
pub open spec fn priced_cost_spec(quantity: i128, rate: i128) -> Option<i128> {
    match quantity.checked_mul(rate) {
        Some(product) => Some(truncated_div_10000(product)),
        None => None,
    }
}

pub(super) open spec fn signal_gate_spec(
    quantity: Option<i128>,
    rates: LambdaRates,
) -> Classification {
    match quantity {
        None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(qty) if qty < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(qty) => match resolved_rate_spec(rates) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(rate) => match priced_cost_spec(qty, rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(cost) => savings_classification_spec(cost),
            },
        },
    }
}

pub(super) open spec fn classify_retry_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match e.function_class {
        FunctionClass::DeployedFunction => {
            if e.retries_observed.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if e.retries_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.retry_count <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRetryCount)
            } else if e.retry_count < policy.retry_count_min {
                Classification::NotEligible
            } else if e.dlq_async_complete != Some(true) {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if !quantities_valid_spec(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if e.lookback_days != Some(WINDOW_DAYS) {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                signal_gate_spec(e.retry_gb_seconds, rates)
            }
        },
        FunctionClass::Other => Classification::NotEligible,
    }
}

pub(super) open spec fn classify_recursion_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match e.function_class {
        FunctionClass::DeployedFunction => {
            if e.recursion_observed.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if e.recursion_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.recursive_chain_depth <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
            } else if e.recursive_chain_depth < policy.recursion_depth_min {
                Classification::NotEligible
            } else if e.recursion_guard_complete != Some(true) {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if !quantities_valid_spec(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if e.lookback_days != Some(WINDOW_DAYS) {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                signal_gate_spec(e.recursive_gb_seconds, rates)
            }
        },
        FunctionClass::Other => Classification::NotEligible,
    }
}

pub open spec fn policy_is_valid_spec(policy: LambdaPolicy) -> bool {
    policy.retry_count_min > 0 && policy.recursion_depth_min > 0
}

pub(super) open spec fn classify_spec(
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

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == savings_classification_spec(cost),
))]
pub fn savings_classification(cost: i128) -> Classification {
    let result = if flux_core::savings_positive(cost) {
        Classification::Priced {
            window_savings: cost,
        }
    } else {
        Classification::BelowThreshold { window_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == savings_classification_spec(cost)) by {
            reveal(savings_classification_spec);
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
        && e.recursive_chain_depth >= 0
        && match e.retry_gb_seconds {
            Some(q) => q >= 0,
            None => true,
        }
        && match e.recursive_gb_seconds {
            Some(q) => q >= 0,
            None => true,
        };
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
fn resolved_rate(rates: LambdaRates) -> Result<i128, NotAssessedReason> {
    let result = match rates.usd_scaled_per_gb_second {
        None => Err(NotAssessedReason::MissingRate),
        Some(r) if r < 0 => Err(NotAssessedReason::InvalidRate),
        Some(r) => Ok(r),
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
    let product = quantity.checked_mul(rate)?;
    Some(product / 10_000)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == signal_gate_spec(quantity, rates),
))]
fn signal_gate(quantity: Option<i128>, rates: LambdaRates) -> Classification {
    let result = match quantity {
        None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(qty) if qty < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(qty) => match resolved_rate(rates) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(rate) => match priced_cost(qty, rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(cost) => savings_classification(cost),
            },
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == signal_gate_spec(quantity, rates)) by {
            reveal(signal_gate_spec);
            reveal(resolved_rate_spec);
            reveal(priced_cost_spec);
            reveal(savings_classification_spec);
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
            if e.retries_observed.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if e.retries_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.retry_count <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRetryCount)
            } else if e.retry_count < policy.retry_count_min {
                Classification::NotEligible
            } else if e.dlq_async_complete != Some(true) {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if !quantities_are_valid(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if e.lookback_days != Some(WINDOW_DAYS) {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                signal_gate(e.retry_gb_seconds, rates)
            }
        }
        FunctionClass::Other => Classification::NotEligible,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_retry_spec(e, policy, rates)) by {
            reveal(classify_retry_spec);
            reveal(signal_gate_spec);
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
            if e.recursion_observed.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if e.recursion_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.recursive_chain_depth <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
            } else if e.recursive_chain_depth < policy.recursion_depth_min {
                Classification::NotEligible
            } else if e.recursion_guard_complete != Some(true) {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if !quantities_are_valid(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if e.lookback_days != Some(WINDOW_DAYS) {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                signal_gate(e.recursive_gb_seconds, rates)
            }
        }
        FunctionClass::Other => Classification::NotEligible,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_recursion_spec(e, policy, rates)) by {
            reveal(classify_recursion_spec);
            reveal(signal_gate_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == policy_is_valid_spec(policy),
))]
fn policy_is_valid(policy: LambdaPolicy) -> bool {
    policy.retry_count_min > 0 && policy.recursion_depth_min > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, policy, rates),
))]
pub(super) fn classify_inner(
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

#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    evidence: LambdaEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    classify_inner(check, evidence, policy, rates)
}

#[cfg(inventory_verus)]
pub(super) use classify_inner as classify;
