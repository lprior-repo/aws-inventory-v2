#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const SCALED_UNITS_PER_CENT: i128 = 100_000_000;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn memory_signal_ok_spec(
        peak: Option<i128>,
        provisioned_memory_gib: i128,
        memory_max_peak_pct: i128,
    ) -> bool {
        match peak {
            Some(peak) => {
                let lhs = peak * 100;
                let rhs = memory_max_peak_pct * provisioned_memory_gib;
                i128::MIN as int <= lhs && lhs <= i128::MAX as int
                    && i128::MIN as int <= rhs && rhs <= i128::MAX as int
                    && lhs <= rhs
            }
            None => false,
        }
    }

    pub open spec fn accelerator_signal_ok_spec(
        peak: Option<i128>,
        accelerator_max_peak_pct: i128,
    ) -> bool {
        match peak {
            Some(pct) => pct <= accelerator_max_peak_pct,
            None => false,
        }
    }

    pub open spec fn threshold_exceeded_spec(delta: i128, threshold: i128) -> bool {
        delta > 0 && delta >= threshold
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int
        && left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result.unwrap() as int == left as int * right as int,
))]
pub fn checked_memory_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::sig(
    fn(peak: i128, provisioned_memory_gib: i128, memory_max_peak_pct: i128) -> bool{result:
        result == (
            i128::MIN <= peak * 100 && peak * 100 <= i128::MAX
                && i128::MIN <= memory_max_peak_pct * provisioned_memory_gib
                && memory_max_peak_pct * provisioned_memory_gib <= i128::MAX
                && peak * 100 <= memory_max_peak_pct * provisioned_memory_gib
        )
    }
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == memory_signal_ok_spec(Some(peak), provisioned_memory_gib, memory_max_peak_pct),
))]
pub fn memory_signal_ok_for_peak(
    peak: i128,
    provisioned_memory_gib: i128,
    memory_max_peak_pct: i128,
) -> bool {
    match (
        checked_memory_product(peak, 100_i128),
        checked_memory_product(memory_max_peak_pct, provisioned_memory_gib),
    ) {
        (Some(lhs), Some(rhs)) => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                assert(lhs as int == peak as int * 100);
                assert(rhs as int
                    == memory_max_peak_pct as int * provisioned_memory_gib as int);
            } };
            lhs <= rhs
        }
        _ => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                assert(!(i128::MIN as int <= peak as int * 100
                    && peak as int * 100 <= i128::MAX as int
                    && i128::MIN as int <= memory_max_peak_pct as int
                        * provisioned_memory_gib as int
                    && memory_max_peak_pct as int * provisioned_memory_gib as int
                        <= i128::MAX as int));
            } };
            false
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == memory_signal_ok_spec(peak, provisioned_memory_gib, memory_max_peak_pct),
))]
pub fn memory_signal_ok(
    peak: Option<i128>,
    provisioned_memory_gib: i128,
    memory_max_peak_pct: i128,
) -> bool {
    match peak {
        Some(mem_peak) => {
            memory_signal_ok_for_peak(mem_peak, provisioned_memory_gib, memory_max_peak_pct)
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(peak_pct: i128, accelerator_max_peak_pct: i128) -> bool{result: result == (peak_pct <= accelerator_max_peak_pct)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == accelerator_signal_ok_spec(Some(peak_pct), accelerator_max_peak_pct),
))]
pub fn accelerator_signal_ok_for_peak(peak_pct: i128, accelerator_max_peak_pct: i128) -> bool {
    peak_pct <= accelerator_max_peak_pct
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == accelerator_signal_ok_spec(peak, accelerator_max_peak_pct),
))]
pub fn accelerator_signal_ok(peak: Option<i128>, accelerator_max_peak_pct: i128) -> bool {
    match peak {
        Some(pct) => accelerator_signal_ok_for_peak(pct, accelerator_max_peak_pct),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_exceeded_spec(delta, threshold),
))]
pub fn threshold_exceeded(delta: i128, threshold: i128) -> bool {
    super::micros::meets_threshold(delta, threshold)
}

pub fn exact_scaled_units_to_cents(scaled_units: i128) -> Option<i128> {
    if scaled_units % SCALED_UNITS_PER_CENT != 0 {
        return None;
    }
    Some(scaled_units / SCALED_UNITS_PER_CENT)
}
