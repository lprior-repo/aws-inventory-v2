#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wcontainers08/flux_core.rs"]
mod flux_core;
const LOOKBACK_DAYS: u32 = 30;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiredPreviewEnvironment,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExpiredPreviewEnvironment => "wcontainers08.expired_preview_environment",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    PreviewNamespace,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewState {
    Active,
    Expired,
    Terminated,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewEvidence {
    pub kind: PreviewKind,
    pub state: Option<PreviewState>,
    pub expired_at_ms: Option<i64>,
    pub evaluated_ms: i64,
    pub monthly_cost: Option<i128>,
    pub price_observed_at_ms: Option<i64>,
    pub protected: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingState,
    MissingProtection,
    MissingExpiry,
    InvalidTimestamp,
    InvalidCost,
    MissingPriceDate,
    InvalidPriceDate,
    StalePriceDate,
    InvalidThreshold,
    ArithmeticOverflow,
    OutsideLookback,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    ExpiredUnpriced,
    Excluded,
    NotAssessed(NotAssessedReason),
    NotEligible,
    BelowThreshold { expired_ms: i128 },
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingDependencyScope,
    InvalidQuoteAmount,
    WrongQuoteCurrency,
    WrongQuoteUnit,
    WrongQuoteSubject,
    WrongQuoteScope,
    Evidence(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingProvenMonthlyCost,
    NoResourceBoundMonthlyQuote,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Priced { monthly_savings_usd_cents: i128 },
    Unpriced(UnpricedReason),
    NotAssessed(UnknownReason),
    Excluded,
    BelowThreshold { expired_ms: i128 },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match classification {
        Classification::Priced { .. } => Some(Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)),
        Classification::ExpiredUnpriced => Some(Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost)),
        Classification::Excluded => Some(Outcome::Excluded),
        Classification::NotAssessed(reason) => Some(Outcome::NotAssessed(UnknownReason::Evidence(reason))),
        Classification::NotEligible => None,
        Classification::BelowThreshold { expired_ms } => Some(Outcome::BelowThreshold { expired_ms }),
    }
))]
pub fn project(classification: Classification) -> Option<Outcome> {
    match classification {
        Classification::Priced { .. } => Some(Outcome::Unpriced(
            UnpricedReason::NoResourceBoundMonthlyQuote,
        )),
        Classification::ExpiredUnpriced => {
            Some(Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost))
        }
        Classification::Excluded => Some(Outcome::Excluded),
        Classification::NotAssessed(reason) => {
            Some(Outcome::NotAssessed(UnknownReason::Evidence(reason)))
        }
        Classification::NotEligible => None,
        Classification::BelowThreshold { expired_ms } => {
            Some(Outcome::BelowThreshold { expired_ms })
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match classification {
        Classification::NotEligible => None,
        classification => {
            if scope_missing {
                Some(Outcome::NotAssessed(UnknownReason::MissingDependencyScope))
            } else if quote_error.is_some() {
                Some(Outcome::NotAssessed(quote_error.unwrap()))
            } else {
                match classification {
                    Classification::Priced { .. } => Some(Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)),
                    Classification::ExpiredUnpriced => Some(Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost)),
                    Classification::Excluded => Some(Outcome::Excluded),
                    Classification::NotAssessed(reason) => Some(Outcome::NotAssessed(UnknownReason::Evidence(reason))),
                    Classification::NotEligible => None,
                    Classification::BelowThreshold { expired_ms } => Some(Outcome::BelowThreshold { expired_ms }),
                }
            }
        }
    }
))]
pub fn project_consumer(
    classification: Classification,
    scope_missing: bool,
    quote_error: Option<UnknownReason>,
) -> Option<Outcome> {
    match classification {
        Classification::NotEligible => None,
        classification => {
            if scope_missing {
                return Some(Outcome::NotAssessed(UnknownReason::MissingDependencyScope));
            }
            if let Some(reason) = quote_error {
                return Some(Outcome::NotAssessed(reason));
            }
            project(classification)
        }
    }
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDefinition {
    pub id: CheckId,
    pub key: &'static str,
    pub eligible_kind: PreviewKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold_ms: i64,
    pub lookback_days: u32,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
impl PolicyDefinition {
    pub const CONTAINERS_EXPIRED_PREVIEW: Self = Self {
        id: CheckId::ExpiredPreviewEnvironment,
        key: "wcontainers08.expired_preview_environment",
        eligible_kind: PreviewKind::PreviewNamespace,
        aws_source: "AWS EKS DescribeCluster + Kubernetes API ListNamespaces",
        units: "timestamps in epoch milliseconds, monthly cost in USD cents",
        signal: "proven preview namespace expiry timestamp and observed Expired state; absent or unscoped state remains unknown",
        threshold_ms: flux_core::days_to_milliseconds(7),
        lookback_days: LOOKBACK_DAYS,
        exclusions: "protection or retention flag blocks cleanup guidance",
        remediation: "delete the expired preview namespace and its workload",
    };
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    ev.kind == PreviewKind::PreviewNamespace,
    ensures match ev.state {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingState),
            Some(PreviewState::Active) => result == Classification::NotEligible,
            Some(PreviewState::Terminated) => result == Classification::NotEligible,
            Some(PreviewState::Expired) => match ev.expired_at_ms {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingExpiry),
                Some(expired_at) if expired_at < 0 || ev.evaluated_ms < 0 => {
                    result == Classification::NotAssessed(NotAssessedReason::InvalidTimestamp)
                }
                Some(expired_at)
                    if ((ev.evaluated_ms as int) - (expired_at as int)) < (-9223372036854775808int)
                        || ((ev.evaluated_ms as int) - (expired_at as int)) > 9223372036854775807int =>
                {
                    result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                }
                Some(_) if threshold_ms < 0 => {
                    result == Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
                }
                Some(expired_at)
                    if ((ev.evaluated_ms as int) - (expired_at as int)) < 0
                        && ev.protected.is_none() =>
                {
                    result == Classification::NotAssessed(NotAssessedReason::MissingProtection)
                }
                Some(expired_at)
                    if ((ev.evaluated_ms as int) - (expired_at as int)) < 0 =>
                {
                    result == Classification::BelowThreshold {
                        expired_ms: (((ev.evaluated_ms as int) - (expired_at as int))) as i128,
                    }
                }
                Some(expired_at)
                    if ((ev.evaluated_ms as int) - (expired_at as int)) > 2_592_000_000int =>
                {
                    result == Classification::NotAssessed(NotAssessedReason::OutsideLookback)
                }
                Some(_) if ev.protected.is_none() => {
                    result == Classification::NotAssessed(NotAssessedReason::MissingProtection)
                }
                Some(expired_at)
                    if ((ev.evaluated_ms as int) - (expired_at as int)) < (threshold_ms as int) =>
                {
                    result == Classification::BelowThreshold {
                        expired_ms: (((ev.evaluated_ms as int) - (expired_at as int))) as i128,
                    }
                }
                Some(_) if ev.protected == Some(true) => result == Classification::Excluded,
                Some(_) => match ev.monthly_cost {
                    None => result == Classification::ExpiredUnpriced,
                    Some(cost) if cost < 0 => {
                        result == Classification::NotAssessed(NotAssessedReason::InvalidCost)
                    }
                    Some(cost) => match ev.price_observed_at_ms {
                        None => result == Classification::NotAssessed(NotAssessedReason::MissingPriceDate),
                        Some(observed) if observed < 0 || observed > ev.evaluated_ms => {
                            result == Classification::NotAssessed(NotAssessedReason::InvalidPriceDate)
                        }
                        Some(observed)
                            if (ev.evaluated_ms as int) - (observed as int) > 2_592_000_000int =>
                        {
                            result == Classification::NotAssessed(NotAssessedReason::StalePriceDate)
                        }
                        Some(_) => result == Classification::Priced { monthly_savings: cost },
                    },
                },
            },
        }
))]
pub(crate) fn classify(ev: PreviewEvidence, threshold_ms: i64) -> Classification {
    match ev.kind {
        PreviewKind::PreviewNamespace => {}
    }
    match ev.state {
        None => return Classification::NotAssessed(NotAssessedReason::MissingState),
        Some(PreviewState::Expired) => {}
        Some(PreviewState::Active) => return Classification::NotEligible,
        Some(PreviewState::Terminated) => return Classification::NotEligible,
    }
    let expired_at = match ev.expired_at_ms {
        None => return Classification::NotAssessed(NotAssessedReason::MissingExpiry),
        Some(expired_at) => expired_at,
    };
    if !flux_core::expiry_timestamps_are_nonnegative(expired_at, ev.evaluated_ms) {
        return Classification::NotAssessed(NotAssessedReason::InvalidTimestamp);
    }
    let elapsed =
        flux_core::elapsed_difference_ms(i128::from(ev.evaluated_ms), i128::from(expired_at));
    if flux_core::elapsed_outside_i64(elapsed) {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    }
    if flux_core::threshold_is_invalid(threshold_ms) {
        return Classification::NotAssessed(NotAssessedReason::InvalidThreshold);
    }
    let threshold = i128::from(threshold_ms);
    if elapsed < 0 {
        if ev.protected.is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingProtection);
        }
        return Classification::BelowThreshold {
            expired_ms: elapsed,
        };
    }
    if !flux_core::elapsed_within_lookback(elapsed, i128::from(flux_core::lookback_milliseconds()))
    {
        return Classification::NotAssessed(NotAssessedReason::OutsideLookback);
    }
    if ev.protected.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingProtection);
    }
    if !flux_core::threshold_reached(elapsed, threshold) {
        return Classification::BelowThreshold {
            expired_ms: elapsed,
        };
    }
    if ev.protected == Some(true) {
        return Classification::Excluded;
    }
    match ev.monthly_cost {
        None => Classification::ExpiredUnpriced,
        Some(cost) if flux_core::monthly_cost_invalid(cost) => {
            Classification::NotAssessed(NotAssessedReason::InvalidCost)
        }
        Some(cost) => {
            let Some(observed_at) = ev.price_observed_at_ms else {
                return Classification::NotAssessed(NotAssessedReason::MissingPriceDate);
            };
            if flux_core::price_timestamp_invalid(ev.evaluated_ms, observed_at) {
                return Classification::NotAssessed(NotAssessedReason::InvalidPriceDate);
            }
            if flux_core::price_timestamp_stale(
                ev.evaluated_ms,
                observed_at,
                flux_core::lookback_milliseconds(),
            ) {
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

    const THRESHOLD_MS: i64 = flux_core::days_to_milliseconds(7);
    const LOOKBACK_MS: i64 = flux_core::lookback_milliseconds();

    fn expired_env(days_expired: i64, cost: Option<i128>) -> PreviewEvidence {
        PreviewEvidence {
            kind: PreviewKind::PreviewNamespace,
            state: Some(PreviewState::Expired),
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64.saturating_add(flux_core::days_to_milliseconds(days_expired)),
            monthly_cost: cost,
            price_observed_at_ms: cost.map(|_| 1_000),
            protected: Some(false),
        }
    }

    #[test]
    fn expired_past_threshold_with_proven_cost_is_priced() {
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

    #[test]
    fn threshold_exact_equality_flags() {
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
        let mut ev = expired_env(7, Some(4_500));
        ev.evaluated_ms -= 1;
        let c = classify(ev, THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::BelowThreshold {
                expired_ms: i128::from(THRESHOLD_MS - 1)
            }
        );
    }

    #[test]
    fn threshold_one_above_flags() {
        let mut ev = expired_env(7, Some(4_500));
        ev.evaluated_ms = ev.evaluated_ms.saturating_add(1);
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
        let boundary = PreviewEvidence {
            expired_at_ms: Some(1_000),
            evaluated_ms: 1_000i64.saturating_add(LOOKBACK_MS),
            ..expired_env(0, Some(4_500))
        };
        assert_eq!(
            classify(boundary, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
        let outside = PreviewEvidence {
            evaluated_ms: 1_001i64.saturating_add(LOOKBACK_MS),
            ..boundary
        };
        assert_eq!(
            classify(outside, THRESHOLD_MS),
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
        let c = classify(expired_env(8, Some(-4_500)), THRESHOLD_MS);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidCost)
        );
    }

    #[test]
    fn missing_or_invalid_price_date_is_not_assessed() {
        let mut priced = expired_env(8, Some(4_500));
        priced.evaluated_ms = 1_000i64.saturating_add(40i64.saturating_mul(LOOKBACK_MS / 30));
        priced.expired_at_ms = Some(
            priced
                .evaluated_ms
                .saturating_sub(8i64.saturating_mul(LOOKBACK_MS / 30)),
        );
        let missing = PreviewEvidence {
            price_observed_at_ms: None,
            ..priced
        };
        assert_eq!(
            classify(missing, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::MissingPriceDate)
        );
        for observed_at in [-1, priced.evaluated_ms.saturating_add(1)] {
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
            price_observed_at_ms: Some(
                priced
                    .evaluated_ms
                    .saturating_sub(LOOKBACK_MS)
                    .saturating_sub(1),
            ),
            ..priced
        };
        assert_eq!(
            classify(stale, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::StalePriceDate)
        );
        let fresh_at_boundary = PreviewEvidence {
            price_observed_at_ms: Some(priced.evaluated_ms.saturating_sub(LOOKBACK_MS)),
            ..priced
        };
        assert_eq!(
            classify(fresh_at_boundary, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }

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
        assert_eq!(policy.lookback_days, 30);
        assert!(policy.aws_source.contains("EKS"));
        assert!(policy.units.contains("USD cents"));
        assert!(policy.signal.contains("expiry timestamp"));
        assert!(policy.exclusions.contains("protection"));
        assert!(policy.remediation.contains("delete"));
    }

    #[test]
    fn valid_then_rejected_then_recovered_never_stales() {
        let ev = expired_env(8, Some(4_500));
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
        let rejected = classify(
            PreviewEvidence {
                monthly_cost: None,
                price_observed_at_ms: None,
                ..ev
            },
            THRESHOLD_MS,
        );
        assert_eq!(rejected, Classification::ExpiredUnpriced);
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
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::Priced {
                monthly_savings: 4_500
            }
        );
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub mod consumer;

#[cfg(kani)]
mod kani_proofs;
