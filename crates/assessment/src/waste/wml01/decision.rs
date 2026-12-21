//! pure decision core for the wml01 SageMaker waste policy slice.
//!
//! Deterministic, no I/O. These functions are the single pure production
//! decision core, proved by `specs/verus/proofAiwml01.rs`. The consumer calls
//! `classify`, but rejects unauthenticated publication even for priced input.
//! Missing
//! evidence is `NotAssessed`, never zero and never a negative claim; a
//! priced result is an arithmetic classification of supplied evidence and a
//! rate; it does not authenticate either. Publication must establish both at
//! its trust boundary. Dependency-scope completeness is also required; its
//! absent typed marker cannot produce a priced classification.
//! Protection or retention blocks cleanup guidance.
//!
//! Units: `instance_hours_per_instance` is the claimed hours per
//! deployed instance over the lookback interval; `invocations_per_minute`
//! is the metered per-minute invocation signal; `lookback_minutes` is the
//! full observation interval in whole minutes. Because evidence stores whole
//! instance-hours, claimed hours may not exceed complete hours in that window.
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per policy slice. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Deployed SageMaker endpoint with zero invocations across the full
    /// lookback interval.
    IdleEndpoint,
    /// Deployed endpoint whose nonzero per-minute invocation signal stays
    /// at or below the oversized-inference maximum while more than one
    /// instance is deployed behind the endpoint configuration.
    OversizedInferenceMinimum,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::IdleEndpoint => "wml01.idle_endpoint"@,
            CheckId::OversizedInferenceMinimum => "wml01.oversized_inference_min"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleEndpoint => "wml01.idle_endpoint",
            CheckId::OversizedInferenceMinimum => "wml01.oversized_inference_min",
        }
    }

    /// Rule id bytes for `Finding` construction and consumer joins.
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::IdleEndpoint => b"wml01.idle_endpoint",
            CheckId::OversizedInferenceMinimum => b"wml01.oversized_inference_min",
        }
    }
}

/// The only eligible deployed kind for both checks.
#[cfg_attr(inventory_verus, verus_verify)]
pub const ELIGIBLE_KIND: &str = "AWS::SageMaker::Endpoint";

/// Minimum full observation interval in whole minutes (7 days).
#[cfg_attr(inventory_verus, verus_verify)]
pub const MIN_LOOKBACK_MINUTES: i128 = 7 * 24 * 60;

/// Maximum observed invocations per minute to qualify as an oversized
/// inference endpoint (currently tied to the minimum workload policy).
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_OVERSIZED_INVOCATIONS_PER_MINUTE: i128 = 10;

/// Minimum USD-micros savings used by the oversized-inference policy.
#[cfg_attr(inventory_verus, verus_verify)]
pub const MIN_OVERSIZED_SAVINGS_MICROS: i128 = 336_000;

/// Complete dependency scope is a typed eligibility condition for either
/// finding; this caller-supplied marker is not independently authenticated.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    Complete,
}

/// The one evidenced signal source: per-endpoint invocation meter
/// observations covering the stated lookback interval.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalSource {
    InvocationMeter,
}

/// Per-endpoint evidence. Every `None` means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointEvidence {
    /// Digest of the deployed `AWS::SageMaker::Endpoint` subject.
    pub deployed_digest: Option<[u8; 32]>,
    /// Assessment period ordinal the meter and instance line describe.
    pub period: Option<u64>,
    /// Reported kind; must equal [`ELIGIBLE_KIND`] for either check.
    pub kind: &'static str,
    /// The evidenced signal source, when observations exist.
    pub source: Option<SignalSource>,
    /// Metered invocations per minute over the lookback interval.
    pub invocations_per_minute: Option<i128>,
    /// Observation interval length in whole minutes.
    pub lookback_minutes: Option<i128>,
    /// Claimed observed hours per deployed instance over the interval; this pure
    /// input is not itself an authenticated AWS observation.
    pub instance_hours_per_instance: Option<i128>,
    /// Instances deployed behind the endpoint configuration.
    pub deployed_instances: Option<u64>,
    /// Instance-type digest binding the rate quote to the deployment.
    pub instance_type_digest: Option<[u8; 32]>,
    /// The hourly instance line was observed in the current period.
    pub instance_line_observed: bool,
    /// A protection or retention control blocks cleanup guidance.
    pub protection_blocks_cleanup: bool,
    /// Complete dependent-resource scope was observed; this claim is untrusted
    /// until a production observation adapter binds it to AWS evidence.
    pub dependency_scope: Option<DependencyScope>,
}

