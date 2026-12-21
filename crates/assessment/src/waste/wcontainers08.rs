//! wcontainers08 — Containers policy slice: expired preview environment.
//!
//! Pure, deterministic, table-driven; no I/O. One stable check ID
//! ([`CheckId::ExpiredPreviewEnvironment`]) isolates the deployed Containers
//! preview-environment example: an eligible preview namespace whose proven
//! expiry timestamp is at or past the grace threshold. Pricing is joined only
//! on proven quantities: the environment's monthly cost is supplied as
//! evidence and never invented. Missing required evidence yields
//! [`Classification::NotAssessed`], an expired environment without a proven
//! cost yields the explicit [`Classification::ExpiredUnpriced`] reason, and a
//! protected/retained environment yields [`Classification::Excluded`] — none
//! of these is a zero, a negative, or a savings claim. A hygiene flag alone
//! never produces a billing claim: the priced component is the proven monthly
//! cost of the environment itself.
//!
//! Every outcome belongs to this ID only; an active or terminated environment
//! is a counterexample that matches nothing (`NotEligible`). The 30-day
//! evidence lookback is inclusive; older or future expiry evidence is unknown.

#[cfg(inventory_verus)]
use vstd::prelude::*;

const DAY_MS: i64 = 86_400_000;
const LOOKBACK_DAYS: i64 = 30;
const LOOKBACK_MS: i64 = LOOKBACK_DAYS * DAY_MS;

// =====================================================================
// Shared executable policy model. Verus and Cargo compile this classifier;
// its contract is the postcondition below, not a copied specification.
// =====================================================================
/// Stable check ID — one per Containers policy slice.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Deployed preview environment whose proven expiry is at or past the
    /// grace threshold.
    ExpiredPreviewEnvironment,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExpiredPreviewEnvironment => "wcontainers08.expired_preview_environment",
        }
    }
}

/// Eligible kind of Containers resource this check isolates.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    /// A deployed preview namespace running workload in the cluster.
    PreviewNamespace,
}

/// Observed lifecycle state of the preview environment. `None` means the
/// state was not observed — unknown, never active by default.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewState {
    Active,
    Expired,
    Terminated,
}

/// Proven per-environment evidence. Absent fields mean unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewEvidence {
    /// Kind of the deployed Containers resource.
    pub kind: PreviewKind,
    /// Observed lifecycle state; `None` when not observed.
    pub state: Option<PreviewState>,
    /// Proven expiry timestamp of the preview environment, in milliseconds
    /// since the epoch; `None` when not proven.
    pub expired_at_ms: Option<i64>,
    /// Evaluation time, in milliseconds since the epoch.
    pub evaluated_ms: i64,
    /// Proven monthly cost of the environment in USD cents; `None` when not
    /// resolved from the price list.
    pub monthly_cost: Option<i128>,
    /// Observation timestamp for the resolved monthly price, in epoch
    /// milliseconds; `None` means no dated price evidence was joined.
    pub price_observed_at_ms: Option<i64>,
    /// Proven protection/retention flag that blocks cleanup guidance.
    /// `None` means protection is unknown: not assessed, never priced.
    pub protected: Option<bool>,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The lifecycle state was not observed.
    MissingState,
    /// Protection/retention status was not proven.
    MissingProtection,
    /// The expiry timestamp was not proven.
    MissingExpiry,
    /// A timestamp is negative.
    InvalidTimestamp,
    /// A resolved monthly cost is negative.
    InvalidCost,
    /// A resolved monthly price has no observation timestamp.
    MissingPriceDate,
    /// A resolved monthly price timestamp is negative or after evaluation.
    InvalidPriceDate,
    /// A resolved monthly price observation is older than the policy lookback.
    StalePriceDate,
    /// The grace threshold is negative.
    InvalidThreshold,
    /// A required subtract would overflow i64.
    ArithmeticOverflow,
    /// The expiry timestamp is outside the configured observation lookback.
    OutsideLookback,
}

