#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};
#[path = "wlambda05/flux_core.rs"]
mod flux_core;
#[cfg(inventory_verus)]
use flux_core::classification_case;
pub use flux_core::{Classification, NotAssessedReason};

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ArchPriceDelta,
    ExpiredTestAlias,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    Arm64,
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionEvidence {
    pub architecture: Architecture,
    pub architecture_compatible: Option<bool>,
    pub duration_gb_seconds: Option<i128>,
    pub requests: Option<i128>,
    pub arch_share_scaled: Option<i128>,
    pub alias_name: Option<[u8; 128]>,
    pub alias_invocations_90d: Option<i128>,
    pub alias_references_complete: Option<bool>,
    pub alias_has_production_reference: Option<bool>,
    pub alias_has_event_source_mapping: Option<bool>,
}

/// Per-GB-second rates in USD scaled by 10^10 (`MONEY_SCALE`), kept at parsed precision until the single truncation to micro-USD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy;


pub open spec fn alias_name_is_test_spec(name: [u8; 128]) -> bool {
    name[0] == 116 && name[1] == 101 && name[2] == 115 && name[3] == 116
        && name[4] == 45 && name[5] != 0
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn compatibility_valid(ev: FunctionEvidence) -> bool {
    match ev.architecture_compatible {
        Some(_) => true,
        None => false,
    }
}

pub open spec fn quantities_valid(ev: FunctionEvidence) -> bool {
    opt_nonneg(ev.duration_gb_seconds) && opt_nonneg(ev.requests)
        && opt_arch_share(ev.arch_share_scaled)
}

pub open spec fn opt_arch_share(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0 && v <= 10_000,
        None => true,
    }
}

pub open spec fn rates_valid(rates: LambdaRates) -> bool {
    opt_nonneg(rates.x86_rate_per_gb_second) && opt_nonneg(rates.arm_rate_per_gb_second)
}
pub open spec fn discount_qualified_spec(x86: i128, arm: i128) -> bool {
    flux_core::discount_qualified_spec(x86, arm)
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantities_valid(ev)))]
fn quantities_valid_exec(ev: FunctionEvidence) -> bool {
    let result = (match ev.duration_gb_seconds { Some(value) => value >= 0, None => true })
        && (match ev.requests { Some(value) => value >= 0, None => true })
        && (match ev.arch_share_scaled { Some(value) => value >= 0 && value <= 10_000, None => true });
    assert(result == quantities_valid(ev)) by {
        reveal(quantities_valid);
        reveal(opt_nonneg);
        reveal(opt_arch_share);
    }
    result
}

pub open spec fn checked_i128(value: int) -> Option<i128> {
    if value < i128::MIN as int || value > i128::MAX as int {
        None
    } else {
        Some(value as i128)
    }
}

pub open spec fn checked_i128_product_spec(left: i128, right: i128) -> Option<i128> {
    checked_i128(left as int * right as int)
}

pub open spec fn checked_i128_difference_spec(left: i128, right: i128) -> Option<i128> {
    checked_i128(left as int - right as int)
}

pub open spec fn delta_classification_spec(cost: int) -> Classification {
    if cost < i128::MIN as int || cost > i128::MAX as int {
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    } else if cost > 0 {
        Classification::Priced { monthly_savings: cost as i128 }
    } else {
        Classification::BelowThreshold { monthly_cost: cost as i128 }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == rates_valid(rates)))]
fn rates_valid_exec(rates: LambdaRates) -> bool {
    (match rates.x86_rate_per_gb_second { Some(value) => value >= 0, None => true })
        && (match rates.arm_rate_per_gb_second { Some(value) => value >= 0, None => true })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == checked_i128_product_spec(left, right)))]
