//! wlambda05 — Lambda waste checks: architecture price delta (x86_64 →
//! arm64/Graviton) and expired test aliases.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the resolved per-unit rates and the proven monthly billable
//! quantities (GB-seconds for duration, and request counts). Missing required
//! evidence yields [`Classification::NotAssessed`], never a zero, a negative,
//! or a savings claim. A hygiene flag alone (an observed architecture, an
//! expired alias) never produces a billing claim without a proven quantity and
//! resolved rates for both architectures.
//!
//! Each ID matches only its own signal and evidence. Expired aliases are
//! hygiene-only; retention blocks cleanup guidance.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and the proof in
// specs/verus/proofAiwlambda05.rs reduces concrete equality on witnesses.
// =====================================================================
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
    /// Active, non-test alias observed in the deployment.
    Active,
    /// Alias proven to be a test alias and proven expired.
    ExpiredTest,
    /// Alias exists but expiry/test status was not observed.
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionEvidence {
    pub architecture: Architecture,
    /// Proven monthly billable duration, in GB-seconds, on the current
    /// architecture. `None` when not observed.
    pub duration_gb_seconds: Option<i128>,
    /// Proven monthly request count. `None` when not observed.
    pub requests: Option<i128>,
    /// Proven architecture price delta share of the monthly billable quantity:
    /// the fraction (scaled by 10_000) of duration attributable to the
    /// architecture price difference. `None` when not observed.
    pub arch_share_scaled: Option<i128>,
    /// Alias observation for the expired-test-alias check.
    pub alias_state: AliasState,
    /// Proven age in days since the alias expired. Meaningful only when the
    /// alias state is `ExpiredTest`.
    pub alias_age_days: Option<i128>,
}

/// Policy knobs: monthly architecture cost gate, minimum alias age in days,
/// and the retention window. Alias guidance requires both age gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub arch_threshold: i128,
    pub alias_threshold: i128,
    /// Minimum age in days since expiry before cleanup guidance applies.
    pub retention_days: i128,
}

/// Resolved rates in micro-USD per GB-second. `None` means unresolved; the
/// arch delta is monthly GB-seconds × share/10_000 × rate difference, in micro-USD.
/// Requests have no architecture delta and are never priced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidShare,
    InvalidAge,
    InvalidRate,
    InvalidPolicy,
    InvalidBinding,
    MissingDuration,
    MissingRequests,
    MissingArchShare,
    MissingRate,
    MissingAliasAge,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int },
    BelowThreshold { monthly_cost: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(ev: FunctionEvidence) -> bool {
    opt_nonneg(ev.duration_gb_seconds) && opt_nonneg(ev.requests)
        && opt_nonneg(ev.arch_share_scaled) && opt_nonneg(ev.alias_age_days)
}

pub open spec fn rates_valid(rates: LambdaRates) -> bool {
    opt_nonneg(rates.x86_rate_per_gb_second) && opt_nonneg(rates.arm_rate_per_gb_second)
}

pub open spec fn policy_valid(policy: LambdaPolicy) -> bool {
    policy.arch_threshold >= 0 && policy.alias_threshold >= 0 && policy.retention_days >= 0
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

pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

/// One (check, function) classification. Eligibility gates first, then
/// evidence presence, then validity, then retention, then threshold.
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
    } else if !quantities_valid(ev) || ev.arch_share_scaled.unwrap_or(0) > 10_000 {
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
                            (delta / 10_000) as i128,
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
        // Hygiene-only: no billing claim from an expired test alias.
        Classification::BelowThreshold { monthly_cost: 0 }
    }
}

/// The either-side invariant holds for every cost/threshold pair: a Priced
/// result always has positive savings >= threshold and equals the cost; a
/// BelowThreshold result always has cost < threshold or a non-positive cost.
pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
    match threshold_classification_spec(cost, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == cost && cost > 0 && cost >= threshold
        }
        Classification::BelowThreshold { monthly_cost } => {
            monthly_cost == cost && (cost <= 0 || cost < threshold)
        }
        _ => false,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per Lambda waste signal. Never renumbered.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// x86_64 function where arm64 is cheaper for the proven quantity.
    ArchPriceDelta,
    /// Test alias proven expired past retention.
    ExpiredTestAlias,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ArchPriceDelta => "wlambda05.arch_price_delta",
            CheckId::ExpiredTestAlias => "wlambda05.expired_test_alias",
        }
    }

    /// AWS source and billable unit described by the check.
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::ArchPriceDelta => ("lambda:GetFunctionConfiguration+CUR", "GB-second"),
            CheckId::ExpiredTestAlias => ("lambda:ListAliases", "alias"),
        }
    }
}

