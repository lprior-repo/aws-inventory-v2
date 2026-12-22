#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> (u8, i128) {
    if delta > 0 && delta >= threshold {
        (0, delta)
    } else {
        (1, delta)
    }
}

pub open spec fn checked_product_fits(hours: i128, rate: i128) -> bool {
    i128::MIN as int <= hours as int * rate as int && hours as int * rate as int <= i128::MAX as int
}

pub open spec fn checked_product_spec(hours: i128, rate: i128) -> Option<i128> {
    let product = hours as int * rate as int;
    if product < i128::MIN as int || product > i128::MAX as int {
        None
    } else {
        Some(product as i128)
    }
}

pub open spec fn checked_spread_product_spec(hours: i128, previous: i128, current: i128) -> Option<
    i128,
> {
    let spread = previous as int - current as int;
    if spread < i128::MIN as int || spread > i128::MAX as int {
        None
    } else {
        checked_product_spec(hours, spread as i128)
    }
}

pub open spec fn extended_support_decision_spec(
    extended: bool,
    base_present: bool,
    premium_present: bool,
    hours: i128,
    premium_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if !extended {
        (2, 0)
    } else if !base_present {
        (15, 0)
    } else if !premium_present {
        (16, 0)
    } else {
        match checked_product_spec(hours, premium_rate) {
            None => (19, 0),
            Some(delta) => threshold_classification_spec(delta, threshold),
        }
    }
}

pub open spec fn previous_generation_decision_spec(
    generation: u8,
    previous_present: bool,
    current_present: bool,
    hours: i128,
    previous_rate: i128,
    current_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if generation != 1 {
        (2, 0)
    } else if !previous_present {
        (17, 0)
    } else if !current_present {
        (18, 0)
    } else {
        match checked_spread_product_spec(hours, previous_rate, current_rate) {
            None => (19, 0),
            Some(delta) => threshold_classification_spec(delta, threshold),
        }
    }
}