fn checked_i128_product_exec(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == checked_i128_difference_spec(left, right)))]
fn checked_i128_difference_exec(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_arch_spec(ev, policy, rates)))]
fn classify_arch_with_rates(
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match ev.architecture {
        Architecture::Arm64 => Classification::NotEligible,
        Architecture::X86_64 => match ev.architecture_compatible {
            None => Classification::NotAssessed(NotAssessedReason::MissingCompatibility),
            Some(false) => Classification::NotEligible,
            Some(true) => match ev.duration_gb_seconds {
                None => Classification::NotAssessed(NotAssessedReason::MissingDuration),
                Some(duration) => match ev.requests {
                    None => Classification::NotAssessed(NotAssessedReason::MissingRequests),
                    Some(_) => match ev.arch_share_scaled {
                        None => Classification::NotAssessed(NotAssessedReason::MissingArchShare),
                        Some(share) => {
                            if !quantities_valid_exec(ev) {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else if !rates_valid_exec(rates) {
                                Classification::NotAssessed(NotAssessedReason::InvalidRate)
                            } else {
                                match (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second) {
                                    (None, _) => Classification::NotAssessed(NotAssessedReason::MissingRate),
                                    (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingRate),
                                    (Some(x86), Some(arm)) => {
                                        if !flux_core::discount_qualified(x86, arm) {
                                            Classification::NotEligible
                                        } else {
                                            match checked_i128_product_exec(duration, share) {
                                                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                                Some(partial) => match checked_i128_difference_exec(x86, arm) {
                                                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                                    Some(spread) => match checked_i128_product_exec(partial, spread) {
                                                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                                        Some(raw) => {
                                                            let cost = flux_core::truncated_micros(raw);
                                                            if cost > 0 {
                                                                Classification::Priced { monthly_savings: cost }
                                                            } else {
                                                                Classification::BelowThreshold { monthly_cost: cost }
                                                            }
                                                        }
                                                    },
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    },
                },
            },
        },
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_spec(ev, policy, rates),
        CheckId::ExpiredTestAlias => classify_alias_spec(ev, policy),
    }
}

pub open spec fn classify_arch_spec(
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    if ev.architecture != Architecture::X86_64 {
        Classification::NotEligible
    } else if ev.architecture_compatible.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingCompatibility)
    } else if ev.architecture_compatible == Some(false) {
        Classification::NotEligible
    } else if ev.duration_gb_seconds.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDuration)
    } else if ev.requests.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingRequests)
    } else if ev.arch_share_scaled.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingArchShare)
    } else if !quantities_valid(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !rates_valid(rates) {
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    } else {
        match (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second) {
            (None, _) | (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingRate),
            (Some(x86), Some(arm)) if !flux_core::discount_qualified_spec(x86, arm) => {
                Classification::NotEligible
            }
            (Some(x86), Some(arm)) => match checked_i128_product_spec(
                ev.duration_gb_seconds.unwrap_or(0),
                ev.arch_share_scaled.unwrap_or(0),
            ) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(partial) => match checked_i128_difference_spec(x86, arm) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(spread) => match checked_i128_product_spec(partial, spread) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(delta) => delta_classification_spec(flux_core::truncated_micros_spec(delta as int)),
                    },
                },
            },
        }
    }
}

pub open spec fn classify_alias_spec(
    ev: FunctionEvidence,
    _policy: LambdaPolicy,
) -> Classification {
    if ev.alias_name.is_none()
        || ev.alias_invocations_90d.is_none()
        || ev.alias_references_complete.is_none()
        || ev.alias_has_production_reference.is_none()
        || ev.alias_has_event_source_mapping.is_none()
        || ev.alias_references_complete != Some(true)
    {
        Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence)
    } else if ev.alias_invocations_90d.unwrap_or(0) < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !(match ev.alias_name {
        Some(name) => alias_name_is_test_spec(name),
        None => false,
    }) || ev.alias_invocations_90d != Some(0i128)
        || ev.alias_has_production_reference != Some(false)
        || ev.alias_has_event_source_mapping != Some(false)
    {
        Classification::NotEligible
    } else {
        Classification::BelowThreshold { monthly_cost: 0 }
    }
}

