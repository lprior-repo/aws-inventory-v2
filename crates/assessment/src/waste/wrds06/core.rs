//! Shared executable RDS classification kernel and its linked Verus contract.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> (u8, i128) {
        if delta > 0 && delta >= threshold { (0, delta) } else { (1, delta) }
    }

    pub open spec fn checked_product_spec(hours: i128, rate: i128) -> Option<i128> {
        let product = hours as int * rate as int;
        if product < i128::MIN as int || product > i128::MAX as int {
            None
        } else { Some(product as i128) }
    }

    pub open spec fn checked_spread_product_spec(
        hours: i128, previous: i128, current: i128,
    ) -> Option<i128> {
        let spread = previous as int - current as int;
        if spread < i128::MIN as int || spread > i128::MAX as int {
            None
        } else { checked_product_spec(hours, spread as i128) }
    }

    pub open spec fn extended_support_decision_spec(
        extended: bool, base_present: bool, premium_present: bool,
        hours: i128, premium_rate: i128, threshold: i128,
    ) -> (u8, i128) {
        if !extended { (2, 0) }
        else if !base_present { (15, 0) }
        else if !premium_present { (16, 0) }
        else { match checked_product_spec(hours, premium_rate) {
            None => (19, 0),
            Some(delta) => threshold_classification_spec(delta, threshold),
        } }
    }

    pub open spec fn previous_generation_decision_spec(
        generation: u8, previous_present: bool, current_present: bool,
        hours: i128, previous_rate: i128, current_rate: i128, threshold: i128,
    ) -> (u8, i128) {
        if generation != 1 { (2, 0) }
        else if !previous_present { (17, 0) }
        else if !current_present { (18, 0) }
        else { match checked_spread_product_spec(hours, previous_rate, current_rate) {
            None => (19, 0),
            Some(delta) => threshold_classification_spec(delta, threshold),
        } }
    }

    pub open spec fn classify_spec(
        check: u8, lookback: Option<i128>, running: Option<i128>, extended: bool,
        generation: u8, base: Option<i128>, premium: Option<i128>,
        previous: Option<i128>, current: Option<i128>, threshold: i128,
    ) -> (u8, i128) {
        if match running { Some(v) => v < 0, None => false }
            || match lookback { Some(v) => v < 0, None => false } {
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
        } else if match base { Some(v) => v < 0, None => false }
            || match premium { Some(v) => v < 0, None => false }
            || match previous { Some(v) => v < 0, None => false }
            || match current { Some(v) => v < 0, None => false } {
            (11, 0)
        } else if running.is_none() {
            (12, 0)
        } else {
            let hours = match running { Some(v) => v, None => 0 };
            if check == 0 {
                if !extended { (2, 0) }
                else if base.is_none() { (15, 0) }
                else if premium.is_none() { (16, 0) }
                else { match checked_product_spec(hours, match premium { Some(v) => v, None => 0 }) {
                    None => (19, 0),
                    Some(delta) => threshold_classification_spec(delta, threshold),
                } }
            } else if generation != 1 { (2, 0) }
            else if previous.is_none() { (17, 0) }
            else if current.is_none() { (18, 0) }
            else { match checked_spread_product_spec(
                hours,
                match previous { Some(v) => v, None => 0 },
                match current { Some(v) => v, None => 0 },
            ) {
                None => (19, 0),
                Some(delta) => threshold_classification_spec(delta, threshold),
            } }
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
#[cfg_attr(flux, flux::sig(fn(hours: i128, rate: i128) -> Option<i128[hours * rate]>[
    i128::MIN <= hours * rate && hours * rate <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_product_spec(hours, rate),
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
#[cfg_attr(flux, flux::sig(fn(
    hours: i128, previous: i128, current: i128
) -> Option<i128[hours * (previous - current)]>[
    i128::MIN <= previous - current && previous - current <= i128::MAX
        && i128::MIN <= hours * (previous - current)
        && hours * (previous - current) <= i128::MAX
]))]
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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    check: u8,
    lookback: Option<i128[@lookback_value]>[@lookback_present],
    running: Option<i128[@running_value]>[@running_present],
    extended: bool,
    generation: u8,
    base: Option<i128[@base_value]>[@base_present],
    premium: Option<i128[@premium_value]>[@premium_present],
    previous: Option<i128[@previous_value]>[@previous_present],
    current: Option<i128[@current_value]>[@current_present],
    threshold: i128
) -> (
    u8[
        if (running_present && running_value < 0)
            || (lookback_present && lookback_value < 0) { 10 }
        else if !lookback_present { 13 }
        else if lookback_value == 0 { 14 }
        else if lookback_present && running_present && running_value > lookback_value { 14 }
        else if (base_present && base_value < 0)
            || (premium_present && premium_value < 0)
            || (previous_present && previous_value < 0)
            || (current_present && current_value < 0) { 11 }
        else if !running_present { 12 }
        else if check == 0 {
            if !extended { 2 }
            else if !base_present { 15 }
            else if !premium_present { 16 }
            else if i128::MIN <= running_value * premium_value
                && running_value * premium_value <= i128::MAX
                && running_value * premium_value > 0
                && running_value * premium_value >= threshold { 0 }
            else if i128::MIN <= running_value * premium_value
                && running_value * premium_value <= i128::MAX { 1 }
            else { 19 }
        } else {
            if generation != 1 { 2 }
            else if !previous_present { 17 }
            else if !current_present { 18 }
            else if i128::MIN <= previous_value - current_value
                && previous_value - current_value <= i128::MAX
                && i128::MIN <= running_value * (previous_value - current_value)
                && running_value * (previous_value - current_value) <= i128::MAX
                && running_value * (previous_value - current_value) > 0
                && running_value * (previous_value - current_value) >= threshold { 0 }
            else if i128::MIN <= previous_value - current_value
                && previous_value - current_value <= i128::MAX
                && i128::MIN <= running_value * (previous_value - current_value)
                && running_value * (previous_value - current_value) <= i128::MAX { 1 }
            else { 19 }
        }
    ],
    i128[
        if check == 0 {
            if extended && lookback_present && running_present
                && 0 <= lookback_value && 0 <= running_value
                && lookback_value != 0 && running_value <= lookback_value
                && (!base_present || 0 <= base_value)
                && (!premium_present || 0 <= premium_value)
                && (!previous_present || 0 <= previous_value)
                && (!current_present || 0 <= current_value)
                && base_present && premium_present
                && i128::MIN <= running_value * premium_value
                && running_value * premium_value <= i128::MAX
            { running_value * premium_value } else { 0 }
        } else {
            if generation == 1 && lookback_present && running_present
                && 0 <= lookback_value && 0 <= running_value
                && lookback_value != 0 && running_value <= lookback_value
                && (!base_present || 0 <= base_value)
                && (!premium_present || 0 <= premium_value)
                && (!previous_present || 0 <= previous_value)
                && (!current_present || 0 <= current_value)
                && previous_present && current_present
                && i128::MIN <= previous_value - current_value
                && previous_value - current_value <= i128::MAX
                && i128::MIN <= running_value * (previous_value - current_value)
                && running_value * (previous_value - current_value) <= i128::MAX
            { running_value * (previous_value - current_value) } else { 0 }
        }
    ]
)))]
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
    if matches!(running, Some(value) if value < 0) || matches!(lookback, Some(value) if value < 0) {
        return (10, 0);
    }
    let Some(window) = lookback else {
        return (13, 0);
    };
    if window == 0 {
        return (14, 0);
    }
    if matches!(running, Some(hours) if hours > window) {
        return (14, 0);
    }
    if matches!(base, Some(value) if value < 0)
        || matches!(premium, Some(value) if value < 0)
        || matches!(previous, Some(value) if value < 0)
        || matches!(current, Some(value) if value < 0)
    {
        return (11, 0);
    }
    let Some(hours) = running else { return (12, 0) };
    if check == 0 {
        return match premium {
            Some(rate) => {
                extended_support_decision(extended, base.is_some(), true, hours, rate, threshold)
            }
            None => extended_support_decision(extended, base.is_some(), false, hours, 0, threshold),
        };
    }
    match (previous, current) {
        (Some(old_rate), Some(new_rate)) => previous_generation_decision(
            generation, true, true, hours, old_rate, new_rate, threshold,
        ),
        (None, Some(new_rate)) => {
            previous_generation_decision(generation, false, true, hours, 0, new_rate, threshold)
        }
        (Some(old_rate), None) => {
            previous_generation_decision(generation, true, false, hours, old_rate, 0, threshold)
        }
        (None, None) => {
            previous_generation_decision(generation, false, false, hours, 0, 0, threshold)
        }
    }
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
