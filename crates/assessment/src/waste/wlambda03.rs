#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant},
    rate::{RateQuery, resolve_rate},
};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::waste::live_consumer::{self, format_priced_amount};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::{Region, ResourceKey};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wlambda03/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
pub(super) use flux_core::{
    checked_product_spec, checked_scaled_numerator_spec, checked_waste_numerator_spec,
    measured_delta_spec,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    LowMeasuredMemory,
    OverallocatedEphemeralStorage,
}

#[cfg_attr(inventory_verus, verus_verify)]
const METRIC_PERIOD_SECONDS: i128 = 3_600;

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == 2_592_000i128))]
    #[must_use]
    pub const fn lookback_seconds(&self) -> i128 {
        match self {
            CheckId::LowMeasuredMemory | CheckId::OverallocatedEphemeralStorage => 2_592_000,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::LowMeasuredMemory => "lambda.low_measured_memory"@,
            CheckId::OverallocatedEphemeralStorage => "lambda.overallocated_ephemeral_storage"@,
        },
    ))]
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::LowMeasuredMemory => "lambda.low_measured_memory",
            CheckId::OverallocatedEphemeralStorage => "lambda.overallocated_ephemeral_storage",
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.0@ == match self {
            CheckId::LowMeasuredMemory => "cloudwatch:Lambda+Lambda:GetFunctionConfiguration"@,
            CheckId::OverallocatedEphemeralStorage => "cloudwatch:Lambda+Lambda:GetFunctionConfiguration"@,
        },
        result.1@ == "GB-second"@,
    ))]
    #[must_use]
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::LowMeasuredMemory => (
                "cloudwatch:Lambda+Lambda:GetFunctionConfiguration",
                "GB-second",
            ),
            CheckId::OverallocatedEphemeralStorage => (
                "cloudwatch:Lambda+Lambda:GetFunctionConfiguration",
                "GB-second",
            ),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    MissingObservation,
    MissingRate,
    ArithmeticOverflow,
    MissingSubject,
    MissingEvidence,
    IncompleteLookback,
    MissingDependencyScope,
    DependencyScopeMismatch,
    MissingDurationArchitectureQuote,
    IncompleteMetricCoverage,
    ConflictingEvidence,
    InvalidPolicy,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}
