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
            CheckId::RecursiveInvocationCost => "wlambda04.recursive_invocation_cost",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::HighRetrySpend => ("lambda:GetFunctionConfiguration+CloudWatch", "GB-second"),
            CheckId::RecursiveInvocationCost => (
                "lambda:GetFunctionRecursionConfig+CloudWatch AWS/Lambda RecursiveInvocationsDropped",
                "Count (dropped; not billed)",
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
    pub(crate) recursion_observed: Option<bool>,
    pub(crate) recursive_cycles: i128,
    pub(crate) dropped_events: Option<i128>,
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
            recursion_observed: None,
            recursive_cycles: 0,
            dropped_events: None,
            retry_gb_seconds: None,
            recursive_gb_seconds: None,
            lookback_days: None,
            deployed_identity: Some(*finding.resource().digest().as_bytes()),
        })
    }
}

#[cfg(inventory_verus)]
verus! {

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
        aws_source: "Lambda recursion configuration and CloudWatch AWS/Lambda RecursiveInvocationsDropped",
        units: "Dropped recursive invocation events (Count); separately evidenced GB-seconds and USD micros per GB-second required for pricing",
        signal: "Observed dropped recursive invocation events indicate recursion hygiene risk, not billed invocations or savings",
        threshold: "Positive monthly priced quantity >= USD 10 per month; dropped-event count alone is never priced",
        lookback: "At least 7 evidenced days of metric and separately evidenced billed-quantity intervals",
        exclusions: "Dropped events are not billed invocations; missing function identity, billed quantity, interval or resolved rate; non-deployed function",
        remediation: "Review recursive triggers and invocation depth; protect data before changing triggers",
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub retry_threshold: i128,
    pub recursion_threshold: i128,
    pub min_lookback_days: i128,
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    pub const fn default_policy() -> Self {
        Self {
            retry_threshold: 10_000_000,
            recursion_threshold: 10_000_000,
            min_lookback_days: 7,
            retention_days: 30,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub(crate) usd_micros_per_gb_second: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl LambdaRates {
    #[cfg(not(inventory_verus))]
    pub const fn unresolved() -> Self {
        Self {
            usd_micros_per_gb_second: None,
        }
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_micros_per_gb_second == None,
    ))]
    pub(super) const fn unresolved() -> Self {
        Self {
            usd_micros_per_gb_second: None,
        }
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_micros_per_gb_second == Some(usd_micros_per_gb_second),
    ))]
    pub(super) const fn resolved(usd_micros_per_gb_second: i128) -> Self {
        Self {
            usd_micros_per_gb_second: Some(usd_micros_per_gb_second),
        }
    }
}

#[cfg(test)]
impl LambdaRates {
    pub const fn resolved(usd_micros_per_gb_second: i128) -> Self {
        Self {
            usd_micros_per_gb_second: Some(usd_micros_per_gb_second),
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
    DroppedEventsUnpriced,
}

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

pub(super) open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub(super) open spec fn quantities_valid_spec(e: LambdaEvidence) -> bool {
    e.retry_count >= 0 && e.recursive_cycles >= 0 && opt_nonneg_spec(e.dropped_events)
        && opt_nonneg_spec(e.retry_gb_seconds) && opt_nonneg_spec(e.recursive_gb_seconds)
}

pub(super) open spec fn resolved_rate_spec(rates: LambdaRates) -> Option<i128> {
    match rates.usd_micros_per_gb_second {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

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

pub(super) open spec fn signal_gate_spec(
    quantity: Option<i128>,
    lookback: Option<i128>,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match lookback {
        None => Classification::NotAssessed(NotAssessedReason::MissingLookback),
        Some(days) if days < 0 => Classification::NotAssessed(
            NotAssessedReason::InvalidLookback,
        ),
        Some(days) if days < policy.min_lookback_days => Classification::NotAssessed(
            NotAssessedReason::InvalidLookback,
        ),
        Some(_) => match quantity {
            None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
            Some(qty) if qty < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(qty) => match resolved_rate_spec(rates) {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(rate) => match priced_cost_spec(qty, rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(cost) => Classification::Priced { monthly_savings: cost },
                },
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
            } else if !quantities_valid_spec(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if match e.lookback_days {
                Some(days) => days < 0 || days < policy.min_lookback_days,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                match signal_gate_spec(e.retry_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { monthly_savings }
                        if e.lookback_days.unwrap() < policy.retention_days =>
                    {
                        Classification::NotEligible
                    }
                    Classification::Priced { monthly_savings } => {
                        threshold_classification_spec(monthly_savings, policy.retry_threshold)
                    },
                    other => other,
                }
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
                match e.dropped_events {
                    Some(dropped) if dropped < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    },
                    Some(dropped) if dropped == 0 => Classification::NotEligible,
                    Some(_) => {
                        Classification::NotAssessed(NotAssessedReason::DroppedEventsUnpriced)
                    },
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                }
            } else if e.recursion_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.recursive_cycles <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
            } else if !quantities_valid_spec(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if match e.lookback_days {
                Some(days) => days < 0 || days < policy.min_lookback_days,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                match signal_gate_spec(e.recursive_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { monthly_savings }
                        if e.lookback_days.unwrap() < policy.retention_days =>
                    {
                        Classification::NotEligible
                    }
                    Classification::Priced { monthly_savings } => {
                        threshold_classification_spec(
                            monthly_savings,
                            policy.recursion_threshold,
                        )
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
        && match e.dropped_events {
            Some(q) => q >= 0,
            None => true,
        }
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
            if e.retries_observed.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if e.retries_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.retry_count <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRetryCount)
            } else if !quantities_are_valid(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if match e.lookback_days {
                Some(days) => days < 0 || days < policy.min_lookback_days,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                match signal_gate(e.retry_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { .. }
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
            if e.recursion_observed.is_none() {
                match e.dropped_events {
                    Some(dropped) if dropped < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(dropped) if dropped == 0 => Classification::NotEligible,
                    Some(_) => {
                        Classification::NotAssessed(NotAssessedReason::DroppedEventsUnpriced)
                    }
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                }
            } else if e.recursion_observed == Some(false) {
                Classification::NotEligible
            } else if e.deployed_identity.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.recursive_cycles <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
            } else if !quantities_are_valid(e) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if e.lookback_days.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            } else if match e.lookback_days {
                Some(days) => days < 0 || days < policy.min_lookback_days,
                None => false,
            } {
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                match signal_gate(e.recursive_gb_seconds, e.lookback_days, policy, rates) {
                    Classification::Priced { .. }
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == policy_is_valid_spec(policy),
))]
fn policy_is_valid(policy: LambdaPolicy) -> bool {
    policy.retry_threshold > 0
        && policy.recursion_threshold > 0
        && policy.min_lookback_days >= 0
        && policy.retention_days >= 0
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
