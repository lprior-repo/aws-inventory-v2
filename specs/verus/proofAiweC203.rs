#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec203_core.rs"]
mod core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

use core::*;
use vstd::prelude::*;

verus! {

fn lookback_spec() -> (result: i128)
    ensures
        result == 720i128,
{
    720i128
}

fn threshold_spec() -> (result: i128)
    ensures
        result == 10_000_000_000i128,
{
    10_000_000_000i128
}

fn window_spec() -> (result: ObservationWindow)
    ensures
        result.start_ms == 0 && result.end_ms == 2_592_000_000,
{
    ObservationWindow { start_ms: 0, end_ms: 2_592_000_000 }
}

fn config_spec() -> (result: PolicyConfig)
    ensures
        result.required_lookback_hours == 720i128 && result.savings_threshold_scaled
            == 10_000_000_000i128,
{
    PolicyConfig {
        required_lookback_hours: lookback_spec(),
        savings_threshold_scaled: threshold_spec(),
    }
}

fn legacy_profile_spec() -> (result: InstanceProfile)
    ensures
        result.family == Family::GeneralPurpose && result.generation == Generation::Legacy
            && result.size_code == SizeCode::Large,
{
    InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Legacy,
        size_code: SizeCode::Large,
    }
}

fn current_profile_spec() -> (result: InstanceProfile)
    ensures
        result.family == Family::GeneralPurpose && result.generation == Generation::Current
            && result.size_code == SizeCode::Large,
{
    InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Current,
        size_code: SizeCode::Large,
    }
}

fn current_burstable_alternative_profile_spec() -> (result: InstanceProfile)
    ensures
        result.family == Family::GeneralPurpose && result.generation == Generation::Current
            && result.size_code == SizeCode::Small,
{
    InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Current,
        size_code: SizeCode::Small,
    }
}

fn burstable_profile_spec() -> (result: InstanceProfile)
    ensures
        result.family == Family::Burstable && result.generation == Generation::Current
            && result.size_code == SizeCode::Small,
{
    InstanceProfile {
        family: Family::Burstable,
        generation: Generation::Current,
        size_code: SizeCode::Small,
    }
}

fn legacy_full_spec() -> (result: EvidenceFacts)
    ensures
        result.observation.is_some() && result.observation.get_Some_0().start_ms == 0
            && result.observation.get_Some_0().end_ms == 2_592_000_000 && result.billed_hours_scaled
            == Some(5_000_000_000_000i128) && result.legacy_cost_scaled == Some(665_000_000_000i128)
            && result.target_cost_scaled == Some(480_000_000_000i128)
            && result.credit_hours_scaled.is_none() && result.credit_cost_scaled.is_none()
            && result.exclusion.is_none(),
{
    EvidenceFacts {
        observation: Some(window_spec()),
        billed_hours_scaled: Some(5_000_000_000_000i128),
        legacy_cost_scaled: Some(665_000_000_000i128),
        target_cost_scaled: Some(480_000_000_000i128),
        credit_hours_scaled: None,
        credit_cost_scaled: None,
        exclusion: None,
    }
}

fn burst_full_spec() -> (result: EvidenceFacts)
    ensures
        result.observation.is_some() && result.observation.get_Some_0().start_ms == 0
            && result.observation.get_Some_0().end_ms == 2_592_000_000
            && result.billed_hours_scaled == Some(7_200_000_000_000i128)
            && result.legacy_cost_scaled == Some(100_000_000_000i128)
            && result.target_cost_scaled == Some(130_000_000_000i128)
            && result.credit_hours_scaled == Some(7_200_000_000_000i128)
            && result.credit_cost_scaled == Some(50_000_000_000i128)
            && result.exclusion.is_none(),
{
    EvidenceFacts {
        observation: Some(window_spec()),
        billed_hours_scaled: Some(7_200_000_000_000i128),
        legacy_cost_scaled: Some(100_000_000_000i128),
        target_cost_scaled: Some(130_000_000_000i128),
        credit_hours_scaled: Some(7_200_000_000_000i128),
        credit_cost_scaled: Some(50_000_000_000i128),
        exclusion: None,
    }
}

