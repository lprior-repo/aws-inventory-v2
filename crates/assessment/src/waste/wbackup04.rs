//! wbackup04 — Backup waste checks: `backup.unneeded_warm_tier` and
//! `backup.legal_hold_excluded_cleanup`.
//!
//! Pure, deterministic, table-driven; no I/O. Each check isolates one subject:
//! a Backup recovery point only ever matches the warm-tier check and a Backup
//! selection only ever matches the legal-hold check, so exactly one check ID,
//! one evidence summary and one explicit economic effect are emitted per
//! subject. Missing or partial evidence yields [`Classification::NotAssessed`].
//! Pricing joins only on proven quantities. [`WarmTierEvidence::ColdConfigured`]
//! proves the warm tier is unneeded but carries no byte quantity, so it can
//! never be priced — a resolved rate alone is not a cost.
//!
//! `lookback_days` is an observation window in days and `tier_bytes` is a
//! quantity in bytes; the two units are never compared. Warm-tier eligibility
//! requires a positive observation window of at least [`WARM_TIER_AGE_DAYS`].
//! The pure classifier permits modeled rates to prove arithmetic only; the
//! production consumer supplies no rate because the published index has no
//! supported AWS Backup price mapping, so every candidate is not-assessed. No
//! scalar rate supplied alongside hygiene evidence is billing authority.
//! In the pure model, only a strictly positive cost meeting the threshold and
//! proven-released protection produces a priced result. Production publication
//! remains not-assessed until an AWS offer resolves. Unknown protection is
//! not-assessed; active retention, legal hold, or Vault Lock is explicitly
//! excluded with no cleanup guidance. Hygiene alone is never a billing claim.

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// A recovery point whose bytes sit in a warm Backup storage tier while
    /// its retention window no longer needs warm storage.
    UnneededWarmTier,
    /// An expired recovery point protected by a legal hold: cleanup is
    /// blocked and no waste claim is emitted.
    LegalHoldExcludedCleanup,
}

/// The evidence state used to classify one Backup subject's warm tier.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmTierEvidence {
    /// S3 Standard-class warm storage with proven tier bytes.
    Standard { tier_bytes: i128 },
    /// A cold transition was configured: the warm tier is not needed, but no
    /// byte quantity is proven, so this evidence alone is never priced.
    ColdConfigured,
    /// AWS Backup omitted the required lifecycle response subject. A separately
    /// reported BackupSizeInBytes is not proven warm-tier quantity.
    MissingTierSubject,
    /// No lifecycle transition is configured: the subject does not match.
    NoColdTransition,
    /// The tier evidence was sampled but is incomplete.
    Missing,
    /// The tier evidence was observed but not fully proven.
    Partial,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const ALL: [CheckId; 2] = [CheckId::UnneededWarmTier, CheckId::LegalHoldExcludedCleanup];

    pub fn as_str(self) -> &'static str {
        match self {
            CheckId::UnneededWarmTier => "wbackup04.unneeded_warm_tier",
            CheckId::LegalHoldExcludedCleanup => "wbackup04.legal_hold_excluded_cleanup",
        }
    }
}

/// The protection state of the subject, including the case where protection
/// cannot be determined. Only [`Protection::Released`] can ever be priced.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    /// Protection state unknown: the subject is not-assessed, never priced.
    Unknown,
    /// The retention window has not expired: cleanup is blocked.
    RetentionActive,
    /// A legal hold is active, but retention expiry has not been proven.
    LegalHold,
    /// Retention eligibility is independently proven while a legal hold is active.
    CleanupEligibleLegalHold,
    /// A legal hold is active while retention still blocks cleanup.
    LegalHoldWithActiveRetention,
    /// An active Vault Lock blocks cleanup.
    VaultLock,
    /// Retention expired with no hold or lock: cleanup is realizable.
    Released,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingTierEvidence,
    MissingObservationWindow,
    MissingRate,
    /// AWS Backup warm-tier quantity has no supported offer mapping in the published price index.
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
    /// Internal model outcome in minor units; production Backup publication
    /// requires a resolved AWS offer and never receives caller-supplied cents.
    Priced { monthly_savings: i128 },
    /// Internal model outcome below threshold, in minor units.
    BelowThreshold { monthly_cost: i128 },
    /// Cleanup guidance is blocked by an active protection or retention.
    Excluded(ExclusionReason),
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The subject does not match this check's eligibility.
    NotEligible,
}

