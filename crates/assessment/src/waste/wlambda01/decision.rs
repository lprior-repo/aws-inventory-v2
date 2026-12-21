#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per Lambda policy slice. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Provisioned concurrency is configured but the function served no
    /// invocations over the observed interval: fully idle capacity.
    IdleProvisionedConcurrency,
    /// Provisioned concurrency is configured above the observed peak demand:
    /// excess capacity that can be reduced, not removed outright.
    ExcessProvisionedConcurrency,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::IdleProvisionedConcurrency =>
                "wlambda01.idle_provisioned_concurrency"@,
            CheckId::ExcessProvisionedConcurrency =>
                "wlambda01.excess_provisioned_concurrency"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleProvisionedConcurrency => "wlambda01.idle_provisioned_concurrency",
            CheckId::ExcessProvisionedConcurrency => "wlambda01.excess_provisioned_concurrency",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::IdleProvisionedConcurrency => b"wlambda01.idle_provisioned_concurrency",
            CheckId::ExcessProvisionedConcurrency => b"wlambda01.excess_provisioned_concurrency",
        }
    }

    /// AWS source and billable unit described by the check. Provisioned
    /// concurrency is billed per provisioned concurrency-hour.
    #[cfg(not(inventory_verus))]
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::IdleProvisionedConcurrency => (
                "lambda:GetFunctionConfiguration+CloudWatch",
                "concurrency-hour",
            ),
            CheckId::ExcessProvisionedConcurrency => (
                "lambda:GetFunctionConfiguration+CloudWatch",
                "concurrency-hour",
            ),
        }
    }
}

/// Resource kinds this slice distinguishes. Only deployed Lambda functions are
/// eligible; a provisioned-concurrency configuration is a property of the
/// function it belongs to, never a standalone subject.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LambdaFunction,
    Other,
}

/// Proven per-subject evidence. Absent observations are unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    /// Provisioned concurrency level configured on the function.
    pub provisioned_concurrency: Option<i128>,
    /// Observation interval in hours over which demand was measured.
    pub lookback_hours: Option<i128>,
    /// Invocations served over the lookback (idle check signal).
    pub observed_invocations: Option<i128>,
    /// Observed peak concurrent executions over the lookback (excess signal).
    pub observed_peak_concurrency: Option<i128>,
    /// Proven configured function memory needed to convert Lambda GB-seconds
    /// into billable concurrency-hours. A digest cannot establish this quantity.
    pub memory_mib: Option<i128>,
    /// Region binding shared with the authoritative published price index.
    pub region_digest: Option<[u8; 32]>,
    /// Digest of the deployed resource identity bound to this evidence.
    pub deployed_resource_digest: Option<[u8; 32]>,
    /// Proven age in days of the current provisioned configuration.
    pub age_days: i128,
}

/// Policy knobs: monthly cost gates per check and the retention lookback that
/// blocks cleanup guidance for freshly changed configurations.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub idle_threshold: i128,
    pub excess_threshold: i128,
    /// Minimum age in days before cleanup guidance applies.
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    /// Conservative starting policy: monthly cost gates of 1,000,000 micros
    /// ($1) per check with a 7-day retention lookback.
    pub const fn default_policy() -> Self {
        Self {
            idle_threshold: 1_000_000,
            excess_threshold: 1_000_000,
            retention_days: 7,
        }
    }
}

