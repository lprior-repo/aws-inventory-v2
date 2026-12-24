#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleEndpoint,
    OversizedInferenceMinimum,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::IdleEndpoint => "ml.idle_sagemaker_endpoint"@,
            CheckId::OversizedInferenceMinimum => "ml.oversized_inference_minimum"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IdleEndpoint => "ml.idle_sagemaker_endpoint",
            Self::OversizedInferenceMinimum => "ml.oversized_inference_minimum",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            Self::IdleEndpoint => b"ml.idle_sagemaker_endpoint",
            Self::OversizedInferenceMinimum => b"ml.oversized_inference_minimum",
        }
    }
}

pub const ELIGIBLE_KIND: &str = "AWS::SageMaker::Endpoint";
pub const OBSERVATION_DAYS: usize = 30;
pub const HOURS_PER_DAY: i128 = 24;
pub const ELIGIBLE_SERVICE_CODE: &str = "AmazonSageMaker";

/// Digest of the region and service code a quote was priced under.
pub(super) fn pricing_scope_digest(region: &str, service_code: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wml01-pricing-scope/v1\0");
    hasher.update(region.as_bytes());
    hasher.update(b"\0");
    hasher.update(service_code.as_bytes());
    *hasher.finalize().as_bytes()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalSource {
    SageMakerEndpointConfiguration,
    CloudWatchDailyInvocations,
    CloudWatchDailyP95Concurrency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointEvidence {
    pub deployed_digest: Option<[u8; 32]>,
    pub period: Option<u64>,
    pub evidence_reference: Option<[u8; 32]>,
    pub finding_id: Option<[u8; 32]>,
    pub kind: &'static str,
    pub source: Option<SignalSource>,
    pub daily_invocations: Option<[Option<i128>; OBSERVATION_DAYS]>,
    pub daily_p95_concurrent_requests: Option<[Option<i128>; OBSERVATION_DAYS]>,
    pub configured_min_replicas: Option<u64>,
    pub instance_type_digest: Option<[u8; 32]>,
    pub standby_owner: Option<bool>,
    pub production_or_scheduled: Option<bool>,
    pub excluded_capacity_floor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuoteBinding {
    pub resource_digest: [u8; 32],
    pub finding_id: [u8; 32],
    pub evidence_reference: [u8; 32],
    pub period: u64,
    pub instance_type_digest: [u8; 32],
    pub baseline_replicas: u64,
    pub alternative_replicas: u64,
    pub replica_hours: i128,
}

impl QuoteBinding {
    pub fn new(
        resource_digest: [u8; 32],
        finding_id: [u8; 32],
        evidence_reference: [u8; 32],
        period: u64,
        instance_type_digest: [u8; 32],
        baseline_replicas: u64,
        alternative_replicas: u64,
    ) -> Option<Self> {
        let observation_days = i128::try_from(OBSERVATION_DAYS).ok()?;
        let replica_hours = i128::from(baseline_replicas.checked_sub(alternative_replicas)?)
            .checked_mul(observation_days)?
            .checked_mul(HOURS_PER_DAY)?;
        Some(Self {
            resource_digest,
            finding_id,
            evidence_reference,
            period,
            instance_type_digest,
            baseline_replicas,
            alternative_replicas,
            replica_hours,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateQuote {
    pub(super) baseline_usd_micros: Option<i128>,
    pub(super) alternative_usd_micros: Option<i128>,
    pub(super) period_days: Option<usize>,
    pub(super) binding: Option<QuoteBinding>,
    pub(super) pricing_scope: Option<[u8; 32]>,
}

impl RateQuote {
    pub const fn unbound(
        baseline_usd_micros: Option<i128>,
        alternative_usd_micros: Option<i128>,
    ) -> Self {
        Self {
            baseline_usd_micros,
            alternative_usd_micros,
            period_days: None,
            binding: None,
            pricing_scope: None,
        }
    }

    pub(super) fn paired(
        binding: QuoteBinding,
        baseline_usd_micros: i128,
        alternative_usd_micros: i128,
        pricing_scope: [u8; 32],
    ) -> Self {
        Self {
            baseline_usd_micros: Some(baseline_usd_micros),
            alternative_usd_micros: Some(alternative_usd_micros),
            period_days: Some(OBSERVATION_DAYS),
            binding: Some(binding),
            pricing_scope: Some(pricing_scope),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeployedEndpoint,
    MissingPeriod,
    MissingEvidenceReference,
    MissingEndpointKind,
    MissingObservation,
    MissingStandbyOwnership,
    MissingConfiguredMinimum,
    MissingInstanceType,
    MissingEndpointEligibility,
    MissingPairedQuote,
    InvalidQuantity,
    ArithmeticOverflow,
    MissingQuoteBinding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings_micros: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub fn daily_invocations_are_complete_and_zero(
    samples: &[Option<i128>; OBSERVATION_DAYS],
) -> Option<bool> {
    let mut has_invocation = false;
    for sample in samples {
        let value = (*sample)?;
        if value < 0 {
            return None;
        }
        has_invocation |= value > 0;
    }
    Some(!has_invocation)
}

pub fn complete_daily_p95(samples: &[Option<i128>; OBSERVATION_DAYS]) -> Option<i128> {
    let mut values = [0i128; OBSERVATION_DAYS];
    for (index, sample) in samples.iter().enumerate() {
        let value = (*sample)?;
        if value < 0 {
            return None;
        }
        let slot = values.get_mut(index)?;
        *slot = value;
    }
    values.sort_unstable();
    let rank = OBSERVATION_DAYS
        .checked_mul(95)?
        .checked_add(99)?
        .checked_div(100)?;
    values.get(rank.checked_sub(1)?).copied()
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(p95_concurrent_requests: i128[@p]) -> Option<u64[(p * 5 + 3) / 4]>[0 <= p && p <= 14_757_395_258_967_641_292]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    result => ensures
        result.is_some() == (
            p95_concurrent_requests >= 0
            && p95_concurrent_requests <= 14_757_395_258_967_641_292
        ),
        result.is_some() ==> result->Some_0 as int ==
            (5 * (p95_concurrent_requests as int) + 3) / 4,
))]
#[allow(clippy::as_conversions, clippy::arithmetic_side_effects)]
pub fn required_minimum_replicas(p95_concurrent_requests: i128) -> Option<u64> {
    if p95_concurrent_requests < 0 || p95_concurrent_requests > 14_757_395_258_967_641_292 {
        return None;
    }
    let p95 = p95_concurrent_requests as u64;
    let quotient = p95 / 4;
    let remainder = match p95 % 4 {
        0 => 0,
        1 => 2,
        2 => 3,
        _ => 4,
    };
    Some(quotient * 5 + remainder)
}

#[cfg(test)]
mod arithmetic_boundary_tests {
    use super::required_minimum_replicas;

    #[test]
    fn accepts_largest_p95_whose_required_minimum_fits_u64() {
        assert_eq!(
            required_minimum_replicas(14_757_395_258_967_641_292),
            Some(u64::MAX),
        );
        assert_eq!(required_minimum_replicas(14_757_395_258_967_641_293), None,);
    }
}

fn paired_delta(
    quote: RateQuote,
    baseline: u64,
    alternative: u64,
) -> Result<i128, NotAssessedReason> {
    let binding = quote
        .binding
        .ok_or(NotAssessedReason::MissingQuoteBinding)?;
    if binding.baseline_replicas != baseline || binding.alternative_replicas != alternative {
        return Err(NotAssessedReason::MissingQuoteBinding);
    }
    let observation_days =
        i128::try_from(OBSERVATION_DAYS).map_err(|_| NotAssessedReason::ArithmeticOverflow)?;
    let expected_replica_hours = i128::from(
        baseline
            .checked_sub(alternative)
            .ok_or(NotAssessedReason::InvalidQuantity)?,
    )
    .checked_mul(observation_days)
    .and_then(|days| days.checked_mul(HOURS_PER_DAY))
    .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    if binding.replica_hours != expected_replica_hours {
        return Err(NotAssessedReason::MissingQuoteBinding);
    }
    let base = quote
        .baseline_usd_micros
        .ok_or(NotAssessedReason::MissingPairedQuote)?;
    let alt = quote
        .alternative_usd_micros
        .ok_or(NotAssessedReason::MissingPairedQuote)?;
    if base < 0 || alt < 0 || alt > base {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    base.checked_sub(alt)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

pub fn classify(check: CheckId, evidence: &EndpointEvidence, quote: RateQuote) -> Classification {
    if evidence.deployed_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedEndpoint);
    }
    if evidence.period.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingPeriod);
    }
    if evidence.evidence_reference.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingEvidenceReference);
    }
    if evidence.kind.is_empty() {
        return Classification::NotAssessed(NotAssessedReason::MissingEndpointKind);
    }
    if evidence.kind != ELIGIBLE_KIND || evidence.excluded_capacity_floor {
        return Classification::NotEligible;
    }
    let Some(instance_type) = evidence.instance_type_digest else {
        return Classification::NotAssessed(NotAssessedReason::MissingInstanceType);
    };
    let Some(configured) = evidence.configured_min_replicas else {
        return Classification::NotAssessed(NotAssessedReason::MissingConfiguredMinimum);
    };
    let required_source = match check {
        CheckId::IdleEndpoint => SignalSource::CloudWatchDailyInvocations,
        CheckId::OversizedInferenceMinimum => SignalSource::CloudWatchDailyP95Concurrency,
    };
    if evidence.source != Some(required_source) {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    let Some(standby_owner) = evidence.standby_owner else {
        return Classification::NotAssessed(NotAssessedReason::MissingStandbyOwnership);
    };
    if standby_owner {
        return Classification::NotEligible;
    }
    let Some(production_or_scheduled) = evidence.production_or_scheduled else {
        return Classification::NotAssessed(NotAssessedReason::MissingEndpointEligibility);
    };
    if production_or_scheduled {
        return Classification::NotEligible;
    }
    let alternative = match check {
        CheckId::IdleEndpoint => {
            let Some(samples) = evidence.daily_invocations else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            let Some(idle) = daily_invocations_are_complete_and_zero(&samples) else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            if !idle {
                return Classification::NotEligible;
            }
            0
        }
        CheckId::OversizedInferenceMinimum => {
            let Some(samples) = evidence.daily_p95_concurrent_requests else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            let Some(p95) = complete_daily_p95(&samples) else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            if p95 < 0 || p95 > 14_757_395_258_967_641_292 {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            }
            let Some(required) = required_minimum_replicas(p95) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if configured <= required {
                return Classification::NotEligible;
            }
            required
        }
    };
    if quote.binding.is_none() || quote.period_days != Some(OBSERVATION_DAYS) {
        return Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding);
    }
    let Some(binding) = quote.binding else {
        return Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding);
    };
    if binding.instance_type_digest != instance_type
        || Some(binding.resource_digest) != evidence.deployed_digest
        || Some(binding.evidence_reference) != evidence.evidence_reference
        || Some(binding.finding_id) != evidence.finding_id
        || Some(binding.period) != evidence.period
        || Some(binding.baseline_replicas) != evidence.configured_min_replicas
    {
        return Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding);
    }
    match paired_delta(quote, configured, alternative) {
        Ok(monthly_savings_micros) => Classification::Priced {
            monthly_savings_micros,
        },
        Err(reason) => Classification::NotAssessed(reason),
    }
}
