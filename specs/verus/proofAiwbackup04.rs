#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup04.rs"]
mod wbackup04;

use vstd::prelude::*;
use wbackup04::*;

verus! {

/// The production consumer has no AWS Backup offer mapping: a positive
/// byte quantity and an arbitrary scalar rate do not authorize USD savings.
fn witness_consumer_has_no_offer_authority() {
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 96_566_067_200 },
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 96_566_067_200 },
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Hygiene evidence without quantity, incomplete tier evidence, and an
/// observation shorter than the policy interval cannot yield priced state.
/// The GetLifecyclePolicy response subject is absent, so even positive
/// BackupSizeInBytes and an arbitrary rate cannot establish warm bytes.
fn witness_missing_tier_subject_fails_closed() {
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::MissingTierSubject,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence));
    assert(classify_spec(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::MissingTierSubject,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    ) == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence));
}

fn witness_missing_quantity_tier_or_interval() {
    let cold = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let partial = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Partial,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let missing = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Missing,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let window = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 96_566_067_200 },
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS - 1,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(cold == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence));
    assert(partial == Classification::NotAssessed(NotAssessedReason::MissingTierEvidence));
    assert(window == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
}

/// Legal-hold cleanup is excluded only after independent cleanup eligibility;
/// merely observing a hold does not establish that retention has expired.
fn witness_distinct_policy_ids() {
    let warm = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes: 96_566_067_200 },
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let eligible_hold = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::CleanupEligibleLegalHold,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let unverified_hold = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::LegalHold,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let active_retention = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::LegalHoldWithActiveRetention,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(warm == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(eligible_hold == Classification::Excluded(ExclusionReason::LegalHold));
    assert(classify_spec(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::CleanupEligibleLegalHold,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    ) == eligible_hold);
    assert(unverified_hold == Classification::NotAssessed(
        NotAssessedReason::MissingCleanupEligibility,
    ));
    assert(classify_spec(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::LegalHold,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    ) == unverified_hold);
    assert(active_retention == Classification::NotEligible);
    assert(classify_spec(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::LegalHoldWithActiveRetention,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    ) == active_retention);
    assert(eligible_hold != unverified_hold);
    assert(unverified_hold != active_retention);
    assert(eligible_hold != active_retention);
}

/// Wrong tier-transition signal and released hold are active counterexamples.
fn witness_counterexamples_do_not_match() {
    let no_transition = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::NoColdTransition,
        Some(250),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    let released_hold = classify(
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        None,
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(no_transition == Classification::NotEligible);
    assert(released_hold == Classification::NotEligible);
}

/// The pure arithmetic helper is only a modeled bridge; multiplying a
/// quantity by a scalar does not establish source, offer, currency or date.
fn witness_amount_overflow_fails_closed(tier_bytes: i128, rate: i128)
    requires
        (tier_bytes as int) >= 0,
        (rate as int) >= 1,
        ((tier_bytes as int) / 1073741824) * (rate as int) > i128::MAX as int,
    ensures
        classify_spec(
            CheckId::UnneededWarmTier,
            WarmTierEvidence::Standard { tier_bytes },
            Some(rate),
            Protection::Released,
            WARM_TIER_AGE_DAYS,
            WARM_TIER_MIN_MONTHLY,
        ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    let result = classify(
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard { tier_bytes },
        Some(rate),
        Protection::Released,
        WARM_TIER_AGE_DAYS,
        WARM_TIER_MIN_MONTHLY,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

fn main() {
}

} // verus!
