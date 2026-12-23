#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
verus! {

pub open spec fn checked_product_spec(left: i128, right: i128) -> Option<i128> {
    if i128::MIN as int <= left as int * right as int <= i128::MAX as int {
        Some((left as int * right as int) as i128)
    } else {
        None
    }
}

pub open spec fn checked_waste_numerator_spec(billed: i128, excess: i128) -> Option<i128> {
    checked_product_spec(billed, excess)
}

pub open spec fn checked_scaled_numerator_spec(numerator: i128, rate: i128) -> Option<i128> {
    checked_product_spec(numerator, rate)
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
        match checked_waste_numerator_spec(billed, (allocated - measured) as i128) {
            None => None,
            Some(numerator) => match checked_scaled_numerator_spec(numerator, rate) {
                None => None,
                Some(scaled_numerator) => match checked_product_spec(allocated, 10_000i128) {
                    None => None,
                    Some(denominator) => Some(
                        (scaled_numerator as int / denominator as int) as i128,
                    ),
                },
            },
        }
    }
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (allocated_mb > 0 && measured_peak_mb >= 0 && measured_peak_mb <= allocated_mb && billed_gb_seconds >= 0)))]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (allocated_mb > 0 && measured_peak_mb >= 0 && measured_peak_mb <= allocated_mb && billed_gb_seconds >= 0)))]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observation_seconds > 0)))]
#[cfg_attr(flux, flux::sig(fn(observation_seconds: i128) -> bool[observation_seconds > 0]))]
pub(super) fn observation_is_admissible(observation_seconds: i128) -> bool {
    observation_seconds > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observation_seconds >= lookback_seconds)))]
#[cfg_attr(flux, flux::sig(fn(observation_seconds: i128, lookback_seconds: i128) -> bool[observation_seconds >= lookback_seconds]))]
pub(super) fn lookback_is_complete(observation_seconds: i128, lookback_seconds: i128) -> bool {
    observation_seconds >= lookback_seconds
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    observation_seconds >= 0 && period_seconds > 0 && observation_seconds % period_seconds == 0
        ==> result == (observation_seconds / period_seconds),
))]
#[cfg_attr(flux, flux::sig(fn(observation_seconds: i128, period_seconds: i128) -> i128[if period_seconds > 0 && observation_seconds >= 0 { observation_seconds / period_seconds } else { 0 }]))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Flux and Verus prove period_seconds > 0 and observation_seconds >= 0 before the division"
)]
pub(super) fn required_sample_count(observation_seconds: i128, period_seconds: i128) -> i128 {
    if period_seconds > 0 && observation_seconds >= 0 {
        observation_seconds / period_seconds
    } else {
        0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
    expected_samples > 0
        && observed_samples == expected_samples
        && observed_samples >= required_samples
)))]
#[cfg_attr(flux, flux::sig(fn(expected_samples: i128, observed_samples: i128, required_samples: i128) -> bool[expected_samples > 0 && observed_samples == expected_samples && observed_samples >= required_samples]))]
pub(super) fn metric_samples_complete(
    expected_samples: i128,
    observed_samples: i128,
    required_samples: i128,
) -> bool {
    expected_samples > 0
        && observed_samples == expected_samples
        && observed_samples >= required_samples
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
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
    left == i128::MAX / 10_000 + 1 && right == 10_000 ==> result.is_none(),
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(allocated: i128, measured: i128, billed: i128, rate: i128)
    -> Option<i128{v: v == billed * (allocated - measured) * rate / (allocated * 10_000) && v >= 0}>[
        allocated > 0 && measured >= 0 && measured <= allocated && billed >= 0 && rate > 0
            && allocated - measured >= 0
            && allocated - measured <= i128::MAX
            && billed * (allocated - measured) <= i128::MAX
            && billed * (allocated - measured) * rate <= i128::MAX
            && allocated * 10_000 <= i128::MAX
    ]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == measured_delta_spec(billed, allocated, measured, rate),
    result is Some ==> result->Some_0 as int >= 0,
))]
pub(super) fn measured_delta(
    allocated: i128,
    measured: i128,
    billed: i128,
    rate: i128,
) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(measured_delta_spec);
        reveal(checked_product_spec);
        reveal(checked_waste_numerator_spec);
        reveal(checked_scaled_numerator_spec);
    }
    if allocated <= 0 || measured < 0 || measured > allocated || billed < 0 || rate <= 0 {
        return None;
    }
    let Some(excess) = allocated.checked_sub(measured) else {
        #[cfg(inventory_verus)]
        proof! {
            assert(measured_delta_spec(billed, allocated, measured, rate) == None::<i128>);
        }
        return None;
    };
    let numerator_result = checked_product(billed, excess);
    let Some(numerator) = numerator_result else {
        #[cfg(inventory_verus)]
        proof! {
            assert(checked_waste_numerator_spec(billed, excess) == None::<i128>);
            assert(measured_delta_spec(billed, allocated, measured, rate) == None::<i128>);
        }
        return None;
    };
    let scaled_numerator_result = checked_product(numerator, rate);
    let Some(scaled_numerator) = scaled_numerator_result else {
        #[cfg(inventory_verus)]
        proof! {
            assert(checked_scaled_numerator_spec(numerator, rate) == None::<i128>);
            assert(measured_delta_spec(billed, allocated, measured, rate) == None::<i128>);
        }
        return None;
    };
    let denominator_result = checked_product(allocated, 10_000);
    let Some(denominator) = denominator_result else {
        #[cfg(inventory_verus)]
        proof! {
            assert(checked_product_spec(allocated, 10_000) == None::<i128>);
            assert(measured_delta_spec(billed, allocated, measured, rate) == None::<i128>);
        }
        return None;
    };
    let Some(quotient) = scaled_numerator.checked_div(denominator) else {
        #[cfg(inventory_verus)]
        proof! {
            assert(measured_delta_spec(billed, allocated, measured, rate) == None::<i128>);
        }
        return None;
    };
    let result = Some(quotient);
    #[cfg(inventory_verus)]
    proof! {
        assert(checked_product_spec(billed, excess) == Some(numerator));
        assert(checked_waste_numerator_spec(billed, excess) == Some(numerator));
        assert(checked_product_spec(numerator, rate) == Some(scaled_numerator));
        assert(checked_scaled_numerator_spec(numerator, rate) == Some(scaled_numerator));
        assert(checked_product_spec(allocated, 10_000) == Some(denominator));
        assert(result == measured_delta_spec(billed, allocated, measured, rate));
    }
    result
}