pub open spec fn either_side(cost: i128) -> bool {
    match delta_classification_spec(cost as int) {
        Classification::Priced { monthly_savings } => monthly_savings == cost && cost > 0,
        Classification::BelowThreshold { monthly_cost } => monthly_cost == cost && cost <= 0,
        _ => false,
    }
}
#[cfg(inventory_verus)]
pub open spec fn classify_without_rates_spec(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_spec_without_rates(ev, policy),
        CheckId::ExpiredTestAlias => classify_alias_spec_without_rates(ev, policy),
    }
}


#[cfg(inventory_verus)]
    pub open spec fn classify_arch_spec_without_rates(
        ev: FunctionEvidence,
        _policy: LambdaPolicy,
    ) -> Classification {
        if ev.architecture != Architecture::X86_64 {
            Classification::NotEligible
        } else if ev.architecture_compatible.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingCompatibility)
        } else if ev.architecture_compatible == Some(false) {
            Classification::NotEligible
        } else if ev.duration_gb_seconds.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingDuration)
        } else if ev.requests.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingRequests)
        } else if ev.arch_share_scaled.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingArchShare)
        } else if !quantities_valid(ev) {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        }
    }

#[cfg(inventory_verus)]
pub open spec fn classify_alias_spec_without_rates(
    ev: FunctionEvidence,
    policy: LambdaPolicy,
) -> Classification {
    flux_core::classification_case_spec(
        false,
        false,
        false,
        false,
        false,
        false,
        false,
        true,
        ev.alias_name.is_some()
            && ev.alias_invocations_90d.is_some()
            && ev.alias_references_complete.is_some()
            && ev.alias_has_production_reference.is_some()
            && ev.alias_has_event_source_mapping.is_some(),
        ev.alias_references_complete == Some(true),
        match ev.alias_invocations_90d { Some(invocations) => invocations >= 0, None => true },
        match ev.alias_name { Some(name) => alias_name_is_test_spec(name), None => false }
            && ev.alias_invocations_90d == Some(0i128)
            && ev.alias_references_complete == Some(true)
            && ev.alias_has_production_reference == Some(false)
            && ev.alias_has_event_source_mapping == Some(false),
    )
}
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_without_rates_spec(check, ev, policy),
))]
pub fn classify(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_without_rates(ev, policy),
        CheckId::ExpiredTestAlias => classify_alias_without_rates(ev, policy),
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_arch_spec_without_rates(ev, policy)))]
fn classify_arch_without_rates(ev: FunctionEvidence, policy: LambdaPolicy) -> Classification {
    match ev.architecture {
        Architecture::Arm64 => Classification::NotEligible,
        Architecture::X86_64 => match ev.architecture_compatible {
            None => Classification::NotAssessed(NotAssessedReason::MissingCompatibility),
            Some(false) => Classification::NotEligible,
            Some(true) => match ev.duration_gb_seconds {
                None => Classification::NotAssessed(NotAssessedReason::MissingDuration),
                Some(_) => match ev.requests {
                    None => Classification::NotAssessed(NotAssessedReason::MissingRequests),
                    Some(_) => match ev.arch_share_scaled {
                        None => Classification::NotAssessed(NotAssessedReason::MissingArchShare),
                        Some(_) => {
                            if quantities_valid_exec(ev) {
                                Classification::NotAssessed(NotAssessedReason::MissingRate)
                            } else {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            }
                        }
                    },
                },
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_alias_spec_without_rates(ev, policy)))]
fn classify_alias_without_rates(ev: FunctionEvidence, policy: LambdaPolicy) -> Classification {
    let result = classification_case(
        false,
        false,
        false,
        false,
        false,
        false,
        false,
        true,
        ev.alias_name.is_some()
            && ev.alias_invocations_90d.is_some()
            && ev.alias_references_complete.is_some()
            && ev.alias_has_production_reference.is_some()
            && ev.alias_has_event_source_mapping.is_some(),
        ev.alias_references_complete == Some(true),
        match ev.alias_invocations_90d { Some(invocations) => invocations >= 0, None => true },
        match ev.alias_name { Some(name) => alias_name_is_test_exec(name), None => false }
            && ev.alias_invocations_90d == Some(0i128)
            && ev.alias_references_complete == Some(true)
            && ev.alias_has_production_reference == Some(false)
            && ev.alias_has_event_source_mapping == Some(false),
    );
    proof! {
        assert(result == classify_alias_spec_without_rates(ev, policy)) by {
            reveal(classify_alias_spec_without_rates);
        }
    }
    result
}
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == alias_name_is_test_spec(name)))]
fn alias_name_is_test_exec(name: [u8; 128]) -> bool {
    name[0] == 116
        && name[1] == 101
        && name[2] == 115
        && name[3] == 116
        && name[4] == 45
        && name[5] != 0
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ArchPriceDelta,
    ExpiredTestAlias,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ArchPriceDelta => "lambda.architecture_price_delta",
            CheckId::ExpiredTestAlias => "lambda.expired_test_aliases",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::ArchPriceDelta => ("lambda:GetFunctionConfiguration+CUR", "GB-second"),
            CheckId::ExpiredTestAlias => ("lambda:ListAliases", "alias"),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    Arm64,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionEvidence {
    pub architecture: Architecture,
    pub architecture_compatible: Option<bool>,
    pub duration_gb_seconds: Option<i128>,
    pub requests: Option<i128>,
    pub arch_share_scaled: Option<i128>,
    pub alias_name: Option<[u8; 128]>,
    pub alias_invocations_90d: Option<i128>,
    pub alias_references_complete: Option<bool>,
    pub alias_has_production_reference: Option<bool>,
    pub alias_has_event_source_mapping: Option<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy;

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    pub const fn default_policy() -> Self {
        Self
    }
}

#[cfg(not(inventory_verus))]
/// Per-GB-second rates in USD scaled by 10^10 (`MONEY_SCALE`), kept at parsed precision until the single truncation to micro-USD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaPriceError {
    MissingRate,
    InvalidRate,
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    pub fn from_price_index(
        index: &crate::prices::p02::PriceIndex,
    ) -> Result<Self, LambdaPriceError> {
        use crate::prices::p01::Currency;
        use crate::prices::p02::PriceInstant;
        use crate::prices::rate::{RateQuery, RateResolveError, resolve_rate};

        fn architecture_rate(
            index: &crate::prices::p02::PriceIndex,
            architecture: &str,
        ) -> Result<i128, LambdaPriceError> {
            let mut resolved = None;
            for product in index.products() {
                let dimensions = product.dimensions();
                let is_lambda = dimensions
                    .iter()
                    .any(|(key, value)| key == "servicecode" && value == "AWSLambda");
                let has_architecture = dimensions.iter().any(|(key, value)| {
                    (key == "processorArchitecture" || key == "architecture")
                        && value.eq_ignore_ascii_case(architecture)
                });
                let is_regional = dimensions
                    .iter()
                    .any(|(key, value)| key == "regionCode" && value == index.region().as_str());
                if !(is_lambda && has_architecture && is_regional) {
                    continue;
                }
                let query_dimensions: Vec<_> = dimensions
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
                    .collect();
                for rate in product.rates().iter().filter(|rate| {
                    rate.unit() == "Lambda-GB-Second"
                        && rate.begin_range().bytes().all(|byte| byte == b'0')
                        && rate.end_range() == "Inf"
                }) {
                    let query = RateQuery {
                        region: index.region(),
                        sku: product.sku(),
                        dimensions: &query_dimensions,
                        term_type: "OnDemand",
                        dimension_code: rate.dimension_code(),
                        currency: Currency::USD,
                        at: PriceInstant::midnight(index.source_date()),
                        tier: 0,
                    };
                    let resolved_rate = match resolve_rate(index, query) {
                        Ok(rate) if rate.metadata().applies_to().is_empty() => rate,
                        Ok(_) | Err(RateResolveError::Unpriced) => continue,
                        Err(RateResolveError::RegionMismatch | RateResolveError::Ambiguous) => {
                            return Err(LambdaPriceError::InvalidRate);
                        }
                    };
                    let rate_scaled = resolved_rate.rate().amount().scaled_units();
                    if resolved.replace(rate_scaled).is_some() {
                        return Err(LambdaPriceError::InvalidRate);
                    }
                }
            }
            resolved.ok_or(LambdaPriceError::MissingRate)
        }
        let x86_rate_per_gb_second = match architecture_rate(index, "x86_64") {
            Ok(rate) => Some(rate),
            Err(LambdaPriceError::MissingRate) => None,
            Err(error) => return Err(error),
        };
        let arm_rate_per_gb_second = match architecture_rate(index, "arm64") {
            Ok(rate) => Some(rate),
            Err(LambdaPriceError::MissingRate) => None,
            Err(error) => return Err(error),
        };
        Ok(Self {
            x86_rate_per_gb_second,
            arm_rate_per_gb_second,
        })
    }

    pub const fn unpriced() -> Self {
        Self {
            x86_rate_per_gb_second: None,
            arm_rate_per_gb_second: None,
        }
    }

    pub const fn resolved(x86: i128, arm: i128) -> Self {
        Self {
            x86_rate_per_gb_second: Some(x86),
            arm_rate_per_gb_second: Some(arm),
        }
    }
}