/// Lambda architectures this slice distinguishes.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    Arm64,
}

/// Alias observation states for the expired-test-alias check.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasState {
    Active,
    ExpiredTest,
    Unobserved,
}

/// Proven per-function evidence. Absent observations are never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionEvidence {
    pub architecture: Architecture,
    /// Proven monthly billable duration in GB-seconds on the current
    /// architecture; `None` when not observed.
    pub duration_gb_seconds: Option<i128>,
    /// Proven monthly request count; `None` when not observed.
    pub requests: Option<i128>,
    /// Proven architecture-delta share of the duration, scaled by 10_000
    /// (10_000 = the whole duration); `None` when not observed.
    pub arch_share_scaled: Option<i128>,
    pub alias_state: AliasState,
    /// Proven days since the alias expired; meaningful only for
    /// [`AliasState::ExpiredTest`].
    pub alias_age_days: Option<i128>,
}

/// Policy knobs: monthly architecture cost gate, minimum alias age in days,
/// and the retention window. Alias guidance requires both age gates.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub arch_threshold: i128,
    pub alias_threshold: i128,
    /// Minimum age in days since expiry before cleanup guidance applies.
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl LambdaPolicy {
    /// Conservative starting policy: arch gate 100 micro-USD/month, alias age
    /// gate 30 days (hygiene-only, no pricing), and a 30-day retention lookback.
    pub const fn default_policy() -> Self {
        Self {
            arch_threshold: 100,
            alias_threshold: 30,
            retention_days: 30,
        }
    }
}

/// Test-only micro-USD/GB-second values for arithmetic boundary coverage.
/// Production classification has no rate injection point.
#[cfg(any(test, kani))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    pub x86_rate_per_gb_second: Option<i128>,
    pub arm_rate_per_gb_second: Option<i128>,
}

