#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};
#[path = "wlambda05/flux_core.rs"]
mod flux_core;
pub use flux_core::{Classification, NotAssessedReason};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Architecture {
    X86_64,
    Arm64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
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
#[cfg_attr(inventory_verus, verus_verify)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum LambdaPriceError {
    MissingRate,
    InvalidRate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct LambdaPolicy;

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    pub const fn default_policy() -> Self {
        Self
    }
}

/// Standard duration SKUs in the AWS Price List. Lambda offers carry no
/// architecture attribute: `group` and `usagetype` name it. Provisioned
/// Concurrency and Lambda@Edge use other groups with the same unit, and the
/// free-tier SKU has an empty `regionCode`.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct DurationOffer {
    group: &'static str,
    usage_type: &'static str,
}

#[cfg(not(inventory_verus))]
const X86_DURATION: DurationOffer = DurationOffer {
    group: "AWS-Lambda-Duration",
    usage_type: "Lambda-GB-Second",
};

#[cfg(not(inventory_verus))]
const ARM_DURATION: DurationOffer = DurationOffer {
    group: "AWS-Lambda-Duration-ARM",
    usage_type: "Lambda-GB-Second-ARM",
};

/// Duration is priced in tiers of the account's monthly GB-seconds per region
/// and architecture (x86 steps at 6 and 15 billion, arm64 at 7.5 and 18.75
/// billion). The evidence covers one function, not the account total, so the
/// first tier is quoted.
#[cfg(not(inventory_verus))]
const FIRST_DURATION_TIER: u64 = 0;

#[cfg(not(inventory_verus))]
impl DurationOffer {
    fn matches(self, dimensions: &[(String, String)], region: &str) -> bool {
        let has = |name: &str, expected: &str| {
            dimensions
                .iter()
                .any(|(key, value)| key == name && value == expected)
        };
        has("servicecode", "AWSLambda")
            && has("regionCode", region)
            && has("group", self.group)
            && dimensions.iter().any(|(key, value)| {
                key == "usagetype" && regional_usage_type_matches(value, self.usage_type)
            })
    }
}

/// AWS prefixes usage types with a billing region code (`USW2-`) everywhere
/// except us-east-1.
#[cfg(not(inventory_verus))]
fn regional_usage_type_matches(offered: &str, usage_type: &str) -> bool {
    offered
        .strip_suffix(usage_type)
        .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('-'))
}