#[cfg(not(inventory_verus))]
fn quantities_valid_exec(ev: FunctionEvidence) -> bool {
    ev.duration_gb_seconds.is_none_or(|value| value >= 0)
        && ev.requests.is_none_or(|value| value >= 0)
        && ev
            .arch_share_scaled
            .is_none_or(flux_core::architecture_share_valid)
}

#[cfg(not(inventory_verus))]
fn rates_valid(rates: LambdaRates) -> bool {
    rates.x86_rate_per_gb_second.is_none_or(|v| v >= 0)
        && rates.arm_rate_per_gb_second.is_none_or(|v| v >= 0)
}

#[cfg(not(inventory_verus))]
fn classify_arch(ev: FunctionEvidence, policy: LambdaPolicy, rates: LambdaRates) -> Classification {
    classify_arch_with_price_result(ev, policy, Ok(rates))
}

#[cfg(not(inventory_verus))]
fn classify_arch_with_price_result(
    evidence: FunctionEvidence,
    _policy: LambdaPolicy,
    rates: Result<LambdaRates, LambdaPriceError>,
) -> Classification {
    if evidence.architecture != Architecture::X86_64 {
        return Classification::NotEligible;
    }
    let Some(compatible) = evidence.architecture_compatible else {
        return Classification::NotAssessed(NotAssessedReason::MissingCompatibility);
    };
    if !compatible {
        return Classification::NotEligible;
    }
    let Some(duration) = evidence.duration_gb_seconds else {
        return Classification::NotAssessed(NotAssessedReason::MissingDuration);
    };
    if evidence.requests.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingRequests);
    }
    let Some(share) = evidence.arch_share_scaled else {
        return Classification::NotAssessed(NotAssessedReason::MissingArchShare);
    };
    if !quantities_valid_exec(evidence) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let rates = match rates {
        Ok(rates) => rates,
        Err(LambdaPriceError::MissingRate) => {
            return Classification::NotAssessed(NotAssessedReason::MissingRate);
        }
        Err(LambdaPriceError::InvalidRate) => {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
    };
    if !rates_valid(rates) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let (Some(x86), Some(arm)) = (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second)
    else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    flux_core::arch_classification(duration, share, x86, arm)
}

