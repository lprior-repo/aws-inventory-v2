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
                "lambda.idle_provisioned_concurrency"@,
            CheckId::ExcessProvisionedConcurrency =>
                "lambda.excess_provisioned_concurrency"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleProvisionedConcurrency => "lambda.idle_provisioned_concurrency",
            CheckId::ExcessProvisionedConcurrency => "lambda.excess_provisioned_concurrency",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::IdleProvisionedConcurrency => b"lambda.idle_provisioned_concurrency",
            CheckId::ExcessProvisionedConcurrency => b"lambda.excess_provisioned_concurrency",
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::IdleProvisionedConcurrency => (
                "lambda:GetProvisionedConcurrencyConfig+cloudwatch:Invocations",
                "concurrency-units+invocations+allocated-GB-seconds",
            ),
            CheckId::ExcessProvisionedConcurrency => (
                "lambda:GetProvisionedConcurrencyConfig+cloudwatch:ConcurrentExecutions",
                "concurrency-units+peak-concurrency+allocated-GB-seconds",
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
    pub required_floor_excluded: Option<bool>,
    pub lookback_hours: Option<i128>,
    pub observed_invocations: Option<i128>,
    pub observed_peak_concurrency: Option<i128>,
    pub memory_mib: Option<i128>,
    pub metered_gb_seconds: Option<i128>,
    pub region_digest: Option<[u8; 32]>,
    pub deployed_resource_digest: Option<[u8; 32]>,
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
pub struct LambdaPolicy;

impl LambdaPolicy {
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn default_policy() -> Self {
        Self
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRate {
    pub(crate) usd_scaled_per_gb_second: Option<i128>,
    pub(crate) memory_mib: Option<i128>,
    pub(crate) region_digest: Option<[u8; 32]>,
    pub(crate) source_digest: Option<[u8; 32]>,
    pub(crate) quote_authority: bool,
    pub(crate) quote_unit: Option<u8>,
    pub(crate) quote_currency: Option<u8>,
    pub(crate) quote_memory_mib: Option<i128>,
    pub(crate) quote_region_digest: Option<[u8; 32]>,
    pub(crate) quote_source_digest: Option<[u8; 32]>,
    pub(crate) quote_validated: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl ResolvedRate {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        resolved_rate_spec(result) == if rate >= 0 && memory_mib > 0 { Some(rate) } else { None },
        result.memory_mib == Some(memory_mib),
        result.region_digest == Some(region_digest),
        result.usd_scaled_per_gb_second == Some(rate),
        result.quote_memory_mib == Some(memory_mib),
        result.quote_region_digest == Some(region_digest),
        result.quote_source_digest == Some(source_digest),
        result.quote_authority,
        result.quote_unit == Some(1),
        result.quote_currency == Some(1),
        result.quote_validated == (rate >= 0 && memory_mib > 0),
    ))]
    pub(super) const fn from_published_quote(
        rate: i128,
        memory_mib: i128,
        region_digest: [u8; 32],
        source_digest: [u8; 32],
    ) -> Self {
        let valid_quote = rate >= 0 && memory_mib > 0;
        let result = Self {
            usd_scaled_per_gb_second: Some(rate),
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
            usd_scaled_per_gb_second: None,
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
        resolved_rate_spec(result).is_none(),
    ))]
    pub const fn for_memory(
        rate: Option<i128>,
        memory_mib: Option<i128>,
        region_digest: Option<[u8; 32]>,
        source_digest: Option<[u8; 32]>,
    ) -> Self {
        Self {
            usd_scaled_per_gb_second: rate,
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
        resolved_rate_spec(result).is_none(),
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
    MissingRequiredConcurrencyFloor,
    MissingInvocationObservation,
    MissingPeakObservation,
    MissingMeteredQuantity,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
    IncompleteScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    FindingWithoutSavings,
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
        && opt_nonneg_spec(e.metered_gb_seconds)
        && match e.memory_mib {
            Some(memory) => memory > 0,
            None => true,
        }
}

pub closed spec fn resolved_rate_spec(rate: ResolvedRate) -> Option<i128> {
    match (
        rate.usd_scaled_per_gb_second,
        rate.source_digest,
        rate.quote_authority,
        rate.quote_unit,
        rate.quote_currency,
    ) {
        (Some(r), Some(source), true, Some(1), Some(1)) if r >= 0
            && matches!(rate.memory_mib, Some(memory) if memory > 0)
            && rate.quote_memory_mib == rate.memory_mib
            && rate.region_digest.is_some() && rate.quote_region_digest == rate.region_digest
            && rate.quote_source_digest == Some(source) && rate.quote_validated => Some(r),
        _ => None,
    }
}

pub open spec fn excess_delta_spec(metered_gb_seconds: i128, rate: i128) -> int {
    metered_gb_seconds * rate
}

pub open spec fn truncated_micros_spec(raw: int) -> int {
    if raw >= 0int {
        raw / 10_000int
    } else {
        0int - ((0int - (raw + 1int)) / 10_000int)
            - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
    }
}

pub open spec fn positive_pricing_classification_spec(delta: i128) -> Classification {
    if delta > 0 {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::NotEligible
    }
}

#[verifier::opaque]
pub open spec fn checked_rate_delta_spec(scaled: i128, rate: i128) -> Option<i128> {
    scaled.checked_mul(rate)
}

pub open spec fn priced_gate_spec(e: LambdaEvidence, rate: i128) -> Classification {
    match (e.lookback_hours, e.metered_gb_seconds) {
        (Some(720), Some(metered)) => match checked_rate_delta_spec(metered, rate) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(delta) => positive_pricing_classification_spec(truncated_micros_spec(delta as int) as i128),
        },
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
        (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingMeteredQuantity),
        (Some(_), Some(_)) => Classification::NotAssessed(NotAssessedReason::IncompleteScope),
    }
}

pub open spec fn classify_idle_spec(
    e: LambdaEvidence,
    rate: i128,
) -> Classification {
    match e.required_floor_excluded {
        None => Classification::NotAssessed(NotAssessedReason::MissingRequiredConcurrencyFloor),
        Some(true) => Classification::NotEligible,
        Some(false) => match e.lookback_hours {
            Some(720) => match e.observed_invocations {
                None => Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation),
                Some(invocations) => {
                    if invocations != 0 {
                        Classification::NotEligible
                    } else {
                        priced_gate_spec(e, rate)
                    }
                },
            },
            _ => Classification::NotAssessed(NotAssessedReason::IncompleteScope),
        },
    }
}