pub open spec fn classify_spec(
    check: u8,
    lookback: Option<i128>,
    running: Option<i128>,
    extended: bool,
    generation: u8,
    base: Option<i128>,
    premium: Option<i128>,
    previous: Option<i128>,
    current: Option<i128>,
    threshold: i128,
) -> (u8, i128) {
    if match running {
        Some(v) => v < 0,
        None => false,
    } || match lookback {
        Some(v) => v < 0,
        None => false,
    } {
        (10, 0)
    } else if lookback.is_none() {
        (13, 0)
    } else if lookback == Some(0) {
        (14, 0)
    } else if match (running, lookback) {
        (Some(hours), Some(window)) => hours > window,
        _ => false,
    } {
        (14, 0)
    } else if match base {
        Some(v) => v < 0,
        None => false,
    } || match premium {
        Some(v) => v < 0,
        None => false,
    } || match previous {
        Some(v) => v < 0,
        None => false,
    } || match current {
        Some(v) => v < 0,
        None => false,
    } {
        (11, 0)
    } else if running.is_none() {
        (12, 0)
    } else {
        let hours = match running {
            Some(v) => v,
            None => 0,
        };
        if check == 0 {
            if !extended {
                (2, 0)
            } else if base.is_none() {
                (15, 0)
            } else if premium.is_none() {
                (16, 0)
            } else {
                match checked_product_spec(
                    hours,
                    match premium {
                        Some(v) => v,
                        None => 0,
                    },
                ) {
                    None => (19, 0),
                    Some(delta) => threshold_classification_spec(delta, threshold),
                }
            }
        } else if generation != 1 {
            (2, 0)
        } else if previous.is_none() {
            (17, 0)
        } else if current.is_none() {
            (18, 0)
        } else {
            match checked_spread_product_spec(
                hours,
                match previous {
                    Some(v) => v,
                    None => 0,
                },
                match current {
                    Some(v) => v,
                    None => 0,
                },
            ) {
                None => (19, 0),
                Some(delta) => threshold_classification_spec(delta, threshold),
            }
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> (
    u8[if delta > 0 && delta >= threshold { 0 } else { 1 }], i128[delta]
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> (u8, i128) {
    if delta > 0 && delta >= threshold {
        (0, delta)
    } else {
        (1, delta)
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(hours: i128, rate: i128) -> Option<i128[hours * rate]>[
    i128::MIN <= hours * rate && hours * rate <= i128::MAX
])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_product_fits(hours, rate),
    result.is_some() ==> result->Some_0 as int == hours as int * rate as int,
))]
pub fn checked_product(hours: i128, rate: i128) -> Option<i128> {
    hours.checked_mul(rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    extended: bool, base_present: bool, premium_present: bool,
    hours: i128, premium_rate: i128, threshold: i128
) -> (
    u8[if !extended { 2 } else if !base_present { 15 } else if !premium_present { 16 }
        else if i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX
            && hours * premium_rate > 0 && hours * premium_rate >= threshold { 0 }
        else if i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX { 1 }
        else { 19 }],
    i128[if extended && base_present && premium_present
        && i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX
        { hours * premium_rate } else { 0 }]
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == extended_support_decision_spec(
        extended, base_present, premium_present, hours, premium_rate, threshold,
    ),
))]
pub fn extended_support_decision(
    extended: bool,
    base_present: bool,
    premium_present: bool,
    hours: i128,
    premium_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if !extended {
        return (2, 0);
    }
    if !base_present {
        return (15, 0);
    }
    if !premium_present {
        return (16, 0);
    }
    let Some(delta) = checked_product(hours, premium_rate) else {
        return (19, 0);
    };
    threshold_classification(delta, threshold)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    generation: u8, previous_present: bool, current_present: bool,
    hours: i128, previous_rate: i128, current_rate: i128, threshold: i128
) -> (
    u8[if generation != 1 { 2 } else if !previous_present { 17 } else if !current_present { 18 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= hours * (previous_rate - current_rate)
            && hours * (previous_rate - current_rate) <= i128::MAX
            && hours * (previous_rate - current_rate) > 0
            && hours * (previous_rate - current_rate) >= threshold { 0 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= hours * (previous_rate - current_rate)
            && hours * (previous_rate - current_rate) <= i128::MAX { 1 }
        else { 19 }],
    i128[if generation == 1 && previous_present && current_present
        && i128::MIN <= previous_rate - current_rate
        && previous_rate - current_rate <= i128::MAX
        && i128::MIN <= hours * (previous_rate - current_rate)
        && hours * (previous_rate - current_rate) <= i128::MAX
        { hours * (previous_rate - current_rate) } else { 0 }]
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == previous_generation_decision_spec(
        generation, previous_present, current_present, hours, previous_rate, current_rate, threshold,
    ),
))]
pub fn previous_generation_decision(
    generation: u8,
    previous_present: bool,
    current_present: bool,
    hours: i128,
    previous_rate: i128,
    current_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if generation != 1 {
        return (2, 0);
    }
    if !previous_present {
        return (17, 0);
    }
    if !current_present {
        return (18, 0);
    }
    let Some(delta) = checked_spread_product(hours, previous_rate, current_rate) else {
        return (19, 0);
    };
    threshold_classification(delta, threshold)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(hours: i128, previous: i128, current: i128) -> Option<i128[hours * (previous - current)]>[
    i128::MIN <= previous - current && previous - current <= i128::MAX
        && i128::MIN <= hours * (previous - current)
        && hours * (previous - current) <= i128::MAX
])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_spread_product_spec(hours, previous, current),
))]
pub fn checked_spread_product(hours: i128, previous: i128, current: i128) -> Option<i128> {
    match previous.checked_sub(current) {
        None => None,
        Some(spread) => checked_product(hours, spread),
    }
}