impl Classification {
    #[must_use]
    pub const fn monthly_savings(self) -> Option<i128> {
        match self {
            Classification::Priced { monthly_savings } => Some(monthly_savings),
            Classification::NotAssessed(_) | Classification::NotEligible => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    pub allocated_memory_mb: i128,
    pub measured_memory_mb: i128,
    pub allocated_storage_mb: i128,
    pub measured_storage_mb: i128,
    pub billed_gb_seconds: i128,
    pub observation_seconds: i128,
    pub expected_metric_samples: u64,
    pub observed_metric_samples: u64,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRateQuote {
    pub check: CheckId,
    pub usd_scaled_units_per_gb_second: i128,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRateQuote {
    check: CheckId,
    usd_scaled_units_per_gb_second: i128,
    sku: String,
    dimensions: Vec<(String, String)>,
    dimension_code: String,
    dimension_description: String,
    region: Region,
    at: PriceInstant,
    published_on: crate::prices::p01::PriceDate,
    source_sha256: [u8; 32],
    partition: inventory_fleet_core::Partition,
    unit: String,
    currency: Currency,
    term_type: String,
    tier: u64,
    effective: crate::prices::p02::EffectiveInterval,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub quote: Option<LambdaRateQuote>,
    #[cfg(not(inventory_verus))]
    failure: Option<NotAssessedReason>,
    #[cfg(not(inventory_verus))]
    conflicting_quote: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    quote: Option<LambdaRateQuote>,
    failure: Option<NotAssessedReason>,
    conflicting_quote: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (rate > 0),
    result.is_some() ==> result->Some_0 == rate,
))]
pub(super) fn positive_supplied_rate(rate: i128) -> Option<i128> {
    if rate > 0 { Some(rate) } else { None }
}

impl LambdaRates {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub fn unpriced() -> Self {
        Self {
            quote: None,
            #[cfg(not(inventory_verus))]
            failure: None,
            #[cfg(not(inventory_verus))]
            conflicting_quote: false,
        }
    }

    #[cfg(not(inventory_verus))]
    fn pricing_failure(reason: NotAssessedReason) -> Self {
        Self {
            quote: None,
            failure: Some(reason),
            conflicting_quote: true,
        }
    }
}

#[cfg(not(inventory_verus))]
fn lambda_product_matches(index: &PriceIndex, query: RateQuery<'_>) -> bool {
    let product = index.sku(query.sku, query.dimensions);
    product.is_some_and(|offer| {
        offer
            .dimensions()
            .iter()
            .any(|(key, value)| key == "servicecode" && value == "AWSLambda")
            && offer
                .dimensions()
                .iter()
                .any(|(key, value)| key == "regionCode" && value == query.region.as_str())
    })
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    #[must_use]
    pub fn resolve(index: &PriceIndex, check: CheckId, query: RateQuery<'_>) -> Self {
        let product_is_lambda = lambda_product_matches(index, query);
        if index.region() != query.region
            || index.partition() != inventory_fleet_core::Partition::Aws
            || !product_is_lambda
            || query.currency != Currency::USD
            || query.term_type != "OnDemand"
            || query.tier != 0
            || index.source_date() != query.at.date()
        {
            return Self::unpriced();
        }
        let resolved = match resolve_rate(index, query) {
            Ok(resolved) => resolved,
            Err(crate::prices::rate::RateResolveError::Ambiguous) => {
                return Self::pricing_failure(NotAssessedReason::MissingRate);
            }
            Err(_) => return Self::unpriced(),
        };
        let rate = resolved.rate();
        let metadata = resolved.metadata();
        if resolved.offer().sku() != query.sku
            || rate.dimension_code() != query.dimension_code
            || index.region() != query.region
            || rate.term_type() != query.term_type
            || rate.amount().currency() != query.currency
            || !rate.effective_interval().contains_instant(query.at)
        {
            return Self::unpriced();
        }
        if rate.dimension_code() != query.dimension_code
            || rate.unit() != "Lambda-GB-Second"
            || rate.amount().currency() != Currency::USD
            || rate.amount().scaled_units() <= 0
            || !rate.is_untiered()
            || !metadata.applies_to().is_empty()
            || !dimension_description_matches(check, rate.description())
        {
            return Self::pricing_failure(NotAssessedReason::MissingRate);
        }
        Self {
            quote: Some(LambdaRateQuote {
                check,
                usd_scaled_units_per_gb_second: rate.amount().scaled_units(),
                sku: query.sku.to_owned(),
                dimensions: query
                    .dimensions
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
                dimension_code: query.dimension_code.to_owned(),
                dimension_description: rate.description().to_owned(),
                region: query.region.clone(),
                at: query.at,
                published_on: index.source_date(),
                source_sha256: *index.source_sha256(),
                partition: index.partition(),
                unit: rate.unit().to_owned(),
                currency: rate.amount().currency(),
                term_type: rate.term_type().to_owned(),
                tier: query.tier,
                effective: rate.effective_interval(),
            }),
            failure: None,
            conflicting_quote: false,
        }
    }

    #[must_use]
    pub fn quote(&self) -> Option<&LambdaRateQuote> {
        self.quote.as_ref()
    }
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    fn rate_for_check(&self, check: CheckId) -> Option<i128> {
        #[cfg(inventory_verus)]
        {
            match self.quote {
                None => None,
                Some(quote) => {
                    if quote.check == check {
                        Some(quote.usd_scaled_units_per_gb_second)
                    } else {
                        None
                    }
                }
            }
        }
        #[cfg(not(inventory_verus))]
        self.quote
            .as_ref()
            .filter(|quote| {
                quote.check == check
                    && quote.partition == inventory_fleet_core::Partition::Aws
                    && quote.currency == Currency::USD
                    && !quote.sku.is_empty()
                    && !quote.dimension_code.is_empty()
                    && dimension_description_matches(check, &quote.dimension_description)
                    && quote
                        .dimensions
                        .iter()
                        .any(|(key, value)| key == "servicecode" && value == "AWSLambda")
                    && quote
                        .dimensions
                        .iter()
                        .any(|(key, value)| key == "regionCode" && value == quote.region.as_str())
                    && quote
                        .dimensions
                        .iter()
                        .any(|(key, value)| key == "location" && !value.is_empty())
                    && quote.term_type == "OnDemand"
                    && quote.unit == "Lambda-GB-Second"
                    && quote.tier == 0
                    && quote.effective.contains_instant(quote.at)
                    && quote.published_on >= quote.at.date()
                    && quote.source_sha256.iter().any(|byte| *byte != 0)
                    && positive_supplied_rate(quote.usd_scaled_units_per_gb_second).is_some()
            })
            .map(|quote| quote.usd_scaled_units_per_gb_second)
    }
}

#[cfg(not(inventory_verus))]
impl LambdaRateQuote {
    read_fields! {
        const_value check: CheckId;
        borrow dimensions: &[(String, String)];
        const_value usd_scaled_units_per_gb_second: i128;
        borrow sku: &str;
        borrow dimension_code: &str;
        borrow dimension_description: &str;
        borrow region: &Region;
        const_value at: PriceInstant;
        const_value published_on: crate::prices::p01::PriceDate;
        const_borrow source_sha256: &[u8; 32];
        const_value partition: inventory_fleet_core::Partition;
        borrow unit: &str;
        const_value currency: Currency;
        borrow term_type: &str;
        const_value tier: u64;
    }
    #[must_use]
    pub const fn effective_interval(&self) -> crate::prices::p02::EffectiveInterval {
        self.effective
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    e.observation_seconds > 0
        && e.observation_seconds < 2_592_000
        ==> result == Classification::NotAssessed(NotAssessedReason::IncompleteLookback),
    check == CheckId::LowMeasuredMemory
        && e.allocated_memory_mb == 1_024
        && e.measured_memory_mb == 256
        && e.billed_gb_seconds == 200
        && e.observation_seconds == 2_592_000
        && e.expected_metric_samples == 720
        && e.observed_metric_samples == 720
        && rates.quote.is_some()
        && rates.quote->Some_0.check == CheckId::LowMeasuredMemory
        && rates.quote->Some_0.usd_scaled_units_per_gb_second == 10_000
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote),
    check == CheckId::OverallocatedEphemeralStorage
        && e.allocated_storage_mb == 10_240
        && e.measured_storage_mb == 2_560
        && e.billed_gb_seconds == 200
        && e.observation_seconds == 2_592_000
        && e.expected_metric_samples == 720
        && e.observed_metric_samples == 720
        && rates.quote.is_some()
        && rates.quote->Some_0.check == CheckId::OverallocatedEphemeralStorage
        && rates.quote->Some_0.usd_scaled_units_per_gb_second == 10_000
        ==> result == (Classification::Priced { monthly_savings: 150 }),
    check == CheckId::OverallocatedEphemeralStorage
        && e.allocated_storage_mb == 10_240
        && e.measured_storage_mb == 2_560
        && e.billed_gb_seconds == 200
        && e.observation_seconds == 2_592_000
        && e.expected_metric_samples == 720
        && e.observed_metric_samples == 719
        ==> result == Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage),
))]
#[must_use]
pub fn classify_with_policy_lookback(
    check: CheckId,
    e: LambdaEvidence,
    rates: LambdaRates,
) -> Classification {
    if e.observation_seconds <= 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if !flux_core::lookback_is_complete(e.observation_seconds, check.lookback_seconds()) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    let required_samples =
        flux_core::required_sample_count(check.lookback_seconds(), METRIC_PERIOD_SECONDS);
    if !flux_core::metric_samples_complete(
        i128::from(e.expected_metric_samples),
        i128::from(e.observed_metric_samples),
        required_samples,
    ) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage);
    }
    classify(check, e, rates)
}

