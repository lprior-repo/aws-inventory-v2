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
/// billion). The evidence covers one function, not the account total.
#[cfg(not(inventory_verus))]
const FIRST_DURATION_TIER: u64 = 0;

#[cfg(not(inventory_verus))]
const DURATION_UNIT: &str = "Lambda-GB-Second";

#[cfg(not(inventory_verus))]
const DURATION_TIER_SCALE: i128 = 10_000_000_000;

#[cfg(not(inventory_verus))]
const DURATION_SHARE_SCALE: i128 = 10_000;

/// The account's monthly GB-seconds in the price index's region, in whole
/// GB-seconds, supplied by the caller. `None` means the account usage for that
/// architecture is unknown.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountDurationUsage {
    pub x86_gb_seconds: Option<u64>,
    pub arm_gb_seconds: Option<u64>,
}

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
#[derive(Clone, Copy)]
struct DurationTier {
    begin: i128,
    end: Option<i128>,
    rate: i128,
}

#[cfg(not(inventory_verus))]
fn resolve_duration_tier<'a>(
    index: &'a crate::prices::p02::PriceIndex,
    sku: &str,
    query_dimensions: &[(&str, &str)],
    dimension_code: &str,
    tier: u64,
) -> Result<Option<crate::prices::rate::ResolvedRate<'a>>, LambdaPriceError> {
    use crate::prices::p01::Currency;
    use crate::prices::p02::PriceInstant;
    use crate::prices::rate::{RateQuery, RateResolveError, resolve_rate};

    let query = RateQuery {
        region: index.region(),
        sku,
        dimensions: query_dimensions,
        term_type: "OnDemand",
        dimension_code,
        currency: Currency::USD,
        at: PriceInstant::midnight(index.source_date()),
        tier,
    };
    match resolve_rate(index, query) {
        Ok(rate) if rate.metadata().applies_to().is_empty() => Ok(Some(rate)),
        Ok(_) | Err(RateResolveError::Unpriced) => Ok(None),
        Err(RateResolveError::RegionMismatch | RateResolveError::Ambiguous) => {
            Err(LambdaPriceError::InvalidRate)
        }
    }
}

#[cfg(not(inventory_verus))]
fn duration_products(
    index: &crate::prices::p02::PriceIndex,
    offer: DurationOffer,
) -> impl Iterator<Item = &crate::prices::p02::SkuOffer> {
    index
        .products()
        .iter()
        .filter(move |product| offer.matches(product.dimensions(), index.region().as_str()))
}

#[cfg(not(inventory_verus))]
fn is_duration_rate(rate: &crate::prices::p02::IndexedRate) -> bool {
    rate.unit() == DURATION_UNIT
}

#[cfg(not(inventory_verus))]
fn first_tier_duration_rate(
    index: &crate::prices::p02::PriceIndex,
    offer: DurationOffer,
) -> Result<Option<i128>, LambdaPriceError> {
    let mut resolved = None;
    for product in duration_products(index, offer) {
        let query_dimensions: Vec<_> = product
            .dimensions()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        for rate in product
            .rates()
            .iter()
            .filter(|rate| is_duration_rate(rate) && is_first_tier(rate.begin_range()))
        {
            let Some(resolved_rate) = resolve_duration_tier(
                index,
                product.sku(),
                &query_dimensions,
                rate.dimension_code(),
                FIRST_DURATION_TIER,
            )?
            else {
                continue;
            };
            let rate_scaled = resolved_rate.rate().amount().scaled_units();
            if resolved.replace(rate_scaled).is_some() {
                return Err(LambdaPriceError::InvalidRate);
            }
        }
    }
    Ok(resolved)
}

#[cfg(not(inventory_verus))]
fn parse_tier_bounds(begin: &str, end: &str) -> Result<(i128, Option<i128>), LambdaPriceError> {
    use crate::prices::p01::DecimalScaled;

    let begin = DecimalScaled::parse(begin)
        .map_err(|_| LambdaPriceError::InvalidRate)?
        .scaled_units();
    if begin < 0 {
        return Err(LambdaPriceError::InvalidRate);
    }
    let end = if end == "Inf" {
        None
    } else {
        let end = DecimalScaled::parse(end)
            .map_err(|_| LambdaPriceError::InvalidRate)?
            .scaled_units();
        if end <= begin {
            return Err(LambdaPriceError::InvalidRate);
        }
        Some(end)
    };
    Ok((begin, end))
}