/// The outcome for one (check, environment) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Expired past the grace threshold with the proven monthly cost joined.
    Priced { monthly_savings: i128 },
    /// Expired past the threshold but no proven monthly cost: explicit
    /// unpriced reason, not zero, not a savings claim.
    ExpiredUnpriced,
    /// Protection or retention blocks the cleanup guidance.
    Excluded,
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The environment does not match this check (wrong kind, or observed
    /// active/terminated: an active counterexample matches nothing).
    NotEligible,
    /// Not yet expired or inside the grace threshold, with the proven elapsed
    /// milliseconds.
    BelowThreshold { expired_ms: i128 },
}

/// Table-driven policy definition for this slice: eligible kind, AWS source
/// and units, evidenced signal, threshold, lookback, exclusions and
/// remediation.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDefinition {
    /// Stable check ID this row drives.
    pub id: CheckId,
    /// Stable registration key; never renumbered.
    pub key: &'static str,
    /// The only eligible Containers kind.
    pub eligible_kind: PreviewKind,
    /// AWS source of the roster/state evidence.
    pub aws_source: &'static str,
    /// Units of each evidenced quantity.
    pub units: &'static str,
    /// The evidenced signal this check consumes.
    pub signal: &'static str,
    /// Grace threshold in milliseconds past the proven expiry before the
    /// environment flags.
    pub threshold_ms: i64,
    /// Observation lookback in days.
    pub lookback_days: u32,
    /// Exclusions applied before any cleanup guidance.
    pub exclusions: &'static str,
    /// Remediation for a flagged environment.
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
impl PolicyDefinition {
    /// The single Containers expired-preview-environment policy row.
    pub const CONTAINERS_EXPIRED_PREVIEW: Self = Self {
        id: CheckId::ExpiredPreviewEnvironment,
        key: "wcontainers08.expired_preview_environment",
        eligible_kind: PreviewKind::PreviewNamespace,
        aws_source: "AWS EKS DescribeCluster + Kubernetes API ListNamespaces",
        units: "timestamps in epoch milliseconds, monthly cost in USD cents",
        signal: "proven preview namespace expiry timestamp and observed Expired state; absent or unscoped state remains unknown",
        threshold_ms: 7 * 86_400_000,
        lookback_days: LOOKBACK_DAYS as u32,
        exclusions: "protection or retention flag blocks cleanup guidance",
        remediation: "delete the expired preview namespace and its workload",
    };
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i64::MIN as int <= evaluated_ms as int - expired_at_ms as int
        && evaluated_ms as int - expired_at_ms as int <= i64::MAX as int),
    result.is_some() ==> result->Some_0 as int == evaluated_ms as int - expired_at_ms as int,
))]
fn elapsed_ms(evaluated_ms: i64, expired_at_ms: i64) -> Option<i64> {
    evaluated_ms.checked_sub(expired_at_ms)
}

