#![feature(proc_macro_hygiene)]

use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wrds06.rs"]
mod wrds06;
#[cfg(inventory_verus)]
use wrds06::classify_core_spec;
use wrds06::*;

macro_rules! classify_exec {
    ($check:expr, $lookback:expr, $running:expr, $extended:expr, $generation:expr, $base:expr, $premium:expr, $previous:expr, $current:expr, $threshold:expr) => {
        classify_exec(ClassificationInput {
            check: $check,
            has_lookback: $lookback.is_some(),
            lookback_hours: $lookback.unwrap_or(0),
            has_running: $running.is_some(),
            running_hours: $running.unwrap_or(0),
            extended: $extended,
            generation: $generation,
            has_base: $base.is_some(),
            base_rate: $base.unwrap_or(0),
            has_premium: $premium.is_some(),
            premium_rate: $premium.unwrap_or(0),
            has_previous: $previous.is_some(),
            previous_rate: $previous.unwrap_or(0),
            has_current: $current.is_some(),
            current_rate: $current.unwrap_or(0),
            threshold: $threshold,
        })
    };
}

verus! {

pub open spec fn some_hours(hours: i128) -> Option<i128> {
    Some(hours)
}

pub open spec fn rates_all() -> ClassRates {
    ClassRates {
        base_rate_per_hour: Some(240),
        premium_rate_per_hour: Some(60),
        previous_rate_per_hour: Some(300),
        current_rate_per_hour: Some(120),
    }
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

pub open spec fn deployed(extended: bool, class: GenerationClass) -> RdsEvidence {
    evidence_full(720, 720, extended, class)
}

fn witness_extended_support_kernel_priced()
    ensures
        classify_core_spec(
            0,
            Some(720),
            Some(720),
            true,
            0,
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (0, 43200),
{
    let result = classify_exec!(
        0,
        Some(720),
        Some(720),
        true,
        0,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
    assert(result == (0, 43200));
}

fn witness_previous_generation_kernel_priced()
    ensures
        classify_core_spec(
            1,
            Some(720),
            Some(720),
            false,
            1,
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (0, 129600),
{
    let result = classify_exec!(
        1,
        Some(720),
        Some(720),
        false,
        1,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
    assert(result == (0, 129600));
}

fn witness_missing_premium_not_assessed()
    ensures
        classify_core_spec(
            0,
            Some(720),
            Some(720),
            true,
            0,
            Some(240),
            None,
            Some(300),
            Some(120),
            100,
        ) == (16, 0),
{
    let result = classify_exec!(
        0,
        Some(720),
        Some(720),
        true,
        0,
        Some(240),
        None,
        Some(300),
        Some(120),
        100,
    );
    assert(result == (16, 0));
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
        classify_core_spec(1, None, Some(720), false, 1, None, None, Some(300), Some(120), 100) == (
            13,
            0,
        ),
{
    let result = classify_exec!(1, None, Some(720), false, 1, None, None, Some(300), Some(120), 100);
    assert(result == (13, 0));
}

fn witness_zero_lookback_not_assessed_before_rates()
    ensures
        classify_core_spec(1, Some(0), Some(0), false, 1, None, None, None, None, 100) == (14, 0),
{
    let result = classify_exec!(1, Some(0), Some(0), false, 1, None, None, None, None, 100);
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
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (12, 0),
{
    let result = classify_exec!(
        0,
        Some(720),
        None,
        true,
        0,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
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
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (2, 0),
        classify_core_spec(
            1,
            Some(720),
            Some(720),
            false,
            2,
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (2, 0),
{
    let current = classify_exec!(
        1,
        Some(720),
        Some(720),
        false,
        0,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
    let unknown = classify_exec!(
        1,
        Some(720),
        Some(720),
        false,
        2,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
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
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (2, 0),
{
    let result = classify_exec!(
        0,
        Some(720),
        Some(720),
        false,
        0,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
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
            Some(240),
            Some(60),
            Some(300),
            Some(120),
            100,
        ) == (14, 0),
{
    let result = classify_exec!(
        0,
        Some(720),
        Some(800),
        true,
        0,
        Some(240),
        Some(60),
        Some(300),
        Some(120),
        100,
    );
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
            Some(240),
            Some(-60i128),
            Some(300),
            Some(120),
            100,
        ) == (11, 0),
{
    let result = classify_exec!(
        0,
        Some(720),
        Some(720),
        true,
        0,
        Some(240),
        Some(-60i128),
        Some(300),
        Some(120),
        100,
    );
    assert(result == (11, 0));
}

fn witness_core_missing_untrusted_usage_is_unpriced()
    ensures
        classify_core_spec(0, None, Some(720), false, 0, None, None, None, None, 100) == (13, 0),
{
    let result = classify_exec!(0, None, Some(720), false, 0, None, None, None, None, 100);
    assert(result == (13, 0));
}

fn main() {
}

}