/// An authority-bound published Lambda rate, expressed in USD micros per
/// provisioned concurrency-hour. Numeric rates can only be minted by the
/// parent module's resolver after matching a published AWSLambda GB-Second
/// offer, region, USD currency, unit, and effective date. Test/proof-only
/// constructors are unavailable to production consumers.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRate {
    pub(super) usd_micros_per_concurrency_hour: Option<i128>,
    pub(super) memory_mib: Option<i128>,
    pub(super) region_digest: Option<[u8; 32]>,
    pub(super) source_digest: Option<[u8; 32]>,
    pub(super) quote_authority: bool,
    pub(super) quote_unit: Option<u8>,
    pub(super) quote_currency: Option<u8>,
    pub(super) quote_memory_mib: Option<i128>,
    pub(super) quote_region_digest: Option<[u8; 32]>,
    pub(super) quote_source_digest: Option<[u8; 32]>,
    pub(super) quote_validated: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl ResolvedRate {
    /// Construct the only priced production rate from an already-validated
    /// published quote. Visibility is limited to this policy module.
    #[cfg(not(inventory_verus))]
    pub(super) const fn from_published_quote(
        rate: i128,
        memory_mib: i128,
        region_digest: [u8; 32],
        source_digest: [u8; 32],
    ) -> Self {
        Self {
            usd_micros_per_concurrency_hour: Some(rate),
            memory_mib: Some(memory_mib),
            region_digest: Some(region_digest),
            source_digest: Some(source_digest),
            quote_authority: true,
            quote_unit: Some(1),
            quote_currency: Some(1),
            quote_memory_mib: Some(memory_mib),
            quote_region_digest: Some(region_digest),
            quote_source_digest: Some(source_digest),
            quote_validated: true,
        }
    }

    /// An absent or invalid published quote is explicitly unpriced.
    #[cfg(not(inventory_verus))]
    pub const fn unpriced(memory_mib: Option<i128>, region_digest: Option<[u8; 32]>) -> Self {
        Self {
            usd_micros_per_concurrency_hour: None,
            memory_mib,
            region_digest,
            source_digest: None,
            quote_authority: false,
            quote_unit: None,
            quote_currency: None,
            quote_memory_mib: None,
            quote_region_digest: None,
            quote_source_digest: None,
            quote_validated: false,
        }
    }

    /// Pure-decision fixtures exist only in unit tests and the linked Verus
    /// harness; production callers cannot inject a numeric rate.
    #[cfg(inventory_verus)]
    pub const fn for_published_quote(
        rate: Option<i128>,
        memory_mib: Option<i128>,
        region_digest: Option<[u8; 32]>,
        source_digest: Option<[u8; 32]>,
    ) -> Self {
        let valid_quote = rate.is_some()
            && matches!(memory_mib, Some(memory) if memory > 0)
            && region_digest.is_some();
        let result = Self {
            usd_micros_per_concurrency_hour: rate,
            memory_mib,
            region_digest,
            source_digest,
            quote_authority: rate.is_some(),
            quote_unit: if rate.is_some() { Some(1) } else { None },
            quote_currency: if rate.is_some() { Some(1) } else { None },
            quote_memory_mib: if rate.is_some() { memory_mib } else { None },
            quote_region_digest: if rate.is_some() { region_digest } else { None },
            quote_source_digest: if rate.is_some() { source_digest } else { None },
            quote_validated: valid_quote,
        };
        #[cfg(inventory_verus)]
        proof! {
            if let (Some(value), Some(_)) = (rate, source_digest) {
                if value >= 0 && valid_quote {
                    assert(resolved_rate_spec(result) == Some(value));
                } else {
                    assert(resolved_rate_spec(result).is_none());
                }
            } else {
                assert(resolved_rate_spec(result).is_none());
            }
        }
        result
    }

    #[cfg(any(test, inventory_verus))]
    pub const fn for_memory(
        rate: Option<i128>,
        memory_mib: Option<i128>,
        region_digest: Option<[u8; 32]>,
        source_digest: Option<[u8; 32]>,
    ) -> Self {
        Self {
            usd_micros_per_concurrency_hour: rate,
            memory_mib,
            region_digest,
            source_digest,
            quote_authority: false,
            quote_unit: None,
            quote_currency: None,
            quote_memory_mib: None,
            quote_region_digest: None,
            quote_source_digest: None,
            quote_validated: false,
        }
    }

    #[cfg(any(test, inventory_verus))]
    pub const fn unbound(rate: Option<i128>) -> Self {
        Self::for_memory(rate, None, None, None)
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    ConflictingEvidence,
    InvalidBinding,
    MissingDeployedIdentity,
    MissingMemoryConfiguration,
    MissingProvisionedLevel,
    MissingLookbackHours,
    MissingInvocationObservation,
    MissingPeakObservation,
    InvalidQuantity,
    InvalidAge,
    InvalidRate,
    InvalidPolicy,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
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
    opt_nonneg_spec(e.provisioned_concurrency)
        && opt_nonneg_spec(e.lookback_hours)
        && opt_nonneg_spec(e.observed_invocations)
        && opt_nonneg_spec(e.observed_peak_concurrency)
        && e.age_days >= 0
        && match e.memory_mib { Some(memory) => memory > 0, None => true }
}

pub open spec fn resolved_rate_spec(rate: ResolvedRate) -> Option<i128> {
    match (rate.usd_micros_per_concurrency_hour, rate.source_digest, rate.quote_authority, rate.quote_unit, rate.quote_currency) {
        (Some(r), Some(source), true, Some(1), Some(1))
            if r >= 0                 && matches!(rate.memory_mib, Some(memory) if memory > 0)
                && rate.quote_memory_mib == rate.memory_mib
                && rate.region_digest.is_some()
                && rate.quote_region_digest == rate.region_digest
                && rate.quote_source_digest == Some(source) && rate.quote_validated => Some(r),
        _ => None,
    }
}

pub open spec fn policy_valid_spec(policy: LambdaPolicy) -> bool {
    policy.idle_threshold >= 0 && policy.excess_threshold >= 0 && policy.retention_days >= 0
}

pub open spec fn idle_delta_spec(provisioned: i128, _lookback: i128, rate: i128) -> int {
    provisioned * 730 * rate
}

pub open spec fn excess_delta_spec(
    provisioned: i128,
    peak: i128,
    _lookback: i128,
    rate: i128,
) -> int {
    (provisioned - peak) * 730 * rate
}

pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

#[verifier::opaque]
pub open spec fn checked_level_product_spec(a: i128, b: i128) -> Option<i128> {
    a.checked_mul(b)
}

#[verifier::opaque]
pub open spec fn checked_excess_product_spec(provisioned: i128, peak: i128) -> Option<i128> {
    match provisioned.checked_sub(peak) {
        None => None,
        Some(levels) => levels.checked_mul(730),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128, peak: i128)
        -> Option<i128[(provisioned - peak) * 730][
            i128::MIN <= provisioned - peak && provisioned - peak <= i128::MAX
                && i128::MIN <= (provisioned - peak) * 730
                && (provisioned - peak) * 730 <= i128::MAX
        ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= provisioned as int - peak as int <= i128::MAX as int
        && i128::MIN as int <= (provisioned as int - peak as int) * 730 <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == (provisioned as int - peak as int) * 730,
    result == checked_excess_product_spec(provisioned, peak),
))]
pub(super) fn checked_excess_product(provisioned: i128, peak: i128) -> Option<i128> {
    let result = match provisioned.checked_sub(peak) {
        None => None,
        Some(levels) => checked_level_product(levels, 730),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(checked_excess_product_spec);
        reveal(checked_level_product_spec);
    }
    result
}