pub open spec fn classify_excess_spec(e: LambdaEvidence, rate: i128) -> Classification {
    match e.required_floor_excluded {
        None => Classification::NotAssessed(NotAssessedReason::MissingRequiredConcurrencyFloor),
        Some(true) => Classification::NotEligible,
        Some(false) => match e.lookback_hours {
            Some(720) => match (e.observed_peak_concurrency, e.provisioned_concurrency) {
                (None, _) => Classification::NotAssessed(NotAssessedReason::MissingPeakObservation),
                (Some(_), None) => {
                    Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
                },
                (Some(peak), Some(provisioned)) => {
                    if peak >= 0 && provisioned >= 2 && peak <= provisioned - 2 {
                        priced_gate_spec(e, rate)
                    } else {
                        Classification::NotEligible
                    }
                },
            },
            _ => Classification::NotAssessed(NotAssessedReason::IncompleteScope),
        },
    }
}

pub closed spec fn rate_invalid_spec(rate: ResolvedRate, e: LambdaEvidence) -> bool {
    rate.memory_mib != e.memory_mib || rate.region_digest != e.region_digest
        || rate.usd_scaled_per_gb_second.is_some() && resolved_rate_spec(rate).is_none()
}

pub(super) proof fn prove_rate_valid_for_evidence(rate: ResolvedRate, e: LambdaEvidence)
    requires
        rate.memory_mib == e.memory_mib,
        rate.region_digest == e.region_digest,
        resolved_rate_spec(rate).is_some(),
    ensures
        !rate_invalid_spec(rate, e),
{
    reveal(rate_invalid_spec);
    reveal(resolved_rate_spec);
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
            other => other,
        }
    } else {
        classify_spec(check, e, policy, rate)
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    _policy: LambdaPolicy,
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
            } else if e.provisioned_concurrency.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
            } else if e.lookback_hours.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
            } else {
                match resolved_rate_spec(rate) {
                    None => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                    Some(resolved) => match check {
                        CheckId::IdleProvisionedConcurrency => {
                            classify_idle_spec(e, resolved)
                        }
                        CheckId::ExcessProvisionedConcurrency => {
                            classify_excess_spec(e, resolved)
                        }
                    },
                }
            }
        },
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: LambdaEvidence) -> bool {
    matches!(e.provisioned_concurrency, Some(level) if level < 0)
        || matches!(e.lookback_hours, Some(hours) if hours < 0)
        || matches!(e.observed_invocations, Some(count) if count < 0)
        || matches!(e.observed_peak_concurrency, Some(peak) if peak < 0)
        || matches!(e.metered_gb_seconds, Some(quantity) if quantity < 0)
        || matches!(e.memory_mib, Some(memory) if memory <= 0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(rate),
))]
pub(super) fn resolved_rate(rate: ResolvedRate) -> Option<i128> {
    match (
        rate.usd_scaled_per_gb_second,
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
        || rate.usd_scaled_per_gb_second.is_some() && resolved_rate(rate).is_none()
}

#[cfg_attr(flux, flux::sig(fn(delta: i128) -> Classification))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == positive_pricing_classification_spec(delta),
))]
fn positive_pricing_classification(delta: i128) -> Classification {
    if delta > 0 {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::NotEligible
    }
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
    #[cfg(inventory_verus)]
    proof! { reveal(checked_rate_delta_spec); }
    scaled.checked_mul(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(e, rate),
))]
fn priced_gate(e: LambdaEvidence, rate: i128) -> Classification {
    let result = match (e.lookback_hours, e.metered_gb_seconds) {
        (Some(720), Some(metered)) => match checked_rate_delta(metered, rate) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(delta) => positive_pricing_classification(truncated_micros(delta)),
        },
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
        (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingMeteredQuantity),
        (Some(_), Some(_)) => Classification::NotAssessed(NotAssessedReason::IncompleteScope),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(e, rate)) by {
            reveal(priced_gate_spec);
            reveal(checked_rate_delta_spec);
            reveal(positive_pricing_classification_spec);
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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(peak: i128, provisioned: i128, has_peak: bool, has_provisioned: bool) -> bool{result:
    result == (has_peak && has_provisioned && peak >= 0 && provisioned >= 2
        && peak <= provisioned - 2)
}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (has_peak && has_provisioned && peak >= 0 && provisioned >= 2
        && peak <= provisioned - 2),
))]
pub(super) fn excess_capacity_is_reducible(
    peak: i128,
    provisioned: i128,
    has_peak: bool,
    has_provisioned: bool,
) -> bool {
    if !has_peak || !has_provisioned || peak < 0 || provisioned < 2 || provisioned < peak {
        return false;
    }
    match provisioned.checked_sub(peak) {
        Some(spare) => spare >= 2,
        None => false,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate_scaled_usd: i128) -> Option<i128[rate_scaled_usd]>[rate_scaled_usd >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result->Some_0 as int == rate_scaled_usd as int,
    result.is_some() == (rate_scaled_usd >= 0),
))]
pub(super) fn rate_scaled_per_gb_second(rate_scaled_usd: i128) -> Option<i128> {
    if rate_scaled_usd < 0 {
        return None;
    }
    Some(rate_scaled_usd)
}

