#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleProvisionedConcurrency,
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LambdaFunction,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub resource_kind: ResourceKind,
    pub provisioned_concurrency: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub observed_invocations: Option<i128>,
    pub observed_peak_concurrency: Option<i128>,
    pub memory_mib: Option<i128>,
    pub region_digest: Option<[u8; 32]>,
    pub deployed_resource_digest: Option<[u8; 32]>,
    pub age_days: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (evidence.deployed_resource_digest == Some(resource_digest)),
))]
pub(super) fn deployed_identity_matches(
    evidence: LambdaEvidence,
    resource_digest: [u8; 32],
) -> bool {
    evidence.deployed_resource_digest == Some(resource_digest)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub idle_threshold: i128,
    pub excess_threshold: i128,
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    pub const fn default_policy() -> Self {
        Self {
            idle_threshold: 1_000_000,
            excess_threshold: 1_000_000,
            retention_days: 7,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRate {
    pub(super) usd_micros_per_concurrency_hour: Option<i128>,
    pub(super) memory_mib: Option<i128>,
    pub(super) region_digest: Option<[u8; 32]>,
    pub(super) source_digest: Option<[u8; 32]>,
    quote_authority: bool,
    quote_unit: Option<u8>,
    quote_currency: Option<u8>,
    quote_memory_mib: Option<i128>,
    quote_region_digest: Option<[u8; 32]>,
    quote_source_digest: Option<[u8; 32]>,
    quote_validated: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl ResolvedRate {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_micros_per_concurrency_hour == Some(rate),
        result.memory_mib == Some(memory_mib),
        result.region_digest == Some(region_digest),
        result.source_digest == Some(source_digest),
        result.quote_authority && result.quote_unit == Some(1) && result.quote_currency == Some(1)
            && result.quote_memory_mib == Some(memory_mib)
            && result.quote_region_digest == Some(region_digest)
            && result.quote_source_digest == Some(source_digest),
        result.quote_validated == (rate >= 0 && memory_mib > 0),
        resolved_rate_spec(result) == if rate >= 0 && memory_mib > 0 { Some(rate) } else { None },
    ))]
    pub(super) const fn from_published_quote(
        rate: i128,
        memory_mib: i128,
        region_digest: [u8; 32],
        source_digest: [u8; 32],
    ) -> Self {
        let valid_quote = rate >= 0 && memory_mib > 0;
        let result = Self {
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
            quote_validated: valid_quote,
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(resolved_rate_spec);
            assert(resolved_rate_spec(result) == if rate >= 0 && memory_mib > 0 { Some(rate) } else { None });
        }
        result
    }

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

    #[cfg(any(test, inventory_verus))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_micros_per_concurrency_hour == rate,
        result.memory_mib == memory_mib,
        result.region_digest == region_digest,
        result.source_digest == source_digest,
        !result.quote_authority && result.quote_unit.is_none() && result.quote_currency.is_none()
            && result.quote_memory_mib.is_none() && result.quote_region_digest.is_none()
            && result.quote_source_digest.is_none() && !result.quote_validated,
        resolved_rate_spec(result).is_none(),
    ))]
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
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.usd_micros_per_concurrency_hour == rate,
        result.memory_mib.is_none() && result.region_digest.is_none() && result.source_digest.is_none()
            && !result.quote_authority && result.quote_unit.is_none() && result.quote_currency.is_none()
            && result.quote_memory_mib.is_none() && result.quote_region_digest.is_none()
            && result.quote_source_digest.is_none() && !result.quote_validated,
    ))]
    pub const fn unbound(rate: Option<i128>) -> Self {
        Self::for_memory(rate, None, None, None)
    }
}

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
    IncompleteScope,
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
        && match e.lookback_hours {
            Some(hours) => hours > 0,
            None => true,
        }
        && opt_nonneg_spec(e.observed_invocations)
        && opt_nonneg_spec(e.observed_peak_concurrency)
        && e.age_days >= 0 && match e.memory_mib {
        Some(memory) => memory > 0,
        None => true,
    }
}

pub open spec fn resolved_rate_spec(rate: ResolvedRate) -> Option<i128> {
    match (
        rate.usd_micros_per_concurrency_hour,
        rate.source_digest,
        rate.quote_authority,
        rate.quote_unit,
        rate.quote_currency,
    ) {
        (Some(r), Some(source), true, Some(1), Some(1)) if r >= 0
            && matches!(rate.memory_mib, Some(memory) if memory > 0) && rate.quote_memory_mib
            == rate.memory_mib && rate.region_digest.is_some() && rate.quote_region_digest
            == rate.region_digest && rate.quote_source_digest == Some(source)
            && rate.quote_validated => Some(r),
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
        },
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        },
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

