#![feature(proc_macro_hygiene)]

use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wrds06.rs"]
mod wrds06;
#[cfg(inventory_verus)]
use wrds06::classify_core_spec;
use wrds06::*;

macro_rules! classify_values_exec {
    ($check:expr, $lookback:expr, $running:expr, $extended:expr, $generation:expr, $base:expr, $premium:expr, $previous:expr, $current:expr, $threshold:expr $(,)?) => {{
        let lookback: Option<i128> = $lookback;
        let running: Option<i128> = $running;
        let base: Option<i128> = $base;
        let premium: Option<i128> = $premium;
        let previous: Option<i128> = $previous;
        let current: Option<i128> = $current;
        classify_values_exec(ClassificationInput {
            check: $check,
            has_lookback: lookback.is_some(),
            lookback_hours: match lookback {
                Some(hours) => hours,
                None => 0i128,
            },
            has_running: running.is_some(),
            running_hours: match running {
                Some(hours) => hours,
                None => 0i128,
            },
            extended: $extended,
            generation: $generation,
            has_base: base.is_some(),
            base_rate: match base {
                Some(rate) => rate,
                None => 0i128,
            },
            has_premium: premium.is_some(),
            premium_rate: match premium {
                Some(rate) => rate,
                None => 0i128,
            },
            has_previous: previous.is_some(),
            previous_rate: match previous {
                Some(rate) => rate,
                None => 0i128,
            },
            has_current: current.is_some(),
            current_rate: match current {
                Some(rate) => rate,
                None => 0i128,
            },
            threshold: $threshold,
        })
    }};
}

verus! {

pub open spec fn some_hours(hours: i128) -> Option<i128> {
    Some(hours)
}

pub open spec fn rates_all() -> ClassRates {
    ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    }
}

pub open spec fn deployed(extended: bool, class: GenerationClass) -> RdsEvidence {
    RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: Some(720),
        extended_support_observed: extended,
        generation_class: class,
    }
}

fn witness_extended_support_kernel_priced()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            deployed(true, GenerationClass::Current),
            rates_all(),
            100,
        ) == (Classification::Priced { monthly_savings: 43200 }),
{
    let check = CheckId::ExtendedSupportPremium;
    let evidence = RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: Some(720),
        extended_support_observed: true,
        generation_class: GenerationClass::Current,
    };
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 100);
    assert(input.check == 0);
    assert(input.lookback_hours == 720);
    assert(input.running_hours == 720);
    assert(input.extended);
    assert(input.generation == 0);
    assert(input.base_rate == 2_400_000);
    assert(input.premium_rate == 600_000);
    let actual = wrds06::classify_values_exec(input);
    assert(actual == (0u8, 43200i128));
    assert(classify(check, evidence, rates, 100) == Classification::Priced {
        monthly_savings: 43200,
    });
    assert(classify_core_spec(
        input.check,
        Some(input.lookback_hours),
        Some(input.running_hours),
        input.extended,
        input.generation,
        Some(input.base_rate),
        Some(input.premium_rate),
        Some(input.previous_rate),
        Some(input.current_rate),
        input.threshold,
    ) == actual);
}

fn witness_previous_generation_kernel_priced()
    ensures
        classify(
            CheckId::PreviousGenerationDelta,
            deployed(false, GenerationClass::Previous),
            rates_all(),
            100,
        ) == (Classification::Priced { monthly_savings: 129600 }),
{
    let check = CheckId::PreviousGenerationDelta;
    let evidence = RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: Some(720),
        extended_support_observed: false,
        generation_class: GenerationClass::Previous,
    };
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 100);
    assert(input.check == 1);
    assert(input.lookback_hours == 720);
    assert(input.running_hours == 720);
    assert(input.generation == 1);
    assert(input.previous_rate == 3_000_000);
    assert(input.current_rate == 1_200_000);
    let actual = wrds06::classify_values_exec(input);
    assert(actual == (0u8, 129600i128));
    assert(classify(check, evidence, rates, 100) == Classification::Priced {
        monthly_savings: 129600,
    });
    assert(classify_core_spec(
        input.check,
        Some(input.lookback_hours),
        Some(input.running_hours),
        input.extended,
        input.generation,
        Some(input.base_rate),
        Some(input.premium_rate),
        Some(input.previous_rate),
        Some(input.current_rate),
        input.threshold,
    ) == actual);
}