#[cfg(not(inventory_verus))]
fn storage_rate_overflows(
    check: CheckId,
    e: &LambdaEvidence,
    rates: &LambdaRates,
    excess: i128,
) -> bool {
    if !matches!(check, CheckId::OverallocatedEphemeralStorage) {
        return false;
    }
    let Some(rate) = rates.rate_for_check(check) else {
        return false;
    };
    let Some(numerator) = e.billed_gb_seconds.checked_mul(excess) else {
        return true;
    };
    numerator.checked_mul(rate).is_none()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    check == CheckId::LowMeasuredMemory
        && e.allocated_memory_mb == 1_024
        && e.measured_memory_mb == 256
        && e.billed_gb_seconds == 200
        && e.observation_seconds == 2_592_000
        && e.expected_metric_samples == 720
        && e.observed_metric_samples == 720
        && rates.quote.is_some()
        && rates.quote->Some_0.check == CheckId::LowMeasuredMemory
        && rates.quote->Some_0.usd_scaled_units_per_gb_second == 10_000
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote),
    check == CheckId::OverallocatedEphemeralStorage
        && e.allocated_storage_mb == 10_240
        && e.measured_storage_mb == 2_560
        && e.billed_gb_seconds == 200
        && e.observation_seconds == 2_592_000
        && e.expected_metric_samples == 720
        && e.observed_metric_samples == 720
        && rates.quote.is_some()
        && rates.quote->Some_0.check == CheckId::OverallocatedEphemeralStorage
        && rates.quote->Some_0.usd_scaled_units_per_gb_second == 10_000
        ==> result == (Classification::Priced { monthly_savings: 150 }),
    check == CheckId::OverallocatedEphemeralStorage
        && e.allocated_storage_mb == 10_240
        && e.measured_storage_mb == 2_560
        && e.billed_gb_seconds == 200
        && e.observation_seconds == 2_592_000
        && e.expected_metric_samples == 720
        && e.observed_metric_samples == 719
        ==> result == Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage),
))]
#[must_use]
pub fn classify(check: CheckId, e: LambdaEvidence, rates: LambdaRates) -> Classification {
    let (allocated, measured) = match check {
        CheckId::LowMeasuredMemory => (e.allocated_memory_mb, e.measured_memory_mb),
        CheckId::OverallocatedEphemeralStorage => (e.allocated_storage_mb, e.measured_storage_mb),
    };
    if !flux_core::observation_is_admissible(e.observation_seconds) {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if e.observation_seconds < 2_592_000 {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    let required_samples =
        flux_core::required_sample_count(check.lookback_seconds(), METRIC_PERIOD_SECONDS);
    if !flux_core::metric_samples_complete(
        i128::from(e.expected_metric_samples),
        i128::from(e.observed_metric_samples),
        required_samples,
    ) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage);
    }
    if !flux_core::quantities_admissible(allocated, measured, e.billed_gb_seconds) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(excess) = allocated.checked_sub(measured) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    #[cfg(inventory_verus)]
    proof! {
        if check == CheckId::LowMeasuredMemory
            && e.allocated_memory_mb == 1_024
            && e.measured_memory_mb == 256
            && e.billed_gb_seconds == 200
        {
            assert(allocated == 1_024);
            assert(excess == 768);
            assert(allocated.checked_mul(10_000).is_some());
            assert(e.billed_gb_seconds.checked_mul(excess).is_some());
        }
        if check == CheckId::OverallocatedEphemeralStorage
            && e.allocated_storage_mb == 10_240
            && e.measured_storage_mb == 2_560
            && e.billed_gb_seconds == 200
        {
            assert(allocated == 10_240);
            assert(excess == 7_680);
            assert(allocated.checked_mul(10_000).is_some());
            assert(e.billed_gb_seconds.checked_mul(excess).is_some());
            assert(check != CheckId::LowMeasuredMemory);
            assert(measured <= allocated / 4);
        }
    }
    if allocated.checked_mul(10_000).is_none() || e.billed_gb_seconds.checked_mul(excess).is_none()
    {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    }
    if !flux_core::lookback_is_complete(e.observation_seconds, check.lookback_seconds()) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    #[cfg(not(inventory_verus))]
    if storage_rate_overflows(check, &e, &rates, excess) {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    }
    let signal_matches = measured <= allocated / 4;
    if !signal_matches {
        return Classification::NotEligible;
    }
    if matches!(check, CheckId::LowMeasuredMemory) {
        return Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote);
    }
    #[cfg(not(inventory_verus))]
    if let Some(reason) = rates.failure {
        return Classification::NotAssessed(reason);
    }
    #[cfg(not(inventory_verus))]
    let rate = match rates.rate_for_check(check) {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
    };
    #[cfg(inventory_verus)]
    let rate = match (rates.quote, check) {
        (
            Some(LambdaRateQuote {
                check: CheckId::LowMeasuredMemory,
                usd_scaled_units_per_gb_second,
            }),
            CheckId::LowMeasuredMemory,
        ) => match positive_supplied_rate(usd_scaled_units_per_gb_second) {
            Some(rate) => rate,
            None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        },
        (
            Some(LambdaRateQuote {
                check: CheckId::OverallocatedEphemeralStorage,
                usd_scaled_units_per_gb_second,
            }),
            CheckId::OverallocatedEphemeralStorage,
        ) => match positive_supplied_rate(usd_scaled_units_per_gb_second) {
            Some(rate) => rate,
            None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        },
        _ => {
            return Classification::NotAssessed(match check {
                CheckId::LowMeasuredMemory => NotAssessedReason::MissingDurationArchitectureQuote,
                CheckId::OverallocatedEphemeralStorage => NotAssessedReason::MissingRate,
            });
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(flux_core::measured_delta_spec);
        reveal(flux_core::checked_product_spec);
        reveal(flux_core::checked_waste_numerator_spec);
        reveal(flux_core::checked_scaled_numerator_spec);
    }
    #[cfg(inventory_verus)]
    proof! {
        if check == CheckId::OverallocatedEphemeralStorage
            && e.allocated_storage_mb == 10_240
            && e.measured_storage_mb == 2_560
            && e.billed_gb_seconds == 200
            && rates.quote.is_some()
            && rates.quote->Some_0.usd_scaled_units_per_gb_second == 10_000
        {
            assert(allocated == 10_240);
            assert(measured == 2_560);
            assert(rate == 10_000);
            assert(flux_core::measured_delta_spec(200, 10_240, 2_560, 10_000) == Some(150i128)) by (compute);
        }
    }
    let savings_result = flux_core::measured_delta(allocated, measured, e.billed_gb_seconds, rate);
    #[cfg(inventory_verus)]
    proof! {
        if check == CheckId::OverallocatedEphemeralStorage
            && e.allocated_storage_mb == 10_240
            && e.measured_storage_mb == 2_560
            && e.billed_gb_seconds == 200
            && rate == 10_000
        {
            assert(savings_result == Some(150i128));
        }
    }
    let Some(savings) = savings_result else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    #[cfg(inventory_verus)]
    proof! {
        if check == CheckId::OverallocatedEphemeralStorage
            && e.allocated_storage_mb == 10_240
            && e.measured_storage_mb == 2_560
            && e.billed_gb_seconds == 200
            && rate == 10_000
        {
            assert(savings == 150);
        }
    }
    if savings <= 0 {
        return Classification::NotEligible;
    }

    Classification::Priced {
        monthly_savings: savings,
    }
}

