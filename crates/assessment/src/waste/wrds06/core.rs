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
            Some(raw) => threshold_classification_spec(
                super::flux_core::truncated_micros_spec(raw as int) as i128,
                threshold,
            ),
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
            Some(raw) => threshold_classification_spec(
                super::flux_core::truncated_micros_spec(raw as int) as i128,
                threshold,
            ),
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
    } else if lookback == Some(0i128) {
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
                    Some(raw) => threshold_classification_spec(
                        super::flux_core::truncated_micros_spec(raw as int) as i128,
                        threshold,
                    ),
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
                Some(raw) => threshold_classification_spec(
                    super::flux_core::truncated_micros_spec(raw as int) as i128,
                    threshold,
                ),
            }
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(check: int, has_lookback: bool, lookback_hours: int, has_running: bool, running_hours: int, extended: bool, generation: int, has_base: bool, base_rate: int, has_premium: bool, premium_rate: int, has_previous: bool, previous_rate: int, has_current: bool, current_rate: int, threshold: int))]
pub struct ClassificationInput {
    #[cfg_attr(flux, flux::field(u8[check]))]
    pub check: u8,
    #[cfg_attr(flux, flux::field(bool[has_lookback]))]
    pub has_lookback: bool,
    #[cfg_attr(flux, flux::field(i128[lookback_hours]))]
    pub lookback_hours: i128,
    #[cfg_attr(flux, flux::field(bool[has_running]))]
    pub has_running: bool,
    #[cfg_attr(flux, flux::field(i128[running_hours]))]
    pub running_hours: i128,
    #[cfg_attr(flux, flux::field(bool[extended]))]
    pub extended: bool,
    #[cfg_attr(flux, flux::field(u8[generation]))]
    pub generation: u8,
    #[cfg_attr(flux, flux::field(bool[has_base]))]
    pub has_base: bool,
    #[cfg_attr(flux, flux::field(i128[base_rate]))]
    pub base_rate: i128,
    #[cfg_attr(flux, flux::field(bool[has_premium]))]
    pub has_premium: bool,
    #[cfg_attr(flux, flux::field(i128[premium_rate]))]
    pub premium_rate: i128,
    #[cfg_attr(flux, flux::field(bool[has_previous]))]
    pub has_previous: bool,
    #[cfg_attr(flux, flux::field(i128[previous_rate]))]
    pub previous_rate: i128,
    #[cfg_attr(flux, flux::field(bool[has_current]))]
    pub has_current: bool,
    #[cfg_attr(flux, flux::field(i128[current_rate]))]
    pub current_rate: i128,
    #[cfg_attr(flux, flux::field(i128[threshold]))]
    pub threshold: i128,
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> (
    u8[if delta > 0 && delta >= threshold { 0 } else { 1 }], i128[delta]
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> (u8, i128) {
    if super::micros::meets_threshold(delta, threshold) {
        (0, delta)
    } else {
        (1, delta)
    }
}
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(hours: i128, rate: i128) -> Option<i128[hours * rate]>[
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
            && (if hours * premium_rate >= 0 { hours * premium_rate / 10_000 } else { 0 - ((0 - (hours * premium_rate + 1)) / 10_000) - if ((0 - (hours * premium_rate + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) > 0 && (if hours * premium_rate >= 0 { hours * premium_rate / 10_000 } else { 0 - ((0 - (hours * premium_rate + 1)) / 10_000) - if ((0 - (hours * premium_rate + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) >= threshold { 0 }
        else if i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX { 1 }
        else { 19 }],
    i128[if extended && base_present && premium_present
        && i128::MIN <= hours * premium_rate && hours * premium_rate <= i128::MAX
        { (if hours * premium_rate >= 0 { hours * premium_rate / 10_000 } else { 0 - ((0 - (hours * premium_rate + 1)) / 10_000) - if ((0 - (hours * premium_rate + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) } else { 0 }]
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
    let Some(raw) = checked_product(hours, premium_rate) else {
        return (19, 0);
    };
    threshold_classification(super::flux_core::truncated_micros(raw), threshold)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    generation: u8, previous_present: bool, current_present: bool,
    hours: i128, previous_rate: i128, current_rate: i128, threshold: i128
) -> (
    u8[if generation != 1 { 2 } else if !previous_present { 17 } else if !current_present { 18 }
        else if i128::MIN <= previous_rate - current_rate && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= hours * (previous_rate - current_rate) && hours * (previous_rate - current_rate) <= i128::MAX
            && (if hours * (previous_rate - current_rate) >= 0 { hours * (previous_rate - current_rate) / 10_000 } else { 0 - ((0 - (hours * (previous_rate - current_rate) + 1)) / 10_000) - if ((0 - (hours * (previous_rate - current_rate) + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) > 0 && (if hours * (previous_rate - current_rate) >= 0 { hours * (previous_rate - current_rate) / 10_000 } else { 0 - ((0 - (hours * (previous_rate - current_rate) + 1)) / 10_000) - if ((0 - (hours * (previous_rate - current_rate) + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) >= threshold { 0 }
        else if i128::MIN <= previous_rate - current_rate && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= hours * (previous_rate - current_rate) && hours * (previous_rate - current_rate) <= i128::MAX { 1 }
        else { 19 }],
    i128[if generation == 1 && previous_present && current_present
        && i128::MIN <= previous_rate - current_rate && previous_rate - current_rate <= i128::MAX
        && i128::MIN <= hours * (previous_rate - current_rate) && hours * (previous_rate - current_rate) <= i128::MAX
        { (if hours * (previous_rate - current_rate) >= 0 { hours * (previous_rate - current_rate) / 10_000 } else { 0 - ((0 - (hours * (previous_rate - current_rate) + 1)) / 10_000) - if ((0 - (hours * (previous_rate - current_rate) + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) } else { 0 }]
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
    let Some(raw) = checked_spread_product(hours, previous_rate, current_rate) else {
        return (19, 0);
    };
    threshold_classification(super::flux_core::truncated_micros(raw), threshold)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(hours: i128, previous: i128, current: i128) -> Option<i128[hours * (previous - current)]>[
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
#[cfg_attr(flux, flux::sig(fn(input: ClassificationInput[@check, @has_lookback, @lookback_hours, @has_running, @running_hours, @extended, @generation, @has_base, @base_rate, @has_premium, @premium_rate, @has_previous, @previous_rate, @has_current, @current_rate, @threshold]) -> (
    u8[if (has_running && running_hours < 0) || (has_lookback && lookback_hours < 0) { 10 }
    else if !has_lookback { 13 }
    else if lookback_hours == 0 || (has_running && running_hours > lookback_hours) { 14 }
    else if (has_base && base_rate < 0) || (has_premium && premium_rate < 0)
        || (has_previous && previous_rate < 0) || (has_current && current_rate < 0) { 11 }
    else if !has_running { 12 }
    else if check == 0 {
        if !extended { 2 } else if !has_base { 15 } else if !has_premium { 16 }
        else if i128::MIN <= running_hours * premium_rate && running_hours * premium_rate <= i128::MAX
            && (if running_hours * premium_rate >= 0 { running_hours * premium_rate / 10_000 } else { 0 - ((0 - (running_hours * premium_rate + 1)) / 10_000) - if ((0 - (running_hours * premium_rate + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) > 0 && (if running_hours * premium_rate >= 0 { running_hours * premium_rate / 10_000 } else { 0 - ((0 - (running_hours * premium_rate + 1)) / 10_000) - if ((0 - (running_hours * premium_rate + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) >= threshold { 0 }
        else if i128::MIN <= running_hours * premium_rate && running_hours * premium_rate <= i128::MAX { 1 }
        else { 19 }
    } else {
        if generation != 1 { 2 } else if !has_previous { 17 } else if !has_current { 18 }
        else if i128::MIN <= previous_rate - current_rate && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate) && running_hours * (previous_rate - current_rate) <= i128::MAX
            && (if running_hours * (previous_rate - current_rate) >= 0 { running_hours * (previous_rate - current_rate) / 10_000 } else { 0 - ((0 - (running_hours * (previous_rate - current_rate) + 1)) / 10_000) - if ((0 - (running_hours * (previous_rate - current_rate) + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) > 0 && (if running_hours * (previous_rate - current_rate) >= 0 { running_hours * (previous_rate - current_rate) / 10_000 } else { 0 - ((0 - (running_hours * (previous_rate - current_rate) + 1)) / 10_000) - if ((0 - (running_hours * (previous_rate - current_rate) + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) >= threshold { 0 }
        else if i128::MIN <= previous_rate - current_rate && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate) && running_hours * (previous_rate - current_rate) <= i128::MAX { 1 }
        else { 19 }
    }],
    i128[if check == 0 {
        if extended && has_lookback && has_running && lookback_hours > 0
            && 0 <= running_hours && running_hours <= lookback_hours
            && (!has_base || base_rate >= 0) && (!has_premium || premium_rate >= 0)
            && (!has_previous || previous_rate >= 0) && (!has_current || current_rate >= 0)
            && has_base && has_premium && i128::MIN <= running_hours * premium_rate && running_hours * premium_rate <= i128::MAX
        { (if running_hours * premium_rate >= 0 { running_hours * premium_rate / 10_000 } else { 0 - ((0 - (running_hours * premium_rate + 1)) / 10_000) - if ((0 - (running_hours * premium_rate + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) } else { 0 }
    } else {
        if generation == 1 && has_lookback && has_running && lookback_hours > 0
            && 0 <= running_hours && running_hours <= lookback_hours
            && (!has_base || base_rate >= 0) && (!has_premium || premium_rate >= 0)
            && (!has_previous || previous_rate >= 0) && (!has_current || current_rate >= 0)
            && has_previous && has_current && i128::MIN <= previous_rate - current_rate && previous_rate - current_rate <= i128::MAX
            && i128::MIN <= running_hours * (previous_rate - current_rate) && running_hours * (previous_rate - current_rate) <= i128::MAX
        { (if running_hours * (previous_rate - current_rate) >= 0 { running_hours * (previous_rate - current_rate) / 10_000 } else { 0 - ((0 - (running_hours * (previous_rate - current_rate) + 1)) / 10_000) - if ((0 - (running_hours * (previous_rate - current_rate) + 1)) % 10_000 == 9_999) { 1 } else { 0 } }) } else { 0 }
    }]
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(
        input.check,
        if input.has_lookback { Some(input.lookback_hours) } else { None },
        if input.has_running { Some(input.running_hours) } else { None },
        input.extended,
        input.generation,
        if input.has_base { Some(input.base_rate) } else { None },
        if input.has_premium { Some(input.premium_rate) } else { None },
        if input.has_previous { Some(input.previous_rate) } else { None },
        if input.has_current { Some(input.current_rate) } else { None },
        input.threshold,
    ),
))]
pub fn classify_values(input: ClassificationInput) -> (u8, i128) {
    let ClassificationInput {
        check,
        has_lookback,
        lookback_hours,
        has_running,
        running_hours,
        extended,
        generation,
        has_base,
        base_rate,
        has_premium,
        premium_rate,
        has_previous,
        previous_rate,
        has_current,
        current_rate,
        threshold,
    } = input;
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
mod tests {
    use super::{ClassificationInput, checked_spread_product, classify_values};

    #[test]
    fn subtract_overflow_is_rejected_then_recovery_prices() {
        assert_eq!(checked_spread_product(1, i128::MAX, i128::MIN), None);
        assert_eq!(checked_spread_product(720, 300, 120), Some(129_600));
    }

    #[test]
    fn missing_lookback_precedes_resolved_rates() {
        assert_eq!(
            classify_values(ClassificationInput {
                check: 1,
                has_lookback: false,
                lookback_hours: 0,
                has_running: true,
                running_hours: 10,
                extended: false,
                generation: 1,
                has_base: true,
                base_rate: 2,
                has_premium: true,
                premium_rate: 3,
                has_previous: true,
                previous_rate: 4,
                has_current: true,
                current_rate: 1,
                threshold: 1,
            }),
            (13, 0)
        );
    }

    #[test]
    fn zero_lookback_precedes_missing_rates_and_recovery_prices() {
        let absent = classify_values(ClassificationInput {
            check: 1,
            has_lookback: true,
            lookback_hours: 0,
            has_running: true,
            running_hours: 0,
            extended: false,
            generation: 1,
            has_base: false,
            base_rate: 0,
            has_premium: false,
            premium_rate: 0,
            has_previous: false,
            previous_rate: 0,
            has_current: false,
            current_rate: 0,
            threshold: 1,
        });
        assert_eq!(absent, (14, 0));
        let recovered = classify_values(ClassificationInput {
            check: 1,
            has_lookback: true,
            lookback_hours: 720,
            has_running: true,
            running_hours: 720,
            extended: false,
            generation: 1,
            has_base: false,
            base_rate: 0,
            has_premium: false,
            premium_rate: 0,
            has_previous: true,
            previous_rate: 3_000_000,
            has_current: true,
            current_rate: 1_200_000,
            threshold: 100,
        });
        assert_eq!(recovered, (0, 129_600));
    }
}