#[cfg(not(inventory_verus))]
fn is_first_tier(begin_range: &str) -> bool {
    !begin_range.is_empty() && begin_range.bytes().all(|byte| byte == b'0')
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    pub fn from_price_index(
        index: &crate::prices::p02::PriceIndex,
    ) -> Result<Self, LambdaPriceError> {
        use crate::prices::p01::Currency;
        use crate::prices::p02::PriceInstant;
        use crate::prices::rate::{RateQuery, RateResolveError, resolve_rate};

        fn duration_rate(
            index: &crate::prices::p02::PriceIndex,
            offer: DurationOffer,
        ) -> Result<Option<i128>, LambdaPriceError> {
            let mut resolved = None;
            for product in index
                .products()
                .iter()
                .filter(|product| offer.matches(product.dimensions(), index.region().as_str()))
            {
                let query_dimensions: Vec<_> = product
                    .dimensions()
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
                    .collect();
                for rate in product.rates().iter().filter(|rate| {
                    rate.unit() == "Lambda-GB-Second" && is_first_tier(rate.begin_range())
                }) {
                    let query = RateQuery {
                        region: index.region(),
                        sku: product.sku(),
                        dimensions: &query_dimensions,
                        term_type: "OnDemand",
                        dimension_code: rate.dimension_code(),
                        currency: Currency::USD,
                        at: PriceInstant::midnight(index.source_date()),
                        tier: FIRST_DURATION_TIER,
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
            Ok(resolved)
        }
        Ok(Self {
            x86_rate_per_gb_second: duration_rate(index, X86_DURATION)?,
            arm_rate_per_gb_second: duration_rate(index, ARM_DURATION)?,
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

#[cfg(inventory_verus)]
verus! {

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

pub open spec fn opt_arch_share(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0 && v <= 10_000,
        None => true,
    }
}

pub open spec fn quantities_valid(ev: FunctionEvidence) -> bool {
    opt_nonneg(ev.duration_gb_seconds) && opt_nonneg(ev.requests)
        && opt_arch_share(ev.arch_share_scaled)
}

pub open spec fn rates_valid(rates: LambdaRates) -> bool {
    opt_nonneg(rates.x86_rate_per_gb_second) && opt_nonneg(rates.arm_rate_per_gb_second)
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

pub open spec fn arch_delta_classification_spec(
    duration: i128,
    share: i128,
    x86: i128,
    arm: i128,
) -> Classification {
    if !flux_core::discount_qualified_spec(x86, arm) {
        Classification::NotEligible
    } else {
        match flux_core::checked_i128(duration as int * share as int) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(partial) => match flux_core::checked_i128(x86 as int - arm as int) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(spread) => match flux_core::checked_i128(partial as int * spread as int) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(raw) => delta_classification_spec(flux_core::truncated_micros_spec(raw as int)),
                },
            },
        }
    }
}

pub open spec fn classify_arch_result_spec(
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: Result<LambdaRates, LambdaPriceError>,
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
        match rates {
            Err(LambdaPriceError::MissingRate) => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Err(LambdaPriceError::InvalidRate) => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Ok(rates) => if !rates_valid(rates) {
                Classification::NotAssessed(NotAssessedReason::InvalidRate)
            } else {
                match (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second) {
                    (None, _) | (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    (Some(x86), Some(arm)) => arch_delta_classification_spec(
                        ev.duration_gb_seconds.unwrap_or(0),
                        ev.arch_share_scaled.unwrap_or(0),
                        x86,
                        arm,
                    ),
                }
            },
        }
    }
}

pub open spec fn classify_arch_spec(
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    classify_arch_result_spec(ev, policy, Ok(rates))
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

pub open spec fn classify_result_spec(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: Result<LambdaRates, LambdaPriceError>,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_result_spec(ev, policy, rates),
        CheckId::ExpiredTestAlias => classify_alias_spec(ev, policy),
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    classify_result_spec(check, ev, policy, Ok(rates))
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantities_valid(ev)))]
fn quantities_valid_exec(ev: FunctionEvidence) -> bool {
    let result = (match ev.duration_gb_seconds {
        Some(value) => value >= 0,
        None => true,
    }) && (match ev.requests {
        Some(value) => value >= 0,
        None => true,
    }) && (match ev.arch_share_scaled {
        Some(share) => flux_core::architecture_share_valid(share),
        None => true,
    });
    #[cfg(inventory_verus)]
    proof! {
        reveal(quantities_valid);
        reveal(opt_nonneg);
        reveal(opt_arch_share);
        assert(result == quantities_valid(ev));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == rates_valid(rates)))]
fn rates_valid_exec(rates: LambdaRates) -> bool {
    (match rates.x86_rate_per_gb_second {
        Some(value) => value >= 0,
        None => true,
    }) && (match rates.arm_rate_per_gb_second {
        Some(value) => value >= 0,
        None => true,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == arch_delta_classification_spec(duration, share, x86, arm)
))]
fn arch_delta_classification(duration: i128, share: i128, x86: i128, arm: i128) -> Classification {
    if !flux_core::discount_qualified(x86, arm) {
        return Classification::NotEligible;
    }
    match flux_core::checked_product(duration, share) {
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        Some(partial) => match flux_core::checked_difference(x86, arm) {
            None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(spread) => match flux_core::checked_product(partial, spread) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(raw) => {
                    let cost = flux_core::truncated_micros(raw);
                    if cost > 0 {
                        Classification::Priced {
                            monthly_savings: cost,
                        }
                    } else {
                        Classification::BelowThreshold { monthly_cost: cost }
                    }
                }
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_arch_result_spec(ev, _policy, rates)
))]
fn classify_arch_with_price_result(
    ev: FunctionEvidence,
    _policy: LambdaPolicy,
    rates: Result<LambdaRates, LambdaPriceError>,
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
                            } else {
                                match rates {
                                    Err(LambdaPriceError::MissingRate) => {
                                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                                    }
                                    Err(LambdaPriceError::InvalidRate) => {
                                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                    }
                                    Ok(rates) => {
                                        if !rates_valid_exec(rates) {
                                            Classification::NotAssessed(
                                                NotAssessedReason::InvalidRate,
                                            )
                                        } else {
                                            match (
                                                rates.x86_rate_per_gb_second,
                                                rates.arm_rate_per_gb_second,
                                            ) {
                                                (None, _) | (Some(_), None) => {
                                                    Classification::NotAssessed(
                                                        NotAssessedReason::MissingRate,
                                                    )
                                                }
                                                (Some(x86), Some(arm)) => {
                                                    arch_delta_classification(
                                                        duration, share, x86, arm,
                                                    )
                                                }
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_alias_spec(ev, _policy)
))]
fn classify_alias(ev: FunctionEvidence, _policy: LambdaPolicy) -> Classification {
    match (
        ev.alias_name,
        ev.alias_invocations_90d,
        ev.alias_references_complete,
        ev.alias_has_production_reference,
        ev.alias_has_event_source_mapping,
    ) {
        (
            Some(name),
            Some(invocations),
            Some(true),
            Some(has_production_reference),
            Some(has_event_source_mapping),
        ) => {
            if invocations < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if flux_core::alias_evidence_qualifies(
                alias_name_is_test_exec(&name),
                invocations,
                true,
                has_production_reference,
                has_event_source_mapping,
            ) {
                Classification::BelowThreshold { monthly_cost: 0 }
            } else {
                Classification::NotEligible
            }
        }
        _ => Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence),
    }
}

#[allow(clippy::indexing_slicing)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == alias_name_is_test_spec(*name)))]
fn alias_name_is_test_exec(name: &[u8; 128]) -> bool {
    name[0] == 116
        && name[1] == 101
        && name[2] == 115
        && name[3] == 116
        && name[4] == 45
        && name[5] != 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_result_spec(check, ev, policy, rates)
))]
fn classify_with_price_result(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: Result<LambdaRates, LambdaPriceError>,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_with_price_result(ev, policy, rates),
        CheckId::ExpiredTestAlias => classify_alias(ev, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates)
))]
pub fn classify_with_rates(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    classify_with_price_result(check, ev, policy, Ok(rates))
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
    classify_with_price_result(
        check,
        evidence,
        policy,
        LambdaRates::from_price_index(index),
    )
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
    fn only_a_present_zero_begin_range_is_the_first_tier() {
        assert!(is_first_tier("0"));
        assert!(is_first_tier("00"));
        assert!(!is_first_tier(""));
        assert!(!is_first_tier("6000000000"));
    }

    #[test]
    fn usage_type_matches_with_or_without_a_billing_region_prefix() {
        for (offered, expected) in [
            ("Lambda-GB-Second", true),
            ("USW2-Lambda-GB-Second", true),
            ("Lambda-GB-Second-ARM", false),
            ("Lambda-Edge-GB-Second", false),
            ("Lambda-Provisioned-GB-Second", false),
            ("XLambda-GB-Second", false),
        ] {
            assert_eq!(
                regional_usage_type_matches(offered, "Lambda-GB-Second"),
                expected,
                "{offered}"
            );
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
    fn expired_test_alias_name_prefix_is_exact() {
        let policy = LambdaPolicy::default_policy();
        for (name, expected) in [
            ("test-", Classification::NotEligible),
            ("tests-x", Classification::NotEligible),
            ("Test-x", Classification::NotEligible),
            ("test-x", Classification::BelowThreshold { monthly_cost: 0 }),
        ] {
            assert_eq!(
                classify_with_rates(
                    CheckId::ExpiredTestAlias,
                    alias_evidence(
                        Some(name),
                        Some(0i128),
                        Some(true),
                        Some(false),
                        Some(false)
                    ),
                    policy,
                    LambdaRates::unpriced()
                ),
                expected,
                "alias name {name:?}"
            );
        }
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
