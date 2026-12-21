#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec203_core.rs"]
mod core;

use core::*;
use vstd::prelude::*;

verus! {

/// A fixed 720-hour evidence window supports only the policy's monthly
/// projection label; it cannot justify a caller-selected annual label.
fn witness_report_period_is_bound_to_window() {
    assert(report_period_matches_window(ReportPeriod::Monthly, Some(720)));
    assert(!report_period_matches_window(ReportPeriod::Annual, Some(720)));
    assert(!report_period_matches_window(ReportPeriod::Hourly, Some(720)));
    assert(!report_period_matches_window(ReportPeriod::Monthly, Some(719)));
    assert(!report_period_matches_window(ReportPeriod::Monthly, None));
}

/// The minimum metered window: one 30-day billing period in hours.
pub open spec fn lookback() -> i128 {
    720
}

/// One currency unit at the money scale.
pub open spec fn threshold() -> i128 {
    10_000_000_000
}

pub open spec fn window() -> ObservationWindow {
    ObservationWindow { start_ms: 0, end_ms: 2_592_000_000 }
}

pub open spec fn config() -> PolicyConfig {
    PolicyConfig { required_lookback_hours: lookback(), savings_threshold_scaled: threshold() }
}

/// Deployed legacy EC2 profile: general-purpose, legacy generation,
/// exact `large` size token (`m3.large`-shaped).
pub open spec fn legacy_profile() -> InstanceProfile {
    InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Legacy,
        size_code: SizeCode::Large,
    }
}

/// Same-size current-generation replacement profile.
pub open spec fn current_profile() -> InstanceProfile {
    InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Current,
        size_code: SizeCode::Large,
    }
}

/// Burstable profile, different size token so it can never target-match.
pub open spec fn burstable_profile() -> InstanceProfile {
    InstanceProfile {
        family: Family::Burstable,
        generation: Generation::Current,
        size_code: SizeCode::Small,
    }
}

/// The deployed t3.small example is the actual shared production mapping,
/// including its exact size token, rather than an unrelated proof fixture.
proof fn burstable_profile_matches_deployed_mapping()
    ensures
        profile_for_parts("t3", "small") == Some(burstable_profile()),
{
}

/// Full legacy facts: 500 hours at $0.133 versus $0.096 per hour.
pub open spec fn legacy_full() -> EvidenceFacts {
    EvidenceFacts {
        observation: Some(window()),
        billed_hours_scaled: Some((500 * threshold()) as i128),
        legacy_cost_scaled: Some((133 * 500 * threshold() / 1000) as i128),
        target_cost_scaled: Some((96 * 500 * threshold() / 1000) as i128),
        credit_hours_scaled: None,
        credit_cost_scaled: None,
        exclusion: None,
    }
}

/// Burst facts without an authoritative subject- and period-bound CUR record.
pub open spec fn burst_full() -> EvidenceFacts {
    EvidenceFacts {
        observation: Some(window()),
        billed_hours_scaled: None,
        legacy_cost_scaled: None,
        target_cost_scaled: None,
        credit_hours_scaled: None,
        credit_cost_scaled: None,
        exclusion: None,
    }
}

/// Legacy example: only the price-gap ID prices it.
fn witness_legacy_priced_only_gap_id() {
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        legacy_full(),
        config(),
    );
    assert(assessed.classification == Classification::Priced {
        savings_scaled: (185 * threshold() / 10) as i128,
    });
    let other = classify(
        CheckId::BurstableCreditPremium,
        legacy_profile(),
        Some(current_profile()),
        legacy_full(),
        config(),
    );
    assert(other.classification == Classification::NotEligible);
}

/// Caller-supplied amounts are not an authoritative credit-charge source.
fn witness_burstable_premium_is_unassessed_without_cur_binding() {
    let caller_quote = EvidenceFacts {
        credit_hours_scaled: Some((40 * threshold()) as i128),
        credit_cost_scaled: Some((2 * threshold()) as i128),
        ..burst_full()
    };
    let assessed = classify(
        CheckId::BurstableCreditPremium,
        burstable_profile(),
        None,
        caller_quote,
        config(),
    );
    assert(assessed.classification == Classification::NotAssessed(
        NotAssessedReason::MissingCreditCharge,
    ));
    assert(assessed.lookback_hours == Some(720));
    let other = classify(
        CheckId::LegacyGenerationPriceGap,
        burstable_profile(),
        None,
        burst_full(),
        config(),
    );
    assert(other.classification == Classification::NotEligible);
    assert(other.lookback_hours == None);
}