#[verifier::opaque]
pub open spec fn checked_rate_delta_spec(scaled: i128, rate: i128) -> Option<i128> {
    scaled.checked_mul(rate)
}

/// The retention gate: a proven age below the retention lookback blocks
/// cleanup guidance even when the cost evidence would price. Only a valid,
/// resolved, non-overflowing subject reaches this gate.
pub open spec fn priced_gate_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: i128,
    threshold: i128,
) -> Classification {
    match (e.provisioned_concurrency, e.lookback_hours) {
        (Some(provisioned), Some(_)) => {
            match checked_level_product_spec(provisioned, 730) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(scaled) => match checked_rate_delta_spec(scaled, rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(delta) => {
                        if e.age_days < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification_spec(delta, threshold)
                        }
                    }
                },
            }
        }
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel),
        (_, None) => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
    }
}

pub open spec fn classify_idle_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: i128,
) -> Classification {
    match e.observed_invocations {
        None => Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation),
        Some(invocations) => {
            if invocations != 0 {
                // Active counterexample: the function serves traffic, so idle
                // removal guidance does not match this subject.
                Classification::NotEligible
            } else {
                priced_gate_spec(e, policy, rate, policy.idle_threshold)
            }
        }
    }
}

pub open spec fn classify_excess_spec(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: i128,
) -> Classification {
    match (
        e.observed_invocations,
        e.observed_peak_concurrency,
        e.provisioned_concurrency,
        e.lookback_hours,
    ) {
        (None, _, _, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
        }
        (Some(_), None, _, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingPeakObservation)
        }
        (Some(0), _, _, _) => Classification::NotEligible,
        (Some(_), Some(_), None, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
        }
        (Some(_), Some(peak), Some(provisioned), _) if peak >= provisioned => {
            Classification::NotEligible
        }
        (Some(_), Some(_), Some(_), None) => {
            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
        }
        (Some(_), Some(peak), Some(provisioned), Some(_)) => {
            match checked_excess_product_spec(provisioned, peak) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(scaled) => match checked_rate_delta_spec(scaled, rate) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(delta) => {
                            if e.age_days < policy.retention_days {
                                Classification::NotEligible
                            } else {
                                threshold_classification_spec(delta, policy.excess_threshold)
                            }
                        }
                    },
                }
        }
    }
}

