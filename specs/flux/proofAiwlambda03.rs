//! Lambda memory and ephemeral-storage Flux obligations use production kernels.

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
pub fn memory_negative_billing_is_inadmissible() -> bool {
    production::low_memory_quantities_admissible(1024, 512, -1)
}

#[flux::sig(fn() -> bool[false])]
pub fn storage_negative_billing_is_inadmissible() -> bool {
    production::ephemeral_storage_quantities_admissible(1024, 512, -1)
}

#[flux::sig(fn(allocated: i128, measured: i128, billed: i128, rate: i128) -> Option<i128{v: v >= 0}[allocated > 0 && measured >= 0 && measured <= allocated && billed >= 0 && rate > 0])]
pub fn memory_savings_never_negative(
    allocated: i128,
    measured: i128,
    billed: i128,
    rate: i128,
) -> Option<i128> {
    production::low_memory_delta(allocated, measured, billed, rate)
}

#[flux::sig(fn(allocated: i128, measured: i128, billed: i128, rate: i128) -> Option<i128{v: v >= 0}[allocated > 0 && measured >= 0 && measured <= allocated && billed >= 0 && rate > 0])]
pub fn storage_savings_never_negative(
    allocated: i128,
    measured: i128,
    billed: i128,
    rate: i128,
) -> Option<i128> {
    production::ephemeral_storage_delta(allocated, measured, billed, rate)
}

#[flux::sig(fn(savings: i128, threshold: i128) -> bool[savings > 0 && savings >= threshold])]
pub fn production_threshold_is_strictly_positive(savings: i128, threshold: i128) -> bool {
    production::meets_threshold(savings, threshold)
}

#[flux::sig(fn() -> Option<i128[0]>[true])]
pub fn exact_memory_no_overallocation_produces_zero_delta() -> Option<i128> {
    production::low_memory_delta(1024, 1024, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[true])]
pub fn exact_storage_no_overallocation_produces_zero_delta() -> Option<i128> {
    production::ephemeral_storage_delta(1024, 1024, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[50_000_000_000]>[true])]
pub fn exact_half_allocation_delta_uses_scaled_quote() -> Option<i128> {
    production::low_memory_delta(1024, 512, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[50_000_000_000]>[true])]
pub fn storage_exact_half_allocation_delta_uses_same_billing_basis() -> Option<i128> {
    production::ephemeral_storage_delta(2048, 1024, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[97_656_250]>[true])]
pub fn memory_one_mb_below_allocation_has_exact_delta() -> Option<i128> {
    production::low_memory_delta(1024, 1023, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[48_828_125]>[true])]
pub fn storage_one_mb_below_allocation_has_exact_delta() -> Option<i128> {
    production::ephemeral_storage_delta(2048, 2047, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[true])]
pub fn memory_positive_allocation_but_zero_excess_has_zero_delta() -> Option<i128> {
    production::low_memory_delta(1024, 1024, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[true])]
pub fn storage_positive_allocation_but_zero_excess_has_zero_delta() -> Option<i128> {
    production::ephemeral_storage_delta(2048, 2048, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_savings_threshold_is_included() -> bool {
    production::meets_threshold(100, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn one_micro_below_savings_threshold_is_excluded() -> bool {
    production::meets_threshold(99, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_savings_is_never_publishable() -> bool {
    production::meets_threshold(0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn memory_savings_exact_threshold_is_published() -> bool {
    let Some(savings) = production::low_memory_delta(1024, 512, 200, 10_000) else {
        return false;
    };
    production::meets_threshold(savings, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn storage_savings_one_below_threshold_is_not_published() -> bool {
    let Some(savings) = production::ephemeral_storage_delta(1024, 512, 198, 10_000) else {
        return false;
    };
    production::meets_threshold(savings, 100)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn memory_zero_allocation_is_inadmissible() -> Option<i128> {
    production::low_memory_delta(0, 0, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn memory_peak_above_allocation_is_inadmissible() -> Option<i128> {
    production::low_memory_delta(1024, 1025, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn storage_zero_allocation_is_inadmissible() -> Option<i128> {
    production::ephemeral_storage_delta(0, 0, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn storage_peak_above_allocation_is_inadmissible() -> Option<i128> {
    production::ephemeral_storage_delta(1024, 1025, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn storage_negative_peak_is_inadmissible() -> Option<i128> {
    production::ephemeral_storage_delta(2048, -1, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn memory_negative_peak_is_inadmissible() -> Option<i128> {
    production::low_memory_delta(2048, -1, 100_000, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn storage_negative_billing_is_inadmissible() -> Option<i128> {
    production::ephemeral_storage_delta(2048, 1024, -1, 10_000_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn memory_negative_billing_is_inadmissible() -> Option<i128> {
    production::low_memory_delta(2048, 1024, -1, 10_000_000_000)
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
pub fn negative_savings_threshold_is_inadmissible() -> bool {
    production::threshold_is_admissible(-1)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_savings_threshold_is_admissible() -> bool {
    production::threshold_is_admissible(0)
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

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn memory_nonpositive_quote_is_inadmissible() -> Option<i128> {
    production::low_memory_delta(1024, 512, 100_000, 0)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn storage_nonpositive_quote_is_inadmissible() -> Option<i128> {
    production::ephemeral_storage_delta(1024, 512, 100_000, -1)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn memory_extreme_quote_overflow_is_unpriced() -> Option<i128> {
    production::low_memory_delta(
        1024,
        512,
        100_000,
        170_141_183_460_469_231_731_687_303_715_884_105_727,
    )
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn storage_extreme_billing_overflow_is_unpriced() -> Option<i128> {
    production::ephemeral_storage_delta(
        2048,
        1024,
        170_141_183_460_469_231_731_687_303_715_884_105_727,
        10_000_000_000,
    )
}
