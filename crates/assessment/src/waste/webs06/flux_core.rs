#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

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

    #[cfg_attr(flux, flux::sig(fn(lookback_hours: i128) -> bool[lookback_hours >= 1]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (lookback_hours >= 1)))]
    pub(crate) fn observation_interval_admissible(lookback_hours: i128) -> bool {
        lookback_hours >= 1i128
    }

    #[cfg_attr(
        flux,
        flux::sig(fn(delta: i128, threshold: i128) -> bool{v: v == (delta > 0 && delta >= threshold)})
    )]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == (delta > 0 && delta >= threshold),
    ))]
    pub(crate) fn threshold_reached(delta: i128, threshold: i128) -> bool {
        delta > 0i128 && delta >= threshold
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

    #[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
    #[cfg_attr(flux, flux::sig(fn(used: i128{0 <= used && used <= (i128::MAX - 99) / 115}) -> Option<i128{v: v == (used * 115 + 99) / 100 && v >= used}>))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == if (used as int * 115int) >= i128::MIN as int
            && (used as int * 115int) <= i128::MAX as int
            && (used as int * 115int + 99int) >= i128::MIN as int
            && (used as int * 115int + 99int) <= i128::MAX as int
        {
            let numerator = used as int * 115int + 99int;
            let quotient = if numerator < 0int {
                -((-numerator) / 100int)
            } else {
                numerator / 100int
            };
            Some(quotient as i128)
        } else { None },
    ))]
    pub(crate) fn checked_oversized_target(used: i128) -> Option<i128> {
        let scaled = used.checked_mul(115i128)?;
        let numerator = scaled.checked_add(99i128)?;
        Some(numerator / 100i128)
    }

    #[cfg_attr(
        flux,
        flux::sig(fn(provisioned: i128{provisioned >= 0}, target: i128{target >= 0}) -> i128{v: v == (if provisioned > target { provisioned - target } else { 0 })})
    )]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => requires
        provisioned >= 0 && target >= 0,
        ensures result == if provisioned > target { provisioned - target } else { 0 },
    ))]
    pub(crate) fn oversized_removable(provisioned: i128, target: i128) -> i128 {
        match provisioned.checked_sub(target) {
            Some(removable) if provisioned >= 0 && target >= 0 => {
                if provisioned > target {
                    removable
                } else {
                    0
                }
            }
            Some(removable) => removable,
            None if provisioned >= 0 && target < 0 => i128::MAX,
            None => i128::MIN,
        }
    }

    #[cfg(any(flux, inventory_verus))]
    #[cfg_attr(flux, flux::sig(fn(present: bool) -> bool[present]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == present))]
    pub(crate) fn source_rate_present(present: bool) -> bool {
        present
    }

    #[cfg(any(flux, inventory_verus))]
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

    #[cfg(any(flux, inventory_verus))]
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