/// Minimum evidenced warm-tier observation window, in days.
#[cfg_attr(inventory_verus, verus_verify)]
pub const WARM_TIER_AGE_DAYS: i64 = 90;
/// Minimum monthly claim threshold, in minor currency units (USD cents).
#[cfg_attr(inventory_verus, verus_verify)]
pub const WARM_TIER_MIN_MONTHLY: i128 = 100;

#[cfg_attr(inventory_verus, verus_verify)]
pub const GIB: i128 = flux_core::GIB;

mod flux_core;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    /// Days determine whether the observation window is sufficient; bytes are
    /// exclusively the priced quantity and are never compared with days.
    pub open spec fn warm_tier_applicable_spec(
        ev: WarmTierEvidence,
        lookback_days: i64,
    ) -> bool {
        match ev {
            WarmTierEvidence::Standard { .. } | WarmTierEvidence::ColdConfigured => {
                lookback_days >= WARM_TIER_AGE_DAYS
            }
            WarmTierEvidence::NoColdTransition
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
            if cost > i128::MAX as int {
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
        if lookback_days < WARM_TIER_AGE_DAYS {
            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
        } else {
            match ev {
                WarmTierEvidence::NoColdTransition => Classification::NotEligible,
                WarmTierEvidence::MissingTierSubject
                | WarmTierEvidence::Missing
                | WarmTierEvidence::Partial => {
                    Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
                }
                WarmTierEvidence::ColdConfigured => {
                    Classification::NotAssessed(NotAssessedReason::MissingQuantity)
                }
                WarmTierEvidence::Standard { tier_bytes } => {
                    if tier_bytes < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidTierBytes)
                    } else if !warm_tier_applicable_spec(ev, lookback_days) {
                        Classification::NotEligible
                    } else {
                        match protection {
                            Protection::Unknown => Classification::NotAssessed(
                                NotAssessedReason::UnknownProtection,
                            ),
                            Protection::RetentionActive => Classification::Excluded(
                                ExclusionReason::RetentionActive,
                            ),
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
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingRate,
                                ),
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
    if flux_core::threshold_is_met(cost, threshold) {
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
    result == warm_tier_applicable_spec(ev, lookback_days),
))]
fn warm_tier_applicable(ev: WarmTierEvidence, lookback_days: i64) -> bool {
    let evidence_candidate = match ev {
        WarmTierEvidence::Standard { .. } | WarmTierEvidence::ColdConfigured => true,
        WarmTierEvidence::NoColdTransition
        | WarmTierEvidence::MissingTierSubject
        | WarmTierEvidence::Missing
        | WarmTierEvidence::Partial => false,
    };
    flux_core::warm_tier_evidence_is_eligible(evidence_candidate, lookback_days, WARM_TIER_AGE_DAYS)
}

/// Convert proven bytes to whole GiB-months and multiply by the modeled rate
/// with checked arithmetic; overflow and invalid values fail closed. A caller
/// scalar is not published as billing authority by the Backup consumer.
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
    match gib.checked_mul(warm_rate) {
        Some(cost) => Ok(cost),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_warm_tier_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_warm_tier_spec(ev, warm_rate, protection, lookback_days, threshold),
))]
fn classify_warm_tier(
    ev: WarmTierEvidence,
    warm_rate: Option<i128>,
    protection: Protection,
    lookback_days: i64,
    threshold: i128,
) -> Classification {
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
            if !warm_tier_applicable(ev, lookback_days) {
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
    result == classify_legal_hold_spec(ev, protection),
))]
fn classify_legal_hold(ev: WarmTierEvidence, protection: Protection) -> Classification {
    if flux_core::legal_hold_cleanup_exclusion_applies(
        ev == WarmTierEvidence::ColdConfigured,
        protection == Protection::CleanupEligibleLegalHold,
    ) {
        return Classification::Excluded(ExclusionReason::LegalHold);
    }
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
        | (WarmTierEvidence::ColdConfigured, Protection::VaultLock) => Classification::NotEligible,
        _ => Classification::NotEligible,
    }
}

