//! wcloudwatch01 — CloudWatch Logs waste checks: infinite log retention and
//! stale billed log storage.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the resolved per-GiB monthly storage rate and the proven billed
//! storage are supplied as evidence. Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. A hygiene flag alone (indefinite retention with no proven billed
//! bytes or resolved rate) never produces a billing claim — the priced
//! component is the computed monthly storage cost itself.
//!
//! Each check ID is isolated: a log group only ever matches the check whose
//! signal it actually exhibits, and only its own evidence and priced component
//! are emitted. Retention is indefinite exactly when AWS reports no
//! retentionInDays; staleness is strictly older than the configured lookback.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwscloudwatch01.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    InfiniteLogRetention,
    StaleBilledStorage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LogGroup,
    LogStream,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogGroupEvidence {
    pub resource_kind: ResourceKind,
    pub retention_in_days: Option<i128>,
    pub last_ingestion_days_ago: Option<i128>,
    pub storage_gib: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    pub retention_flag_threshold: i128,
    pub stale_flag_threshold: i128,
    pub recommended_retention_days: i128,
    pub stale_after_days: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogRates {
    pub storage_per_gib_month: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int },
    BelowThreshold { monthly_cost: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// Mirrors cargo `LogRates::resolved`.
pub open spec fn rates_all() -> LogRates {
    LogRates { storage_per_gib_month: Some(2) }
}

/// Mirrors cargo `CloudWatchPolicy::default_policy`.
pub open spec fn policy_default() -> CloudWatchPolicy {
    CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 90,
    }
}

/// The shared priced path: quantity gate, rate gate, then the single
/// threshold decision on the computed monthly storage cost.
pub open spec fn priced_gate(
    ev: LogGroupEvidence,
    rates: LogRates,
    threshold: int,
) -> Classification {
    if ev.storage_gib < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match rates.storage_per_gib_month {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(r) => {
                let cost: int = ev.storage_gib * r;
                threshold_classification(cost, threshold)
            }
        }
    }
}

/// One (check, log group) classification, mirroring cargo `classify` ordering
/// exactly: kind gate, per-check signal gate, then quantity/policy/rate gates,
/// then the computed cost against the check's threshold.
pub open spec fn classify(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::LogGroup {
        Classification::NotEligible
    } else {
        match check {
            CheckId::InfiniteLogRetention => {
                match ev.retention_in_days {
                    Some(_) => Classification::NotEligible,
                    None => {
                        if ev.storage_gib < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if policy.recommended_retention_days < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                        } else {
                            priced_gate(ev, rates, policy.retention_flag_threshold as int)
                        }
                    }
                }
            }
            CheckId::StaleBilledStorage => {
                match ev.last_ingestion_days_ago {
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                    Some(days) => {
                        if days < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if policy.stale_after_days <= 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                        } else if days <= policy.stale_after_days {
                            Classification::NotEligible
                        } else {
                            priced_gate(ev, rates, policy.stale_flag_threshold as int)
                        }
                    }
                }
            }
        }
    }
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else does not.
pub open spec fn threshold_classification(cost: int, threshold: int) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

/// Either-side invariant: Priced implies positive savings equal to the cost at
/// or above the threshold; BelowThreshold implies a cost strictly below the
/// threshold or non-positive.
pub open spec fn either_side(cost: int, threshold: int) -> bool {
    match threshold_classification(cost, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == cost && cost > 0 && cost >= threshold
        }
        Classification::BelowThreshold { monthly_cost: c } => {
            c == cost && (cost <= 0 || cost < threshold)
        }
        _ => false,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per CloudWatch Logs waste signal.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Log group whose retention is indefinite (AWS reports no retentionInDays).
    InfiniteLogRetention,
    /// Log group with proven billed storage and no ingestion strictly older
    /// than the configured lookback.
    StaleBilledStorage,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::InfiniteLogRetention => "wcloudwatch01.infinite_log_retention",
            CheckId::StaleBilledStorage => "wcloudwatch01.stale_billed_storage",
        }
    }
}

/// Resource kinds this slice distinguishes; only log groups carry retention
/// and billed storage subject to these checks.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LogGroup,
    LogStream,
}

/// Proven per-log-group evidence. Absent means unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogGroupEvidence {
    pub resource_kind: ResourceKind,
    /// Retention in days as reported by AWS; `None` means indefinite
    /// retention (no retentionInDays reported).
    pub retention_in_days: Option<i128>,
    /// Whole days since the last proven ingestion event; `None` means the
    /// observation interval is unavailable.
    pub last_ingestion_days_ago: Option<i128>,
    /// Proven billed storage in whole GiB, scaled 1:1.
    pub storage_gib: i128,
}