#[cfg_attr(flux, flux::sig(fn(
    check: u8,
    has_lookback: bool,
    lookback_hours: i128,
    has_running: bool,
    running_hours: i128,
    extended: bool,
    generation: u8,
    has_base: bool,
    base_rate: i128,
    has_premium: bool,
    premium_rate: i128,
    has_previous: bool,
    previous_rate: i128,
    has_current: bool,
    current_rate: i128,
    threshold: i128,
) -> (
    u8[if (has_running && running_hours < 0) || (has_lookback && lookback_hours < 0) { 10 }
    else if !has_lookback { 13 }
    else if lookback_hours == 0 || (has_running && running_hours > lookback_hours) { 14 }
    else if (has_base && base_rate < 0) || (has_premium && premium_rate < 0)
        || (has_previous && previous_rate < 0) || (has_current && current_rate < 0) { 11 }
    else if !has_running { 12 }
    else if check == 0 {
        if !extended { 2 } else if !has_base { 15 } else if !has_premium { 16 }
        else if i128::MIN <= running_hours * premium_rate
            && running_hours * premium_rate <= i128::MAX
            && running_hours * premium_rate > 0 && running_hours * premium_rate >= threshold { 0 }
        else if i128::MIN <= running_hours * premium_rate
            && running_hours * premium_rate <= i128::MAX { 1 }
        else { 19 }
    } else {
        if generation != 1 { 2 } else if !has_previous { 17 } else if !has_current { 18 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate)
            && running_hours * (previous_rate - current_rate) <= i128::MAX
            && running_hours * (previous_rate - current_rate) > 0
            && running_hours * (previous_rate - current_rate) >= threshold { 0 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate)
            && running_hours * (previous_rate - current_rate) <= i128::MAX { 1 }
        else { 19 }
    }],
    i128[if check == 0 {
        if extended && has_lookback && has_running && lookback_hours > 0
            && 0 <= running_hours && running_hours <= lookback_hours
            && (!has_base || base_rate >= 0) && (!has_premium || premium_rate >= 0)
            && (!has_previous || previous_rate >= 0) && (!has_current || current_rate >= 0)
            && has_base && has_premium && i128::MIN <= running_hours * premium_rate
            && running_hours * premium_rate <= i128::MAX
        { running_hours * premium_rate } else { 0 }
    } else {
        if generation == 1 && has_lookback && has_running && lookback_hours > 0
            && 0 <= running_hours && running_hours <= lookback_hours
            && (!has_base || base_rate >= 0) && (!has_premium || premium_rate >= 0)
            && (!has_previous || previous_rate >= 0) && (!has_current || current_rate >= 0)
            && has_previous && has_current && i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate)
            && running_hours * (previous_rate - current_rate) <= i128::MAX
        { running_hours * (previous_rate - current_rate) } else { 0 }
    }]
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(
        check,
        if has_lookback { Some(lookback_hours) } else { None },
        if has_running { Some(running_hours) } else { None },
        extended,
        generation,
        if has_base { Some(base_rate) } else { None },
        if has_premium { Some(premium_rate) } else { None },
        if has_previous { Some(previous_rate) } else { None },
        if has_current { Some(current_rate) } else { None },
        threshold,
    ),
))]
pub fn classify_values(
    check: u8,
    has_lookback: bool,
    lookback_hours: i128,
    has_running: bool,
    running_hours: i128,
    extended: bool,
    generation: u8,
    has_base: bool,
    base_rate: i128,
    has_premium: bool,
    premium_rate: i128,
    has_previous: bool,
    previous_rate: i128,
    has_current: bool,
    current_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if (has_running && running_hours < 0) || (has_lookback && lookback_hours < 0) {
        return (10, 0);
    }
    if !has_lookback {
        return (13, 0);
    }
    if lookback_hours == 0 || (has_running && running_hours > lookback_hours) {
        return (14, 0);
    }
    if (has_base && base_rate < 0)
        || (has_premium && premium_rate < 0)
        || (has_previous && previous_rate < 0)
        || (has_current && current_rate < 0)
    {
        return (11, 0);
    }
    if !has_running {
        return (12, 0);
    }
    if check == 0 {
        extended_support_decision(
            extended,
            has_base,
            has_premium,
            running_hours,
            premium_rate,
            threshold,
        )
    } else {
        previous_generation_decision(
            generation,
            has_previous,
            has_current,
            running_hours,
            previous_rate,
            current_rate,
            threshold,
        )
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, lookback, running, extended, generation,
        base, premium, previous, current, threshold),
))]
pub fn classify(
    check: u8,
    lookback: Option<i128>,
    running: Option<i128>,
    extended: bool,
    generation: u8,
    base: Option<i128>,
    premium: Option<i128>,
    previous: Option<i128>,
    current: Option<i128>,
    threshold: i128,
) -> (u8, i128) {
    let has_lookback = lookback.is_some();
    let lookback_hours = lookback.unwrap_or(0);
    let has_running = running.is_some();
    let running_hours = running.unwrap_or(0);
    let has_base = base.is_some();
    let base_rate = base.unwrap_or(0);
    let has_premium = premium.is_some();
    let premium_rate = premium.unwrap_or(0);
    let has_previous = previous.is_some();
    let previous_rate = previous.unwrap_or(0);
    let has_current = current.is_some();
    let current_rate = current.unwrap_or(0);
    if (has_running && running_hours < 0) || (has_lookback && lookback_hours < 0) {
        return (10, 0);
    }
    if !has_lookback {
        return (13, 0);
    }
    if lookback_hours == 0 || (has_running && running_hours > lookback_hours) {
        return (14, 0);
    }
    if (has_base && base_rate < 0)
        || (has_premium && premium_rate < 0)
        || (has_previous && previous_rate < 0)
        || (has_current && current_rate < 0)
    {
        return (11, 0);
    }
    if !has_running {
        return (12, 0);
    }
    if check == 0 {
        extended_support_decision(
            extended,
            has_base,
            has_premium,
            running_hours,
            premium_rate,
            threshold,
        )
    } else {
        previous_generation_decision(
            generation,
            has_previous,
            has_current,
            running_hours,
            previous_rate,
            current_rate,
            threshold,
        )
    }
}

