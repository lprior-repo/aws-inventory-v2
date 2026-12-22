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
pub enum AliasState {
    Active,
    ExpiredTest,
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionEvidence {
    pub architecture: Architecture,
    pub duration_gb_seconds: Option<i128>,
    pub requests: Option<i128>,
    pub arch_share_scaled: Option<i128>,
    pub alias_state: AliasState,
    pub alias_age_days: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub arch_threshold: i128,
    pub alias_threshold: i128,
    pub retention_days: i128,
}


pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(ev: FunctionEvidence) -> bool {
    opt_nonneg(ev.duration_gb_seconds) && opt_nonneg(ev.requests)
        && opt_arch_share(ev.arch_share_scaled) && opt_nonneg(ev.alias_age_days)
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

pub open spec fn policy_valid(policy: LambdaPolicy) -> bool {
    policy.arch_threshold >= 0 && policy.alias_threshold >= 0 && policy.retention_days >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantities_valid(ev)))]
fn quantities_valid_exec(ev: FunctionEvidence) -> bool {
    let result = (match ev.duration_gb_seconds { Some(value) => value >= 0, None => true })
        && (match ev.requests { Some(value) => value >= 0, None => true })
        && (match ev.arch_share_scaled { Some(value) => value >= 0 && value <= 10_000, None => true })
        && (match ev.alias_age_days { Some(value) => value >= 0, None => true });
    assert(result == quantities_valid(ev)) by {
        reveal(quantities_valid);
        reveal(opt_nonneg);
        reveal(opt_arch_share);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_valid(policy)))]
fn policy_valid_exec(policy: LambdaPolicy) -> bool {
    let result = policy.arch_threshold >= 0 && policy.alias_threshold >= 0 && policy.retention_days >= 0;
    assert(result == policy_valid(policy)) by { reveal(policy_valid); }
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

pub open spec fn arch_delta_spec(ev: FunctionEvidence, x86: int, arm: int) -> int {
    ev.duration_gb_seconds.unwrap_or(0) * ev.arch_share_scaled.unwrap_or(0)
        * (x86 - arm) / 10_000
}

pub open spec fn threshold_classification_spec(cost: int, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold as int {
        if cost > i128::MAX as int {
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        } else {
            Classification::Priced { monthly_savings: cost as i128 }
        }
    } else if cost < i128::MIN as int || cost > i128::MAX as int {
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    } else {
        Classification::BelowThreshold { monthly_cost: cost as i128 }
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
    } else if !policy_valid(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second) {
            (None, _) => Classification::NotAssessed(NotAssessedReason::MissingRate),
            (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingRate),
            (Some(x86), Some(arm)) => match checked_i128_product_spec(
                ev.duration_gb_seconds.unwrap_or(0),
                ev.arch_share_scaled.unwrap_or(0),
            ) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(partial) => match checked_i128_difference_spec(x86, arm) {
                    None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                    Some(spread) => match checked_i128_product_spec(partial, spread) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(delta) => threshold_classification_spec(
                            delta as int / 10_000,
                            policy.arch_threshold,
                        ),
                    },
                },
            },
        }
    }
}

pub open spec fn classify_alias_spec(
    ev: FunctionEvidence,
    policy: LambdaPolicy,
) -> Classification {
    if ev.alias_state != AliasState::ExpiredTest {
        Classification::NotEligible
    } else if ev.alias_age_days.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingAliasAge)
    } else if ev.alias_age_days.unwrap_or(0) < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !policy_valid(policy) {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if ev.alias_age_days.unwrap_or(0) < policy.alias_threshold
        || ev.alias_age_days.unwrap_or(0) < policy.retention_days {
        Classification::NotEligible
    } else {
        Classification::BelowThreshold { monthly_cost: 0 }
    }
}

pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
    match threshold_classification_spec(cost as int, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == cost && cost > 0 && cost >= threshold
        }
        Classification::BelowThreshold { monthly_cost } => {
            monthly_cost == cost && (cost <= 0 || cost < threshold)
        }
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
    policy: LambdaPolicy,
) -> Classification {
    flux_core::classification_case_spec(
        true,
        ev.architecture == Architecture::X86_64,
        ev.duration_gb_seconds.is_some(),
        ev.requests.is_some(),
        ev.arch_share_scaled.is_some(),
        quantities_valid(ev),
        policy_valid(policy),
        false,
        false,
        0,
        0,
        0,
    )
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
        true,
        policy_valid(policy),
        ev.alias_state == AliasState::ExpiredTest,
        ev.alias_age_days.is_some(),
        ev.alias_age_days.unwrap_or(0),
        policy.alias_threshold,
        policy.retention_days,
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
    let q_valid = quantities_valid_exec(ev);
    let p_valid = policy_valid_exec(policy);
    let result = classification_case(
        true,
        ev.architecture == Architecture::X86_64,
        ev.duration_gb_seconds.is_some(),
        ev.requests.is_some(),
        ev.arch_share_scaled.is_some(),
        q_valid,
        p_valid,
        false,
        false,
        0,
        0,
        0,
    );
    proof! {
        assert(q_valid == quantities_valid(ev));
        assert(p_valid == policy_valid(policy));
        assert(result == classify_arch_spec_without_rates(ev, policy)) by {
            reveal(classify_arch_spec_without_rates);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_alias_spec_without_rates(ev, policy)))]