/// Classify one deployed preview environment against this check's threshold.
/// A priced classification reflects only the caller-supplied cost and dated
/// price evidence; it does not establish an authoritative resource quote. This
/// private result is not a public savings authorization. The same executable is
/// used by Cargo and by the Verus proof harness.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if ev.kind != PreviewKind::PreviewNamespace {
        result == Classification::NotEligible
    } else {
        match ev.state {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingState),
            Some(state) if state != PreviewState::Expired => {
                result == Classification::NotEligible
            }
            Some(_) => match ev.expired_at_ms {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingExpiry),
                Some(expired_at) if expired_at < 0 || ev.evaluated_ms < 0 => {
                    result == Classification::NotAssessed(NotAssessedReason::InvalidTimestamp)
                }
                Some(expired_at)
                    if !(i64::MIN as int <= ev.evaluated_ms as int - expired_at as int
                        && ev.evaluated_ms as int - expired_at as int <= i64::MAX as int) =>
                {
                    result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                }
                Some(_) if threshold_ms < 0 => {
                    result == Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
                }
                Some(expired_at)
                    if ev.evaluated_ms as int - expired_at as int < 0
                        || ev.evaluated_ms as int - expired_at as int > LOOKBACK_MS as int =>
                {
                    result == Classification::NotAssessed(NotAssessedReason::OutsideLookback)
                }
                Some(_) if ev.protected.is_none() => {
                    result == Classification::NotAssessed(NotAssessedReason::MissingProtection)
                }
                Some(expired_at)
                    if ev.evaluated_ms as int - expired_at as int < threshold_ms as int =>
                {
                    result == Classification::BelowThreshold {
                        expired_ms: (ev.evaluated_ms as int - expired_at as int) as i128,
                    }
                }
                Some(_) if ev.protected == Some(true) => result == Classification::Excluded,
                Some(_) => match ev.monthly_cost {
                    None => result == Classification::ExpiredUnpriced,
                    Some(cost) if cost < 0 => {
                        result == Classification::NotAssessed(NotAssessedReason::InvalidCost)
                    }
                    Some(cost) if ev.price_observed_at_ms.is_none() => {
                        result == Classification::NotAssessed(NotAssessedReason::MissingPriceDate)
                    }
                    Some(cost) if ev.price_observed_at_ms.is_some_and(|observed| {
                        observed < 0 || observed > ev.evaluated_ms
                    }) => {
                        result == Classification::NotAssessed(NotAssessedReason::InvalidPriceDate)
                    }
                    Some(cost) if ev.price_observed_at_ms.is_some_and(|observed| {
                        ev.evaluated_ms as int - observed as int > LOOKBACK_MS as int
                    }) => {
                        result == Classification::NotAssessed(NotAssessedReason::StalePriceDate)
                    }
                    Some(cost) => result == Classification::Priced { monthly_savings: cost },
                },
            },
        }
    }
))]
pub(crate) fn classify(ev: PreviewEvidence, threshold_ms: i64) -> Classification {
    if ev.kind != PreviewKind::PreviewNamespace {
        return Classification::NotEligible;
    }
    match ev.state {
        None => return Classification::NotAssessed(NotAssessedReason::MissingState),
        Some(PreviewState::Expired) => {}
        Some(_) => return Classification::NotEligible,
    }
    let expired_at = match ev.expired_at_ms {
        None => return Classification::NotAssessed(NotAssessedReason::MissingExpiry),
        Some(expired_at) => expired_at,
    };
    if expired_at < 0 || ev.evaluated_ms < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidTimestamp);
    }
    let elapsed = match elapsed_ms(ev.evaluated_ms, expired_at) {
        Some(elapsed) => i128::from(elapsed),
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if threshold_ms < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidThreshold);
    }
    let threshold = i128::from(threshold_ms);
    if elapsed < 0 || elapsed > i128::from(LOOKBACK_MS) {
        return Classification::NotAssessed(NotAssessedReason::OutsideLookback);
    }
    // Missing protection is gated before the threshold: unknown protection is
    // never assessed as BelowThreshold, only as NotAssessed(MissingProtection).
    if ev.protected.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingProtection);
    }
    if elapsed < threshold {
        return Classification::BelowThreshold {
            expired_ms: elapsed,
        };
    }
    if ev.protected == Some(true) {
        return Classification::Excluded;
    }
    match ev.monthly_cost {
        None => Classification::ExpiredUnpriced,
        Some(cost) if cost < 0 => Classification::NotAssessed(NotAssessedReason::InvalidCost),
        Some(cost) => {
            let Some(observed_at) = ev.price_observed_at_ms else {
                return Classification::NotAssessed(NotAssessedReason::MissingPriceDate);
            };
            if observed_at < 0 || observed_at > ev.evaluated_ms {
                return Classification::NotAssessed(NotAssessedReason::InvalidPriceDate);
            }
            if ev.evaluated_ms - observed_at > LOOKBACK_MS {
                return Classification::NotAssessed(NotAssessedReason::StalePriceDate);
            }
            Classification::Priced {
                monthly_savings: cost,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD_MS: i64 = 7 * DAY_MS;

    fn expired_env(days_expired: i64, cost: Option<i128>) -> PreviewEvidence {
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000 + days_expired * DAY_MS,
            monthly_cost: cost,
            price_observed_at_ms: cost.map(|_| 1_000),
            protected: Some(false),
        }
    }

    // ---- happy path ----

    #[test]
    fn expired_past_threshold_with_proven_cost_is_priced() {
        // 8 days past expiry, proven 4,500 USD cents/month.
        let c = classify(expired_env(8, Some(4_500)), THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }

    #[test]
    fn expired_without_proven_cost_is_explicitly_unpriced() {
        let c = classify(expired_env(8, None), THRESHOLD_MS);
        assert_eq!(c, Classification::ExpiredUnpriced);
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        // Exactly 7 days elapsed => Priced.
        let c = classify(expired_env(7, Some(4_500)), THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        // 6 days 23h 59m 59s elapsed => BelowThreshold.
        let mut ev = expired_env(7, Some(4_500));
        ev.evaluated_ms -= 1;
        let c = classify(ev, THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::BelowThreshold {
                expired_ms: (THRESHOLD_MS - 1) as i128
            }
        );
    }

    #[test]
    fn threshold_one_above_flags() {
        let mut ev = expired_env(7, Some(4_500));
        ev.evaluated_ms += 1;
        let c = classify(ev, THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }

    #[test]
    fn not_yet_expired_is_below_threshold_not_priced() {
        // Valid positive timestamps, expiry after evaluation: elapsed is
        // negative, still BelowThreshold, never priced.
        let ev = PreviewEvidence {
            expired_at_ms: Some(2_000_000),
            evaluated_ms: 1_000_000,
            ..expired_env(0, Some(4_500))
        };
        let c = classify(ev, THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::BelowThreshold {
                expired_ms: -1_000_000
            }
        );
    }

    // ---- eligibility isolation: counterexamples match nothing ----

    #[test]
    fn active_environment_is_not_eligible() {
        let ev = PreviewEvidence {
            state: Some(PreviewState::Active),
            expired_at_ms: None,
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(classify(ev, THRESHOLD_MS), Classification::NotEligible);
    }

    #[test]
    fn terminated_environment_is_not_eligible() {
        let ev = PreviewEvidence {
            state: Some(PreviewState::Terminated),
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(classify(ev, THRESHOLD_MS), Classification::NotEligible);
    }

    // ---- not-assessed gating (adverse cases) ----

    #[test]
    fn missing_state_is_not_assessed() {
        let ev = PreviewEvidence {
            state: None,
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::MissingState)
        );
    }

    #[test]
    fn missing_expiry_is_not_assessed() {
        let ev = PreviewEvidence {
            expired_at_ms: None,
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::MissingExpiry)
        );
    }

    #[test]
    fn negative_timestamp_is_invalid() {
        let ev = PreviewEvidence {
            expired_at_ms: Some(-1),
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::InvalidTimestamp)
        );
        let ev = PreviewEvidence {
            evaluated_ms: -1,
            ..expired_env(0, Some(4_500))
        };
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::InvalidTimestamp)
        );
    }

    #[test]
    fn expiry_outside_lookback_is_not_assessed() {
        let mut ev = expired_env(30, Some(4_500));
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
        ev.evaluated_ms += 1;
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::OutsideLookback)
        );
        ev.evaluated_ms = 999;
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::OutsideLookback)
        );
    }

    #[test]
    fn negative_threshold_is_invalid_before_comparison() {
        let future_expiry = PreviewEvidence {
            expired_at_ms: Some(2),
            evaluated_ms: 1,
            ..expired_env(0, Some(4_500))
        };
        assert_eq!(
            classify(future_expiry, -1),
            Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
        );
        assert_eq!(
            classify(expired_env(8, Some(4_500)), -1),
            Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
        );
    }

    #[test]
    fn negative_cost_is_invalid_not_savings() {
        // A negative cost would otherwise invent negative "savings".
        let c = classify(expired_env(8, Some(-4_500)), THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidCost)
        );
    }

    #[test]
    fn missing_or_invalid_price_date_is_not_assessed() {
        let priced = expired_env(8, Some(4_500));
        let missing = PreviewEvidence {
            price_observed_at_ms: None,
            ..priced
        };
        assert_eq!(
            classify(missing, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::MissingPriceDate)
        );
        for observed_at in [-1, priced.evaluated_ms + 1] {
            let invalid = PreviewEvidence {
                price_observed_at_ms: Some(observed_at),
                ..priced
            };
            assert_eq!(
                classify(invalid, THRESHOLD_MS),
                Classification::NotAssessed(NotAssessedReason::InvalidPriceDate)
            );
        }
        let stale = PreviewEvidence {
            price_observed_at_ms: Some(priced.evaluated_ms - LOOKBACK_MS - 1),
            ..priced
        };
        assert_eq!(
            classify(stale, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::StalePriceDate)
        );
        let fresh_at_boundary = PreviewEvidence {
            price_observed_at_ms: Some(priced.evaluated_ms - LOOKBACK_MS),
            ..priced
        };
        assert_eq!(
            classify(fresh_at_boundary, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }

    // ---- protection/retention exclusion ----

    #[test]
    fn protection_blocks_cleanup_guidance_even_when_priced() {
        let ev = PreviewEvidence {
            protected: Some(true),
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(classify(ev, THRESHOLD_MS), Classification::Excluded);
    }

    #[test]
    fn protection_blocks_guidance_with_adjacent_elapsed_values() {
        for days in [7, 8, 9] {
            let ev = PreviewEvidence {
                protected: Some(true),
                ..expired_env(days, Some(4_500))
            };
            assert_eq!(classify(ev, THRESHOLD_MS), Classification::Excluded);
        }
    }

    #[test]
    fn unknown_protection_is_not_assessed_not_excluded() {
        // Protection unknown: NotAssessed(MissingProtection), distinct from
        // the proven-protection Excluded, and never priced.
        let ev = PreviewEvidence {
            protected: None,
            ..expired_env(8, Some(4_500))
        };
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::MissingProtection)
        );
        assert_ne!(classify(ev, THRESHOLD_MS), Classification::Excluded);
    }

    #[test]
    fn unknown_protection_below_threshold_is_still_not_assessed() {
        // Missing protection gates before the threshold: even inside grace,
        // the outcome is NotAssessed(MissingProtection), never BelowThreshold.
        for days in [0, 6, 7] {
            let ev = PreviewEvidence {
                protected: None,
                ..expired_env(days, Some(4_500))
            };
            assert_eq!(
                classify(ev, THRESHOLD_MS),
                Classification::NotAssessed(NotAssessedReason::MissingProtection)
            );
        }
    }

    // ---- no double counting: one ID, one outcome per subject ----

    #[test]
    fn duplicate_evidence_yields_one_identical_outcome() {
        let ev = expired_env(8, Some(4_500));
        let first = classify(ev, THRESHOLD_MS);
        let second = classify(ev, THRESHOLD_MS);
        assert_eq!(first, second);
        assert_eq!(
            first,
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }

    #[test]
    fn check_id_string_is_stable() {
        assert_eq!(
            CheckId::ExpiredPreviewEnvironment.as_str(),
            "wcontainers08.expired_preview_environment"
        );
    }

    #[test]
    fn policy_row_is_stable_and_complete() {
        let policy = PolicyDefinition::CONTAINERS_EXPIRED_PREVIEW;
        assert_eq!(policy.id, CheckId::ExpiredPreviewEnvironment);
        assert_eq!(policy.key, "wcontainers08.expired_preview_environment");
        assert_eq!(policy.eligible_kind, PreviewKind::PreviewNamespace);
        assert_eq!(policy.threshold_ms, THRESHOLD_MS);
        assert_eq!(policy.lookback_days, LOOKBACK_DAYS as u32);
        assert!(policy.aws_source.contains("EKS"));
        assert!(policy.units.contains("USD cents"));
        assert!(policy.signal.contains("expiry timestamp"));
        assert!(policy.exclusions.contains("protection"));
        assert!(policy.remediation.contains("delete"));
    }

    // ---- valid -> rejected -> recovered ----

    #[test]
    fn valid_then_rejected_then_recovered_never_stales() {
        let ev = expired_env(8, Some(4_500));
        // Valid: priced.
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
        // Rejected: required field removed (no proven cost).
        let rejected = classify(
            PreviewEvidence {
                monthly_cost: None,
                price_observed_at_ms: None,
                ..ev
            },
            THRESHOLD_MS,
        );
        assert_eq!(rejected, Classification::ExpiredUnpriced);
        // Rejected again: observation interval removed (no expiry timestamp).
        let rejected = classify(
            PreviewEvidence {
                expired_at_ms: None,
                ..ev
            },
            THRESHOLD_MS,
        );
        assert_eq!(
            rejected,
            Classification::NotAssessed(NotAssessedReason::MissingExpiry)
        );
        // Recovered: same valid input prices identically; no stale rejection.
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }
}

/// Public aggregation and atomic publication boundary for this policy slice.
#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(kani)]
mod kani_proofs;