#[verifier::opaque]
pub open spec fn checked_rate_delta_spec(scaled: i128, rate: i128) -> Option<i128> {
    scaled.checked_mul(rate)
}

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
                    },
                },
            }
        },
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
                Classification::NotEligible
            } else {
                priced_gate_spec(e, policy, rate, policy.idle_threshold)
            }
        },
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
        },
        (Some(0), _, _, _) => Classification::NotEligible,
        (Some(_), None, _, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingPeakObservation)
        },
        (Some(_), Some(_), None, _) => {
            Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
        },
        (Some(_), Some(peak), Some(provisioned), _) if peak >= provisioned => {
            Classification::NotEligible
        },
        (Some(_), Some(peak), Some(provisioned), _) if peak < 0 || provisioned < 0 => {
            Classification::NotEligible
        },
        (Some(_), Some(_), Some(_), None) => {
            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
        },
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
                    },
                },
            }
        },
    }
}

pub open spec fn rate_invalid_spec(rate: ResolvedRate, e: LambdaEvidence) -> bool {
    rate.memory_mib != e.memory_mib || rate.region_digest != e.region_digest
        || rate.usd_micros_per_concurrency_hour.is_some() && resolved_rate_spec(rate).is_none()
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) proof fn invalid_rate_classification(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: ResolvedRate,
)
    requires
        e.resource_kind == ResourceKind::LambdaFunction,
        e.deployed_resource_digest.is_some(),
        e.memory_mib.is_some(),
        rate_invalid_spec(rate, e),
    ensures
        classify_spec(check, e, policy, rate)
            == Classification::NotAssessed(NotAssessedReason::InvalidRate),
{
    reveal(classify_spec);
    reveal(rate_invalid_spec);
    reveal(resolved_rate_spec);
}

pub(super) open spec fn classify_bound_spec(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: ResolvedRate,
    resource_digest: [u8; 32],
) -> Classification {
    if e.deployed_resource_digest != Some(resource_digest) {
        match classify_spec(check, e, policy, rate) {
            Classification::Priced { monthly_savings: _ } => {
                Classification::NotAssessed(NotAssessedReason::InvalidBinding)
            }
            Classification::BelowThreshold { delta: _ } => {
                Classification::NotAssessed(NotAssessedReason::InvalidBinding)
            }
            other => other,
        }
    } else {
        classify_spec(check, e, policy, rate)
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
        ResourceKind::LambdaFunction => {
            if e.deployed_resource_digest.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
            } else if e.memory_mib.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingMemoryConfiguration)
            } else if rate_invalid_spec(rate, e) {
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
                        CheckId::IdleProvisionedConcurrency => {
                            classify_idle_spec(e, policy, resolved)
                        }
                        CheckId::ExcessProvisionedConcurrency => {
                            classify_excess_spec(e, policy, resolved)
                        }
                    },
                }
            }
        },
    }
}

}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128, peak: i128) -> Option<i128{v: v == (provisioned - peak) * 730}>[
    i128::MIN <= provisioned - peak && provisioned - peak <= i128::MAX
        && i128::MIN <= (provisioned - peak) * 730 && (provisioned - peak) * 730 <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_excess_product_spec(provisioned, peak),
))]
pub(super) fn checked_excess_product(provisioned: i128, peak: i128) -> Option<i128> {
    let difference = match checked_level_difference(provisioned, peak) {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(checked_excess_product_spec);
                assert(checked_excess_product_spec(provisioned, peak).is_none());
            }
            return None;
        }
        Some(difference) => difference,
    };
    let result = checked_level_product(difference, 730);
    #[cfg(inventory_verus)]
    proof! {
        reveal(checked_excess_product_spec);
        assert(provisioned.checked_sub(peak) == Some(difference));
        assert(result == difference.checked_mul(730));
        assert(result == checked_excess_product_spec(provisioned, peak));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: LambdaEvidence) -> bool {
    matches!(e.provisioned_concurrency, Some(level) if level < 0)
        || matches!(e.lookback_hours, Some(hours) if hours <= 0)
        || matches!(e.observed_invocations, Some(count) if count < 0)
        || matches!(e.observed_peak_concurrency, Some(peak) if peak < 0)
        || e.age_days < 0
        || matches!(e.memory_mib, Some(memory) if memory <= 0)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128, peak: i128) -> Option<i128{v: v == provisioned - peak}>[
        i128::MIN <= provisioned - peak && provisioned - peak <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == provisioned.checked_sub(peak),
))]
fn checked_level_difference(provisioned: i128, peak: i128) -> Option<i128> {
    provisioned.checked_sub(peak)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(rate),
))]
pub(super) fn resolved_rate(rate: ResolvedRate) -> Option<i128> {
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
pub(super) fn rate_is_invalid(rate: ResolvedRate, e: LambdaEvidence) -> bool {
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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(a: i128, b: i128) -> Option<i128{v: v == a * b}>[
    i128::MIN <= a * b && a * b <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= a as int * b as int
        && a as int * b as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == a as int * b as int,
))]
pub(super) fn checked_level_product(a: i128, b: i128) -> Option<i128> {
    a.checked_mul(b)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled: i128, rate: i128) -> Option<i128{v: v == scaled * rate}>[
    i128::MIN <= scaled * rate && scaled * rate <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= scaled as int * rate as int
        && scaled as int * rate as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == scaled as int * rate as int,
    result == checked_rate_delta_spec(scaled, rate),
))]
pub(super) fn checked_rate_delta(scaled: i128, rate: i128) -> Option<i128> {
    let result = checked_level_product(scaled, rate);
    #[cfg(inventory_verus)]
    proof! {
        reveal(checked_rate_delta_spec);
        reveal(checked_level_product_spec);
        assert(result == scaled.checked_mul(rate));
    }
    result
}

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