/// Policy knobs: the monthly cost gate per check, the remediation target
/// retention, and the staleness lookback window.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    /// Monthly cost at or above which an infinite-retention group flags.
    pub retention_flag_threshold: i128,
    /// Monthly cost at or above which a stale group flags.
    pub stale_flag_threshold: i128,
    /// Retention recommended as the remediation target for indefinite groups.
    pub recommended_retention_days: i128,
    /// A group is stale only when its last ingestion is strictly older than
    /// this many days.
    pub stale_after_days: i128,
}

#[cfg(not(inventory_verus))]
impl CloudWatchPolicy {
    /// Conservative starting policy: 100/GiB-month cost gates, one-year
    /// remediation retention, 90-day staleness lookback.
    pub const fn default_policy() -> Self {
        Self {
            retention_flag_threshold: 100,
            stale_flag_threshold: 100,
            recommended_retention_days: 365,
            stale_after_days: 90,
        }
    }
}

/// Resolved per-GiB monthly storage rate for the group's region. `None` means
/// unresolved — the group is then not-assessed rather than priced at a guess.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogRates {
    pub storage_per_gib_month: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl LogRates {
    /// Resolved rate fixture; test and proof builds only.
    pub const fn resolved(storage_per_gib_month: i128) -> Self {
        Self {
            storage_per_gib_month: Some(storage_per_gib_month),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// Proven storage or the observation interval is negative.
    InvalidQuantity,
    /// The resolved per-GiB rate is negative.
    InvalidRate,
    /// The per-GiB storage rate was not resolved.
    MissingRate,
    /// The staleness observation interval is unavailable.
    MissingObservation,
    /// The configured lookback or remediation retention is invalid.
    InvalidPolicy,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, log group) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly storage cost recovered by the check's remediation.
    Priced { monthly_savings: i128 },
    /// Cost computed but strictly below the check's flag threshold.
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The group does not exhibit this check's signal or kind.
    NotEligible,
}

/// Classify one log group against one check. Returns `NotEligible` when the
/// resource kind or the check's signal does not match, `NotAssessed` when
/// required evidence is missing, otherwise the threshold comparison decides
/// `Priced` vs `BelowThreshold`.
#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::LogGroup {
        return Classification::NotEligible;
    }
    match check {
        CheckId::InfiniteLogRetention => classify_infinite_retention(ev, policy, rates),
        CheckId::StaleBilledStorage => classify_stale_billed(ev, policy, rates),
    }
}