/// Unbound on-demand quote in USD micros per instance-hour. This is only for
/// pure classification; publication requires separate authoritative evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateQuote {
    pub usd_micros_per_instance_hour: Option<i128>,
}

impl RateQuote {
    /// Quote for pure classification only; the current consumer rejects every
    /// nonempty publication batch because authoritative evidence is unavailable.
    pub const fn unbound(usd_micros_per_instance_hour: Option<i128>) -> Self {
        Self {
            usd_micros_per_instance_hour,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeployedEndpoint,
    MissingPeriod,
    MissingKind,
    MissingMeterObservations,
    MissingDependencyScope,
    MissingInvocations,
    MissingLookback,
    MissingInstanceHours,
    MissingInstanceCount,
    MissingInstanceType,
    MissingInstanceLine,
    MissingOnDemandRate,
    InvalidQuantity,
    InvalidKind,
    ArithmeticOverflow,
    InsufficientLookback,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { period_savings_micros: i128 },
    BelowThreshold,
    NotEligible,
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (value@ == expected@),
))]
fn text_matches(value: &str, expected: &str) -> bool {
    value == expected
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn idle_signal_matches_spec(invocations: i128) -> bool {
    invocations == 0
}

pub open spec fn oversized_signal_matches_spec(invocations: i128) -> bool {
    invocations > 0 && invocations <= MAX_OVERSIZED_INVOCATIONS_PER_MINUTE
}

pub open spec fn hours_fit_window_spec(minutes: i128, hours: i128) -> bool {
    minutes >= 0 && hours >= 0 && hours <= minutes / 60
}

pub open spec fn lookback_sufficient_spec(present: bool, minutes: i128) -> bool {
    present && minutes >= MIN_LOOKBACK_MINUTES
}

pub open spec fn savings_meets_threshold_spec(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

pub open spec fn source_and_scope_present_spec(
    source_present: bool, dependency_scope_present: bool,
) -> bool {
    source_present && dependency_scope_present
}

pub open spec fn oversized_can_reduce_spec(instances: u64) -> bool {
    instances > 1
}

pub open spec fn valid_rate_quote_spec(present: bool, micros_per_hour: i128) -> bool {
    present && micros_per_hour >= 0
}

pub open spec fn removed_instances_spec(instances: u64) -> int {
    instances as int - 1
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(e: EndpointEvidence) -> bool {
    opt_nonneg(e.invocations_per_minute)
        && opt_nonneg(e.lookback_minutes)
        && opt_nonneg(e.instance_hours_per_instance)
        && match (e.lookback_minutes, e.instance_hours_per_instance) {
            (Some(minutes), Some(hours)) => hours_fit_window_spec(minutes, hours),
            _ => true,
        }
}

pub open spec fn resolved_rate(rate: RateQuote) -> Option<i128> {
    match rate.usd_micros_per_instance_hour {
        Some(value) if valid_rate_quote_spec(true, value) => Some(value),
        _ => None,
    }
}

pub open spec fn interval_valid(e: EndpointEvidence) -> bool {
    match e.lookback_minutes {
        Some(minutes) => lookback_sufficient_spec(true, minutes),
        None => false,
    }
}

pub open spec fn idle_matches(e: EndpointEvidence) -> bool {
    e.kind@ == ELIGIBLE_KIND@
        && !e.protection_blocks_cleanup
        && interval_valid(e)
        && match e.invocations_per_minute {
            Some(invocations) => idle_signal_matches_spec(invocations),
            None => false,
        }
}

pub open spec fn oversized_matches(e: EndpointEvidence) -> bool {
    e.kind@ == ELIGIBLE_KIND@
        && !e.protection_blocks_cleanup
        && interval_valid(e)
        && match e.invocations_per_minute {
            Some(invocations) => oversized_signal_matches_spec(invocations),
            None => false,
        }
        && match e.deployed_instances {
            Some(count) => count > 1,
            None => false,
        }
}

pub open spec fn required_present(e: EndpointEvidence) -> bool {
    e.deployed_digest.is_some()
        && e.period.is_some()
        && e.kind@ != ""@
        && e.source.is_some()
        && e.invocations_per_minute.is_some()
        && e.lookback_minutes.is_some()
        && e.instance_hours_per_instance.is_some()
        && e.deployed_instances.is_some()
        && e.instance_type_digest.is_some()
        && e.instance_line_observed
        && e.dependency_scope.is_some()
}

pub open spec fn savings_delta_fits(instance_hours: i128, instances: i128, rate: i128) -> bool {
    let first = instance_hours as int * instances as int;
    let product = first * rate as int;
    i128::MIN as int <= first && first <= i128::MAX as int
        && i128::MIN as int <= product && product <= i128::MAX as int
}

pub open spec fn checked_mul_spec(left: i128, right: i128) -> Option<i128> {
    if i128::MIN as int <= left as int * right as int <= i128::MAX as int {
        Some((left as int * right as int) as i128)
    } else {
        None
    }
}

pub open spec fn savings_delta(instance_hours: i128, instances: i128, rate: i128) -> Option<i128> {
    match checked_mul_spec(instance_hours, instances) {
        Some(total) => checked_mul_spec(total, rate),
        None => None,
    }
}

pub open spec fn threshold_class(delta: i128, threshold: i128) -> Classification {
    if savings_meets_threshold_spec(delta, threshold) {
        Classification::Priced { period_savings_micros: delta }
    } else {
        Classification::BelowThreshold
    }
}

pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
    match threshold_class(delta, threshold) {
        Classification::Priced { period_savings_micros } => {
            period_savings_micros == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold => delta <= 0 || delta < threshold,
        _ => false,
    }
}

pub open spec fn priced_idles_only_when_idle(
    check: CheckId, e: EndpointEvidence, rate: RateQuote, threshold: i128,
) -> bool {
    match check {
        CheckId::IdleEndpoint => {
            match classify_spec(check, e, rate, threshold) {
                Classification::Priced { period_savings_micros: _ } =>
                    idle_matches(e) && resolved_rate(rate).is_some(),
                _ => true,
            }
        }
        CheckId::OversizedInferenceMinimum => {
            match classify_spec(check, e, rate, threshold) {
                Classification::Priced { period_savings_micros: _ } =>
                    oversized_matches(e) && resolved_rate(rate).is_some(),
                _ => true,
            }
        }
    }
}

pub open spec fn missing_field_not_priced(
    check: CheckId, e: EndpointEvidence, rate: RateQuote, threshold: i128,
) -> bool {
    !required_present(e) ==> match classify_spec(check, e, rate, threshold) {
        Classification::NotAssessed(_) => true,
        _ => false,
    }
}

pub open spec fn classify_idle_spec(e: EndpointEvidence, rate: i128, threshold: i128) -> Classification {
    if e.protection_blocks_cleanup {
        Classification::NotEligible
    } else if !interval_valid(e) {
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    } else if !match e.invocations_per_minute {
        Some(invocations) => idle_signal_matches_spec(invocations),
        None => false,
    } {
        Classification::NotEligible
    } else {
        match e.instance_hours_per_instance {
            None => Classification::NotAssessed(NotAssessedReason::MissingInstanceHours),
            Some(hours) =>
                match savings_delta(hours, e.deployed_instances.unwrap_or(0) as i128, rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(delta) => threshold_class(delta, threshold),
                },
        }
    }
}

pub open spec fn oversized_policy_threshold(threshold: i128) -> i128 {
    if threshold < MIN_OVERSIZED_SAVINGS_MICROS {
        MIN_OVERSIZED_SAVINGS_MICROS
    } else {
        threshold
    }
}

pub open spec fn classify_oversized_spec(e: EndpointEvidence, rate: i128, threshold: i128) -> Classification {
    if e.protection_blocks_cleanup {
        Classification::NotEligible
    } else if !interval_valid(e) {
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    } else if e.invocations_per_minute.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    } else if !match e.invocations_per_minute {
        Some(invocations) => oversized_signal_matches_spec(invocations),
        None => false,
    } {
        Classification::NotEligible
    } else {
        match e.deployed_instances {
            None => Classification::NotAssessed(NotAssessedReason::MissingInstanceCount),
            Some(count) if !oversized_can_reduce_spec(count) => Classification::NotEligible,
            Some(count) =>
                match e.instance_hours_per_instance {
                    None => Classification::NotAssessed(NotAssessedReason::MissingInstanceHours),
                    Some(hours) =>
                        match savings_delta(hours, removed_instances_spec(count) as i128, rate) {
                            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                            Some(delta) => threshold_class(
                                delta,
                                oversized_policy_threshold(threshold),
                            ),
                        },
                },
        }
    }
}

pub open spec fn classify_spec(
    check: CheckId, e: EndpointEvidence, rate: RateQuote, threshold: i128,
) -> Classification {
    if e.deployed_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedEndpoint)
    } else if e.period.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingPeriod)
    } else if e.kind@ == ""@ {
        Classification::NotAssessed(NotAssessedReason::MissingKind)
    } else if e.kind@ != ELIGIBLE_KIND@ {
        Classification::NotEligible
    } else if !quantities_valid(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !source_and_scope_present_spec(
        e.source.is_some(),
        e.dependency_scope.is_some(),
    ) {
        if e.source.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingMeterObservations)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        }
    } else if e.invocations_per_minute.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    } else if e.lookback_minutes.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else if e.instance_hours_per_instance.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInstanceHours)
    } else if e.deployed_instances.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInstanceCount)
    } else if e.instance_type_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
    } else if !e.instance_line_observed {
        Classification::NotAssessed(NotAssessedReason::MissingInstanceLine)
    } else {
        match resolved_rate(rate) {
            None => Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
            Some(resolved) => match check {
                CheckId::IdleEndpoint => classify_idle_spec(e, resolved, threshold),
                CheckId::OversizedInferenceMinimum => classify_oversized_spec(e, resolved, threshold),
            },
        }
    }
}

} // verus!