#[cfg(not(inventory_verus))]
fn classify_with_price_result(
    check: CheckId,
    evidence: FunctionEvidence,
    policy: LambdaPolicy,
    rates: Result<LambdaRates, LambdaPriceError>,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_with_price_result(evidence, policy, rates),
        CheckId::ExpiredTestAlias => classify_alias(evidence, policy),
    }
}

#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    evidence: FunctionEvidence,
    policy: LambdaPolicy,
    index: &crate::prices::p02::PriceIndex,
) -> Classification {
    if check == CheckId::ExpiredTestAlias {
        return classify_alias(evidence, policy);
    }
    match LambdaRates::from_price_index(index) {
        Ok(rates) => classify_with_rates(check, evidence, policy, rates),
        Err(LambdaPriceError::MissingRate) => {
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        }
        Err(LambdaPriceError::InvalidRate) => {
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn classify_with_rates(
    check: CheckId,
    evidence: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch(evidence, policy, rates),
        CheckId::ExpiredTestAlias => classify_alias(evidence, policy),
    }
}
#[cfg(not(inventory_verus))]
fn alias_name_is_test(name: &[u8; 128]) -> bool {
    name.get(..5) == Some(b"test-") && name.get(5).is_some_and(|byte| *byte != 0)
}

#[cfg(not(inventory_verus))]
fn classify_alias(ev: FunctionEvidence, _policy: LambdaPolicy) -> Classification {
    if ev.alias_invocations_90d.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence);
    }
    let (
        Some(alias_name),
        Some(invocations),
        Some(references_complete),
        Some(has_production_reference),
        Some(has_event_source_mapping),
    ) = (
        ev.alias_name,
        ev.alias_invocations_90d,
        ev.alias_references_complete,
        ev.alias_has_production_reference,
        ev.alias_has_event_source_mapping,
    )
    else {
        return Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence);
    };
    if invocations < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !references_complete {
        return Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence);
    }
    if !flux_core::alias_evidence_qualifies(
        alias_name_is_test(&alias_name),
        invocations,
        references_complete,
        has_production_reference,
        has_event_source_mapping,
    ) {
        return Classification::NotEligible;
    }
    Classification::BelowThreshold { monthly_cost: 0 }
}

