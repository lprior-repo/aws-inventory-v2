use core::cmp::Ordering;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
const MAX_SCALE: u8 = 6;
#[cfg_attr(inventory_verus, verus_verify)]
const NORMALIZED_SCALE: u32 = 1_000_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(whole: int, fraction: int))]
#[cfg_attr(flux, flux::invariant(fraction < 1_000_000))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DecimalParts {
    #[cfg_attr(flux, flux::field(u128[whole]))]
    pub(super) whole: u128,
    #[cfg_attr(flux, flux::field(u32[fraction]))]
    pub(super) fraction: u32,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn units(parts: DecimalParts) -> int {
        parts.whole as int * 1000000 + parts.fraction as int
    }

    pub(super) open spec fn valid(parts: DecimalParts) -> bool {
        parts.fraction < 1000000
    }

    pub(super) closed spec fn power_of_ten(scale: u8) -> nat {
        match scale {
            0 => 1,
            1 => 10,
            2 => 100,
            3 => 1_000,
            4 => 10_000,
            5 => 100_000,
            6 => 1_000_000,
            _ => 0,
        }
    }

    pub(super) closed spec fn fractional_multiplier(scale: u8) -> nat {
        match scale {
            0 => 1_000_000,
            1 => 100_000,
            2 => 10_000,
            3 => 1_000,
            4 => 100,
            5 => 10,
            6 => 1,
            _ => 0,
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count > 0]))]
#[cfg_attr(inventory_verus, verus_spec(present => ensures present == (count > 0)))]
pub(super) fn has_observation(count: usize) -> bool {
    count > 0
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count > 1]))]
#[cfg_attr(inventory_verus, verus_spec(has_pair => ensures has_pair == (count > 1)))]
pub(super) fn has_net_change(count: usize) -> bool {
    count > 1
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(factor) => scale <= 6 && factor as int == power_of_ten(scale) as int,
        None => scale > 6,
    },
))]
pub(super) fn scale_factor(scale: u8) -> Option<u32> {
    match scale {
        0 => Some(1),
        1 => Some(10),
        2 => Some(100),
        3 => Some(1_000),
        4 => Some(10_000),
        5 => Some(100_000),
        6 => Some(NORMALIZED_SCALE),
        _ => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(whole: u128, fraction: u32)
    -> Option<DecimalParts{v: v.whole == whole && v.fraction == fraction && v.fraction < 1_000_000}>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if fraction < 1000000 { Some(DecimalParts { whole, fraction }) } else { None },
))]
fn normalized(whole: u128, fraction: u32) -> Option<DecimalParts> {
    if fraction < NORMALIZED_SCALE {
        Some(DecimalParts { whole, fraction })
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(coefficient: u128, scale: u8) -> Option<DecimalParts{v: scale <= 6 && v.fraction < 1_000_000}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(parts) => scale <= 6 && valid(parts)
            && units(parts) == coefficient as int * fractional_multiplier(scale) as int,
        None => scale > 6,
    },
))]
pub(super) fn decimal_parts(coefficient: u128, scale: u8) -> Option<DecimalParts> {
    if scale > MAX_SCALE {
        return None;
    }
    let divisor = scale_factor(scale)?;
    let multiplier = scale_factor(MAX_SCALE.checked_sub(scale)?)?;
    let converted_divisor = u128::from(divisor);
    #[cfg(inventory_verus)]
    proof! {
        assert(divisor > 0 && divisor <= 1000000);
        assert(multiplier as int == fractional_multiplier(scale) as int);
        assert(divisor as int * multiplier as int == 1000000) by {
            match scale {
                0 => { assert(divisor == 1 && multiplier == 1000000); }
                1 => { assert(divisor == 10 && multiplier == 100000); }
                2 => { assert(divisor == 100 && multiplier == 10000); }
                3 => { assert(divisor == 1000 && multiplier == 1000); }
                4 => { assert(divisor == 10000 && multiplier == 100); }
                5 => { assert(divisor == 100000 && multiplier == 10); }
                _ => { assert(divisor == 1000000 && multiplier == 1); }
            }
        }
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(coefficient as int, divisor as int);
        vstd::arithmetic::div_mod::lemma_mod_bound(coefficient as int, divisor as int);
    }
    let whole = coefficient.checked_div(converted_divisor)?;
    let remainder = coefficient.checked_rem(converted_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert((remainder as int * multiplier as int) < 1000000
            && whole as int * 1000000 + remainder as int * multiplier as int
                == coefficient as int * multiplier as int) by (nonlinear_arith)
            requires
                0 <= remainder < divisor,
                0 < multiplier,
                divisor as int * multiplier as int == 1000000,
                coefficient as int == divisor as int * whole as int + remainder as int;
    }
    let fraction = u32::try_from(remainder).ok()?.checked_mul(multiplier)?;
    normalized(whole, fraction)
}