fn witness_missing_premium_not_assessed()
    ensures
        classify_core_spec(
            0,
            Some(720),
            Some(720),
            true,
            0,
            Some(2_400_000),
            None,
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (16u8, 0i128),
{
    let check = CheckId::ExtendedSupportPremium;
    let evidence = RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: Some(720),
        extended_support_observed: true,
        generation_class: GenerationClass::Current,
    };
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: None,
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 100);
    assert(input.has_premium == false);
    let result = wrds06::classify_values_exec(input);
    assert(result == (16u8, 0i128));
}

pub open spec fn evidence_without_lookback(running: i128) -> RdsEvidence {
    RdsEvidence {
        lookback_hours: None,
        observed_running_hours: some_hours(running),
        extended_support_observed: false,
        generation_class: GenerationClass::Previous,
    }
}

fn witness_missing_lookback_not_assessed()
    ensures
        classify_core_spec(1, None, Some(720), false, 1, None, None, Some(3_000_000), Some(1_200_000), 100) == (
            13u8,
            0i128,
        ),
{
    let check = CheckId::PreviousGenerationDelta;
    let evidence = RdsEvidence {
        lookback_hours: None,
        observed_running_hours: Some(720),
        extended_support_observed: false,
        generation_class: GenerationClass::Previous,
    };
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 100);
    assert(input.has_lookback == false);
    let result = wrds06::classify_values_exec(input);
    assert(result == (13, 0));
}

pub open spec fn evidence_full(
    running: i128,
    lookback: i128,
    extended: bool,
    class: GenerationClass,
) -> RdsEvidence {
    RdsEvidence {
        lookback_hours: some_hours(lookback),
        observed_running_hours: some_hours(running),
        extended_support_observed: extended,
        generation_class: class,
    }
}

fn witness_zero_lookback_not_assessed_before_rates()
    ensures
        classify_core_spec(1, Some(0), Some(0), false, 1, None, None, None, None, 100) == (14u8, 0i128),
{
    let check = CheckId::PreviousGenerationDelta;
    let evidence = RdsEvidence {
        lookback_hours: Some(0),
        observed_running_hours: Some(0),
        extended_support_observed: false,
        generation_class: GenerationClass::Previous,
    };
    let rates = ClassRates {
        base_rate_per_hour: None,
        premium_rate_per_hour: None,
        previous_rate_per_hour: None,
        current_rate_per_hour: None,
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 100);
    assert(input.lookback_hours == 0);
    let result = wrds06::classify_values_exec(input);
    assert(result == (14, 0));
}

fn witness_missing_running_hours_not_assessed()
    ensures
        classify_core_spec(
            0,
            Some(720),
            None,
            true,
            0,
            Some(2_400_000),
            Some(600_000),
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (12u8, 0i128),
{
    let check = CheckId::ExtendedSupportPremium;
    let evidence = RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: None,
        extended_support_observed: true,
        generation_class: GenerationClass::Current,
    };
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 100);
    assert(input.has_running == false);
    let result = wrds06::classify_values_exec(input);
    assert(result == (12, 0));
}

