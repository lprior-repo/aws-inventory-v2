#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wbackup04.rs"]
mod wbackup04;

use vstd::prelude::*;
use wbackup04::*;

verus! {

fn witness_threshold_exact_equality_is_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: i128::MAX }),
{
    let result = threshold_classification(i128::MAX, i128::MAX);
    assert(result == Classification::Priced { monthly_savings: i128::MAX });
    result
}

fn witness_threshold_one_below_at_max_is_not_priced() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold {
            monthly_cost: 170141183460469231731687303715884105726,
        }),
{
    let result = threshold_classification(i128::MAX - 1, i128::MAX);
    assert(result == Classification::BelowThreshold {
        monthly_cost: 170141183460469231731687303715884105726,
    });
    result
}

fn witness_threshold_minimum_and_zero_are_not_priced() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { monthly_cost: i128::MIN }),
{
    let result = threshold_classification(i128::MIN, i128::MIN);
    assert(result == Classification::BelowThreshold { monthly_cost: i128::MIN });
    result
}

fn witness_consumer_has_no_offer_authority() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
{
    let result = classify_for_publication(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 96_566_067_200 },
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable));
    result
}

fn witness_three_gib_publication_has_no_amount() -> (result: Option<i128>)
    ensures
        result == None,
{
    let classification = classify_for_publication(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 3 * GIB },
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(classification == Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable));
    let result = publication_monthly_savings(classification);
    assert(result == None);
    result
}

fn witness_missing_tier_subject_fails_closed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence),
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::MissingTierSubject,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence));
    result
}

fn witness_cold_tier_without_quantity_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingQuantity),
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    result
}

fn witness_partial_tier_evidence_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence),
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Partial,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence));
    result
}

fn witness_short_observation_window_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 96_566_067_200 },
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS - 1,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
    result
}

fn witness_legal_hold_blocks_only_independently_eligible_cleanup() -> (result: Classification)
    ensures
        result == Classification::Excluded(ExclusionReason::LegalHold),
{
    let result = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::CleanupEligibleLegalHold,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::Excluded(ExclusionReason::LegalHold));
    result
}

fn witness_legal_hold_without_cleanup_eligibility_is_unknown() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility),
{
    let result = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::LegalHold,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility));
    result
}

fn witness_active_retention_blocks_legal_hold_cleanup() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let result = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::LegalHoldWithActiveRetention,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotEligible);
    result
}

fn witness_warm_tier_without_transition_does_not_match() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::NoColdTransition,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS - 1,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotEligible);
    result
}

fn witness_released_hold_does_not_match_cleanup_finding() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    let result = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotEligible);
    result
}

fn witness_amount_overflow_fails_closed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: i128::MAX },
        Some(i128::MAX),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    result
}

fn main() {
}

}