#[cfg(not(inventory_verus))]
#[path = "wlambda05/consumer.rs"]
pub mod consumer;

#[cfg(test)]
mod tests {
    use super::*;

    fn architecture_evidence(
        duration: Option<i128>,
        requests: Option<i128>,
        share: Option<i128>,
    ) -> FunctionEvidence {
        FunctionEvidence {
            architecture: Architecture::X86_64,
            architecture_compatible: Some(true),
            duration_gb_seconds: duration,
            requests,
            arch_share_scaled: share,
            alias_name: None,
            alias_invocations_90d: None,
            alias_references_complete: None,
            alias_has_production_reference: None,
            alias_has_event_source_mapping: None,
        }
    }

    fn alias_evidence(
        name: Option<&str>,
        invocations: Option<i128>,
        references_complete: Option<bool>,
        production_reference: Option<bool>,
        event_mapping: Option<bool>,
    ) -> FunctionEvidence {
        let alias_name = name.map(|name| {
            let mut bytes = [0; 128];
            bytes[..name.len()].copy_from_slice(name.as_bytes());
            bytes
        });
        FunctionEvidence {
            architecture: Architecture::Arm64,
            architecture_compatible: None,
            duration_gb_seconds: None,
            requests: None,
            arch_share_scaled: None,
            alias_name,
            alias_invocations_90d: invocations,
            alias_references_complete: references_complete,
            alias_has_production_reference: production_reference,
            alias_has_event_source_mapping: event_mapping,
        }
    }