#[cfg_attr(flux, flux::sig(fn(
    left_whole: u128,
    left_fraction: u32,
    right_whole: u128,
    right_fraction: u32,
) -> bool[
    left_whole < right_whole || (left_whole == right_whole && left_fraction < right_fraction)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left_whole < right_whole
        || (left_whole == right_whole && left_fraction < right_fraction)),
))]
pub(super) fn less_than(
    left_whole: u128,
    left_fraction: u32,
    right_whole: u128,
    right_fraction: u32,
) -> bool {
    left_whole < right_whole || (left_whole == right_whole && left_fraction < right_fraction)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(updated => ensures
    match *old_endpoints {
        None => updated == (*parts, *parts),
        Some((first, _)) => updated == (first, *parts),
    },
))]
pub(super) fn update_endpoints(
    old_endpoints: &Option<(DecimalParts, DecimalParts)>,
    parts: &DecimalParts,
) -> (DecimalParts, DecimalParts) {
    match *old_endpoints {
        None => (*parts, *parts),
        Some((first, _)) => (first, *parts),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(order => requires
    valid(left), valid(right),
    ensures
        (order == Ordering::Less) == (units(left) < units(right)),
        (order == Ordering::Equal) == (units(left) == units(right)),
        (order == Ordering::Greater) == (units(left) > units(right)),
))]
pub(super) fn compare(left: DecimalParts, right: DecimalParts) -> Ordering {
    if less_than(left.whole, left.fraction, right.whole, right.fraction) {
        Ordering::Less
    } else if less_than(right.whole, right.fraction, left.whole, left.fraction) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    valid(*first), valid(*last),
    ensures match result {
        Some((direction, parts)) => valid(parts) && match direction {
            Ordering::Less => units(*first) < units(*last)
                && units(parts) == units(*last) - units(*first),
            Ordering::Equal => units(*first) == units(*last) && units(parts) == 0,
            Ordering::Greater => units(*first) > units(*last)
                && units(parts) == units(*first) - units(*last),
        },
        None => false,
    },
))]
pub(super) fn net_change(
    first: &DecimalParts,
    last: &DecimalParts,
) -> Option<(Ordering, DecimalParts)> {
    let order = compare(*first, *last);
    let magnitude = match order {
        Ordering::Less => difference(last, first)?,
        Ordering::Equal => DecimalParts {
            whole: 0,
            fraction: 0,
        },
        Ordering::Greater => difference(first, last)?,
    };
    Some((order, magnitude))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    valid(*upper), valid(*lower),
    ensures match result {
        Some(parts) => units(*upper) >= units(*lower) && valid(parts)
            && units(parts) == units(*upper) - units(*lower),
        None => units(*upper) < units(*lower),
    },
))]
pub(super) fn difference(upper: &DecimalParts, lower: &DecimalParts) -> Option<DecimalParts> {
    if less_than(upper.whole, upper.fraction, lower.whole, lower.fraction) {
        return None;
    }
    let whole_difference = upper.whole.checked_sub(lower.whole)?;
    if upper.fraction >= lower.fraction {
        let fraction = upper.fraction.checked_sub(lower.fraction)?;
        normalized(whole_difference, fraction)
    } else {
        let whole = whole_difference.checked_sub(1)?;
        let fraction = NORMALIZED_SCALE
            .checked_sub(lower.fraction)?
            .checked_add(upper.fraction)?;
        normalized(whole, fraction)
    }
}
