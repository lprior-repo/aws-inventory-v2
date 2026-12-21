//! Shared pure Lambda savings kernel used by production and Flux proofs.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[verifier::opaque]
pub open spec fn checked_waste_numerator_spec(billed: i128, excess: i128) -> Option<i128> {
    billed.checked_mul(excess)
}

#[verifier::opaque]
pub open spec fn checked_scaled_numerator_spec(numerator: i128, rate: i128) -> Option<i128> {
    numerator.checked_mul(rate)
}

pub open spec fn measured_delta_spec(
    billed: i128,
    allocated: i128,
    measured: i128,
    rate: i128,
) -> Option<i128> {
    if allocated <= 0 || measured < 0 || measured > allocated || billed < 0 || rate <= 0 {
        None
    } else {
        match checked_waste_numerator_spec(billed, allocated - measured) {
            None => None,
            Some(numerator) => match checked_scaled_numerator_spec(numerator, rate) {
                None => None,
                Some(scaled_numerator) => match allocated.checked_mul(10_000i128) {
                    None => None,
                    Some(denominator) => Some(scaled_numerator / denominator),
                },
            },
        }
    }
}

} // verus!

#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> bool[threshold >= 0]))]
pub(super) fn threshold_is_admissible(threshold: i128) -> bool {
    threshold >= 0
}

#[cfg_attr(flux, flux::sig(fn(savings: i128, threshold: i128) -> bool[savings > 0 && savings >= threshold]))]
pub(super) fn meets_threshold(savings: i128, threshold: i128) -> bool {
    savings > 0 && savings >= threshold
}

#[cfg_attr(flux, flux::sig(fn(savings: i128, threshold: i128) -> bool[savings > 0 && savings >= threshold]))]
pub(super) fn low_memory_threshold_passes(savings: i128, threshold: i128) -> bool {
    meets_threshold(savings, threshold)
}

#[cfg_attr(flux, flux::sig(fn(savings: i128, threshold: i128) -> bool[savings > 0 && savings >= threshold]))]
pub(super) fn storage_threshold_passes(savings: i128, threshold: i128) -> bool {
    meets_threshold(savings, threshold)
}

#[cfg_attr(flux, flux::sig(fn(allocated_mb: i128, measured_peak_mb: i128, billed_gb_seconds: i128) -> bool[allocated_mb > 0 && measured_peak_mb >= 0 && measured_peak_mb <= allocated_mb && billed_gb_seconds >= 0]))]
pub(super) fn low_memory_quantities_admissible(
    allocated_mb: i128,
    measured_peak_mb: i128,
    billed_gb_seconds: i128,
) -> bool {
    allocated_mb > 0
        && measured_peak_mb >= 0
        && measured_peak_mb <= allocated_mb
        && billed_gb_seconds >= 0
}

#[cfg_attr(flux, flux::sig(fn(allocated_mb: i128, measured_peak_mb: i128, billed_gb_seconds: i128) -> bool[allocated_mb > 0 && measured_peak_mb >= 0 && measured_peak_mb <= allocated_mb && billed_gb_seconds >= 0]))]
pub(super) fn ephemeral_storage_quantities_admissible(
    allocated_mb: i128,
    measured_peak_mb: i128,
    billed_gb_seconds: i128,
) -> bool {
    allocated_mb > 0
        && measured_peak_mb >= 0
        && measured_peak_mb <= allocated_mb
        && billed_gb_seconds >= 0
}

#[cfg_attr(flux, flux::sig(fn(observation_seconds: i128) -> bool[observation_seconds > 0]))]
pub(super) fn observation_is_admissible(observation_seconds: i128) -> bool {
    observation_seconds > 0
}

#[cfg_attr(flux, flux::sig(fn(allocated_present: bool, measured_present: bool, billed_present: bool) -> bool[allocated_present && measured_present && billed_present]))]
pub(super) fn memory_required_evidence_present(
    allocated_present: bool,
    measured_present: bool,
    billed_present: bool,
) -> bool {
    allocated_present && measured_present && billed_present
}

#[cfg_attr(flux, flux::sig(fn(allocated_present: bool, measured_present: bool, billed_present: bool) -> bool[allocated_present && measured_present && billed_present]))]
pub(super) fn storage_required_evidence_present(
    allocated_present: bool,
    measured_present: bool,
    billed_present: bool,
) -> bool {
    allocated_present && measured_present && billed_present
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128{left >= 0}, right: i128{right >= 0 && (right == 0 || left <= i128::MAX / right)}) -> Option<i128[left * right])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::sig(fn(allocated: i128, measured: i128, billed: i128, rate: i128) -> Option<i128{v: v >= 0}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == measured_delta_spec(billed, allocated, measured, rate),
))]
pub(super) fn measured_delta(
    allocated: i128,
    measured: i128,
    billed: i128,
    rate: i128,
) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(checked_waste_numerator_spec);
        reveal(checked_scaled_numerator_spec);
    }
    if allocated <= 0 || measured < 0 || measured > allocated || billed < 0 || rate <= 0 {
        return None;
    }
    let excess = allocated - measured;
    if excess > 0 && billed > i128::MAX / excess {
        return None;
    }
    let Some(numerator) = checked_product(billed, allocated - measured) else {
        return None;
    };
    if rate > 0 && numerator > i128::MAX / rate {
        return None;
    }
    let Some(scaled_numerator) = checked_product(numerator, rate) else {
        return None;
    };
    // Divide in source scale, then convert the USD 10-decimal amount to micros.
    if allocated > i128::MAX / 10_000 {
        return None;
    }
    let Some(denominator) = checked_product(allocated, 10_000) else {
        return None;
    };
    Some(scaled_numerator / denominator)
}

#[cfg_attr(flux, flux::sig(fn(allocated_mb: i128, measured_peak_mb: i128, billed_gb_seconds: i128, usd_scaled_units_per_gb_second: i128) -> Option<i128{v: v >= 0}))]
pub(super) fn low_memory_delta(
    allocated_mb: i128,
    measured_peak_mb: i128,
    billed_gb_seconds: i128,
    usd_scaled_units_per_gb_second: i128,
) -> Option<i128> {
    measured_delta(
        allocated_mb,
        measured_peak_mb,
        billed_gb_seconds,
        usd_scaled_units_per_gb_second,
    )
}

#[cfg_attr(flux, flux::sig(fn(allocated_mb: i128, measured_peak_mb: i128, billed_gb_seconds: i128, usd_scaled_units_per_gb_second: i128) -> Option<i128{v: v >= 0}))]
pub(super) fn ephemeral_storage_delta(
    allocated_mb: i128,
    measured_peak_mb: i128,
    billed_gb_seconds: i128,
    usd_scaled_units_per_gb_second: i128,
) -> Option<i128> {
    measured_delta(
        allocated_mb,
        measured_peak_mb,
        billed_gb_seconds,
        usd_scaled_units_per_gb_second,
    )
}