proof fn witness_report_period_is_bound_to_window_spec() {
    assert(report_period_matches_window_spec(ReportPeriod::Monthly, Some(720)));
    assert(!report_period_matches_window_spec(ReportPeriod::Annual, Some(720)));
    assert(!report_period_matches_window_spec(ReportPeriod::Hourly, Some(720)));
    assert(!report_period_matches_window_spec(ReportPeriod::Monthly, Some(719)));
    assert(!report_period_matches_window_spec(ReportPeriod::Monthly, None));
}

fn witness_legacy_priced_only_gap_id() -> (result: Assessment)
    ensures
        result.classification == (Classification::Priced { savings_scaled: 185_000_000_000i128 }),
{
    let check = CheckId::LegacyGenerationPriceGap;
    let deployed = legacy_profile_spec();
    let target = Some(current_profile_spec());
    let facts = legacy_full_spec();
    let config = config_spec();
    let result = classify(check, deployed, target, facts, config);
    proof! {
        assert(result == classify_spec(check, deployed, target, facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(legacy_classification_spec);
        reveal(target_matches_spec);
        reveal(valid_quantities_spec);
        reveal(delta_classification_spec);
    }
    assert(result.classification == Classification::Priced { savings_scaled: 185_000_000_000i128 });
    let other_check = CheckId::BurstableCreditPremium;
    let other = classify(other_check, deployed, target, facts, config);
    assert(other.classification == Classification::NotEligible);
    result
}

fn witness_burstable_premium_requires_target_but_stays_unassessed() -> (result: Assessment)
    ensures
        result.classification == Classification::NotAssessed(NotAssessedReason::MissingCreditCharge),
{
    let facts = burst_full_spec();
    let check = CheckId::BurstableCreditPremium;
    let deployed = burstable_profile_spec();
    let alternative = Some(current_burstable_alternative_profile_spec());
    let config = config_spec();
    let result = classify(check, deployed, alternative, facts, config);
    proof! {
        assert(result == classify_spec(check, deployed, alternative, facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(target_matches_spec);
        reveal(burstable_classification_spec);
    }
    assert(result.classification == Classification::NotAssessed(NotAssessedReason::MissingCreditCharge));
    proof! { reveal(classify_spec); }
    assert(result.lookback_hours == Some(720));
    let missing_target = classify(check, deployed, None, facts, config);
    assert(missing_target.classification == Classification::NotAssessed(
        NotAssessedReason::MissingTargetType,
    ));
    let other = classify(CheckId::LegacyGenerationPriceGap, deployed, None, facts, config);
    assert(other.classification == Classification::NotEligible);
    assert(other.lookback_hours == None);
    result
}

fn witness_burstable_caller_cost_threshold_edges_never_yield_savings() {
    let check = CheckId::BurstableCreditPremium;
    let deployed = InstanceProfile {
        family: Family::Burstable,
        generation: Generation::Current,
        size_code: SizeCode::Small,
    };
    let target = Some(InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Current,
        size_code: SizeCode::Small,
    });
    let config = config_spec();

    let below_facts = EvidenceFacts {
        credit_cost_scaled: Some(9_999_999_999i128),
        ..burst_full_spec()
    };
    let below = classify(check, deployed, target, below_facts, config);
    proof! {
        assert(below == classify_spec(check, deployed, target, below_facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(target_matches_spec);
        reveal(burstable_classification_spec);
    }
    assert(below.classification == Classification::NotAssessed(
        NotAssessedReason::MissingCreditCharge,
    ));

    let at_facts = EvidenceFacts {
        credit_cost_scaled: Some(10_000_000_000i128),
        ..burst_full_spec()
    };
    let at = classify(check, deployed, target, at_facts, config);
    proof! {
        assert(at == classify_spec(check, deployed, target, at_facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(target_matches_spec);
        reveal(burstable_classification_spec);
    }
    assert(at.classification == Classification::NotAssessed(
        NotAssessedReason::MissingCreditCharge,
    ));

    let above_facts = EvidenceFacts {
        credit_cost_scaled: Some(10_000_000_001i128),
        ..burst_full_spec()
    };
    let above = classify(check, deployed, target, above_facts, config);
    proof! {
        assert(above == classify_spec(check, deployed, target, above_facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(target_matches_spec);
        reveal(burstable_classification_spec);
    }
    assert(above.classification == Classification::NotAssessed(
        NotAssessedReason::MissingCreditCharge,
    ));
}

fn witness_missing_target_price_not_assessed() {
    let facts = EvidenceFacts { target_cost_scaled: None, ..legacy_full_spec() };
    let check = CheckId::LegacyGenerationPriceGap;
    let deployed = legacy_profile_spec();
    let target = Some(current_profile_spec());
    let config = config_spec();
    let result = classify(check, deployed, target, facts, config);
    proof! {
        assert(result == classify_spec(check, deployed, target, facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(legacy_classification_spec);
        reveal(target_matches_spec);
        reveal(valid_quantities_spec);
    }
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingTargetPrice,
    ));
    assert(match result.classification {
        Classification::Priced { .. } => false,
        _ => true,
    });
}

fn witness_missing_observation_not_assessed() {
    let facts = EvidenceFacts { observation: None, ..legacy_full_spec() };
    let result = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile_spec(),
        Some(current_profile_spec()),
        facts,
        config_spec(),
    );
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
    assert(match result.classification {
        Classification::Priced { .. } => false,
        _ => true,
    });
    let burst_facts = EvidenceFacts { observation: None, ..burst_full_spec() };
    let burst = classify(
        CheckId::BurstableCreditPremium,
        burstable_profile_spec(),
        None,
        burst_facts,
        config_spec(),
    );
    assert(burst.classification == Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
    let missing_charge_facts = EvidenceFacts {
        credit_cost_scaled: None,
        ..burst_full_spec()
    };
    let missing_charge = classify(
        CheckId::BurstableCreditPremium,
        burstable_profile_spec(),
        Some(current_burstable_alternative_profile_spec()),
        missing_charge_facts,
        config_spec(),
    );
    assert(missing_charge.classification == Classification::NotAssessed(
        NotAssessedReason::MissingCreditCharge,
    ));
}

fn witness_short_window_not_assessed() {
    let short = ObservationWindow { start_ms: 0, end_ms: 2_588_400_000 };
    let facts = EvidenceFacts { observation: Some(short), ..legacy_full_spec() };
    let result = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile_spec(),
        Some(current_profile_spec()),
        facts,
        config_spec(),
    );
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::ShortObservationWindow,
    ));
    assert(match result.classification {
        Classification::Priced { .. } => false,
        _ => true,
    });
}

fn witness_different_size_target_not_assessed() {
    let wrong_size = InstanceProfile {
        family: Family::GeneralPurpose,
        generation: Generation::Current,
        size_code: SizeCode::Medium,
    };
    let check = CheckId::LegacyGenerationPriceGap;
    let deployed = legacy_profile_spec();
    let target = Some(wrong_size);
    let facts = legacy_full_spec();
    let config = config_spec();
    let result = classify(check, deployed, target, facts, config);
    proof! {
        assert(result == classify_spec(check, deployed, target, facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(legacy_classification_spec);
        reveal(target_matches_spec);
    }
    assert(result.classification == Classification::NotAssessed(NotAssessedReason::InvalidTarget));
    assert(match result.classification {
        Classification::Priced { .. } => false,
        _ => true,
    });
}

fn witness_active_counterexample_not_eligible() {
    let result = classify(
        CheckId::LegacyGenerationPriceGap,
        burstable_profile_spec(),
        None,
        burst_full_spec(),
        config_spec(),
    );
    assert(result.classification == Classification::NotEligible);
    assert(match result.classification {
        Classification::Priced { .. } => false,
        _ => true,
    });
}

fn witness_exclusions_block_savings() {
    let protected_facts = EvidenceFacts {
        exclusion: Some(Exclusion::Protection),
        ..legacy_full_spec()
    };
    let protected = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile_spec(),
        Some(current_profile_spec()),
        protected_facts,
        config_spec(),
    );
    assert(protected.classification == Classification::Excluded);
    let retained_facts = EvidenceFacts {
        exclusion: Some(Exclusion::Retention),
        ..burst_full_spec()
    };
    let retained = classify(
        CheckId::BurstableCreditPremium,
        burstable_profile_spec(),
        None,
        retained_facts,
        config_spec(),
    );
    assert(retained.classification == Classification::Excluded);
}

fn witness_threshold_boundary() {
    let at = EvidenceFacts {
        legacy_cost_scaled: Some(20_000_000_000i128),
        target_cost_scaled: Some(10_000_000_000i128),
        ..legacy_full_spec()
    };
    let check = CheckId::LegacyGenerationPriceGap;
    let deployed = legacy_profile_spec();
    let target = Some(current_profile_spec());
    let config = config_spec();
    let result = classify(check, deployed, target, at, config);
    proof! {
        assert(result == classify_spec(check, deployed, target, at, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(legacy_classification_spec);
        reveal(target_matches_spec);
        reveal(valid_quantities_spec);
        reveal(delta_classification_spec);
    }
    assert(result.classification == Classification::Priced { savings_scaled: 10_000_000_000i128 });
    let below = EvidenceFacts {
        legacy_cost_scaled: Some(20_000_000_000i128),
        target_cost_scaled: Some(10_000_000_001i128),
        ..legacy_full_spec()
    };
    let under = classify(check, deployed, target, below, config);
    proof! {
        assert(under == classify_spec(check, deployed, target, below, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(legacy_classification_spec);
        reveal(target_matches_spec);
        reveal(valid_quantities_spec);
        reveal(delta_classification_spec);
    }
    assert(under.classification == Classification::BelowThreshold {
        delta_scaled: 9_999_999_999i128,
    });
}

fn witness_ids_disjoint() {
    let legacy = legacy_profile_spec();
    let burstable = burstable_profile_spec();
    let legacy_gap_id = CheckId::LegacyGenerationPriceGap;
    let burstable_id = CheckId::BurstableCreditPremium;
    let legacy_gap_eligible = eligible(legacy_gap_id, legacy);
    let legacy_burst_eligible = eligible(burstable_id, legacy);
    let burstable_credit_eligible = eligible(burstable_id, burstable);
    let burstable_gap_eligible = eligible(legacy_gap_id, burstable);
    assert(legacy_gap_eligible);
    assert(!legacy_burst_eligible);
    assert(burstable_credit_eligible);
    assert(!burstable_gap_eligible);
}

fn witness_invalid_quantities_not_priced() {
    let facts = EvidenceFacts { billed_hours_scaled: Some(-1i128), ..legacy_full_spec() };
    let check = CheckId::LegacyGenerationPriceGap;
    let deployed = legacy_profile_spec();
    let target = Some(current_profile_spec());
    let config = config_spec();
    let result = classify(check, deployed, target, facts, config);
    proof! {
        assert(result == classify_spec(check, deployed, target, facts, config));
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_hours_spec);
        reveal(legacy_classification_spec);
        reveal(target_matches_spec);
        reveal(valid_quantities_spec);
    }
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
    assert(match result.classification {
        Classification::Priced { .. } => false,
        _ => true,
    });
    let bad_config = PolicyConfig {
        required_lookback_hours: -1i128,
        savings_threshold_scaled: threshold_spec(),
    };
    let misconfigured = classify(
        CheckId::LegacyGenerationPriceGap,
        legacy_profile_spec(),
        Some(current_profile_spec()),
        legacy_full_spec(),
        bad_config,
    );
    assert(misconfigured.classification == Classification::NotAssessed(
        NotAssessedReason::InvalidConfig,
    ));
}

fn main() {
}

}