#[cfg(any(flux, not(inventory_verus)))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> (
    u8[if delta > 0 && delta >= threshold { 0 } else { 1 }], i128[delta]
)))]
pub fn threshold_classification(delta: i128, threshold: i128) -> (u8, i128) {
    if delta > 0 && delta >= threshold {
        (0, delta)
    } else {
        (1, delta)
    }
}

#[cfg(any(flux, not(inventory_verus)))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(hours: i128, rate: i128) -> Option<i128[hours * rate]>[
    i128::MIN <= hours * rate && hours * rate <= i128::MAX
])
)]
pub fn checked_product(hours: i128, rate: i128) -> Option<i128> {
    hours.checked_mul(rate)
}

#[cfg(any(flux, not(inventory_verus)))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    extended: bool, base_present: bool, premium_present: bool,
    hours: i128, premium_rate: i128, threshold: i128
) -> (
    u8[if !extended { 2 } else if !base_present { 15 } else if !premium_present { 16 }
        else if i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX
            && hours * premium_rate > 0 && hours * premium_rate >= threshold { 0 }
        else if i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX { 1 }
        else { 19 }],
    i128[if extended && base_present && premium_present
        && i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX
        { hours * premium_rate } else { 0 }]
)))]
pub fn extended_support_decision(
    extended: bool,
    base_present: bool,
    premium_present: bool,
    hours: i128,
    premium_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if !extended {
        return (2, 0);
    }
    if !base_present {
        return (15, 0);
    }
    if !premium_present {
        return (16, 0);
    }
    let Some(delta) = checked_product(hours, premium_rate) else {
        return (19, 0);
    };
    threshold_classification(delta, threshold)
}