#[cfg(not(inventory_verus))]
fn tier_point(begin: i128, end: Option<i128>) -> Result<u64, LambdaPriceError> {
    let ceil = begin
        .checked_add(DURATION_TIER_SCALE - 1)
        .ok_or(LambdaPriceError::InvalidRate)?
        / DURATION_TIER_SCALE;
    let point = u64::try_from(ceil).map_err(|_| LambdaPriceError::InvalidRate)?;
    let point_scaled = i128::from(point)
        .checked_mul(DURATION_TIER_SCALE)
        .ok_or(LambdaPriceError::InvalidRate)?;
    if point_scaled < begin || end.is_some_and(|end| point_scaled >= end) {
        return Err(LambdaPriceError::InvalidRate);
    }
    Ok(point)
}

#[cfg(not(inventory_verus))]
fn duration_tiers(
    index: &crate::prices::p02::PriceIndex,
    offer: DurationOffer,
) -> Result<Vec<DurationTier>, LambdaPriceError> {
    let mut tiers = Vec::new();
    for product in duration_products(index, offer) {
        let query_dimensions: Vec<_> = product
            .dimensions()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        for rate in product
            .rates()
            .iter()
            .filter(|rate| is_duration_rate(rate))
        {
            let (begin, end) = parse_tier_bounds(rate.begin_range(), rate.end_range())?;
            let point = tier_point(begin, end)?;
            let Some(resolved) = resolve_duration_tier(
                index,
                product.sku(),
                &query_dimensions,
                rate.dimension_code(),
                point,
            )?
            else {
                continue;
            };
            tiers.push(DurationTier {
                begin,
                end,
                rate: resolved.rate().amount().scaled_units(),
            });
        }
    }
    Ok(tiers)
}

/// Quotes the span `[lo, hi)` (or the single point `lo == hi` when nothing
/// moved) from the tiers that overlap it. Overlaps fail closed as
/// `InvalidRate`, missing tiers or gaps as `MissingRate`.
#[cfg(not(inventory_verus))]
fn select_span_rate(
    tiers: &[DurationTier],
    lo: i128,
    hi: i128,
    prefer_low: bool,
) -> Result<i128, LambdaPriceError> {
    let mut touched: Vec<DurationTier> = tiers
        .iter()
        .copied()
        .filter(|tier| {
            if lo == hi {
                tier.begin <= lo && tier.end.is_none_or(|end| lo < end)
            } else {
                tier.begin < hi && tier.end.is_none_or(|end| lo < end)
            }
        })
        .collect();
    if touched.is_empty() {
        return Err(LambdaPriceError::MissingRate);
    }
    touched.sort_unstable_by_key(|tier| (tier.begin, tier.end.unwrap_or(i128::MAX)));
    let mut previous: Option<&DurationTier> = None;
    for tier in &touched {
        if let Some(prev) = previous
            && prev.end.as_ref().is_none_or(|end| tier.begin < *end)
        {
            return Err(LambdaPriceError::InvalidRate);
        }
        previous = Some(tier);
    }
    let mut cursor = lo;
    for (position, tier) in touched.iter().enumerate() {
        if position == 0 {
            if tier.begin > lo {
                return Err(LambdaPriceError::MissingRate);
            }
        } else if tier.begin > cursor {
            return Err(LambdaPriceError::MissingRate);
        } else if tier.begin < cursor {
            return Err(LambdaPriceError::InvalidRate);
        }
        cursor = match tier.end {
            Some(end) if end < hi => end,
            Some(_) | None => hi,
        };
        if cursor >= hi {
            break;
        }
    }
    if cursor < hi {
        return Err(LambdaPriceError::MissingRate);
    }
    let mut selected: Option<i128> = None;
    for tier in &touched {
        selected = Some(match selected {
            None => tier.rate,
            Some(current) if prefer_low => current.min(tier.rate),
            Some(current) => current.max(tier.rate),
        });
    }
    selected.ok_or(LambdaPriceError::MissingRate)
}