#[cfg(not(inventory_verus))]
fn dimension_description_matches(check: CheckId, description: &str) -> bool {
    let has_word = |expected: &str| {
        description
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case(expected))
    };
    match check {
        CheckId::LowMeasuredMemory => {
            has_word("compute") && !has_word("ephemeral") && !has_word("storage")
        }
        CheckId::OverallocatedEphemeralStorage => {
            has_word("ephemeral") && has_word("storage") && !has_word("compute")
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn select_priced<I>(inputs: I) -> LambdaAssessment
where
    I: IntoIterator<Item = LambdaInput>,
{
    assess_lambda(inputs)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaKind {
    Function,
    Other,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    MemoryGbSecond,
    EphemeralStorageGbSecond,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub check: CheckId,
    pub eligible_kind: LambdaKind,
    pub aws_source: &'static str,
    pub allocated_unit: &'static str,
    pub measured_unit: &'static str,
    pub billing_unit: &'static str,
    pub savings_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub lookback_seconds: i128,
    pub required_dependency_scope: DependencyScope,
    pub required_price_dimension_evidence: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
const LOW_MEASURED_MEMORY_POLICY: LambdaPolicy = LambdaPolicy {
    check: CheckId::LowMeasuredMemory,
    eligible_kind: LambdaKind::Function,
    aws_source: "AWS Lambda GetFunctionConfiguration + CloudWatch Lambda metrics",
    allocated_unit: "MB",
    measured_unit: "MB",
    billing_unit: "GB-second",
    savings_unit: "USD micros/month",
    evidenced_signal: "complete 30-day p99 memory peak is at most the configured allocation threshold",
    lookback_seconds: CheckId::LowMeasuredMemory.lookback_seconds(),
    required_dependency_scope: DependencyScope::MemoryGbSecond,
    required_price_dimension_evidence: "price dimension description contains compute and not ephemeral storage",
    exclusions: "non-Function kinds, protected or retained functions, headroom and temporary-file peaks, triggers, aliases, event sources, schedules, required concurrency, and untraced dependencies",
    remediation: "right-size memory toward the evidenced peak; do not delete the function",
};

#[cfg(not(inventory_verus))]
const OVERALLOCATED_EPHEMERAL_STORAGE_POLICY: LambdaPolicy = LambdaPolicy {
    check: CheckId::OverallocatedEphemeralStorage,
    eligible_kind: LambdaKind::Function,
    aws_source: "AWS Lambda GetFunctionConfiguration + CloudWatch Lambda metrics",
    allocated_unit: "MB",
    measured_unit: "MB",
    billing_unit: "GB-second",
    savings_unit: "USD micros/month",
    evidenced_signal: "complete 30-day p99 ephemeral storage use is at most the configured allocation threshold",
    lookback_seconds: CheckId::LowMeasuredMemory.lookback_seconds(),
    required_dependency_scope: DependencyScope::EphemeralStorageGbSecond,
    required_price_dimension_evidence: "price dimension description contains ephemeral and storage and not compute",
    exclusions: "non-Function kinds, protected or retained functions, headroom and temporary-file peaks, triggers, aliases, event sources, schedules, required concurrency, and untraced dependencies",
    remediation: "right-size ephemeral storage toward the evidenced peak; retain required /tmp data",
};

#[cfg(not(inventory_verus))]
pub const LAMBDA_POLICIES: [LambdaPolicy; 2] = [
    LOW_MEASURED_MEMORY_POLICY,
    OVERALLOCATED_EPHEMERAL_STORAGE_POLICY,
];

#[cfg(not(inventory_verus))]
impl CheckId {
    #[must_use]
    pub const fn policy(&self) -> &'static LambdaPolicy {
        match self {
            CheckId::LowMeasuredMemory => &LOW_MEASURED_MEMORY_POLICY,
            CheckId::OverallocatedEphemeralStorage => &OVERALLOCATED_EPHEMERAL_STORAGE_POLICY,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaObservation {
    pub allocated_memory_mb: Option<i128>,
    pub measured_memory_mb: Option<i128>,
    pub allocated_storage_mb: Option<i128>,
    pub measured_storage_mb: Option<i128>,
    pub billed_gb_seconds: Option<i128>,
    pub observation_seconds: Option<i128>,
    pub expected_metric_samples: Option<u64>,
    pub observed_metric_samples: Option<u64>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
live_consumer::impl_binding_matches!(LambdaBinding);

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub subject: String,
    pub binding: Option<LambdaBinding>,
    pub check: CheckId,
    pub kind: LambdaKind,
    pub evidence: LambdaObservation,
    pub rates: LambdaRates,
    pub dependency_scope: Option<DependencyScope>,
    pub retained: bool,
    pub protected: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    input: LambdaInput,
    classification: Classification,
    conflict: bool,
    blocked: bool,
    not_assessed: Option<NotAssessedReason>,
}

#[cfg(not(inventory_verus))]
impl LambdaResult {
    read_fields! {
        borrow input: &LambdaInput;
        value classification: Classification;
    }

    #[must_use]
    pub fn monthly_savings(&self) -> Option<i128> {
        self.classification.monthly_savings()
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
}

#[cfg(not(inventory_verus))]
fn cleanup_excluded(input: &LambdaInput, _policy: &LambdaPolicy) -> bool {
    input.protected
}

#[cfg(not(inventory_verus))]
impl LambdaAssessment {
    #[must_use]
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }

    pub fn recommendations(&self) -> impl Iterator<Item = &LambdaResult> {
        self.items.iter().filter(|item| {
            !cleanup_excluded(item.input(), item.input().check.policy())
                && item.classification
                    != Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
                && item.classification
                    != Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
                && matches!(
                    item.classification,
                    Classification::Priced { .. } | Classification::NotAssessed(_)
                )
        })
    }

    pub fn publication(&self) -> impl Iterator<Item = &LambdaResult> {
        self.items
            .iter()
            .filter(|item| matches!(item.classification, Classification::Priced { .. }))
    }
}

#[cfg(not(inventory_verus))]
fn unused_dimension(value: &Option<i128>) -> i128 {
    (*value).unwrap_or_default()
}

#[cfg(not(inventory_verus))]
fn complete_metric_samples(
    check: CheckId,
    observation: &LambdaObservation,
) -> Result<(u64, u64), NotAssessedReason> {
    let metric_samples_complete = matches!(
        (
            observation.expected_metric_samples,
            observation.observed_metric_samples,
            observation.observation_seconds,
        ),
        (Some(expected), Some(observed), Some(seconds))
            if seconds > 0
                && flux_core::metric_samples_complete(
                    i128::from(expected),
                    i128::from(observed),
                    flux_core::required_sample_count(check.lookback_seconds(), METRIC_PERIOD_SECONDS),
                )
    );
    if !metric_samples_complete {
        return Err(NotAssessedReason::IncompleteMetricCoverage);
    }
    let expected_metric_samples = observation
        .expected_metric_samples
        .ok_or(NotAssessedReason::IncompleteMetricCoverage)?;
    let observed_metric_samples = observation
        .observed_metric_samples
        .ok_or(NotAssessedReason::IncompleteMetricCoverage)?;
    Ok((expected_metric_samples, observed_metric_samples))
}

#[cfg(not(inventory_verus))]
fn complete_evidence(
    check: CheckId,
    observation: &LambdaObservation,
) -> Result<LambdaEvidence, NotAssessedReason> {
    let (allocated, measured) = match check {
        CheckId::LowMeasuredMemory => (
            observation.allocated_memory_mb,
            observation.measured_memory_mb,
        ),
        CheckId::OverallocatedEphemeralStorage => (
            observation.allocated_storage_mb,
            observation.measured_storage_mb,
        ),
    };
    let allocated_present = allocated.is_some();
    let measured_present = measured.is_some();
    let billed_present = observation.billed_gb_seconds.is_some();
    let required_evidence_present = match check {
        CheckId::LowMeasuredMemory | CheckId::OverallocatedEphemeralStorage => {
            flux_core::required_evidence_present(
                allocated_present,
                measured_present,
                billed_present,
            )
        }
    };
    if !required_evidence_present {
        return Err(NotAssessedReason::MissingEvidence);
    }
    let resolved_allocated = allocated.ok_or(NotAssessedReason::MissingEvidence)?;
    let resolved_measured = measured.ok_or(NotAssessedReason::MissingEvidence)?;
    let billed_gb_seconds = observation
        .billed_gb_seconds
        .ok_or(NotAssessedReason::MissingEvidence)?;
    let observation_seconds = observation
        .observation_seconds
        .ok_or(NotAssessedReason::MissingObservation)?;
    let (expected_metric_samples, observed_metric_samples) =
        complete_metric_samples(check, observation)?;
    Ok(LambdaEvidence {
        allocated_memory_mb: match check {
            CheckId::LowMeasuredMemory => resolved_allocated,
            CheckId::OverallocatedEphemeralStorage => {
                unused_dimension(&observation.allocated_memory_mb)
            }
        },
        measured_memory_mb: match check {
            CheckId::LowMeasuredMemory => resolved_measured,
            CheckId::OverallocatedEphemeralStorage => {
                unused_dimension(&observation.measured_memory_mb)
            }
        },
        allocated_storage_mb: match check {
            CheckId::LowMeasuredMemory => unused_dimension(&observation.allocated_storage_mb),
            CheckId::OverallocatedEphemeralStorage => resolved_allocated,
        },
        measured_storage_mb: match check {
            CheckId::LowMeasuredMemory => unused_dimension(&observation.measured_storage_mb),
            CheckId::OverallocatedEphemeralStorage => resolved_measured,
        },
        billed_gb_seconds,
        observation_seconds,
        expected_metric_samples,
        observed_metric_samples,
    })
}

#[cfg(not(inventory_verus))]
fn classify_input(input: &LambdaInput) -> Classification {
    let policy = input.check.policy();
    if input.subject.is_empty() {
        return Classification::NotAssessed(NotAssessedReason::MissingSubject);
    }
    if input.kind != policy.eligible_kind {
        return Classification::NotEligible;
    }
    if policy.lookback_seconds <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if input.protected || input.retained {
        return Classification::NotEligible;
    }
    if cleanup_excluded(input, policy) {
        return Classification::NotEligible;
    }
    let evidence = match complete_evidence(input.check, &input.evidence) {
        Ok(evidence) => evidence,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    if input.dependency_scope.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if input.dependency_scope != Some(policy.required_dependency_scope) {
        return Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch);
    }
    if evidence.observation_seconds <= 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if !flux_core::lookback_is_complete(evidence.observation_seconds, policy.lookback_seconds) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    classify_with_policy_lookback(input.check, evidence, input.rates.clone())
}

#[cfg(not(inventory_verus))]
fn same_assessment_subject(left: &LambdaInput, right: &LambdaInput) -> bool {
    if left.subject != right.subject || left.check != right.check {
        return false;
    }
    match (&left.binding, &right.binding) {
        (Some(present_left), Some(present_right)) => {
            present_left.resource == present_right.resource
                && present_left.resource.account == present_right.resource.account
        }
        (None, None) => true,
        _ => false,
    }
}

#[cfg(not(inventory_verus))]
fn same_relevant_input(left: &LambdaInput, right: &LambdaInput) -> bool {
    let dimensions_match = match left.check {
        CheckId::LowMeasuredMemory => {
            left.evidence.allocated_memory_mb == right.evidence.allocated_memory_mb
                && left.evidence.measured_memory_mb == right.evidence.measured_memory_mb
        }
        CheckId::OverallocatedEphemeralStorage => {
            left.evidence.allocated_storage_mb == right.evidence.allocated_storage_mb
                && left.evidence.measured_storage_mb == right.evidence.measured_storage_mb
        }
    };
    dimensions_match
        && left.evidence.billed_gb_seconds == right.evidence.billed_gb_seconds
        && left.evidence.observation_seconds == right.evidence.observation_seconds
        && left.evidence.expected_metric_samples == right.evidence.expected_metric_samples
        && left.evidence.observed_metric_samples == right.evidence.observed_metric_samples
        && (left.check == CheckId::LowMeasuredMemory || left.rates == right.rates)
        && left.binding == right.binding
        && left.dependency_scope == right.dependency_scope
        && left.kind == right.kind
        && left.retained == right.retained
        && left.protected == right.protected
}

#[cfg(not(inventory_verus))]
fn adverse_reason_priority(reason: NotAssessedReason) -> Option<u8> {
    match reason {
        NotAssessedReason::MissingEvidence => Some(0),
        NotAssessedReason::MissingObservation => Some(1),
        NotAssessedReason::MissingDependencyScope => Some(2),
        NotAssessedReason::DependencyScopeMismatch => Some(3),
        NotAssessedReason::IncompleteLookback => Some(4),
        NotAssessedReason::IncompleteMetricCoverage => Some(5),
        NotAssessedReason::InvalidQuantity => Some(6),
        NotAssessedReason::InvalidPolicy => Some(7),
        NotAssessedReason::MissingRate => Some(8),
        NotAssessedReason::MissingDurationArchitectureQuote => Some(9),
        NotAssessedReason::ArithmeticOverflow => Some(10),
        NotAssessedReason::MissingSubject | NotAssessedReason::ConflictingEvidence => None,
    }
}

#[cfg(not(inventory_verus))]
fn merge_not_assessed(slot: &mut Option<NotAssessedReason>, reason: NotAssessedReason) {
    let Some(existing) = *slot else {
        *slot = Some(reason);
        return;
    };
    if existing == NotAssessedReason::ConflictingEvidence
        || reason == NotAssessedReason::ConflictingEvidence
    {
        *slot = Some(NotAssessedReason::ConflictingEvidence);
        return;
    }
    match (
        adverse_reason_priority(existing),
        adverse_reason_priority(reason),
    ) {
        (Some(existing_priority), Some(reason_priority)) => {
            if reason_priority < existing_priority {
                *slot = Some(reason);
            }
        }
        (Some(_), None) => {}
        (None, Some(_)) => *slot = Some(reason),
        (None, None) if existing == NotAssessedReason::ConflictingEvidence => {}
        (None, None)
            if existing == NotAssessedReason::MissingRate
                || existing == NotAssessedReason::MissingDurationArchitectureQuote => {}
        (None, None)
            if reason == NotAssessedReason::MissingRate
                || reason == NotAssessedReason::MissingDurationArchitectureQuote =>
        {
            *slot = Some(reason);
        }
        (None, None) if existing != reason => {
            *slot = Some(NotAssessedReason::ConflictingEvidence);
        }
        (None, None) => {}
    }
}

#[cfg(not(inventory_verus))]
fn conflict_comparable(classification: &Classification) -> bool {
    matches!(*classification, Classification::Priced { .. })
        || matches!(
            *classification,
            Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
        )
}

#[cfg(not(inventory_verus))]
fn merge_input_and_report_replacement(
    existing: &mut LambdaResult,
    input: &LambdaInput,
    classification: Classification,
) -> bool {
    let existing_comparable = conflict_comparable(&existing.classification);
    if classification != Classification::NotEligible
        && !existing.blocked
        && existing_comparable
        && conflict_comparable(&classification)
        && !same_relevant_input(&existing.input, input)
    {
        existing.conflict = true;
    }
    if classification == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence) {
        existing.conflict = true;
    }
    if classification == Classification::NotEligible {
        existing.blocked = true;
    }

    if let Classification::NotAssessed(reason) = classification {
        let prior_reason = existing.not_assessed;
        merge_not_assessed(&mut existing.not_assessed, reason);
        prior_reason != existing.not_assessed && existing.not_assessed == Some(reason)
    } else {
        classification == Classification::NotEligible
    }
}

#[cfg(not(inventory_verus))]
pub fn assess_lambda<I>(inputs: I) -> LambdaAssessment
where
    I: IntoIterator<Item = LambdaInput>,
{
    use std::hash::{BuildHasher, RandomState};
    const LINEAR_LIMIT: usize = 16;
    let mut items: Vec<LambdaResult> = Vec::new();
    let mut positions = std::collections::HashMap::new();
    let hashes = RandomState::new();
    let identity = |input: &LambdaInput| {
        hashes.hash_one((
            input.subject.as_str(),
            input.check.as_str(),
            input.binding.as_ref().map(|binding| &binding.resource),
        ))
    };
    for input in inputs {
        let classification = classify_input(&input);
        let existing = existing_position(&items, &mut positions, &input, &identity, LINEAR_LIMIT);
        if let Some(present_existing) = existing.and_then(|index| items.get_mut(index)) {
            if merge_input_and_report_replacement(present_existing, &input, classification) {
                present_existing.input = input;
                present_existing.classification = classification;
            }
            continue;
        }
        items.push(new_result(input, classification));
    }
    for item in &mut items {
        finalize_result(item);
    }
    LambdaAssessment { items }
}

#[cfg(not(inventory_verus))]
fn existing_position(
    items: &[LambdaResult],
    positions: &mut std::collections::HashMap<u64, usize>,
    input: &LambdaInput,
    identity: &impl Fn(&LambdaInput) -> u64,
    linear_limit: usize,
) -> Option<usize> {
    if items.len() < linear_limit {
        return items
            .iter()
            .position(|item| same_assessment_subject(&item.input, input));
    }
    if positions.is_empty() {
        positions.extend(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| (identity(&item.input), index)),
        );
    }
    let key = identity(input);
    match positions.get(&key).copied() {
        Some(index)
            if items
                .get(index)
                .is_some_and(|item| same_assessment_subject(&item.input, input)) =>
        {
            Some(index)
        }
        Some(_) => items
            .iter()
            .position(|item| same_assessment_subject(&item.input, input)),
        None => {
            positions.insert(key, items.len());
            None
        }
    }
}

#[cfg(not(inventory_verus))]
fn new_result(input: LambdaInput, classification: Classification) -> LambdaResult {
    let blocked = classification == Classification::NotEligible;
    let not_assessed = match classification {
        Classification::NotAssessed(reason) => Some(reason),
        Classification::Priced { .. } | Classification::NotEligible => None,
    };
    LambdaResult {
        input,
        classification,
        conflict: false,
        blocked,
        not_assessed,
    }
}

#[cfg(not(inventory_verus))]
fn finalize_result(item: &mut LambdaResult) {
    if item.blocked {
        item.classification = Classification::NotEligible;
        return;
    }
    if item.conflict {
        item.classification = Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
        return;
    }
    if let Some(reason) = item.not_assessed {
        item.classification = Classification::NotAssessed(reason);
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    check: CheckId,
    finding: FindingView<'view>,
    outcome: Classification,
}

#[cfg(not(inventory_verus))]
live_consumer::impl_savings_recommendation_accessors!(SavingsRecommendation);

#[cfg(not(inventory_verus))]
impl SavingsRecommendation<'_> {
    #[must_use]
    pub fn resource_key(&self) -> &ResourceKey {
        self.finding.resource()
    }

    #[must_use]
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        if self.check == CheckId::LowMeasuredMemory {
            return None;
        }
        match self.outcome {
            Classification::Priced { monthly_savings } if monthly_savings > 0 => {
                Some(monthly_savings)
            }
            Classification::Priced { .. }
            | Classification::NotAssessed(_)
            | Classification::NotEligible => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    let Some(binding) = result.input().binding.as_ref() else {
        return false;
    };
    binding.resource.id.as_str() == result.input().subject.as_str()
        && finding.finding().rule_id() == result.input().check.as_str().as_bytes()
        && binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding)
        && result
            .input()
            .binding
            .as_ref()
            .is_some_and(|binding| binding.matches_observation(finding))
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &LambdaResult,
) -> Option<FindingView<'view>> {
    let binding = result.input().binding.as_ref()?;
    live_consumer::unique_current_finding(view, binding.source.as_bytes(), |_, finding| {
        result_identity_matches(result, finding)
    })
    .filter(|finding| result_evidence_matches(result, finding))
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items()
        .iter()
        .filter(|result| {
            matches!(
                result.classification(),
                Classification::Priced { .. } | Classification::NotAssessed(_)
            ) && result.classification()
                != Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        })
        .filter(|result| !cleanup_excluded(result.input(), result.input().check.policy()))
        .filter(|result| {
            result.classification()
                != Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
                && result.classification()
                    != Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
        })
        .filter_map(|result| {
            Some(SavingsRecommendation {
                check: result.input().check,
                finding: finding_for_result(view, result)?,
                outcome: result.classification(),
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum LambdaReportError {
    #[error("Lambda savings input could not be validated: {0}")]
    Input(#[from] SavingsInputError),
    #[error("Lambda savings report could not be encoded: {0}")]
    Projection(#[from] SavingsProjectionError),
    #[error("unable to allocate Lambda savings report inputs")]
    Allocation,
    #[error("Lambda savings report exceeds the supported recommendation limit")]
    TooManyRecommendations,
}

#[cfg(not(inventory_verus))]
fn require_usd_currency(currency: &str) -> Result<(), SavingsInputError> {
    if currency == "USD" {
        Ok(())
    } else {
        Err(SavingsInputError::InvalidCurrency)
    }
}

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: &Classification) -> Result<Option<String>, SavingsInputError> {
    match *outcome {
        Classification::Priced { monthly_savings } => {
            live_consumer::priced_amount_text(monthly_savings).map(Some)
        }
        Classification::NotAssessed(_) | Classification::NotEligible => Ok(None),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct SavingsInputOptions<'view> {
    pub amount: Option<&'view str>,
    pub currency: &'view str,
    pub billing_period: BillingPeriod,
}

#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendation: &SavingsRecommendation<'data>,
    options: &SavingsInputOptions<'view>,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        Classification::Priced { monthly_savings } if monthly_savings <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let Some(validated) = live_consumer::validated_savings(
        live_consumer::verified_result(
            view,
            &recommendation.finding,
            assessment.items(),
            |result| {
                let binding = result.input().binding.as_ref()?;
                (result.input().check == recommendation.check
                    && result_evidence_matches(result, &recommendation.finding))
                .then_some(binding.source.as_bytes())
            },
            finding_for_result,
        )?,
        |result| result.classification(),
        &recommendation.outcome,
        |outcome: &Classification| outcome_amount_text(outcome),
        options.amount,
        |_| Ok(()),
    )?
    else {
        return Ok(None);
    };
    live_consumer::validate_savings_metadata(options.currency, options.billing_period)?;
    live_consumer::build_savings_input(validated, options.currency, options.billing_period)
        .map(Some)
}

#[cfg(not(inventory_verus))]
pub fn savings_csv(
    view: &AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
    assessment: &LambdaAssessment,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<String, LambdaReportError> {
    require_usd_currency(currency).map_err(LambdaReportError::Input)?;
    let recommendations = recommendations(view, assessment);
    if recommendations.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(LambdaReportError::TooManyRecommendations);
    }
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for recommendation in &recommendations {
        amounts.push(priced_amount_text(recommendation));
    }
    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for (recommendation, amount) in recommendations.iter().zip(&amounts) {
        if let Some(input) = savings_input(
            view,
            assessment,
            recommendation,
            &SavingsInputOptions {
                amount: amount.as_deref(),
                currency,
                billing_period,
            },
        )? {
            inputs.push(input);
        }
    }
    encode_savings_csv(view, safe_report, &inputs).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    include!("wlambda03/tests.rs");

    #[test]
    fn savings_input_validates_amount_before_currency_and_period() {
        use super::{SavingsInputOptions, priced_amount_text, savings_input};
        use crate::report::csv::savings::{BillingPeriod, SavingsInputError};

        fn verify_case(
            check: CheckId,
            subject: &str,
            evidence_byte: u8,
            assertions: impl for<'view> FnOnce(
                &crate::evidence::view::AssessmentView<'view>,
                &LambdaAssessment,
                &super::SavingsRecommendation<'view>,
            ),
        ) {
            use crate::evidence::fact::{
                AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext,
                EvidenceReference, Finding, ReasonCode,
            };
            use crate::evidence::view::{
                AssessmentView, FindingResourceBinding, ResourceCoverageEvidence,
                ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
            };
            use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

            let resource = ResourceKey {
                account: AccountId::parse("123456789012").fixture("account"),
                region: Region::parse(REGION).fixture("region"),
                kind: Kind::parse("AWS::Lambda::Function").fixture("kind"),
                id: ResourceId::parse(subject).fixture("resource ID"),
            };
            let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
                    .fixture("evidence context"),
                coverage_class: CoverageClass::Fresh,
                reason_code: ReasonCode::None,
                observed_at_ms: 1_735_689_600_000,
                confidence_permille: 1000,
                amount_basis: AmountBasis::Gross {
                    usd_micros: 10_000_000,
                },
            })
            .fixture("evidence envelope");
            let finding = Finding::new(&crate::evidence::fact::FindingInput {
                rule_id: check.as_str().as_bytes(),
                rule_version: b"1",
                subject_key: subject.as_bytes(),
                evidence_source: b"cur://lambda",
                evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
                period: 17,
                envelope,
            })
            .fixture("finding");
            let findings = [&finding];
            let coverage = [ResourceCoverageEvidence::new(
                &resource,
                Eligibility::Eligible,
                true,
                b"cur://lambda",
            )];
            let finding_resources = [FindingResourceBinding::new(&finding, &resource)];
            let source_links = [(&resource, b"cur://lambda".as_slice())];
            let mut builder = ViewBuilder::new();
            builder
                .add_section_with_finding_resources(
                    SectionInput {
                        id: "lambda-savings-order",
                        status: SectionStatus::Complete,
                        findings: &findings,
                        eligible_resources: ResourceDenominator::Known {
                            eligible: 1,
                            observed: 1,
                        },
                        default_resources: ResourceDenominator::Known {
                            eligible: 0,
                            observed: 0,
                        },
                        resource_coverage: &coverage,
                        expected_scopes: ScopeDenominator::Known { expected: 0 },
                        scope_outcomes: &[],
                        source_links: &source_links,
                        scope_explanations: &[],
                        observed_at_ms: 1_735_689_600_000,
                    },
                    &finding_resources,
                )
                .fixture("assessment section");
            let view: AssessmentView<'_> = builder.finish();
            let mut input = deployed_input(subject, check);
            input.binding = Some(LambdaBinding {
                resource: resource.clone(),
                source: "cur://lambda".to_owned(),
                stable_id: finding.stable_id(),
                evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
                period: 17,
            });
            let assessment = assess_lambda([input]);
            let projected = recommendations(&view, &assessment);
            let recommendation = projected.first().fixture("savings recommendation");
            assertions(&view, &assessment, recommendation);
        }

        verify_case(
            CheckId::OverallocatedEphemeralStorage,
            "lambda-savings-order-priced",
            51,
            |view, assessment, recommendation| {
                assert_eq!(
                    priced_amount_text(recommendation).as_deref(),
                    Some("0.000150")
                );
                assert!(matches!(
                    savings_input(
                        view,
                        assessment,
                        recommendation,
                        &SavingsInputOptions {
                            amount: Some("0.000150"),
                            currency: "USD",
                            billing_period: BillingPeriod::Monthly,
                        },
                    ),
                    Ok(Some(_))
                ));
                assert!(matches!(
                    savings_input(
                        view,
                        assessment,
                        recommendation,
                        &SavingsInputOptions {
                            amount: Some("0.000150"),
                            currency: "EUR",
                            billing_period: BillingPeriod::Annual,
                        },
                    ),
                    Err(SavingsInputError::InvalidCurrency)
                ));
                assert!(matches!(
                    savings_input(
                        view,
                        assessment,
                        recommendation,
                        &SavingsInputOptions {
                            amount: Some("0.000150"),
                            currency: "USD",
                            billing_period: BillingPeriod::Annual,
                        },
                    ),
                    Err(SavingsInputError::InvalidAmount)
                ));
                assert!(matches!(
                    savings_input(
                        view,
                        assessment,
                        recommendation,
                        &SavingsInputOptions {
                            amount: Some("0.000151"),
                            currency: "EUR",
                            billing_period: BillingPeriod::Annual,
                        },
                    ),
                    Err(SavingsInputError::InvalidAmount)
                ));
            },
        );
        verify_case(
            CheckId::LowMeasuredMemory,
            "lambda-savings-order-unpriced",
            52,
            |view, assessment, recommendation| {
                assert_eq!(priced_amount_text(recommendation), None);
                assert!(matches!(
                    savings_input(
                        view,
                        assessment,
                        recommendation,
                        &SavingsInputOptions {
                            amount: None,
                            currency: "EUR",
                            billing_period: BillingPeriod::Annual,
                        },
                    ),
                    Ok(None)
                ));
            },
        );
    }
}