#[cfg(any(flux, not(inventory_verus)))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    generation: u8, previous_present: bool, current_present: bool,
    hours: i128, previous_rate: i128, current_rate: i128, threshold: i128
) -> (
    u8[if generation != 1 { 2 } else if !previous_present { 17 } else if !current_present { 18 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= hours * (previous_rate - current_rate)
            && hours * (previous_rate - current_rate) <= i128::MAX
            && hours * (previous_rate - current_rate) > 0
            && hours * (previous_rate - current_rate) >= threshold { 0 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= hours * (previous_rate - current_rate)
            && hours * (previous_rate - current_rate) <= i128::MAX { 1 }
        else { 19 }],
    i128[if generation == 1 && previous_present && current_present
        && i128::MIN <= previous_rate - current_rate
        && previous_rate - current_rate <= i128::MAX
        && i128::MIN <= hours * (previous_rate - current_rate)
        && hours * (previous_rate - current_rate) <= i128::MAX
        { hours * (previous_rate - current_rate) } else { 0 }]
)))]
pub fn previous_generation_decision(
    generation: u8,
    previous_present: bool,
    current_present: bool,
    hours: i128,
    previous_rate: i128,
    current_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if generation != 1 {
        return (2, 0);
    }
    if !previous_present {
        return (17, 0);
    }
    if !current_present {
        return (18, 0);
    }
    let Some(delta) = checked_spread_product(hours, previous_rate, current_rate) else {
        return (19, 0);
    };
    threshold_classification(delta, threshold)
}

#[cfg(any(flux, not(inventory_verus)))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(hours: i128, previous: i128, current: i128) -> Option<i128[hours * (previous - current)]>[
    i128::MIN <= previous - current && previous - current <= i128::MAX
        && i128::MIN <= hours * (previous - current)
        && hours * (previous - current) <= i128::MAX
])
)]
pub fn checked_spread_product(hours: i128, previous: i128, current: i128) -> Option<i128> {
    match previous.checked_sub(current) {
        None => None,
        Some(spread) => checked_product(hours, spread),
    }
}

#[cfg(any(flux, not(inventory_verus)))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    check: u8,
    has_lookback: bool,
    lookback_hours: i128,
    has_running: bool,
    running_hours: i128,
    extended: bool,
    generation: u8,
    has_base: bool,
    base_rate: i128,
    has_premium: bool,
    premium_rate: i128,
    has_previous: bool,
    previous_rate: i128,
    has_current: bool,
    current_rate: i128,
    threshold: i128,
) -> (
    u8[if (has_running && running_hours < 0) || (has_lookback && lookback_hours < 0) { 10 }
    else if !has_lookback { 13 }
    else if lookback_hours == 0 || (has_running && running_hours > lookback_hours) { 14 }
    else if (has_base && base_rate < 0) || (has_premium && premium_rate < 0)
        || (has_previous && previous_rate < 0) || (has_current && current_rate < 0) { 11 }
    else if !has_running { 12 }
    else if check == 0 {
        if !extended { 2 } else if !has_base { 15 } else if !has_premium { 16 }
        else if i128::MIN <= running_hours * premium_rate
            && running_hours * premium_rate <= i128::MAX
            && running_hours * premium_rate > 0 && running_hours * premium_rate >= threshold { 0 }
        else if i128::MIN <= running_hours * premium_rate
            && running_hours * premium_rate <= i128::MAX { 1 }
        else { 19 }
    } else {
        if generation != 1 { 2 } else if !has_previous { 17 } else if !has_current { 18 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate)
            && running_hours * (previous_rate - current_rate) <= i128::MAX
            && running_hours * (previous_rate - current_rate) > 0
            && running_hours * (previous_rate - current_rate) >= threshold { 0 }
        else if i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate)
            && running_hours * (previous_rate - current_rate) <= i128::MAX { 1 }
        else { 19 }
    }],
    i128[if check == 0 {
        if extended && has_lookback && has_running && lookback_hours > 0
            && 0 <= running_hours && running_hours <= lookback_hours
            && (!has_base || base_rate >= 0) && (!has_premium || premium_rate >= 0)
            && (!has_previous || previous_rate >= 0) && (!has_current || current_rate >= 0)
            && has_base && has_premium && i128::MIN <= running_hours * premium_rate
            && running_hours * premium_rate <= i128::MAX
        { running_hours * premium_rate } else { 0 }
    } else {
        if generation == 1 && has_lookback && has_running && lookback_hours > 0
            && 0 <= running_hours && running_hours <= lookback_hours
            && (!has_base || base_rate >= 0) && (!has_premium || premium_rate >= 0)
            && (!has_previous || previous_rate >= 0) && (!has_current || current_rate >= 0)
            && has_previous && has_current && i128::MIN <= previous_rate - current_rate
            && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate)
            && running_hours * (previous_rate - current_rate) <= i128::MAX
        { running_hours * (previous_rate - current_rate) } else { 0 }
    }]
)))]
pub fn classify_values(
    check: u8,
    has_lookback: bool,
    lookback_hours: i128,
    has_running: bool,
    running_hours: i128,
    extended: bool,
    generation: u8,
    has_base: bool,
    base_rate: i128,
    has_premium: bool,
    premium_rate: i128,
    has_previous: bool,
    previous_rate: i128,
    has_current: bool,
    current_rate: i128,
    threshold: i128,
) -> (u8, i128) {
    if (has_running && running_hours < 0) || (has_lookback && lookback_hours < 0) {
        return (10, 0);
    }
    if !has_lookback {
        return (13, 0);
    }
    if lookback_hours == 0 || (has_running && running_hours > lookback_hours) {
        return (14, 0);
    }
    if (has_base && base_rate < 0)
        || (has_premium && premium_rate < 0)
        || (has_previous && previous_rate < 0)
        || (has_current && current_rate < 0)
    {
        return (11, 0);
    }
    if !has_running {
        return (12, 0);
    }
    if check == 0 {
        extended_support_decision(
            extended,
            has_base,
            has_premium,
            running_hours,
            premium_rate,
            threshold,
        )
    } else {
        previous_generation_decision(
            generation,
            has_previous,
            has_current,
            running_hours,
            previous_rate,
            current_rate,
            threshold,
        )
    }
}