#[cfg(any(flux, inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(allocated_mb: i128, measured_peak_mb: i128, billed_gb_seconds: i128, usd_scaled_units_per_gb_second: i128) -> Option<i128{v: v == billed_gb_seconds * (allocated_mb - measured_peak_mb) * usd_scaled_units_per_gb_second / (allocated_mb * 10_000) && v >= 0}>[
    allocated_mb > 0 && measured_peak_mb >= 0 && measured_peak_mb <= allocated_mb && billed_gb_seconds >= 0 && usd_scaled_units_per_gb_second > 0
        && allocated_mb - measured_peak_mb >= 0
        && allocated_mb - measured_peak_mb <= i128::MAX
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) >= 0
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) <= i128::MAX
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) * usd_scaled_units_per_gb_second >= 0
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) * usd_scaled_units_per_gb_second <= i128::MAX
        && allocated_mb * 10_000 >= 0
        && allocated_mb * 10_000 <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn low_memory_delta(
    allocated_mb: i128,
    measured_peak_mb: i128,
    billed_gb_seconds: i128,
    usd_scaled_units_per_gb_second: i128,
) -> Option<i128> {
    if !low_memory_quantities_admissible(allocated_mb, measured_peak_mb, billed_gb_seconds)
        || usd_scaled_units_per_gb_second <= 0
    {
        return None;
    }
    measured_delta(
        allocated_mb,
        measured_peak_mb,
        billed_gb_seconds,
        usd_scaled_units_per_gb_second,
    )
}

#[cfg(any(flux, inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(allocated_mb: i128, measured_peak_mb: i128, billed_gb_seconds: i128, usd_scaled_units_per_gb_second: i128) -> Option<i128{v: v == billed_gb_seconds * (allocated_mb - measured_peak_mb) * usd_scaled_units_per_gb_second / (allocated_mb * 10_000) && v >= 0}>[
    allocated_mb > 0 && measured_peak_mb >= 0 && measured_peak_mb <= allocated_mb && billed_gb_seconds >= 0 && usd_scaled_units_per_gb_second > 0
        && allocated_mb - measured_peak_mb >= 0
        && allocated_mb - measured_peak_mb <= i128::MAX
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) >= 0
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) <= i128::MAX
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) * usd_scaled_units_per_gb_second >= 0
        && billed_gb_seconds * (allocated_mb - measured_peak_mb) * usd_scaled_units_per_gb_second <= i128::MAX
        && allocated_mb * 10_000 >= 0
        && allocated_mb * 10_000 <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn ephemeral_storage_delta(
    allocated_mb: i128,
    measured_peak_mb: i128,
    billed_gb_seconds: i128,
    usd_scaled_units_per_gb_second: i128,
) -> Option<i128> {
    if !ephemeral_storage_quantities_admissible(allocated_mb, measured_peak_mb, billed_gb_seconds)
        || usd_scaled_units_per_gb_second <= 0
    {
        return None;
    }
    measured_delta(
        allocated_mb,
        measured_peak_mb,
        billed_gb_seconds,
        usd_scaled_units_per_gb_second,
    )
}