/// Classify one subject through the single production pure core. The Verus
/// specification is a bridge for this function, not a second implementation.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, warm_rate, protection, lookback_days, threshold),
))]
pub fn classify(
    check: CheckId,
    ev: WarmTierEvidence,
    warm_rate: Option<i128>,
    protection: Protection,
    lookback_days: i64,
    threshold: i128,
) -> Classification {
    match check {
        CheckId::UnneededWarmTier => {
            classify_warm_tier(ev, warm_rate, protection, lookback_days, threshold)
        }
        CheckId::LegalHoldExcludedCleanup => classify_legal_hold(ev, protection),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = WARM_TIER_MIN_MONTHLY;

    // ---- warm tier happy path: priced only from proven bytes ----

    #[test]
    fn missing_tier_subject_fails_closed_even_with_an_available_rate() {
        assert_eq!(
            classify(
                CheckId::UnneededWarmTier,
                WarmTierEvidence::MissingTierSubject,
                Some(250),
                Protection::Released,
                WARM_TIER_AGE_DAYS,
                THRESHOLD,
            ),
            Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
        );
    }

    #[test]
    fn cold_configured_without_quantity_never_prices_the_rate() {
        assert_eq!(
            classify(
                CheckId::UnneededWarmTier,
                WarmTierEvidence::ColdConfigured,
                Some(250),
                Protection::Released,
                WARM_TIER_AGE_DAYS,
                THRESHOLD,
            ),
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
    }

    // ---- warm tier happy path: priced only from proven bytes ----

    #[test]
    fn standard_tier_bytes_price_the_proven_quantity() {
        // 3 GiB warm bytes @100/GiB-mo = 300 >= 100.
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 3 * GIB,
        };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(100),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 300
            }
        );
    }

    #[test]
    fn standard_tier_bytes_convert_to_whole_gib_months_before_multiplying() {
        // 3.5 GiB converts to 3 GiB-months before the rate is applied.
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 3 * GIB + GIB / 2,
        };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(100),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 300
            }
        );
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(100),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            100,
        );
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
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(99),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            100,
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 99 });
    }

    #[test]
    fn threshold_one_above_flags() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(202),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            201,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 202
            }
        );
    }

    // ---- eligibility isolation ----

    #[test]
    fn no_cold_transition_is_not_eligible_for_warm_tier_check() {
        let c = classify(
            CheckId::UnneededWarmTier,
            WarmTierEvidence::NoColdTransition,
            Some(500),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn partial_tier_evidence_is_not_assessed_not_zero() {
        for ev in [
            WarmTierEvidence::MissingTierSubject,
            WarmTierEvidence::Missing,
            WarmTierEvidence::Partial,
        ] {
            let c = classify(
                CheckId::UnneededWarmTier,
                ev,
                Some(500),
                Protection::Released,
                WARM_TIER_AGE_DAYS,
                THRESHOLD,
            );
            assert_eq!(
                c,
                Classification::NotAssessed(NotAssessedReason::MissingTierEvidence)
            );
        }
    }

    #[test]
    fn observation_window_threshold_is_measured_in_days() {
        // Byte quantity does not substitute for the required 90-day window.
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let short = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(500),
            Protection::Released,
            89,
            THRESHOLD,
        );
        assert_eq!(
            short,
            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
        );
        let exact = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(500),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            exact,
            Classification::Priced {
                monthly_savings: 500
            }
        );
    }

    // ---- protection: protected and unknown-protection subjects never price, both IDs ----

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
            let c = classify(
                CheckId::UnneededWarmTier,
                ev,
                Some(500),
                protection,
                WARM_TIER_AGE_DAYS,
                THRESHOLD,
            );
            assert_eq!(c, Classification::Excluded(expected));
        }
    }

    #[test]
    fn warm_tier_never_prices_unknown_protection() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 10 * GIB,
        };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(500),
            Protection::Unknown,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::UnknownProtection)
        );
    }

    #[test]
    fn legal_hold_check_excludes_blocked_actions_and_never_prices() {
        for (protection, expected) in [
            (
                Protection::RetentionActive,
                ExclusionReason::RetentionActive,
            ),
            (Protection::LegalHold, ExclusionReason::LegalHold),
            (Protection::VaultLock, ExclusionReason::VaultLock),
        ] {
            let c = classify(
                CheckId::LegalHoldExcludedCleanup,
                WarmTierEvidence::ColdConfigured,
                Some(500),
                protection,
                WARM_TIER_AGE_DAYS,
                THRESHOLD,
            );
            assert_eq!(c, Classification::Excluded(expected));
        }
    }

    #[test]
    fn legal_hold_check_never_prices_unknown_protection() {
        let c = classify(
            CheckId::LegalHoldExcludedCleanup,
            WarmTierEvidence::ColdConfigured,
            Some(500),
            Protection::Unknown,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::UnknownProtection)
        );
    }

    #[test]
    fn released_protection_is_not_eligible_for_the_hold_check() {
        let c = classify(
            CheckId::LegalHoldExcludedCleanup,
            WarmTierEvidence::ColdConfigured,
            Some(500),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    // ---- not-assessed gating (adverse cases) ----

    #[test]
    fn missing_rate_is_not_assessed() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            None,
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn missing_observation_window_is_not_assessed() {
        for lookback_days in [-1, 0] {
            let c = classify(
                CheckId::UnneededWarmTier,
                WarmTierEvidence::Standard {
                    tier_bytes: 10 * GIB,
                },
                Some(500),
                Protection::Released,
                lookback_days,
                THRESHOLD,
            );
            assert_eq!(
                c,
                Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
            );
        }
    }

    #[test]
    fn negative_tier_bytes_is_invalid_not_zero() {
        let ev = WarmTierEvidence::Standard { tier_bytes: -1 };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(100),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidTierBytes)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate_not_savings() {
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(-100),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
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
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(i128::MAX),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    // ---- no double counting: one subject yields one classification ----

    #[test]
    fn each_check_is_independent_and_single() {
        let ev = WarmTierEvidence::Standard {
            tier_bytes: 10 * GIB,
        };
        let warm = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(500),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        let hold = classify(
            CheckId::LegalHoldExcludedCleanup,
            WarmTierEvidence::ColdConfigured,
            Some(500),
            Protection::LegalHold,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        // The proven-byte subject prices on the warm-tier check and the
        // protected subject is excluded on the hold check: exactly one
        // economic effect each, never both priced.
        assert_eq!(
            warm,
            Classification::Priced {
                monthly_savings: 5000
            }
        );
        assert_eq!(hold, Classification::Excluded(ExclusionReason::LegalHold));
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
        let a = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(500),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        let b = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(500),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(a, b);
    }

    #[test]
    fn zero_cost_below_positive_threshold() {
        // Proven bytes with a zero rate: zero is never a savings claim.
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(0),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        // Zero cost with threshold 0 stays BelowThreshold.
        let ev = WarmTierEvidence::Standard { tier_bytes: GIB };
        let c = classify(
            CheckId::UnneededWarmTier,
            ev,
            Some(0),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            0,
        );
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

    // ---- protection on unmatched subjects ----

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
            let c = classify(
                CheckId::LegalHoldExcludedCleanup,
                ev,
                Some(500),
                Protection::LegalHold,
                WARM_TIER_AGE_DAYS,
                THRESHOLD,
            );
            assert_eq!(c, Classification::NotEligible);
        }
    }
}
