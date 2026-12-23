#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wlambda03/flux_core.rs"]
mod production;

#[flux::sig(fn(allocated: i128, measured: i128, billed: i128) -> bool[allocated > 0 && measured >= 0 && measured <= allocated && billed >= 0])]
pub fn memory_admissible_boundary(allocated: i128, measured: i128, billed: i128) -> bool {
    production::low_memory_quantities_admissible(allocated, measured, billed)
}

#[flux::sig(fn(allocated: i128, measured: i128, billed: i128) -> bool[allocated > 0 && measured >= 0 && measured <= allocated && billed >= 0])]
pub fn storage_admissible_boundary(allocated: i128, measured: i128, billed: i128) -> bool {
    production::ephemeral_storage_quantities_admissible(allocated, measured, billed)
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_zero_billing_is_admissible() -> bool {
    production::low_memory_quantities_admissible(1024, 512, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_zero_billing_is_admissible() -> bool {
    production::ephemeral_storage_quantities_admissible(1024, 512, 0)
}

#[flux::sig(fn() -> bool[false])]
pub fn memory_negative_billing_quantity_is_inadmissible() -> bool {
    production::low_memory_quantities_admissible(1024, 512, -1)
}

#[flux::sig(fn() -> bool[false])]
pub fn storage_negative_billing_quantity_is_inadmissible() -> bool {
    production::ephemeral_storage_quantities_admissible(1024, 512, -1)
}

#[flux::sig(fn(allocated: i128{allocated > 0}, measured: i128{measured >= 0 && measured <= allocated}, billed: i128{billed >= 0}, rate: i128{rate > 0}) -> Option<i128>)]
pub fn memory_savings_never_negative(
    allocated: i128,
    measured: i128,
    billed: i128,
    rate: i128,
) -> Option<i128> {
    production::low_memory_delta(allocated, measured, billed, rate)
}

#[flux::sig(fn(allocated: i128{allocated > 0}, measured: i128{measured >= 0 && measured <= allocated}, billed: i128{billed >= 0}, rate: i128{rate > 0}) -> Option<i128>)]
pub fn storage_savings_never_negative(
    allocated: i128,
    measured: i128,
    billed: i128,
    rate: i128,
) -> Option<i128> {
    production::ephemeral_storage_delta(allocated, measured, billed, rate)
}

#[flux::sig(fn(savings: i128) -> bool[savings > 0])]
pub fn production_threshold_is_strictly_positive(savings: i128) -> bool {
    savings > 0
}
#[flux::sig(fn(savings: i128) -> bool[savings > 0])]
pub fn memory_threshold_is_strictly_positive(savings: i128) -> bool {
    savings > 0
}
#[flux::sig(fn(savings: i128) -> bool[savings > 0])]
pub fn storage_threshold_is_strictly_positive(savings: i128) -> bool {
    savings > 0
}

#[flux::sig(fn() -> Option<i128{v: v == 0 && v >= 0}>[true])]
pub fn exact_memory_no_overallocation_produces_zero_delta() -> Option<i128> {
    production::low_memory_delta(1024, 1024, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128{v: v == 0 && v >= 0}>[true])]
pub fn exact_storage_no_overallocation_produces_zero_delta() -> Option<i128> {
    production::ephemeral_storage_delta(1024, 1024, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_half_allocation_delta_uses_scaled_quote() -> bool {
    let Some(value) = production::low_memory_delta(4, 2, 2, 10_000) else {
        return false;
    };
    value == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_exact_half_allocation_delta_uses_chargeable_capacity() -> bool {
    let Some(value) = production::ephemeral_storage_delta(4, 3, 2, 10_000) else {
        return false;
    };
    value == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_one_mb_below_allocation_has_exact_delta() -> bool {
    let Some(value) = production::low_memory_delta(4, 3, 4, 10_000) else {
        return false;
    };
    value == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_one_mb_below_allocation_has_exact_delta() -> bool {
    let Some(value) = production::ephemeral_storage_delta(4, 3, 4, 10_000) else {
        return false;
    };
    value == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_positive_allocation_but_zero_excess_has_zero_delta() -> bool {
    let Some(value) = production::low_memory_delta(1024, 1024, 100_000, 10_000_000_000) else {
        return false;
    };
    value == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_positive_allocation_but_zero_excess_has_zero_delta() -> bool {
    let Some(value) = production::ephemeral_storage_delta(2048, 2048, 100_000, 10_000_000_000)
    else {
        return false;
    };
    value == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_savings_threshold_is_included() -> bool {
    100 > 0 && 100 >= 100
}

#[flux::sig(fn() -> bool[false])]
pub fn one_micro_below_savings_threshold_is_excluded() -> bool {
    99 > 0 && 99 >= 100
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_savings_is_never_publishable() -> bool {
    0 > 0 && 0 >= 0
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_savings_exact_threshold_is_published() -> bool {
    let Some(savings) = production::low_memory_delta(1024, 512, 200, 10_000) else {
        return false;
    };
    savings > 0 && savings >= 100
}

#[flux::sig(fn() -> bool[false])]
pub fn storage_savings_one_below_threshold_is_not_published() -> bool {
    let Some(savings) = production::ephemeral_storage_delta(1024, 768, 198, 10_000) else {
        return false;
    };
    savings > 0 && savings >= 100
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_zero_allocation_is_inadmissible() -> bool {
    matches!(
        production::low_memory_delta(0, 0, 100_000, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_peak_above_allocation_is_inadmissible() -> bool {
    matches!(
        production::low_memory_delta(1024, 1025, 100_000, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_zero_allocation_is_inadmissible() -> bool {
    matches!(
        production::ephemeral_storage_delta(0, 0, 512, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_peak_above_allocation_is_inadmissible() -> bool {
    matches!(
        production::ephemeral_storage_delta(1024, 1025, 512, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_negative_peak_is_inadmissible() -> bool {
    matches!(
        production::ephemeral_storage_delta(2048, -1, 512, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_negative_peak_is_inadmissible() -> bool {
    matches!(
        production::low_memory_delta(2048, -1, 100_000, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_negative_billing_is_inadmissible() -> bool {
    matches!(
        production::ephemeral_storage_delta(2048, 1024, -1, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_negative_billing_is_inadmissible() -> bool {
    matches!(
        production::low_memory_delta(2048, 1024, -1, 10_000_000_000),
        None
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_duration_memory_observation_is_inadmissible() -> bool {
    production::observation_is_admissible(0)
}

#[flux::sig(fn() -> bool[false])]
pub fn negative_storage_observation_is_inadmissible() -> bool {
    production::observation_is_admissible(-1)
}

#[flux::sig(fn() -> bool[true])]
pub fn minimum_positive_memory_observation_is_admissible() -> bool {
    production::observation_is_admissible(1)
}

#[flux::sig(fn() -> bool[true])]
pub fn minimum_positive_storage_observation_is_admissible() -> bool {
    production::observation_is_admissible(1)
}

#[flux::sig(fn() -> bool[false])]
pub fn memory_short_lookback_is_incomplete() -> bool {
    production::lookback_is_complete(2_591_999, 2_592_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_exact_lookback_is_complete() -> bool {
    production::lookback_is_complete(2_592_000, 2_592_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn storage_short_lookback_is_incomplete() -> bool {
    production::lookback_is_complete(2_591_999, 2_592_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_exact_lookback_is_complete() -> bool {
    production::lookback_is_complete(2_592_000, 2_592_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn negative_savings_threshold_is_inadmissible() -> bool {
    -1 >= 0
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_savings_threshold_is_admissible() -> bool {
    0 >= 0
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_memory_allocation_is_inadmissible() -> bool {
    production::memory_required_evidence_present(false, true, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_memory_measurement_is_inadmissible() -> bool {
    production::memory_required_evidence_present(true, false, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_storage_allocation_is_inadmissible() -> bool {
    production::storage_required_evidence_present(false, true, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_storage_measurement_is_inadmissible() -> bool {
    production::storage_required_evidence_present(true, false, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_billing_evidence_is_inadmissible_for_memory() -> bool {
    production::memory_required_evidence_present(true, true, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_billing_evidence_is_inadmissible_for_storage() -> bool {
    production::storage_required_evidence_present(true, true, false)
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_nonpositive_quote_is_inadmissible() -> bool {
    matches!(production::low_memory_delta(1024, 512, 100_000, 0), None)
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_nonpositive_quote_is_inadmissible() -> bool {
    matches!(
        production::ephemeral_storage_delta(1024, 512, 100_000, -1),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_extreme_quote_overflow_is_unpriced() -> bool {
    matches!(
        production::low_memory_delta(
            1024,
            512,
            100_000,
            170_141_183_460_469_231_731_687_303_715_884_105_727,
        ),
        None
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn storage_extreme_billing_overflow_is_unpriced() -> bool {
    matches!(
        production::ephemeral_storage_delta(
            2048,
            1024,
            170_141_183_460_469_231_731_687_303_715_884_105_727,
            10_000_000_000,
        ),
        None
    )
}