/// Removing a required field (the target price) makes the gap ID unknown,
/// never a savings claim.
fn witness_missing_target_price_not_assessed() {
    let facts = EvidenceFacts { target_cost_scaled: None, ..legacy_full() };
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        facts,
        config(),
    );
    assert(assessed.classification == Classification::NotAssessed(
        NotAssessedReason::MissingTargetPrice,
    ));
}

/// Removing the observation interval makes both IDs not assessed.
fn witness_missing_observation_not_assessed() {
    let facts = EvidenceFacts { observation: None, ..legacy_full() };
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        facts,
        config(),
    );
    assert(assessed.classification == Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
    let burst_facts = EvidenceFacts { observation: None, ..burst_full() };
    let burst = classify(
        CheckId::BurstableCreditPremium,
        burstable_profile(),
        None,
        burst_facts,
        config(),
    );
    assert(burst.classification == Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
}

/// A short observation window is not assessed: unknown is never recast as
/// zero or priced.
fn witness_short_window_not_assessed() {
    let short = ObservationWindow { start_ms: 0, end_ms: 2_588_400_000 };
    let facts = EvidenceFacts { observation: Some(short), ..legacy_full() };
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        facts,
        config(),
    );
    assert(assessed.classification == Classification::NotAssessed(
        NotAssessedReason::ShortObservationWindow,
    ));
}

/// A different full size token is not a same-size replacement.
fn witness_different_size_target_not_assessed() {
    let wrong_size = InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Current,
        size_code: SizeCode::Medium,
    };
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(wrong_size),
        legacy_full(),
        config(),
    );
    assert(assessed.classification == Classification::NotAssessed(
        NotAssessedReason::InvalidTarget,
    ));
}

/// Active counterexample: a burstable instance through the price-gap ID
/// is NotEligible, so no savings is fabricated for the wrong ID.
fn witness_active_counterexample_not_eligible() {
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        burstable_profile(),
        None,
        burst_full(),
        config(),
    );
    assert(assessed.classification == Classification::NotEligible);
}

/// Protection and retention block cleanup guidance: excluded, never priced.
fn witness_exclusions_block_savings() {
    let protected_facts = EvidenceFacts { exclusion: Some(Exclusion::Protection), ..legacy_full() };
    let protected = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        protected_facts,
        config(),
    );
    assert(protected.classification == Classification::Excluded);
    let retained_facts = EvidenceFacts { exclusion: Some(Exclusion::Retention), ..burst_full() };
    let retained = classify(
        CheckId::BurstableCreditPremium,
        burstable_profile(),
        None,
        retained_facts,
        config(),
    );
    assert(retained.classification == Classification::Excluded);
}

/// Boundary exactness: == threshold flags, one scaled unit below does not.
fn witness_threshold_boundary() {
    let at = EvidenceFacts {
        legacy_cost_scaled: Some(133 * 500 * threshold() / 1000),
        target_cost_scaled: Some(133 * 500 * threshold() / 1000 - threshold()),
        ..legacy_full()
    };
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        at,
        config(),
    );
    assert(assessed.classification == Classification::Priced { savings_scaled: threshold() });
    let below = EvidenceFacts {
        legacy_cost_scaled: Some(133 * 500 * threshold() / 1000),
        target_cost_scaled: Some(133 * 500 * threshold() / 1000 - threshold() + 1),
        ..legacy_full()
    };
    let under = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        below,
        config(),
    );
    assert(under.classification == Classification::BelowThreshold {
        delta_scaled: (threshold() - 1) as i128,
    });
}

/// The two IDs' eligible kinds are disjoint: no profile is priced by both,
/// so there is no double counting.
fn witness_ids_disjoint() {
    assert(forall|profile: InstanceProfile|
        !(eligible(CheckId::LegacyGenerationPriceGap, profile) && eligible(
            CheckId::BurstableCreditPremium,
            profile,
        )));
}

/// Negative or invalid quantities never price a subject.
fn witness_invalid_quantities_not_priced() {
    let facts = EvidenceFacts { billed_hours_scaled: Some(-1), ..legacy_full() };
    let assessed = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        facts,
        config(),
    );
    assert(assessed.classification == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
    let bad_config = PolicyConfig {
        required_lookback_hours: -1,
        savings_threshold_scaled: threshold(),
    };
    let misconfigured = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile(),
        Some(current_profile()),
        legacy_full(),
        bad_config,
    );
    assert(misconfigured.classification == Classification::NotAssessed(
        NotAssessedReason::InvalidConfig,
    ));
}

fn main() {
}

} // verus!