fn witness_current_generation_not_eligible()
    ensures
        classify_core_spec(
            1,
            Some(720),
            Some(720),
            false,
            0,
            Some(2_400_000),
            Some(600_000),
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (2u8, 0i128),
        classify_core_spec(
            1,
            Some(720),
            Some(720),
            false,
            2,
            Some(2_400_000),
            Some(600_000),
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (2, 0),
{
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let current_input = wrds06::core_classification_input(
        CheckId::PreviousGenerationDelta,
        RdsEvidence {
            lookback_hours: Some(720),
            observed_running_hours: Some(720),
            extended_support_observed: false,
            generation_class: GenerationClass::Current,
        },
        rates,
        100,
    );
    let unknown_input = wrds06::core_classification_input(
        CheckId::PreviousGenerationDelta,
        RdsEvidence {
            lookback_hours: Some(720),
            observed_running_hours: Some(720),
            extended_support_observed: false,
            generation_class: GenerationClass::Unknown,
        },
        rates,
        100,
    );
    assert(current_input.generation == 0);
    assert(unknown_input.generation == 2);
    let current = wrds06::classify_values_exec(current_input);
    let unknown = wrds06::classify_values_exec(unknown_input);
    assert(current == (2, 0));
    assert(unknown == (2, 0));
}

fn witness_without_window_not_eligible()
    ensures
        classify_core_spec(
            0,
            Some(720),
            Some(720),
            false,
            0,
            Some(2_400_000),
            Some(600_000),
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (2u8, 0i128),
{
    let input = wrds06::core_classification_input(
        CheckId::ExtendedSupportPremium,
        RdsEvidence {
            lookback_hours: Some(720),
            observed_running_hours: Some(720),
            extended_support_observed: false,
            generation_class: GenerationClass::Current,
        },
        ClassRates {
            base_rate_per_hour: Some(2_400_000),
            premium_rate_per_hour: Some(600_000),
            previous_rate_per_hour: Some(3_000_000),
            current_rate_per_hour: Some(1_200_000),
        },
        100,
    );
    let result = wrds06::classify_values_exec(input);
    assert(result == (2, 0));
}

fn witness_threshold_either_side_symbolic()
    ensures
        forall|delta: i128, threshold: i128| either_side(delta, threshold),
{
    assert forall|delta: i128, threshold: i128| either_side(delta, threshold) by {
        let result = threshold_classification(delta, threshold);
        if delta > 0 && delta >= threshold {
            assert(result == Classification::Priced { monthly_savings: delta });
        } else {
            assert(result == Classification::BelowThreshold { delta });
        }
    }
}

fn witness_threshold_boundary()
    ensures
        threshold_classification(100, 100) == (Classification::Priced { monthly_savings: 100 }),
        threshold_classification(99, 100) == (Classification::BelowThreshold { delta: 99 }),
        threshold_classification(101, 100) == (Classification::Priced { monthly_savings: 101 }),
{
}

fn witness_non_positive_threshold()
    ensures
        threshold_classification(0, 0) == (Classification::BelowThreshold { delta: 0 }),
        threshold_classification(-5i128, -100i128) == (Classification::BelowThreshold {
            delta: -5i128,
        }),
{
}

fn witness_interval_exceeded_invalid()
    ensures
        classify_core_spec(
            0,
            Some(720),
            Some(800),
            true,
            0,
            Some(2_400_000),
            Some(600_000),
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (14u8, 0i128),
{
    let input = wrds06::core_classification_input(
        CheckId::ExtendedSupportPremium,
        RdsEvidence {
            lookback_hours: Some(720),
            observed_running_hours: Some(800),
            extended_support_observed: true,
            generation_class: GenerationClass::Current,
        },
        ClassRates {
            base_rate_per_hour: Some(2_400_000),
            premium_rate_per_hour: Some(600_000),
            previous_rate_per_hour: Some(3_000_000),
            current_rate_per_hour: Some(1_200_000),
        },
        100,
    );
    let result = wrds06::classify_values_exec(input);
    assert(result == (14, 0));
}

fn witness_negative_rate_invalid()
    ensures
        classify_core_spec(
            0,
            Some(720),
            Some(720),
            true,
            0,
            Some(2_400_000),
            Some(-600_000i128),
            Some(3_000_000),
            Some(1_200_000),
            100,
        ) == (11u8, 0i128),
{
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(-600_000),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(
        CheckId::ExtendedSupportPremium,
        RdsEvidence {
            lookback_hours: Some(720),
            observed_running_hours: Some(720),
            extended_support_observed: true,
            generation_class: GenerationClass::Current,
        },
        rates,
        100,
    );
    let result = wrds06::classify_values_exec(input);
    assert(result == (11, 0));
}

fn witness_fractional_micro_rate_truncates_once()
    ensures
        classify(
            CheckId::ExtendedSupportPremium,
            deployed(true, GenerationClass::Current),
            ClassRates {
                base_rate_per_hour: Some(2_400_000),
                premium_rate_per_hour: Some(10_123_456_789),
                previous_rate_per_hour: Some(3_000_000),
                current_rate_per_hour: Some(1_200_000),
            },
            10,
        ) == (Classification::Priced { monthly_savings: 728_888_888 }),
{
    let check = CheckId::ExtendedSupportPremium;
    let evidence = RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: Some(720),
        extended_support_observed: true,
        generation_class: GenerationClass::Current,
    };
    let rates = ClassRates {
        base_rate_per_hour: Some(2_400_000),
        premium_rate_per_hour: Some(10_123_456_789),
        previous_rate_per_hour: Some(3_000_000),
        current_rate_per_hour: Some(1_200_000),
    };
    let input = wrds06::core_classification_input(check, evidence, rates, 10);
    let actual = wrds06::classify_values_exec(input);
    assert(actual == (0u8, 728_888_888i128));
}

fn witness_core_missing_untrusted_usage_is_unpriced()
    ensures
        classify_core_spec(0, None, Some(720), false, 0, None, None, None, None, 100) == (13u8, 0i128),
{
    let result =
        classify_values_exec!(0, None::<i128>, Some(720), false, 0, None::<i128>, None::<i128>, None::<i128>, None::<i128>, 100);
    assert(result == (13, 0));
}

fn main() {
}

}