#[cfg(inventory_verus)]
macro_rules! decision_exec_items {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! decision_exec_items {
    ($($item:item)*) => { $($item)* };
}

decision_exec_items! {
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
pub(super) fn checked_priced_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == savings_delta(instance_hours, instances, rate),
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(instance_hours: i128, instances: i128, rate: i128) -> Option<i128[
    instance_hours * instances * rate
]>[
    i128::MIN <= instance_hours * instances
        && instance_hours * instances <= i128::MAX
        && i128::MIN <= instance_hours * instances * rate
        && instance_hours * instances * rate <= i128::MAX
]))]
pub(super) fn priced_delta(instance_hours: i128, instances: i128, rate: i128) -> Option<i128> {
    match checked_priced_product(instance_hours, instances) {
        Some(total) => checked_priced_product(total, rate),
        None => None,
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == idle_signal_matches_spec(invocations),
))]
#[cfg_attr(flux, flux::sig(fn(invocations: i128) -> bool[invocations == 0]))]
pub(crate) fn idle_signal_matches(invocations: i128) -> bool {
    invocations == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == oversized_signal_matches_spec(invocations),
))]
#[cfg_attr(flux, flux::sig(fn(invocations: i128) -> bool[
    invocations > 0 && invocations <= MAX_OVERSIZED_INVOCATIONS_PER_MINUTE
]))]
pub(crate) fn oversized_signal_matches(invocations: i128) -> bool {
    invocations > 0 && invocations <= MAX_OVERSIZED_INVOCATIONS_PER_MINUTE
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == hours_fit_window_spec(minutes, hours),
))]
#[cfg_attr(flux, flux::sig(fn(minutes: i128, hours: i128) -> bool[
    minutes >= 0 && hours >= 0 && hours <= minutes / 60
]))]
pub(crate) fn hours_fit_window(minutes: i128, hours: i128) -> bool {
    minutes >= 0 && hours >= 0 && hours <= minutes / 60
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == lookback_sufficient_spec(present, minutes),
))]
#[cfg_attr(flux, flux::sig(fn(present: bool, minutes: i128) -> bool[
    present && minutes >= MIN_LOOKBACK_MINUTES
]))]
pub(crate) fn lookback_sufficient(present: bool, minutes: i128) -> bool {
    present && minutes >= MIN_LOOKBACK_MINUTES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == savings_meets_threshold_spec(delta, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[
    delta > 0 && delta >= threshold
]))]
pub(crate) fn savings_meets_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == source_and_scope_present_spec(source_present, dependency_scope_present),
))]
#[cfg_attr(flux, flux::sig(fn(
    source_present: bool, dependency_scope_present: bool,
) -> bool[source_present && dependency_scope_present]))]
pub(crate) fn source_and_scope_present(
    source_present: bool,
    dependency_scope_present: bool,
) -> bool {
    source_present && dependency_scope_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == valid_rate_quote_spec(present, micros_per_hour),
))]
#[cfg_attr(flux, flux::sig(fn(present: bool, micros_per_hour: i128) -> bool[
    present && micros_per_hour >= 0
]))]
pub(crate) fn valid_rate_quote(present: bool, micros_per_hour: i128) -> bool {
    present && micros_per_hour >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == oversized_can_reduce_spec(instances),
))]
#[cfg_attr(flux, flux::sig(fn(instances: u64) -> bool[instances > 1]))]
pub(crate) fn oversized_can_reduce(instances: u64) -> bool {
    instances > 1
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    instances > 0,
    ensures result == instances - 1,
))]
#[cfg_attr(flux, flux::sig(fn(instances: u64{instances > 0}) -> u64[instances - 1]))]
pub(crate) fn removed_instance_count(instances: u64) -> u64 {
    instances - 1
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid(*e),
))]
fn quantities_are_invalid(e: &EndpointEvidence) -> bool {
    matches!(e.invocations_per_minute, Some(v) if v < 0)
        || matches!(e.lookback_minutes, Some(v) if v < 0)
        || matches!(e.instance_hours_per_instance, Some(v) if v < 0)
        || matches!(
            (e.lookback_minutes, e.instance_hours_per_instance),
            (Some(minutes), Some(hours)) if !hours_fit_window(minutes, hours)
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate(rate),
))]
fn exec_resolved_rate(rate: RateQuote) -> Option<i128> {
    match rate.usd_micros_per_instance_hour {
        Some(value) if valid_rate_quote(true, value) => Some(value),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == interval_valid(*e),
))]
fn exec_interval_valid(e: &EndpointEvidence) -> bool {
    match e.lookback_minutes {
        Some(minutes) => lookback_sufficient(true, minutes),
        None => lookback_sufficient(false, 0),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == oversized_policy_threshold(threshold),
))]
#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> i128[
    if threshold < MIN_OVERSIZED_SAVINGS_MICROS {
        MIN_OVERSIZED_SAVINGS_MICROS
    } else {
        threshold
    }
]))]
pub(crate) fn exec_oversized_policy_threshold(threshold: i128) -> i128 {
    if threshold < MIN_OVERSIZED_SAVINGS_MICROS {
        MIN_OVERSIZED_SAVINGS_MICROS
    } else {
        threshold
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_class(delta, threshold),
))]
fn exec_threshold_class(delta: i128, threshold: i128) -> Classification {
    if savings_meets_threshold(delta, threshold) {
        Classification::Priced {
            period_savings_micros: delta,
        }
    } else {
        Classification::BelowThreshold
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_idle_spec(*e, rate, threshold),
))]
fn classify_idle(e: &EndpointEvidence, rate: i128, threshold: i128) -> Classification {
    if e.protection_blocks_cleanup {
        return Classification::NotEligible;
    }
    if !exec_interval_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    if !matches!(e.invocations_per_minute, Some(invocations) if idle_signal_matches(invocations)) {
        return Classification::NotEligible;
    }
    match e.instance_hours_per_instance {
        None => Classification::NotAssessed(NotAssessedReason::MissingInstanceHours),
        Some(hours) => {
            match priced_delta(hours, i128::from(e.deployed_instances.unwrap_or(0)), rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => exec_threshold_class(delta, threshold),
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_oversized_spec(*e, rate, threshold),
))]
fn classify_oversized(e: &EndpointEvidence, rate: i128, threshold: i128) -> Classification {
    if e.protection_blocks_cleanup {
        return Classification::NotEligible;
    }
    if !exec_interval_valid(e) {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    let Some(invocations) = e.invocations_per_minute else {
        return Classification::NotAssessed(NotAssessedReason::MissingInvocations);
    };
    if !oversized_signal_matches(invocations) {
        return Classification::NotEligible;
    }
    match e.deployed_instances {
        None => Classification::NotAssessed(NotAssessedReason::MissingInstanceCount),
        Some(count) if count <= 1 => Classification::NotEligible,
        Some(count) => match e.instance_hours_per_instance {
            None => Classification::NotAssessed(NotAssessedReason::MissingInstanceHours),
            Some(hours) => {
                match priced_delta(hours, i128::from(removed_instance_count(count)), rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(delta) => {
                        exec_threshold_class(delta, exec_oversized_policy_threshold(threshold))
                    }
                }
            }
        },
    }
}

/// The exact threshold decision, shared by both checks: priced only above
/// zero and at or above the threshold.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_class(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    exec_threshold_class(delta, threshold)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, *e, rate, threshold),
))]
pub fn classify(
    check: CheckId,
    e: &EndpointEvidence,
    rate: RateQuote,
    threshold: i128,
) -> Classification {
    let Some(_) = e.deployed_digest else {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedEndpoint);
    };
    if e.period.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingPeriod);
    }
    if text_matches(e.kind, "") {
        return Classification::NotAssessed(NotAssessedReason::MissingKind);
    }
    if !text_matches(e.kind, ELIGIBLE_KIND) {
        return Classification::NotEligible;
    }
    if quantities_are_invalid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !source_and_scope_present(e.source.is_some(), e.dependency_scope.is_some()) {
        if e.source.is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingMeterObservations);
        }
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if e.invocations_per_minute.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInvocations);
    }
    if e.lookback_minutes.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    }
    if e.instance_hours_per_instance.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceHours);
    }
    if e.deployed_instances.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceCount);
    }
    if e.instance_type_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceType);
    }
    if !e.instance_line_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceLine);
    }
    let Some(resolved) = exec_resolved_rate(rate) else {
        return Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate);
    };
    match check {
        CheckId::IdleEndpoint => classify_idle(e, resolved, threshold),
        CheckId::OversizedInferenceMinimum => classify_oversized(e, resolved, threshold),
    }
}