#[cfg(any(test, kani))]
impl LambdaRates {
    /// Resolved rate fixture; test and proof builds only.
    pub const fn resolved(x86: i128, arm: i128) -> Self {
        Self {
            x86_rate_per_gb_second: Some(x86),
            arm_rate_per_gb_second: Some(arm),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity or share is negative, or the share exceeds 10_000.
    InvalidQuantity,
    /// The alias age is negative.
    InvalidAge,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// A policy knob is negative.
    InvalidPolicy,
    /// The input does not bind to exactly one current, known-scope finding.
    InvalidBinding,
    /// The proven monthly duration was not observed.
    MissingDuration,
    /// The proven monthly request count was not observed.
    MissingRequests,
    /// The architecture-delta share was not observed.
    MissingArchShare,
    /// A required per-unit rate was not resolved.
    MissingRate,
    /// The alias expiry age was not observed for an expired test alias.
    MissingAliasAge,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from moving to arm64.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold; for
    /// `ExpiredTestAlias` this is the hygiene-only guidance outcome.
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The subject does not match this check's signal.
    NotEligible,
}

#[cfg(not(inventory_verus))]
fn quantities_valid(ev: FunctionEvidence) -> bool {
    ev.duration_gb_seconds.is_none_or(|v| v >= 0)
        && ev.requests.is_none_or(|v| v >= 0)
        && ev
            .arch_share_scaled
            .is_none_or(|v| (0..=10_000).contains(&v))
        && ev.alias_age_days.is_none_or(|v| v >= 0)
}

#[cfg(any(test, kani))]
fn rates_valid(rates: LambdaRates) -> bool {
    rates.x86_rate_per_gb_second.is_none_or(|v| v >= 0)
        && rates.arm_rate_per_gb_second.is_none_or(|v| v >= 0)
}

#[cfg(not(inventory_verus))]
fn policy_valid(policy: LambdaPolicy) -> bool {
    policy.arch_threshold >= 0 && policy.alias_threshold >= 0 && policy.retention_days >= 0
}

/// Test/proof-only scalar threshold arithmetic helper.
#[cfg(any(test, kani))]
fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

/// Classify one function against one check. Returns `NotEligible` when the
/// subject does not match the check's signal, `NotAssessed` when required
/// evidence is missing or invalid, otherwise the threshold comparison decides
/// `Priced` vs `BelowThreshold`. The expired-test-alias check never prices:
/// its only non-NotEligible outcomes are `BelowThreshold` (hygiene guidance)
/// or an explicit `NotAssessed` reason.
#[cfg(any(test, kani))]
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
fn classify_without_rates(
    check: CheckId,
    ev: FunctionEvidence,
    policy: LambdaPolicy,
) -> Classification {
    match check {
        CheckId::ArchPriceDelta => classify_arch_without_rates(ev, policy),
        CheckId::ExpiredTestAlias => classify_alias(ev, policy),
    }
}

#[cfg(not(inventory_verus))]
fn classify_arch_without_rates(ev: FunctionEvidence, policy: LambdaPolicy) -> Classification {
    if ev.architecture != Architecture::X86_64 {
        return Classification::NotEligible;
    }
    if ev.duration_gb_seconds.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDuration);
    }
    if ev.requests.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingRequests);
    }
    if ev.arch_share_scaled.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingArchShare);
    }
    if !quantities_valid(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !policy_valid(policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    Classification::NotAssessed(NotAssessedReason::MissingRate)
}

#[cfg(any(test, kani))]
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
    if !quantities_valid(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !rates_valid(rates) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !policy_valid(policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    let (Some(x86), Some(arm)) = (rates.x86_rate_per_gb_second, rates.arm_rate_per_gb_second)
    else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    // GB-seconds × share/10_000 × micro-USD/GB-second = micro-USD. Checked
    // arithmetic keeps the unscaled product from wrapping.
    let Some(partial) = duration.checked_mul(share) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    let Some(spread) = x86.checked_sub(arm) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    let Some(raw) = partial.checked_mul(spread) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    let delta = raw / 10_000;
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
    if !policy_valid(policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if age < policy.alias_threshold || age < policy.retention_days {
        // Both the alias-age threshold and retention window must have elapsed.
        return Classification::NotEligible;
    }
    // Hygiene-only: an expired test alias never produces a billing claim.
    Classification::BelowThreshold { monthly_cost: 0 }
}

/// Consumer projection bound to the exact current AssessmentView evidence.
#[cfg(not(inventory_verus))]
#[path = "wlambda05/consumer.rs"]
pub mod consumer;

#[cfg(kani)]
mod kani_proofs;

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

    // ------------------------------------------------------------------
    // Arch price delta — happy path and threshold boundaries
    // ------------------------------------------------------------------
    #[test]
    fn arch_delta_priced_when_delta_meets_threshold() {
        // 100 GB-s × 5000/10_000 × 1 micro-USD/GB-s = 50 micro-USD.
        // Below the 100 micro-USD threshold.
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
        // 200 GB-s × 10_000/10_000 × 1 micro-USD/GB-s = 200 micro-USD.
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
        // 100 GB-s × 10_000/10_000 × 1 micro-USD/GB-s = 100 micro-USD.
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
        // 99 GB-s × 10_000/10_000 × 1 micro-USD/GB-s = 99 micro-USD.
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

    // ------------------------------------------------------------------
    // Arch price delta — evidence gates
    // ------------------------------------------------------------------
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

    // ------------------------------------------------------------------
    // Expired test aliases
    // ------------------------------------------------------------------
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

    // ------------------------------------------------------------------
    // Isolation, duplicate evidence and stability
    // ------------------------------------------------------------------
    #[test]
    fn each_check_is_independent_and_single() {
        // The x86 function only matches the arch check; the alias only matches
        // the alias check. Neither ID can claim the other's evidence.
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
        // classify_with_rates is a pure per-(check, subject) function: repeating the same
        // evidence cannot create a second priced item; identity is the caller's
        // (check, subject) key, so identical duplicates collapse to one result.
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
        // Zero delta with a zero threshold: still BelowThreshold, never Priced.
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
