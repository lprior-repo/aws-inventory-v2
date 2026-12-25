#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn truncated_micros_spec(raw: int) -> int {
        if raw >= 0int {
            raw / 10_000int
        } else {
            0int - ((0int - (raw + 1int)) / 10_000int)
                - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
        }
    }
}

macro_rules! verified_core_items {
    ($($item:item)*) => {
        #[cfg(inventory_verus)]
        verus! { $($item)* }
        $(
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

verified_core_items! {
    #[cfg_attr(
        flux,
        flux::sig(fn(legacy_check: bool, standard: bool, gp3: bool) -> bool{v: v == ((legacy_check && standard) || (!legacy_check && gp3))})
    )]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == ((legacy_check && standard) || (!legacy_check && gp3)),
    ))]
    pub(crate) fn check_volume_admissible(legacy_check: bool, standard: bool, gp3: bool) -> bool {
        (legacy_check && standard) || (!legacy_check && gp3)
    }

    #[allow(dead_code)]
    #[cfg_attr(flux, flux::sig(fn(lookback_hours: i128) -> bool[lookback_hours == 720]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (lookback_hours == 720)))]
    pub(crate) fn observation_interval_admissible(lookback_hours: i128) -> bool {
        lookback_hours == 720i128
    }

    #[cfg_attr(flux, flux::sig(fn(used: i128{used >= 0}, allocation: i128{allocation > 0}, provisioned: i128{provisioned >= 500}) -> bool{v: v == (used <= allocation / 5)}))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => requires used >= 0 && allocation > 0 && provisioned >= 500, ensures result == (used <= allocation / 5)))]
    pub(crate) fn filesystem_utilization_admissible(used: i128, allocation: i128, provisioned: i128) -> bool {
        used >= 0 && allocation > 0 && provisioned >= 500 && used <= allocation / 5
    }

    #[allow(dead_code)]
    #[cfg_attr(flux, flux::sig(fn(complete: bool, excluded: bool) -> bool{v: v == (complete && !excluded)}))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (complete && !excluded)))]
    pub fn exclusion_evidence_admissible(complete: bool, excluded: bool) -> bool {
        complete && !excluded
    }

    #[cfg_attr(flux, flux::sig(fn(delta: i128, _threshold: i128) -> bool{v: v == (delta > 0)}))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (delta > 0),
    ))]
    pub(crate) fn threshold_reached(delta: i128, _threshold: i128) -> bool {
        delta > 0i128
    }

    #[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
    #[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left - right}>[i128::MIN <= left - right && left - right <= i128::MAX]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == if (left as int - right as int) >= i128::MIN as int
            && (left as int - right as int) <= i128::MAX as int
        { Some((left as int - right as int) as i128) } else { None },
    ))]
    pub(crate) fn checked_rate_gap(left: i128, right: i128) -> Option<i128> {
        left.checked_sub(right)
    }

    #[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
    #[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> Option<i128{v: v == quantity * rate}>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == if (quantity as int * rate as int) >= i128::MIN as int
            && (quantity as int * rate as int) <= i128::MAX as int
        { Some((quantity as int * rate as int) as i128) } else { None },
    ))]
    pub(crate) fn checked_monthly_delta(quantity: i128, rate: i128) -> Option<i128> {
        quantity.checked_mul(rate)
    }

    #[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 10_000 } else { 0 - ((0 - (raw + 1)) / 10_000) - if ((0 - (raw + 1)) % 10_000 == 9_999) { 1 } else { 0 } }]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
    #[allow(clippy::arithmetic_side_effects)]
    pub(crate) fn truncated_micros(raw: i128) -> i128 {
        if raw < 0 {
            let magnitude_minus_one = 0 - (raw + 1);
            let quotient = magnitude_minus_one / 10_000;
            let round_up = if magnitude_minus_one % 10_000 == 9_999 {
                1
            } else {
                0
            };
            0 - quotient - round_up
        } else {
            raw / 10_000
        }
    }

    #[cfg(any(test, flux, inventory_verus))]
    #[cfg_attr(flux, flux::sig(fn(used: i128) -> Option<i128{v: v == used}>[0 <= used]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == if used >= 0 { Some(used) } else { None },
    ))]
    pub(crate) fn checked_oversized_target(used: i128) -> Option<i128> {
        if used >= 0 { Some(used) } else { None }
    }

    #[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
    #[cfg_attr(
        flux,
        flux::sig(fn(provisioned: i128{provisioned >= 0}, target: i128{target >= 0}) -> Option<i128{v: v == (if provisioned > target { provisioned - target } else { 0 })}>[true])
    )]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => requires
        provisioned >= 0 && target >= 0,
        ensures result == if provisioned > target { provisioned.checked_sub(target) } else { Some(0i128) },
    ))]
    pub(crate) fn oversized_removable(provisioned: i128, target: i128) -> Option<i128> {
        if provisioned > target {
            provisioned.checked_sub(target)
        } else {
            Some(0)
        }
    }

    #[cfg(any(test, flux, inventory_verus))]
    #[cfg_attr(flux, flux::sig(fn(present: bool) -> bool[present]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == present))]
    pub(crate) fn source_rate_present(present: bool) -> bool {
        present
    }

    #[cfg(any(test, flux, inventory_verus))]
    #[cfg_attr(flux, flux::sig(fn(present: bool) -> bool[present]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == present))]
    pub(crate) fn target_rate_present(present: bool) -> bool {
        present
    }

    #[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (rate >= 0)))]
    pub(crate) fn rate_admissible(rate: i128) -> bool {
        rate >= 0i128
    }

    #[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity >= 0]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity >= 0)))]
    pub(crate) fn quantity_admissible(quantity: i128) -> bool {
        quantity >= 0i128
    }

    #[cfg(any(test, flux, inventory_verus))]
    #[cfg_attr(
        flux,
        flux::sig(fn(present: bool, complete: bool) -> bool{v: v == (present && complete)})
    )]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (present && complete)))]
    pub(crate) fn guest_observation_admissible(present: bool, complete: bool) -> bool {
        present && complete
    }
}