#[cfg(not(inventory_verus))]
fn moved_gb_seconds(
    duration_gb_seconds: Option<i128>,
    arch_share_scaled: Option<i128>,
) -> Result<Option<i128>, LambdaPriceError> {
    let (Some(duration), Some(share)) = (duration_gb_seconds, arch_share_scaled) else {
        return Ok(None);
    };
    if duration < 0 || !(0..=DURATION_SHARE_SCALE).contains(&share) {
        return Ok(None);
    }
    let scaled = duration
        .checked_mul(share)
        .ok_or(LambdaPriceError::InvalidRate)?;
    let moved = scaled
        .checked_add(DURATION_SHARE_SCALE - 1)
        .ok_or(LambdaPriceError::InvalidRate)?
        / DURATION_SHARE_SCALE;
    Ok(Some(moved))
}

#[cfg(not(inventory_verus))]
fn first_tier_rates(
    index: &crate::prices::p02::PriceIndex,
) -> Result<LambdaRates, LambdaPriceError> {
    Ok(LambdaRates {
        x86_rate_per_gb_second: first_tier_duration_rate(index, X86_DURATION)?,
        arm_rate_per_gb_second: first_tier_duration_rate(index, ARM_DURATION)?,
    })
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    /// Quotes each architecture's first duration tier. The account's monthly
    /// usage is unknown here, so existing callers keep the first-tier result;
    /// use [`Self::from_price_index_for_usage`] to select the tiers the
    /// account's usage reaches.
    pub fn from_price_index(
        index: &crate::prices::p02::PriceIndex,
    ) -> Result<Self, LambdaPriceError> {
        first_tier_rates(index)
    }

    /// Quotes the duration tiers reached by moving a function's GB-seconds from
    /// x86 to arm64, given the account's monthly GB-seconds per architecture.
    /// The moved GB-seconds are `ceil(duration * share / 10_000)`; moving
    /// removes them from the top of the x86 usage and adds them to the top of
    /// the arm usage. A span touching several tiers quotes the lowest x86 rate
    /// and the highest arm rate it touches, so savings are never overstated.
    /// Tiers must cover the span without gaps or overlaps. An architecture
    /// with unknown usage keeps its first-tier rate, and missing or invalid
    /// function quantities also keep the first-tier rates because `classify`
    /// rejects those rows.
    pub fn from_price_index_for_usage(
        index: &crate::prices::p02::PriceIndex,
        usage: AccountDurationUsage,
        duration_gb_seconds: Option<i128>,
        arch_share_scaled: Option<i128>,
    ) -> Result<Self, LambdaPriceError> {
        let Some(moved) = moved_gb_seconds(duration_gb_seconds, arch_share_scaled)? else {
            return first_tier_rates(index);
        };
        let moved_scaled = moved
            .checked_mul(DURATION_TIER_SCALE)
            .ok_or(LambdaPriceError::InvalidRate)?;
        let x86 = match usage.x86_gb_seconds {
            Some(measured) => {
                let measured_scaled = i128::from(measured)
                    .checked_mul(DURATION_TIER_SCALE)
                    .ok_or(LambdaPriceError::InvalidRate)?;
                if measured_scaled < moved_scaled {
                    return Err(LambdaPriceError::InvalidRate);
                }
                let tiers = duration_tiers(index, X86_DURATION)?;
                Some(select_span_rate(
                    &tiers,
                    measured_scaled
                        .checked_sub(moved_scaled)
                        .ok_or(LambdaPriceError::InvalidRate)?,
                    measured_scaled,
                    true,
                )?)
            }
            None => first_tier_duration_rate(index, X86_DURATION)?,
        };
        let arm = match usage.arm_gb_seconds {
            Some(measured) => {
                let measured_scaled = i128::from(measured)
                    .checked_mul(DURATION_TIER_SCALE)
                    .ok_or(LambdaPriceError::InvalidRate)?;
                let end = measured_scaled
                    .checked_add(moved_scaled)
                    .ok_or(LambdaPriceError::InvalidRate)?;
                let tiers = duration_tiers(index, ARM_DURATION)?;
                Some(select_span_rate(
                    &tiers,
                    measured_scaled,
                    end,
                    false,
                )?)
            }
            None => first_tier_duration_rate(index, ARM_DURATION)?,
        };
        Ok(Self {
            x86_rate_per_gb_second: x86,
            arm_rate_per_gb_second: arm,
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