#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 10_000 } else { 0 - ((0 - (raw + 1)) / 10_000) - if ((0 - (raw + 1)) % 10_000 == 9_999) { 1 } else { 0 } }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
#[allow(clippy::arithmetic_side_effects)]
pub(super) fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 10_000;
        let round_up = if magnitude_minus_one % 10_000 == 9_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 10_000
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_idle_spec(e, rate),
))]
fn classify_idle(e: LambdaEvidence, rate: i128) -> Classification {
    let result = match e.required_floor_excluded {
        None => Classification::NotAssessed(NotAssessedReason::MissingRequiredConcurrencyFloor),
        Some(true) => Classification::NotEligible,
        Some(false) => match e.lookback_hours {
            Some(720) => match e.observed_invocations {
                None => {
                    Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
                }
                Some(invocations) if !idle_observation_is_idle(invocations, true) => {
                    Classification::NotEligible
                }
                Some(_) => priced_gate(e, rate),
            },
            _ => Classification::NotAssessed(NotAssessedReason::IncompleteScope),
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_idle_spec(e, rate)) by {
            reveal(classify_idle_spec);
            reveal(priced_gate_spec);
            reveal(checked_rate_delta_spec);
            reveal(positive_pricing_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_excess_spec(e, rate),
))]
fn classify_excess(e: LambdaEvidence, rate: i128) -> Classification {
    let result = match e.required_floor_excluded {
        None => Classification::NotAssessed(NotAssessedReason::MissingRequiredConcurrencyFloor),
        Some(true) => Classification::NotEligible,
        Some(false) => match e.lookback_hours {
            Some(720) => match (e.observed_peak_concurrency, e.provisioned_concurrency) {
                (None, _) => Classification::NotAssessed(NotAssessedReason::MissingPeakObservation),
                (Some(_), None) => {
                    Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
                }
                (Some(peak), Some(provisioned)) => {
                    if excess_capacity_is_reducible(peak, provisioned, true, true) {
                        priced_gate(e, rate)
                    } else {
                        Classification::NotEligible
                    }
                }
            },
            _ => Classification::NotAssessed(NotAssessedReason::IncompleteScope),
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_excess_spec(e, rate)) by {
            reveal(classify_excess_spec);
            reveal(priced_gate_spec);
            reveal(checked_rate_delta_spec);
            reveal(positive_pricing_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == classify_bound_spec(check, e, policy, rate, resource_digest),
    result.1 == (e.deployed_resource_digest == Some(resource_digest)),
    e.deployed_resource_digest != Some(resource_digest)
        && matches!(classify_spec(check, e, policy, rate), Classification::Priced { .. })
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
    if !deployed_identity_matches && matches!(classification, Classification::Priced { .. }) {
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
                )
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
#[cfg_attr(not(inventory_verus), allow(unused_variables))]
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
    if e.deployed_resource_digest.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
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
    if e.provisioned_concurrency.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel);
    }
    if e.lookback_hours.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                == classify_spec(check, e, policy, rate)) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    }
    let resolved = match resolved_rate(rate) {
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
        CheckId::IdleProvisionedConcurrency => classify_idle(e, resolved),
        CheckId::ExcessProvisionedConcurrency => classify_excess(e, resolved),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, e, policy, rate)) by {
        reveal(classify_spec);
        reveal(classify_idle_spec);
        reveal(classify_excess_spec);
        reveal(rate_invalid_spec);
        reveal(resolved_rate_spec);
        reveal(priced_gate_spec);
        reveal(checked_rate_delta_spec);
        reveal(positive_pricing_classification_spec);
        }
    }
    result
}
