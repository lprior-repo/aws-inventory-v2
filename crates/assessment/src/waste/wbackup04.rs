use super::micros::meets_threshold;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnneededWarmTier,

    LegalHoldExcludedCleanup,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmTierEvidence {
    Standard { tier_bytes: i128 },

    ColdConfigured,

    MissingTierSubject,

    NoColdTransition,

    Missing,

    Partial,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const ALL: [CheckId; 2] = [CheckId::UnneededWarmTier, CheckId::LegalHoldExcludedCleanup];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            CheckId::UnneededWarmTier => "wbackup04.unneeded_warm_tier",
            CheckId::LegalHoldExcludedCleanup => "wbackup04.legal_hold_excluded_cleanup",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unknown,

    RetentionActive,

    LegalHold,

    CleanupEligibleLegalHold,

    LegalHoldWithActiveRetention,

    VaultLock,

    Released,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingTierEvidence,
    MissingObservationWindow,
    MissingRate,

    PriceOfferUnavailable,
    MissingQuantity,
    UnknownProtection,
    InvalidTierBytes,
    InvalidRate,
    ArithmeticOverflow,
    MissingCleanupEligibility,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    LegalHold,
    VaultLock,
    RetentionActive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },

    BelowThreshold { monthly_cost: i128 },

    Excluded(ExclusionReason),

    NotAssessed(NotAssessedReason),

    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassificationInput {
    pub check: CheckId,
    pub evidence: WarmTierEvidence,
    pub warm_rate: Option<i128>,
    pub protection: Protection,
    pub lookback_days: i64,
    pub threshold: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const WARM_TIER_AGE_DAYS: i64 = 90;

#[cfg_attr(inventory_verus, verus_verify)]
pub const WARM_TIER_MIN_MONTHLY: i128 = 100;

#[cfg(not(inventory_verus))]
pub const GIB: i128 = 1_073_741_824;

#[path = "wbackup04/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {
    pub const GIB: i128 = 1_073_741_824;
    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }



    pub open spec fn warm_tier_applicable_spec(
        ev: WarmTierEvidence,
        lookback_days: i64,
    ) -> bool {
        match ev {
            WarmTierEvidence::Standard { .. } => lookback_days >= WARM_TIER_AGE_DAYS,
            WarmTierEvidence::ColdConfigured
            | WarmTierEvidence::NoColdTransition
            | WarmTierEvidence::MissingTierSubject
            | WarmTierEvidence::Missing
            | WarmTierEvidence::Partial => false,
        }
    }

    pub open spec fn warm_rate_cost_spec(
        warm_rate: i128,
        tier_bytes: i128,
    ) -> Result<i128, NotAssessedReason> {
        if tier_bytes < 0 {
            Err(NotAssessedReason::InvalidTierBytes)
        } else if warm_rate < 0 {
            Err(NotAssessedReason::InvalidRate)
        } else {
            let gib = (tier_bytes as int) / (GIB as int);
            let cost = gib * (warm_rate as int);
            if cost < i128::MIN as int || cost > i128::MAX as int {
                Err(NotAssessedReason::ArithmeticOverflow)
            } else {
                Ok(cost as i128)
            }
        }
    }

    pub open spec fn classify_warm_tier_spec(
        ev: WarmTierEvidence,
        warm_rate: Option<i128>,
        protection: Protection,
        lookback_days: i64,
        threshold: i128,
    ) -> Classification {
        match (ev, lookback_days < WARM_TIER_AGE_DAYS) {
            (WarmTierEvidence::NoColdTransition, _) => Classification::NotEligible,
            (_, true) => Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
            (WarmTierEvidence::MissingTierSubject, false)
            | (WarmTierEvidence::Missing, false)
            | (WarmTierEvidence::Partial, false) => {
                Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
            }
            (WarmTierEvidence::ColdConfigured, false) => {
                Classification::NotAssessed(NotAssessedReason::MissingQuantity)
            }
            (WarmTierEvidence::Standard { tier_bytes }, false) => {
                if tier_bytes < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidTierBytes)
                } else if !warm_tier_applicable_spec(ev, lookback_days) {
                    Classification::NotEligible
                } else {
                    match protection {
                        Protection::Unknown => {
                            Classification::NotAssessed(NotAssessedReason::UnknownProtection)
                        }
                        Protection::RetentionActive => {
                            Classification::Excluded(ExclusionReason::RetentionActive)
                        }
                        Protection::LegalHold | Protection::CleanupEligibleLegalHold => {
                            Classification::Excluded(ExclusionReason::LegalHold)
                        }
                        Protection::LegalHoldWithActiveRetention => {
                            Classification::Excluded(ExclusionReason::LegalHold)
                        }
                        Protection::VaultLock => {
                            Classification::Excluded(ExclusionReason::VaultLock)
                        }
                        Protection::Released => match warm_rate {
                            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                            Some(rate) => match warm_rate_cost_spec(rate, tier_bytes) {
                                Ok(cost) => threshold_classification_spec(cost, threshold),
                                Err(reason) => Classification::NotAssessed(reason),
                            },
                        },
                    }
                }
            }
        }
    }

    pub open spec fn classify_legal_hold_spec(
        ev: WarmTierEvidence,
        protection: Protection,
    ) -> Classification {
        if ev != WarmTierEvidence::ColdConfigured {
            Classification::NotEligible
        } else {
            match protection {
                Protection::Unknown => {
                    Classification::NotAssessed(NotAssessedReason::UnknownProtection)
                }
                Protection::CleanupEligibleLegalHold => {
                    Classification::Excluded(ExclusionReason::LegalHold)
                }
                Protection::LegalHold => {
                    Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility)
                }
                Protection::LegalHoldWithActiveRetention
                | Protection::RetentionActive
                | Protection::VaultLock
                | Protection::Released => Classification::NotEligible,
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: WarmTierEvidence,
        warm_rate: Option<i128>,
        protection: Protection,
        lookback_days: i64,
        threshold: i128,
    ) -> Classification {
        match check {
            CheckId::UnneededWarmTier => classify_warm_tier_spec(
                ev, warm_rate, protection, lookback_days, threshold,
            ),
            CheckId::LegalHoldExcludedCleanup => classify_legal_hold_spec(ev, protection),
        }
    }



    pub open spec fn publication_classification_spec(
        check: CheckId,
        ev: WarmTierEvidence,
        warm_rate: Option<i128>,
        protection: Protection,
        lookback_days: i64,
        threshold: i128,
    ) -> Classification {
        match (check, ev, classify_spec(check, ev, warm_rate, protection, lookback_days, threshold)) {
            (
                CheckId::UnneededWarmTier,
                WarmTierEvidence::Standard { .. },
                Classification::Priced { .. } | Classification::BelowThreshold { .. },
            )
            | (
                CheckId::UnneededWarmTier,
                WarmTierEvidence::Standard { .. },
                Classification::NotAssessed(NotAssessedReason::MissingRate),
            ) => Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
            (_, _, classification) => classification,
        }
    }

    pub open spec fn publication_monthly_savings_spec(
        classification: Classification,
    ) -> Option<i128> {
        match classification {
            Classification::Priced { monthly_savings } => {
                if monthly_savings > 0 {
                    Some(monthly_savings)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(threshold_classification_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub(crate) fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if meets_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(warm_tier_applicable_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == warm_tier_applicable_spec(*evidence, lookback_days),
))]
fn warm_tier_applicable(evidence: &WarmTierEvidence, lookback_days: i64) -> bool {
    let ev = *evidence;
    let evidence_candidate = match ev {
        WarmTierEvidence::Standard { .. } => true,
        WarmTierEvidence::ColdConfigured
        | WarmTierEvidence::NoColdTransition
        | WarmTierEvidence::MissingTierSubject
        | WarmTierEvidence::Missing
        | WarmTierEvidence::Partial => false,
    };
    flux_core::warm_tier_evidence_is_eligible(evidence_candidate, lookback_days, WARM_TIER_AGE_DAYS)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(warm_rate_cost_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == warm_rate_cost_spec(warm_rate, tier_bytes),
))]
fn warm_rate_cost(warm_rate: i128, tier_bytes: i128) -> Result<i128, NotAssessedReason> {
    if !flux_core::quantity_is_nonnegative(tier_bytes) {
        return Err(NotAssessedReason::InvalidTierBytes);
    }
    if !flux_core::rate_is_nonnegative(warm_rate) {
        return Err(NotAssessedReason::InvalidRate);
    }
    let gib = flux_core::whole_gib_units(tier_bytes);
    match flux_core::checked_product(gib, warm_rate) {
        Some(cost) => Ok(cost),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_warm_tier_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_warm_tier_spec(
        input.evidence,
        input.warm_rate,
        input.protection,
        input.lookback_days,
        input.threshold,
    ),
))]
fn classify_warm_tier(input: &ClassificationInput) -> Classification {
    let ClassificationInput {
        check: _,
        evidence: ev,
        warm_rate,
        protection,
        lookback_days,
        threshold,
    } = *input;
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_warm_tier_spec);
    }
    if let WarmTierEvidence::NoColdTransition = ev {
        return Classification::NotEligible;
    }
    if !flux_core::warm_tier_evidence_is_eligible(true, lookback_days, WARM_TIER_AGE_DAYS) {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow);
    }
    match ev {
        WarmTierEvidence::NoColdTransition => Classification::NotEligible,
        WarmTierEvidence::MissingTierSubject => {
            Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
        }
        WarmTierEvidence::Missing | WarmTierEvidence::Partial => {
            Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
        }
        WarmTierEvidence::ColdConfigured => {
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        }
        WarmTierEvidence::Standard { tier_bytes } => {
            if tier_bytes < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidTierBytes);
            }
            if !warm_tier_applicable(&ev, lookback_days) {
                return Classification::NotEligible;
            }
            match protection {
                Protection::Unknown => {
                    Classification::NotAssessed(NotAssessedReason::UnknownProtection)
                }
                Protection::RetentionActive => {
                    Classification::Excluded(ExclusionReason::RetentionActive)
                }
                Protection::LegalHold
                | Protection::CleanupEligibleLegalHold
                | Protection::LegalHoldWithActiveRetention => {
                    Classification::Excluded(ExclusionReason::LegalHold)
                }
                Protection::VaultLock => Classification::Excluded(ExclusionReason::VaultLock),
                Protection::Released => match warm_rate {
                    None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    Some(rate) => match warm_rate_cost(rate, tier_bytes) {
                        Ok(cost) => threshold_classification(cost, threshold),
                        Err(reason) => Classification::NotAssessed(reason),
                    },
                },
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_legal_hold_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_legal_hold_spec(*evidence, protection),
))]
fn classify_legal_hold(evidence: &WarmTierEvidence, protection: Protection) -> Classification {
    let ev = *evidence;
    let cold_configured = matches!(ev, WarmTierEvidence::ColdConfigured);
    let cleanup_eligible = matches!(protection, Protection::CleanupEligibleLegalHold);
    let blocks_cleanup =
        flux_core::legal_hold_cleanup_exclusion_applies(cold_configured, cleanup_eligible);
    let result = if blocks_cleanup {
        Classification::Excluded(ExclusionReason::LegalHold)
    } else {
        match (ev, protection) {
            (WarmTierEvidence::ColdConfigured, Protection::Unknown) => {
                Classification::NotAssessed(NotAssessedReason::UnknownProtection)
            }
            (WarmTierEvidence::ColdConfigured, Protection::RetentionActive) => {
                Classification::NotEligible
            }
            (WarmTierEvidence::ColdConfigured, Protection::LegalHold) => {
                Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility)
            }
            (WarmTierEvidence::ColdConfigured, Protection::LegalHoldWithActiveRetention)
            | (WarmTierEvidence::ColdConfigured, Protection::VaultLock) => {
                Classification::NotEligible
            }
            _ => Classification::NotEligible,
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_legal_hold_spec);
        assert(blocks_cleanup == (cold_configured && cleanup_eligible));
        match ev {
            WarmTierEvidence::ColdConfigured => match protection {
                Protection::Unknown => {
                    assert(ev == WarmTierEvidence::ColdConfigured);
                    assert(protection == Protection::Unknown);
                    assert(cold_configured);
                    assert(!cleanup_eligible);
                    assert(!blocks_cleanup);
                    assert(result == Classification::NotAssessed(NotAssessedReason::UnknownProtection));
                    assert(result == classify_legal_hold_spec(ev, protection));
                }
                Protection::RetentionActive => assert(result == classify_legal_hold_spec(ev, protection)),
                Protection::LegalHold => assert(result == classify_legal_hold_spec(ev, protection)),
                Protection::CleanupEligibleLegalHold => {
                    assert(ev == WarmTierEvidence::ColdConfigured);
                    assert(protection == Protection::CleanupEligibleLegalHold);
                    assert(cold_configured);
                    assert(cleanup_eligible);
                    assert(blocks_cleanup);
                    assert(result == Classification::Excluded(ExclusionReason::LegalHold));
                    assert(result == classify_legal_hold_spec(ev, protection));
                }
                Protection::LegalHoldWithActiveRetention => assert(result == classify_legal_hold_spec(ev, protection)),
                Protection::VaultLock => assert(result == classify_legal_hold_spec(ev, protection)),
                Protection::Released => {
                    assert(ev == WarmTierEvidence::ColdConfigured);
                    assert(protection == Protection::Released);
                    assert(cold_configured);
                    assert(!cleanup_eligible);
                    assert(!blocks_cleanup);
                    assert(result == Classification::NotEligible);
                    assert(result == classify_legal_hold_spec(ev, protection));
                }
            },
            _ => assert(result == classify_legal_hold_spec(ev, protection)),
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(
        input.check,
        input.evidence,
        input.warm_rate,
        input.protection,
        input.lookback_days,
        input.threshold,
    ),
))]
#[must_use]
pub fn classify(input: &ClassificationInput) -> Classification {
    match input.check {
        CheckId::UnneededWarmTier => classify_warm_tier(input),
        CheckId::LegalHoldExcludedCleanup => classify_legal_hold(&input.evidence, input.protection),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(publication_classification_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == publication_classification_spec(
        input.check,
        input.evidence,
        input.warm_rate,
        input.protection,
        input.lookback_days,
        input.threshold,
    ),
))]
#[must_use]
pub fn classify_for_publication(input: &ClassificationInput) -> Classification {
    let classification = classify(input);
    match (input.check, input.evidence, classification) {
        (
            CheckId::UnneededWarmTier,
            WarmTierEvidence::Standard { .. },
            Classification::Priced { .. } | Classification::BelowThreshold { .. },
        )
        | (
            CheckId::UnneededWarmTier,
            WarmTierEvidence::Standard { .. },
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        ) => Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
        (_, _, matched_classification) => matched_classification,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(publication_monthly_savings_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == publication_monthly_savings_spec(*classification),
))]
#[must_use]
pub fn publication_monthly_savings(classification: &Classification) -> Option<i128> {
    match *classification {
        Classification::Priced { monthly_savings } if monthly_savings > 0 => Some(monthly_savings),
        Classification::Priced { .. }
        | Classification::BelowThreshold { .. }
        | Classification::Excluded(_)
        | Classification::NotAssessed(_)
        | Classification::NotEligible => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = WARM_TIER_MIN_MONTHLY;

    #[test]
    fn missing_tier_subject_fails_closed_even_with_an_available_rate() {
        assert_eq!(
            classify(&ClassificationInput {
                check: CheckId::UnneededWarmTier,
                evidence: WarmTierEvidence::MissingTierSubject,
                warm_rate: Some(250),
                protection: Protection::Released,
                lookback_days: WARM_TIER_AGE_DAYS,
                threshold: THRESHOLD,
            }),
            Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
        );
    }

    #[test]
    fn cold_configured_without_quantity_never_prices_the_rate() {
        assert_eq!(
            classify(&ClassificationInput {
                check: CheckId::UnneededWarmTier,
                evidence: WarmTierEvidence::ColdConfigured,
                warm_rate: Some(250),
                protection: Protection::Released,
                lookback_days: WARM_TIER_AGE_DAYS,
                threshold: THRESHOLD,
            }),
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
    }

    #[test]
    fn standard_tier_bytes_price_the_proven_quantity() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 3 * GIB,
        };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(100),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 300
            }
        );
    }

    #[test]
    fn standard_tier_bytes_convert_to_whole_gib_months_before_multiplying() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 3 * GIB + GIB / 2,
        };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(100),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 300
            }
        );
    }

    #[test]
    fn threshold_exact_equality_flags() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(100),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: 100,
        });
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(99),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: 100,
        });
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 99 });
    }

    #[test]
    fn threshold_one_above_flags() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(202),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: 201,
        });
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 202
            }
        );
    }

    #[test]
    fn no_cold_transition_is_not_eligible_for_warm_tier_check() {
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: WarmTierEvidence::NoColdTransition,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn partial_tier_evidence_is_not_assessed_not_zero() {
        for ev in [
            WarmTierEvidence::MissingTierSubject,
            WarmTierEvidence::Missing,
            WarmTierEvidence::Partial,
        ] {
            let c = classify(&ClassificationInput {
                check: CheckId::UnneededWarmTier,
                evidence: ev,
                warm_rate: Some(500),
                protection: Protection::Released,
                lookback_days: WARM_TIER_AGE_DAYS,
                threshold: THRESHOLD,
            });
            assert_eq!(
                c,
                Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
            );
        }
    }

    #[test]
    fn observation_window_threshold_is_measured_in_days() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let short = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: 89,
            threshold: THRESHOLD,
        });
        assert_eq!(
            short,
            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
        );
        let exact = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            exact,
            Classification::Priced {
                monthly_savings: 500
            }
        );
    }

    #[test]
    fn warm_tier_never_prices_protected_subjects() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 10 * GIB,
        };
        for (protection, expected) in [
            (
                Protection::RetentionActive,
                ExclusionReason::RetentionActive,
            ),
            (Protection::LegalHold, ExclusionReason::LegalHold),
            (Protection::VaultLock, ExclusionReason::VaultLock),
        ] {
            let c = classify(&ClassificationInput {
                check: CheckId::UnneededWarmTier,
                evidence: ev,
                warm_rate: Some(500),
                protection: protection,
                lookback_days: WARM_TIER_AGE_DAYS,
                threshold: THRESHOLD,
            });
            assert_eq!(c, Classification::Excluded(expected));
        }
    }

    #[test]
    fn warm_tier_never_prices_unknown_protection() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 10 * GIB,
        };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(500),
            protection: Protection::Unknown,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::UnknownProtection)
        );
    }

    #[test]
    fn legal_hold_check_requires_cleanup_eligibility_before_exclusion() {
        for (protection, expected) in [
            (Protection::RetentionActive, Classification::NotEligible),
            (
                Protection::LegalHold,
                Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility),
            ),
            (
                Protection::CleanupEligibleLegalHold,
                Classification::Excluded(ExclusionReason::LegalHold),
            ),
            (Protection::VaultLock, Classification::NotEligible),
        ] {
            let classification = classify(&ClassificationInput {
                check: CheckId::LegalHoldExcludedCleanup,
                evidence: WarmTierEvidence::ColdConfigured,
                warm_rate: Some(500),
                protection: protection,
                lookback_days: WARM_TIER_AGE_DAYS,
                threshold: THRESHOLD,
            });
            assert_eq!(classification, expected);
        }
    }

    #[test]
    fn legal_hold_check_never_prices_unknown_protection() {
        let c = classify(&ClassificationInput {
            check: CheckId::LegalHoldExcludedCleanup,
            evidence: WarmTierEvidence::ColdConfigured,
            warm_rate: Some(500),
            protection: Protection::Unknown,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::UnknownProtection)
        );
    }

    #[test]
    fn released_protection_is_not_eligible_for_the_hold_check() {
        let c = classify(&ClassificationInput {
            check: CheckId::LegalHoldExcludedCleanup,
            evidence: WarmTierEvidence::ColdConfigured,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn missing_rate_is_not_assessed() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: None,
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn missing_observation_window_is_not_assessed() {
        for lookback_days in [-1, 0] {
            let c = classify(&ClassificationInput {
                check: CheckId::UnneededWarmTier,
                evidence: WarmTierEvidence::Standard {
                    tier_bytes: 10 * GIB,
                },
                warm_rate: Some(500),
                protection: Protection::Released,
                lookback_days: lookback_days,
                threshold: THRESHOLD,
            });
            assert_eq!(
                c,
                Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
            );
        }
    }

    #[test]
    fn negative_tier_bytes_is_invalid_not_zero() {
        let ev = WarmTierEvidence::Standard { tier_bytes: -1 };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(100),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidTierBytes)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate_not_savings() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(-100),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: i128::MAX,
        };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(i128::MAX),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 10 * GIB,
        };
        let warm = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        let hold = classify(&ClassificationInput {
            check: CheckId::LegalHoldExcludedCleanup,
            evidence: WarmTierEvidence::ColdConfigured,
            warm_rate: Some(500),
            protection: Protection::LegalHold,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });

        assert_eq!(
            warm,
            Classification::Priced {
                monthly_savings: 5000
            }
        );
        assert_eq!(
            hold,
            Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility)
        );
        assert_ne!(
            CheckId::UnneededWarmTier.as_str(),
            CheckId::LegalHoldExcludedCleanup.as_str()
        );
    }

    #[test]
    fn duplicate_classification_is_idempotent() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 10 * GIB,
        };
        let a = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        let b = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(500),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(a, b);
    }

    #[test]
    fn zero_cost_below_positive_threshold() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(0),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: THRESHOLD,
        });
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(&ClassificationInput {
            check: CheckId::UnneededWarmTier,
            evidence: ev,
            warm_rate: Some(0),
            protection: Protection::Released,
            lookback_days: WARM_TIER_AGE_DAYS,
            threshold: 0,
        });
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
        assert_eq!(
            threshold_classification(1, 0),
            Classification::Priced { monthly_savings: 1 }
        );
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::UnneededWarmTier.as_str(),
            "wbackup04.unneeded_warm_tier"
        );
        assert_eq!(
            CheckId::LegalHoldExcludedCleanup.as_str(),
            "wbackup04.legal_hold_excluded_cleanup"
        );
        assert_eq!(CheckId::ALL.len(), 2);
    }

    #[test]
    fn legal_hold_check_ignores_unmatched_subjects() {
        for ev in [
            WarmTierEvidence::NoColdTransition,
            WarmTierEvidence::Missing,
            WarmTierEvidence::Partial,
            WarmTierEvidence::Standard {
                tier_bytes: 10 * GIB,
            },
        ] {
            let c = classify(&ClassificationInput {
                check: CheckId::LegalHoldExcludedCleanup,
                evidence: ev,
                warm_rate: Some(500),
                protection: Protection::LegalHold,
                lookback_days: WARM_TIER_AGE_DAYS,
                threshold: THRESHOLD,
            });
            assert_eq!(c, Classification::NotEligible);
        }
    }
}