#[cfg(test)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub fn classify(
    check: u8,
    lookback: Option<i128>,
    running: Option<i128>,
    extended: bool,
    generation: u8,
    base: Option<i128>,
    premium: Option<i128>,
    previous: Option<i128>,
    current: Option<i128>,
    threshold: i128,
) -> (u8, i128) {
    classify_values(
        check,
        lookback.is_some(),
        lookback.unwrap_or(0),
        running.is_some(),
        running.unwrap_or(0),
        extended,
        generation,
        base.is_some(),
        base.unwrap_or(0),
        premium.is_some(),
        premium.unwrap_or(0),
        previous.is_some(),
        previous.unwrap_or(0),
        current.is_some(),
        current.unwrap_or(0),
        threshold,
    )
}
#[cfg(test)]
mod tests {
    use super::{checked_spread_product, classify};

    #[test]
    fn subtract_overflow_is_rejected_then_recovery_prices() {
        assert_eq!(checked_spread_product(1, i128::MAX, i128::MIN), None);
        assert_eq!(checked_spread_product(720, 300, 120), Some(129_600));
    }

    #[test]
    fn missing_lookback_precedes_resolved_rates() {
        assert_eq!(
            classify(
                1,
                None,
                Some(10),
                false,
                1,
                Some(2),
                Some(3),
                Some(4),
                Some(1),
                1
            ),
            (13, 0)
        );
    }

    #[test]
    fn zero_lookback_precedes_missing_rates_and_recovery_prices() {
        let absent = classify(1, Some(0), Some(0), false, 1, None, None, None, None, 1);
        assert_eq!(absent, (14, 0));
        let recovered = classify(
            1,
            Some(720),
            Some(720),
            false,
            1,
            None,
            None,
            Some(300),
            Some(120),
            100,
        );
        assert_eq!(recovered, (0, 129_600));
    }
}
}