pub open spec fn rate_invalid_spec(rate: ResolvedRate, e: LambdaEvidence) -> bool {
    rate.memory_mib != e.memory_mib || rate.region_digest != e.region_digest
        || rate.usd_micros_per_concurrency_hour.is_some() && resolved_rate_spec(rate).is_none()
}

pub open spec fn classify_bound_spec(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: ResolvedRate,
) -> Classification {
    match e.deployed_resource_digest {
        None => Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
        Some(_) => match e.memory_mib {
            None => Classification::NotAssessed(NotAssessedReason::MissingMemoryConfiguration),
            Some(_) => {
                if rate_invalid_spec(rate, e) {
                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                } else if !quantities_valid_spec(e) {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if !policy_valid_spec(policy) {
                    Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                } else if e.provisioned_concurrency.is_none() {
                    Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
                } else if e.lookback_hours.is_none() {
                    Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                } else {
                    match resolved_rate_spec(rate) {
                        None => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                        Some(resolved) => match check {
                            CheckId::IdleProvisionedConcurrency => classify_idle_spec(e, policy, resolved),
                            CheckId::ExcessProvisionedConcurrency => classify_excess_spec(e, policy, resolved),
                        },
                    }
                }
            }
        },
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: ResolvedRate,
) -> Classification {
    match e.resource_kind {
        ResourceKind::Other => Classification::NotEligible,
        ResourceKind::LambdaFunction => classify_bound_spec(check, e, policy, rate),
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: LambdaEvidence) -> bool {
    matches!(e.provisioned_concurrency, Some(level) if level < 0)
        || matches!(e.lookback_hours, Some(hours) if hours < 0)
        || matches!(e.observed_invocations, Some(count) if count < 0)
        || matches!(e.observed_peak_concurrency, Some(peak) if peak < 0)
        || e.age_days < 0
        || matches!(e.memory_mib, Some(memory) if memory <= 0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(rate),
))]
fn resolved_rate(rate: ResolvedRate) -> Option<i128> {
    match (
        rate.usd_micros_per_concurrency_hour,
        rate.source_digest,
        rate.quote_authority,
        rate.quote_unit,
        rate.quote_currency,
    ) {
        (Some(r), Some(source), true, Some(1), Some(1))
            if r >= 0
                && matches!(rate.memory_mib, Some(memory) if memory > 0)
                && rate.quote_memory_mib == rate.memory_mib
                && rate.region_digest.is_some()
                && rate.quote_region_digest == rate.region_digest
                && rate.quote_source_digest == Some(source)
                && rate.quote_validated =>
        {
            Some(r)
        }
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == rate_invalid_spec(rate, e),
))]
fn rate_is_invalid(rate: ResolvedRate, e: LambdaEvidence) -> bool {
    rate.memory_mib != e.memory_mib
        || rate.region_digest != e.region_digest
        || rate.usd_micros_per_concurrency_hour.is_some() && resolved_rate(rate).is_none()
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (delta > 0 && delta >= threshold),
))]
pub(super) fn delta_meets_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta_meets_threshold(delta, threshold) {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(a: i128, b: i128) -> Option<i128[a * b][
    i128::MIN <= a * b && a * b <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= a as int * b as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == a as int * b as int,
    result == checked_level_product_spec(a, b),
))]
pub(super) fn checked_level_product(a: i128, b: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_level_product_spec); }
    a.checked_mul(b)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled: i128, rate: i128) -> Option<i128[scaled * rate][
    i128::MIN <= scaled * rate && scaled * rate <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= scaled as int * rate as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == scaled as int * rate as int,
    result == checked_rate_delta_spec(scaled, rate),
))]
pub(super) fn checked_rate_delta(scaled: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    scaled.checked_mul(rate)
}