#[cfg(not(inventory_verus))]
fn classify_infinite_retention(
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if ev.retention_in_days.is_some() {
        return Classification::NotEligible;
    }
    if ev.storage_gib < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if policy.recommended_retention_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    match rates.storage_per_gib_month {
        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        Some(rate) => {
            let monthly_cost = match ev.storage_gib.checked_mul(rate) {
                Some(cost) => cost,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            threshold_classification(monthly_cost, policy.retention_flag_threshold)
        }
    }
}

#[cfg(not(inventory_verus))]
fn classify_stale_billed(
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    match ev.last_ingestion_days_ago {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days_ago) => {
            if days_ago < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if policy.stale_after_days <= 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
            }
            if days_ago <= policy.stale_after_days {
                return Classification::NotEligible;
            }
            if ev.storage_gib < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            match rates.storage_per_gib_month {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(rate) if rate < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                }
                Some(rate) => {
                    let monthly_cost = match ev.storage_gib.checked_mul(rate) {
                        Some(cost) => cost,
                        None => {
                            return Classification::NotAssessed(
                                NotAssessedReason::ArithmeticOverflow,
                            );
                        }
                    };
                    threshold_classification(monthly_cost, policy.stale_flag_threshold)
                }
            }
        }
    }
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> CloudWatchPolicy {
        CloudWatchPolicy::default_policy()
    }

    fn rates(rate: i128) -> LogRates {
        LogRates::resolved(rate)
    }

    fn no_rates() -> LogRates {
        LogRates {
            storage_per_gib_month: None,
        }
    }

    fn group(retention: Option<i128>, days_ago: Option<i128>, gib: i128) -> LogGroupEvidence {
        LogGroupEvidence {
            resource_kind: ResourceKind::LogGroup,
            retention_in_days: retention,
            last_ingestion_days_ago: days_ago,
            storage_gib: gib,
        }
    }

    fn stream(gib: i128) -> LogGroupEvidence {
        LogGroupEvidence {
            resource_kind: ResourceKind::LogStream,
            retention_in_days: None,
            last_ingestion_days_ago: Some(0),
            storage_gib: gib,
        }
    }

    // ---- happy paths: one priced ID per satisfied signal ----

    #[test]
    fn infinite_retention_priced_when_cost_meets_threshold() {
        // None retention = indefinite; 100 GiB @2 = 200 >= 100.
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 100),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn stale_priced_when_inactive_beyond_lookback() {
        // Finite retention keeps the infinite check out; 200 days > 90 lookback.
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(200), 100),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    // ---- threshold exactness, both sides, both checks ----

    #[test]
    fn infinite_threshold_exact_equality_flags() {
        // 50 GiB @2 = 100 == threshold.
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 50),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn infinite_threshold_one_below_does_not_flag() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 49),
            policy(),
            rates(2),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 98 });
    }

    #[test]
    fn infinite_threshold_one_above_flags() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 101),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 202
            }
        );
    }

    #[test]
    fn stale_threshold_exact_equality_flags() {
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(200), 50),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn stale_threshold_one_below_does_not_flag() {
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(200), 49),
            policy(),
            rates(2),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 98 });
    }

    // ---- eligibility isolation ----

    #[test]
    fn finite_retention_is_not_eligible_for_infinite_check() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(Some(30), Some(5), 100),
            policy(),
            rates(2),
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn group_exactly_at_lookback_is_active_not_stale() {
        // days == stale_after_days => still active, strictly-older required.
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(90), 100),
            policy(),
            rates(2),
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn days_one_over_lookback_is_assessed() {
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(91), 100),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn log_stream_is_not_eligible_for_both_checks() {
        for check in [CheckId::InfiniteLogRetention, CheckId::StaleBilledStorage] {
            assert_eq!(
                classify(check, stream(100), policy(), rates(2)),
                Classification::NotEligible
            );
        }
    }

    #[test]
    fn stale_group_with_finite_retention_priced_only_by_stale_check() {
        let ev = group(Some(365), Some(200), 100);
        assert_eq!(
            classify(CheckId::InfiniteLogRetention, ev, policy(), rates(2)),
            Classification::NotEligible
        );
        assert_eq!(
            classify(CheckId::StaleBilledStorage, ev, policy(), rates(2)),
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn active_infinite_group_priced_only_by_infinite_check() {
        let ev = group(None, Some(10), 100);
        assert_eq!(
            classify(CheckId::InfiniteLogRetention, ev, policy(), rates(2)),
            Classification::Priced {
                monthly_savings: 200
            }
        );
        assert_eq!(
            classify(CheckId::StaleBilledStorage, ev, policy(), rates(2)),
            Classification::NotEligible
        );
    }

    // ---- not-assessed gating (adverse cases) ----

    #[test]
    fn missing_rate_is_not_assessed_for_infinite_check() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 100),
            policy(),
            no_rates(),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn missing_rate_is_not_assessed_for_stale_check() {
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(200), 100),
            policy(),
            no_rates(),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn missing_observation_is_not_assessed_for_stale_check() {
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), None, 100),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }

    #[test]
    fn missing_observation_does_not_block_infinite_check() {
        // The infinite check needs retention semantics and pricing only.
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, None, 100),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn negative_storage_is_invalid_quantity_infinite_check() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), -5),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_observation_is_invalid_quantity_stale_check() {
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(-1), 100),
            policy(),
            rates(2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate_not_savings() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 100),
            policy(),
            rates(-2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(200), 100),
            policy(),
            rates(-2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn zero_lookback_is_invalid_policy_for_stale_check() {
        let p = CloudWatchPolicy {
            stale_after_days: 0,
            ..policy()
        };
        let c = classify(
            CheckId::StaleBilledStorage,
            group(Some(365), Some(1), 100),
            p,
            rates(2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
    }

    #[test]
    fn negative_recommended_retention_is_invalid_policy_infinite_check() {
        let p = CloudWatchPolicy {
            recommended_retention_days: -1,
            ..policy()
        };
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 100),
            p,
            rates(2),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), i128::MAX),
            policy(),
            rates(i128::MAX),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    // ---- hygiene flag alone never claims billing ----

    #[test]
    fn hygiene_flag_alone_makes_no_billing_claim() {
        // Indefinite retention with no resolved rate: not assessed, no savings.
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 100),
            policy(),
            no_rates(),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn zero_cost_below_positive_threshold_is_not_priced() {
        let c = classify(
            CheckId::InfiniteLogRetention,
            group(None, Some(5), 0),
            policy(),
            rates(2),
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        assert_eq!(
            threshold_classification(0, 0),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
        assert_eq!(
            threshold_classification(-5, -10),
            Classification::BelowThreshold { monthly_cost: -5 }
        );
        assert_eq!(
            threshold_classification(1, 0),
            Classification::Priced { monthly_savings: 1 }
        );
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::InfiniteLogRetention.as_str(),
            "wcloudwatch01.infinite_log_retention"
        );
        assert_eq!(
            CheckId::StaleBilledStorage.as_str(),
            "wcloudwatch01.stale_billed_storage"
        );
    }
}