    #[test]
    fn architecture_price_delta_requires_measured_workload_and_price() {
        let policy = LambdaPolicy::default_policy();
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                architecture_evidence(Some(200), Some(1), Some(10_000)),
                policy,
                LambdaRates::resolved(1_000_000, 900_000),
            ),
            Classification::Priced {
                monthly_savings: 2_000
            }
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                architecture_evidence(Some(10_000), Some(1), Some(10_000)),
                policy,
                LambdaRates::resolved(200_000_000, 180_000_000),
            ),
            Classification::Priced {
                monthly_savings: 20_000_000
            }
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                architecture_evidence(None, Some(1), Some(10_000)),
                policy,
                LambdaRates::resolved(200_000_000, 180_000_000),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDuration)
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                architecture_evidence(Some(10_000), Some(1), Some(10_000)),
                policy,
                LambdaRates::unpriced(),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn architecture_discount_requires_at_least_ten_percent() {
        let evidence = architecture_evidence(Some(1), Some(1), Some(10_000));
        let policy = LambdaPolicy::default_policy();
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                evidence.clone(),
                policy,
                LambdaRates::resolved(1_000_000, 910_000),
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                evidence,
                policy,
                LambdaRates::resolved(1_000_000, 900_000),
            ),
            Classification::Priced {
                monthly_savings: 10
            }
        );
    }

    #[test]
    fn architecture_discount_rejects_near_miss_and_accepts_more_than_ten_percent() {
        let evidence = architecture_evidence(Some(200), Some(1), Some(10_000));
        let policy = LambdaPolicy::default_policy();
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                evidence.clone(),
                policy,
                LambdaRates::resolved(1_000_000, 910_000),
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                evidence,
                policy,
                LambdaRates::resolved(1_000_000, 800_000),
            ),
            Classification::Priced {
                monthly_savings: 4_000
            }
        );
    }

    #[test]
    fn architecture_price_delta_truncates_to_whole_micro_usd() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(100_000, 90_000);
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                architecture_evidence(Some(1), Some(1), Some(10_000)),
                policy,
                rates,
            ),
            Classification::Priced { monthly_savings: 1 }
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                architecture_evidence(Some(1), Some(1), Some(9_999)),
                policy,
                rates,
            ),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
    }

    #[test]
    fn expired_test_alias_requires_zero_invocations_and_closed_scope() {
        let policy = LambdaPolicy::default_policy();
        let qualified = alias_evidence(
            Some("test-cleanup"),
            Some(0i128),
            Some(true),
            Some(false),
            Some(false),
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                qualified,
                policy,
                LambdaRates::unpriced()
            ),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
        for evidence in [
            alias_evidence(None, Some(0i128), Some(true), Some(false), Some(false)),
            alias_evidence(
                Some("test-cleanup"),
                None,
                Some(true),
                Some(false),
                Some(false),
            ),
            alias_evidence(
                Some("test-cleanup"),
                Some(0i128),
                None,
                Some(false),
                Some(false),
            ),
            alias_evidence(
                Some("test-cleanup"),
                Some(0i128),
                Some(false),
                Some(false),
                Some(false),
            ),
        ] {
            assert_eq!(
                classify_with_rates(
                    CheckId::ExpiredTestAlias,
                    evidence,
                    policy,
                    LambdaRates::unpriced()
                ),
                Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence)
            );
        }
        for evidence in [
            alias_evidence(
                Some("production"),
                Some(0i128),
                Some(true),
                Some(false),
                Some(false),
            ),
            alias_evidence(
                Some("test-cleanup"),
                Some(1),
                Some(true),
                Some(false),
                Some(false),
            ),
            alias_evidence(
                Some("test-cleanup"),
                Some(0i128),
                Some(true),
                Some(true),
                Some(false),
            ),
            alias_evidence(
                Some("test-cleanup"),
                Some(0i128),
                Some(true),
                Some(false),
                Some(true),
            ),
        ] {
            assert_eq!(
                classify_with_rates(
                    CheckId::ExpiredTestAlias,
                    evidence,
                    policy,
                    LambdaRates::unpriced()
                ),
                Classification::NotEligible
            );
        }
    }
}