#[cfg_attr(flux, flux::sig(fn(invocations: i128, present: bool) -> bool{result:
    result == (present && invocations == 0)
}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (present && invocations == 0),
))]
pub(super) fn idle_observation_is_idle(invocations: i128, present: bool) -> bool {
    present && invocations == 0
}

#[cfg_attr(flux, flux::sig(fn(
    peak: i128, provisioned: i128, has_peak: bool, has_provisioned: bool,
) -> bool{result:
    result == (has_peak && has_provisioned && peak >= 0 && provisioned >= 0 && peak < provisioned)
}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (has_peak && has_provisioned && peak >= 0 && provisioned >= 0 && peak < provisioned),
))]
pub(super) fn excess_capacity_is_reducible(
    peak: i128,
    provisioned: i128,
    has_peak: bool,
    has_provisioned: bool,
) -> bool {
    has_peak && has_provisioned && peak >= 0 && provisioned >= 0 && peak < provisioned
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate_scaled_usd: i128, memory_mib: i128) -> Option<i128{v: v == rate_scaled_usd * memory_mib * 3_600 / 10_240_000}>[
    rate_scaled_usd >= 0 && memory_mib > 0
        && i128::MIN <= rate_scaled_usd * memory_mib
        && rate_scaled_usd * memory_mib <= i128::MAX
        && i128::MIN <= rate_scaled_usd * memory_mib * 3_600
        && rate_scaled_usd * memory_mib * 3_600 <= i128::MAX
        && (rate_scaled_usd * memory_mib * 3_600) % 10_240_000 == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result->Some_0 as int
        == rate_scaled_usd as int * memory_mib as int * 3_600 / 10_240_000,
    result.is_some() == (rate_scaled_usd >= 0 && memory_mib > 0
        && i128::MIN as int <= rate_scaled_usd as int * memory_mib as int
        && rate_scaled_usd as int * memory_mib as int <= i128::MAX as int
        && i128::MIN as int <= (rate_scaled_usd as int * memory_mib as int) * 3_600
        && (rate_scaled_usd as int * memory_mib as int) * 3_600 <= i128::MAX as int
        && (rate_scaled_usd as int * memory_mib as int) * 3_600 % 10_240_000 == 0),
))]
pub(super) fn rate_micros_per_concurrency_hour(
    rate_scaled_usd: i128,
    memory_mib: i128,
) -> Option<i128> {
    if rate_scaled_usd < 0 || memory_mib <= 0 {
        return None;
    }
    let scaled_rate = checked_level_product(rate_scaled_usd, memory_mib)?;
    let numerator = checked_level_product(scaled_rate, 3_600)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(numerator as int == rate_scaled_usd as int * memory_mib as int * 3_600);
    }
    if numerator % 10_240_000 != 0 {
        return None;
    }
    let result = Some(numerator / 10_240_000);
    #[cfg(inventory_verus)]
    proof! {
        reveal(checked_level_product_spec);
        assert(scaled_rate as int == rate_scaled_usd as int * memory_mib as int);
        assert(numerator as int == scaled_rate as int * 3_600);
        assert(result.is_some());
        assert(result.unwrap() as int == rate_scaled_usd as int * memory_mib as int * 3_600 / 10_240_000);
    }
    result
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
        Some(invocations) if !idle_observation_is_idle(invocations, true) => {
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
    let result = match e.observed_invocations {
        None => Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation),
        Some(invocations) if idle_observation_is_idle(invocations, true) => {
            Classification::NotEligible
        }
        Some(_) => match e.observed_peak_concurrency {
            None => Classification::NotAssessed(NotAssessedReason::MissingPeakObservation),
            Some(peak) => match e.provisioned_concurrency {
                None => Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel),
                Some(provisioned)
                    if !excess_capacity_is_reducible(peak, provisioned, true, true) =>
                {
                    Classification::NotEligible
                }
                Some(provisioned) => match e.lookback_hours {
                    None => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
                    Some(_) => match checked_excess_product(provisioned, peak) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(scaled) => match checked_rate_delta(scaled, rate) {
                            None => {
                                Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                            }
                            Some(delta) => {
                                if e.age_days < policy.retention_days {
                                    Classification::NotEligible
                                } else {
                                    threshold_classification(delta, policy.excess_threshold)
                                }
                            }
                        },
                    },
                },
            },
        },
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == classify_bound_spec(check, e, policy, rate, resource_digest),
    result.1 == (e.deployed_resource_digest == Some(resource_digest)),
    e.deployed_resource_digest != Some(resource_digest)
        && matches!(classify_spec(check, e, policy, rate), Classification::Priced { .. }
            | Classification::BelowThreshold { .. })
        ==> result.0 == Classification::NotAssessed(NotAssessedReason::InvalidBinding),
))]
pub(super) fn classify_bound_resource(
    check: CheckId,
    e: LambdaEvidence,
    policy: LambdaPolicy,
    rate: ResolvedRate,
    resource_digest: [u8; 32],
) -> (Classification, bool) {
    let deployed_identity_matches = deployed_identity_matches(e, resource_digest);
    let initial_classification = classify(check, e, policy, rate);
    let mut classification = initial_classification;
    if !deployed_identity_matches
        && matches!(
            classification,
            Classification::Priced { .. } | Classification::BelowThreshold { .. }
        )
    {
        classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(deployed_identity_matches == (e.deployed_resource_digest == Some(resource_digest)));
        assert(initial_classification == classify_spec(check, e, policy, rate));
        assert(classification == classify_bound_spec(check, e, policy, rate, resource_digest)) by {
            reveal(classify_bound_spec);
            reveal(classify_spec);
        }
        if !deployed_identity_matches
            && matches!(classify_spec(check, e, policy, rate), Classification::Priced { .. }
                | Classification::BelowThreshold { .. })
        {
            assert(classification == Classification::NotAssessed(NotAssessedReason::InvalidBinding));
        }
        if !deployed_identity_matches {
            assert(classification == classify_bound_spec(check, e, policy, rate, resource_digest)) by {
                reveal(classify_bound_spec);
                reveal(classify_spec);
            }
        } else {
            assert(classification == classify_bound_spec(check, e, policy, rate, resource_digest)) by {
                reveal(classify_bound_spec);
                reveal(classify_spec);
            }
        }
    }
    (classification, deployed_identity_matches)
}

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
                    reveal(classify_bound_spec);
                    reveal(rate_invalid_spec);
                    reveal(resolved_rate_spec);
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
    let invalid_rate = rate_is_invalid(rate, e);
    if invalid_rate {
        #[cfg(inventory_verus)]
        proof! {
            assert(invalid_rate);
            assert(Classification::NotAssessed(NotAssessedReason::InvalidRate)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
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
    let resolved_rate_result = resolved_rate(rate);
    let resolved = match resolved_rate_result {
        Some(value) => value,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    == classify_spec(check, e, policy, rate)) by {
                    reveal(classify_spec);
                    reveal(resolved_rate_spec);
                }
            }
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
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