/// `lookback_hours` is an evidence-coverage requirement, not a billing
/// multiplier: configured concurrency is a standing capacity charge, so the
/// estimate uses a normalized 730-hour month. The single threshold decision
/// uses this monthly delta; anything below threshold, zero, or negative does
/// not qualify, so a non-positive threshold can never turn zero into savings.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(e, policy, rate, threshold),
))]
fn priced_gate(
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: i128,
    threshold: i128,
) -> Classification {
    let result = match (e.provisioned_concurrency, e.lookback_hours) {
        (Some(provisioned), Some(_)) => match checked_level_product(provisioned, 730) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(scaled) => match checked_rate_delta(scaled, rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => {
                    if e.age_days < policy.retention_days {
                        Classification::NotEligible
                    } else {
                        threshold_classification(delta, threshold)
                    }
                }
            },
        },
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel),
        (_, None) => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(e, policy, rate, threshold)) by {
            reveal(priced_gate_spec);
            reveal(checked_level_product_spec);
            reveal(checked_rate_delta_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(flux, flux::sig(fn(invocations: Option<i128[@count]>[@present]) -> bool[present && count == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (invocations == Some(0)),
))]
pub(super) fn idle_observation_is_idle(invocations: Option<i128>) -> bool {
    match invocations {
        Some(count) => count == 0,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(
    peak: Option<i128[@observed_peak]>[@has_peak],
    provisioned: Option<i128[@configured]>[@has_provisioned],
) -> bool[
    has_peak && has_provisioned && observed_peak >= 0 && configured >= 0
        && observed_peak < configured]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (peak, provisioned) {
        (Some(observed_peak), Some(configured)) =>
            observed_peak >= 0 && configured >= 0 && observed_peak < configured,
        _ => false,
    },
))]
pub(super) fn excess_capacity_is_reducible(peak: Option<i128>, provisioned: Option<i128>) -> bool {
    match (peak, provisioned) {
        (Some(observed_peak), Some(configured)) => {
            observed_peak >= 0 && configured >= 0 && observed_peak < configured
        }
        _ => false,
    }
}

/// Convert the parsed USD decimal rate and configured memory into exact USD
/// micros per concurrency-hour. Fractional micros and overflow stay unpriced.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate_scaled_usd: i128, memory_mib: i128)
    -> Option<i128[rate_scaled_usd * memory_mib * 3_600 / 10_240_000][
            rate_scaled_usd >= 0 && memory_mib > 0
                && rate_scaled_usd * memory_mib <= i128::MAX
                && rate_scaled_usd * memory_mib * 3_600 <= i128::MAX
                && rate_scaled_usd * memory_mib * 3_600 % 10_240_000 == 0
        ]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (rate_scaled_usd >= 0 && memory_mib > 0
        && rate_scaled_usd as int * memory_mib as int * 3_600 >= 0
        && rate_scaled_usd as int * memory_mib as int * 3_600 <= i128::MAX as int
        && rate_scaled_usd as int * memory_mib as int * 3_600 % 10_240_000 == 0),
    result.is_some() ==> result->Some_0 as int
        == rate_scaled_usd as int * memory_mib as int * 3_600 / 10_240_000,
))]
pub(super) fn rate_micros_per_concurrency_hour(
    rate_scaled_usd: i128,
    memory_mib: i128,
) -> Option<i128> {
    if rate_scaled_usd < 0 || memory_mib <= 0 {
        return None;
    }
    let numerator = rate_scaled_usd
        .checked_mul(memory_mib)?
        .checked_mul(3_600)?;
    let denominator = 10_240_000i128;
    if numerator < 0 || numerator % denominator != 0 {
        return None;
    }
    numerator.checked_div(denominator)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_idle_spec(e, policy, rate),
))]
fn classify_idle(e: LambdaEvidence, policy: LambdaPolicy, rate: i128) -> Classification {
    match e.observed_invocations {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
                    == classify_idle_spec(e, policy, rate)) by {
                    reveal(classify_idle_spec);
                }
            }
            Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
        }
        Some(invocations) if !idle_observation_is_idle(e.observed_invocations) => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_idle_spec(e, policy, rate)) by {
                    reveal(classify_idle_spec);
                }
            }
            Classification::NotEligible
        }
        Some(_) => {
            let result = priced_gate(e, policy, rate, policy.idle_threshold);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == classify_idle_spec(e, policy, rate)) by {
                    reveal(classify_idle_spec);
                    reveal(priced_gate_spec);
                }
            }
            result
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_excess_spec(e, policy, rate),
))]
fn classify_excess(e: LambdaEvidence, policy: LambdaPolicy, rate: i128) -> Classification {
    let result = match (
        e.observed_invocations,
        e.observed_peak_concurrency,
        e.provisioned_concurrency,
        e.lookback_hours,
    ) {
        (None, _, _, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
        }
        (Some(_), None, _, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingPeakObservation)
        }
        (Some(invocations), _, _, _) if idle_observation_is_idle(Some(invocations)) => {
            Classification::NotEligible
        }
        (Some(_), Some(_), None, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
        }
        (Some(_), Some(peak), Some(provisioned), _)
            if !excess_capacity_is_reducible(
                e.observed_peak_concurrency,
                e.provisioned_concurrency,
            ) =>
        {
            Classification::NotEligible
        }
        (Some(_), Some(peak), Some(provisioned), None) => {
            let _ = (peak, provisioned);
            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
        }
        (Some(_), Some(peak), Some(provisioned), Some(_)) => {
            match checked_excess_product(provisioned, peak) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(scaled) => match checked_rate_delta(scaled, rate) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(delta) => {
                        if e.age_days < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification(delta, policy.excess_threshold)
                        }
                    }
                },
            }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_excess_spec(e, policy, rate)) by {
            reveal(classify_excess_spec);
            reveal(checked_excess_product_spec);
            reveal(checked_rate_delta_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

/// Classify one subject against one check. Active counterexamples return
/// `NotEligible`; required evidence is validated before the retention gate, so
/// an unobserved interval or unresolved rate remains `NotAssessed`, never a
/// zero or a savings claim. A hygiene flag alone (provisioned level configured)
/// never produces a billing claim without a proven quantity and resolved rate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, policy, rate),
))]
pub fn classify(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: ResolvedRate,
) -> Classification {
    match e.resource_kind {
        ResourceKind::Other => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_spec(check, e, policy, rate)) by {
                    reveal(classify_spec);
                }
            }
            return Classification::NotEligible;
        }
        ResourceKind::LambdaFunction => {}
    }
    match e.deployed_resource_digest {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
                    == classify_spec(check, e, policy, rate)) by {
                    reveal(classify_spec);
                }
            }
            return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
        }
        Some(_) => {}
    }
    if e.memory_mib.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingMemoryConfiguration)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::MissingMemoryConfiguration);
    }
    if rate_is_invalid(rate, e) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidRate)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
                reveal(classify_bound_spec);
                reveal(rate_invalid_spec);
                reveal(resolved_rate_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if quantities_are_invalid(e) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let policy_valid =
        policy.idle_threshold >= 0 && policy.excess_threshold >= 0 && policy.retention_days >= 0;
    if !policy_valid {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
                reveal(policy_valid_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    let Some(provisioned) = e.provisioned_concurrency else {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel);
    };
    let Some(lookback) = e.lookback_hours else {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    };
    let _ = (provisioned, lookback);
    let Some(resolved) = resolved_rate(rate) else {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidRate)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
                reveal(resolved_rate_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    };
    let result = match check {
        CheckId::IdleProvisionedConcurrency => classify_idle(e, policy, resolved),
        CheckId::ExcessProvisionedConcurrency => classify_excess(e, policy, resolved),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, e, policy, rate)) by {
            reveal(classify_spec);
            reveal(classify_idle_spec);
            reveal(classify_excess_spec);
        }
    }
    result
}