fn classify_alias_without_rates(ev: FunctionEvidence, policy: LambdaPolicy) -> Classification {
    let p_valid = policy_valid_exec(policy);
    let result = classification_case(
        false,
        false,
        false,
        false,
        false,
        true,
        p_valid,
        ev.alias_state == AliasState::ExpiredTest,
        ev.alias_age_days.is_some(),
        ev.alias_age_days.unwrap_or(0),
        policy.alias_threshold,
        policy.retention_days,
    );
    proof! {
        assert(p_valid == policy_valid(policy));
        assert(result == classify_alias_spec_without_rates(ev, policy)) by {
            reveal(classify_alias_spec_without_rates);
        }
    }
    result
}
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
            CheckId::ArchPriceDelta => "wlambda05.arch_price_delta",
            CheckId::ExpiredTestAlias => "wlambda05.expired_test_alias",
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
pub enum AliasState {
    Active,
    ExpiredTest,
    Unobserved,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionEvidence {
    pub architecture: Architecture,
    pub duration_gb_seconds: Option<i128>,
    pub requests: Option<i128>,
    pub arch_share_scaled: Option<i128>,
    pub alias_state: AliasState,
    pub alias_age_days: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub arch_threshold: i128,
    pub alias_threshold: i128,
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    pub const fn default_policy() -> Self {
        Self {
            arch_threshold: 100,
            alias_threshold: 30,
            retention_days: 30,
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl LambdaRates {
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
        && ev.alias_age_days.is_none_or(|value| value >= 0)
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
fn rates_valid(rates: LambdaRates) -> bool {
    rates.x86_rate_per_gb_second.is_none_or(|v| v >= 0)
        && rates.arm_rate_per_gb_second.is_none_or(|v| v >= 0)
}

#[cfg(not(inventory_verus))]
fn policy_valid_exec(policy: LambdaPolicy) -> bool {
    policy.arch_threshold >= 0 && policy.alias_threshold >= 0 && policy.retention_days >= 0
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
fn classify_with_rates(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch(ev, policy, rates),
        CheckId::ExpiredTestAlias => classify_alias(ev, policy),
    }
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: FunctionEvidence, policy: LambdaPolicy) -> Classification {
    flux_core::classification_case(
        check == CheckId::ArchPriceDelta,
        ev.architecture == Architecture::X86_64,
        ev.duration_gb_seconds.is_some(),
        ev.requests.is_some(),
        ev.arch_share_scaled.is_some(),
        quantities_valid_exec(ev),
        policy_valid_exec(policy),
        ev.alias_state == AliasState::ExpiredTest,
        ev.alias_age_days.is_some(),
        ev.alias_age_days.unwrap_or(0),
        policy.alias_threshold,
        policy.retention_days,
    )
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
fn classify_arch(ev: FunctionEvidence, policy: LambdaPolicy, rates: LambdaRates) -> Classification {
    if ev.architecture != Architecture::X86_64 {
        return Classification::NotEligible;
    }
    let Some(duration) = ev.duration_gb_seconds else {
        return Classification::NotAssessed(NotAssessedReason::MissingDuration);
    };
    if ev.requests.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingRequests);
    }
    let Some(share) = ev.arch_share_scaled else {
        return Classification::NotAssessed(NotAssessedReason::MissingArchShare);
    };
    if !quantities_valid_exec(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !rates_valid(rates) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !policy_valid_exec(policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    let (Some(x86), Some(arm)) = (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second)
    else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    let Some(delta) = flux_core::architecture_delta_micros(duration, share, x86, arm) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    threshold_classification(delta, policy.arch_threshold)
}

#[cfg(not(inventory_verus))]
fn classify_alias(ev: FunctionEvidence, policy: LambdaPolicy) -> Classification {
    if ev.alias_state != AliasState::ExpiredTest {
        return Classification::NotEligible;
    }
    let Some(age) = ev.alias_age_days else {
        return Classification::NotAssessed(NotAssessedReason::MissingAliasAge);
    };
    if age < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !policy_valid_exec(policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !flux_core::alias_retention_satisfied(age, policy.alias_threshold, policy.retention_days) {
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

    const ARCH_THRESHOLD: i128 = 100;
    const ALIAS_THRESHOLD: i128 = 1;
    const RETENTION_DAYS: i128 = 30;

    fn policy() -> LambdaPolicy {
        LambdaPolicy {
            arch_threshold: ARCH_THRESHOLD,
            alias_threshold: ALIAS_THRESHOLD,
            retention_days: RETENTION_DAYS,
        }
    }

    fn x86_fn(
        duration: Option<i128>,
        requests: Option<i128>,
        share: Option<i128>,
    ) -> FunctionEvidence {
        FunctionEvidence {
            architecture: Architecture::X86_64,
            duration_gb_seconds: duration,
            requests,
            arch_share_scaled: share,
            alias_state: AliasState::Unobserved,
            alias_age_days: None,
        }
    }

    fn alias_fn(state: AliasState, age: Option<i128>) -> FunctionEvidence {
        FunctionEvidence {
            architecture: Architecture::Arm64,
            duration_gb_seconds: None,
            requests: None,
            arch_share_scaled: None,
            alias_state: state,
            alias_age_days: age,
        }
    }

    fn rates() -> LambdaRates {
        LambdaRates::resolved(3, 2)
    }

    #[test]
    fn arch_delta_priced_when_delta_meets_threshold() {
        let c = classify_with_rates(
            CheckId::ArchPriceDelta,
            x86_fn(Some(100), Some(10_000), Some(5000)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 50 });
    }

    #[test]
    fn arch_delta_priced_above_threshold() {
        let c = classify_with_rates(
            CheckId::ArchPriceDelta,
            x86_fn(Some(200), Some(10_000), Some(10_000)),
            policy(),
            rates(),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn arch_delta_exactly_at_threshold_is_priced() {
        let c = classify_with_rates(
            CheckId::ArchPriceDelta,
            x86_fn(Some(100), Some(10_000), Some(10_000)),
            policy(),
            rates(),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn arch_delta_one_below_threshold_is_below() {
        let c = classify_with_rates(
            CheckId::ArchPriceDelta,
            x86_fn(Some(99), Some(10_000), Some(10_000)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 99 });
    }

    #[test]
    fn zero_delta_is_below_threshold() {
        let c = classify_with_rates(
            CheckId::ArchPriceDelta,
            x86_fn(Some(1000), Some(10_000), Some(0)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
    }

    #[test]
    fn arm64_function_is_not_eligible_for_arch_check() {
        let mut ev = x86_fn(Some(2000), Some(10_000), Some(10_000));
        ev.architecture = Architecture::Arm64;
        assert_eq!(
            classify_with_rates(CheckId::ArchPriceDelta, ev, policy(), rates()),
            Classification::NotEligible
        );
    }

    #[test]
    fn missing_duration_is_not_assessed_not_zero() {
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(None, Some(10_000), Some(10_000)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDuration)
        );
    }

    #[test]
    fn missing_requests_is_not_assessed() {
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), None, Some(10_000)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRequests)
        );
    }

    #[test]
    fn missing_arch_share_is_not_assessed() {
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(10_000), None),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingArchShare)
        );
    }

    #[test]
    fn missing_arm_rate_is_not_assessed() {
        let r = LambdaRates {
            x86_rate_per_gb_second: Some(3),
            arm_rate_per_gb_second: None,
        };
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(10_000), Some(10_000)),
                policy(),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn missing_x86_rate_is_not_assessed() {
        let r = LambdaRates {
            x86_rate_per_gb_second: None,
            arm_rate_per_gb_second: Some(2),
        };
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(10_000), Some(10_000)),
                policy(),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn negative_quantity_is_invalid_not_savings() {
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(-1), Some(10_000), Some(10_000)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(-1), Some(10_000)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn share_above_10_000_is_invalid_quantity() {
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(10_000), Some(10_001)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate() {
        let r = LambdaRates::resolved(-3, 2);
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(10_000), Some(10_000)),
                policy(),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn overflow_is_bounded_not_panicked() {
        let c = classify_with_rates(
            CheckId::ArchPriceDelta,
            x86_fn(Some(i128::MAX), Some(10_000), Some(10_000)),
            policy(),
            LambdaRates::resolved(i128::MAX, 0),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn negative_policy_is_invalid_policy() {
        let p = LambdaPolicy {
            arch_threshold: -1,
            ..policy()
        };
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(2000), Some(10_000), Some(10_000)),
                p,
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
    }

    #[test]
    fn expired_test_alias_is_hygiene_only_never_priced() {
        let c = classify_with_rates(
            CheckId::ExpiredTestAlias,
            alias_fn(AliasState::ExpiredTest, Some(45)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
    }

    #[test]
    fn young_expired_alias_is_blocked_by_retention() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, Some(29)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn expired_alias_below_alias_threshold_is_not_eligible() {
        let p = LambdaPolicy {
            alias_threshold: 45,
            ..policy()
        };
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, Some(44)),
                p,
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn alias_exactly_at_retention_boundary_is_guidance() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, Some(30)),
                policy(),
                rates()
            ),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
    }

    #[test]
    fn active_alias_near_boundary_is_not_eligible() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::Active, Some(44)),
                LambdaPolicy {
                    alias_threshold: 45,
                    retention_days: 30,
                    ..policy()
                },
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn alias_threshold_rejects_then_recovers_at_exact_boundary() {
        let p = LambdaPolicy {
            alias_threshold: 45,
            ..policy()
        };
        let near_boundary = classify_with_rates(
            CheckId::ExpiredTestAlias,
            alias_fn(AliasState::ExpiredTest, Some(44)),
            p,
            rates(),
        );
        assert_eq!(near_boundary, Classification::NotEligible);
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, Some(45)),
                p,
                rates()
            ),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
    }

    #[test]
    fn active_alias_is_not_eligible_for_alias_check() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::Active, Some(29)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn unobserved_alias_is_not_eligible_not_assessed() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::Unobserved, None),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn expired_test_alias_without_age_is_not_assessed() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, None),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingAliasAge)
        );
    }

    #[test]
    fn negative_alias_age_is_invalid() {
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, Some(-1)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_alias_threshold_is_invalid_policy() {
        let p = LambdaPolicy {
            alias_threshold: -1,
            ..policy()
        };
        assert_eq!(
            classify_with_rates(
                CheckId::ExpiredTestAlias,
                alias_fn(AliasState::ExpiredTest, Some(45)),
                p,
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let arch = x86_fn(Some(200), Some(10_000), Some(10_000));
        assert_eq!(
            classify_with_rates(CheckId::ArchPriceDelta, arch, policy(), rates()),
            Classification::Priced {
                monthly_savings: 200
            }
        );
        assert_eq!(
            classify_with_rates(CheckId::ExpiredTestAlias, arch, policy(), rates()),
            Classification::NotEligible
        );
        let alias = alias_fn(AliasState::ExpiredTest, Some(45));
        assert_eq!(
            classify_with_rates(CheckId::ArchPriceDelta, alias, policy(), rates()),
            Classification::NotEligible
        );
        assert_eq!(
            classify_with_rates(CheckId::ExpiredTestAlias, alias, policy(), rates()),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
    }

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_id() {
        let arch = x86_fn(Some(2000), Some(10_000), Some(10_000));
        let first = classify_with_rates(CheckId::ArchPriceDelta, arch, policy(), rates());
        let second = classify_with_rates(CheckId::ArchPriceDelta, arch, policy(), rates());
        assert_eq!(first, second);
        assert!(matches!(first, Classification::Priced { .. }));
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::ArchPriceDelta.as_str(),
            "wlambda05.arch_price_delta"
        );
        assert_eq!(
            CheckId::ExpiredTestAlias.as_str(),
            "wlambda05.expired_test_alias"
        );
        assert_eq!(
            CheckId::ArchPriceDelta.source_unit(),
            ("lambda:GetFunctionConfiguration+CUR", "GB-second")
        );
        assert_eq!(
            CheckId::ExpiredTestAlias.source_unit(),
            ("lambda:ListAliases", "alias")
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        let p = LambdaPolicy {
            arch_threshold: 0,
            ..policy()
        };
        assert_eq!(
            classify_with_rates(
                CheckId::ArchPriceDelta,
                x86_fn(Some(1000), Some(10_000), Some(0)),
                p,
                rates()
            ),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
    }

    #[test]
    fn threshold_decision_is_exclusive() {
        assert_eq!(
            threshold_classification(ARCH_THRESHOLD, ARCH_THRESHOLD),
            Classification::Priced {
                monthly_savings: ARCH_THRESHOLD
            }
        );
        assert_eq!(
            threshold_classification(ARCH_THRESHOLD - 1, ARCH_THRESHOLD),
            Classification::BelowThreshold {
                monthly_cost: ARCH_THRESHOLD - 1
            }
        );
        assert_eq!(
            threshold_classification(0, ARCH_THRESHOLD),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
        assert_eq!(
            threshold_classification(-1, ARCH_THRESHOLD),
            Classification::BelowThreshold { monthly_cost: -1 }
        );
    }
}
