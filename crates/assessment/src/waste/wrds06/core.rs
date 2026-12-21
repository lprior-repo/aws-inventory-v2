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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> (u8, i128) {
    if delta > 0 && delta >= threshold { (0, delta) } else { (1, delta) }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_product_spec(hours, rate),
))]
pub fn checked_product(hours: i128, rate: i128) -> Option<i128> {
    hours.checked_mul(rate)
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, lookback, running, extended, generation,
        base, premium, previous, current, threshold),
))]
pub fn classify(
    check: u8, lookback: Option<i128>, running: Option<i128>, extended: bool,
    generation: u8, base: Option<i128>, premium: Option<i128>,
    previous: Option<i128>, current: Option<i128>, threshold: i128,
) -> (u8, i128) {
    if matches!(running, Some(value) if value < 0)
        || matches!(lookback, Some(value) if value < 0) {
        return (10, 0);
    }
    let Some(window) = lookback else { return (13, 0) };
    if window == 0 { return (14, 0); }
    if matches!(running, Some(hours) if hours > window) { return (14, 0); }
    if matches!(base, Some(value) if value < 0)
        || matches!(premium, Some(value) if value < 0)
        || matches!(previous, Some(value) if value < 0)
        || matches!(current, Some(value) if value < 0) {
        return (11, 0);
    }
    let Some(hours) = running else { return (12, 0) };
    let delta = if check == 0 {
        if !extended { return (2, 0); }
        if base.is_none() { return (15, 0); }
        let Some(rate) = premium else { return (16, 0) };
        match checked_product(hours, rate) { Some(value) => value, None => return (19, 0) }
    } else {
        if generation != 1 { return (2, 0); }
        let Some(old_rate) = previous else { return (17, 0) };
        let Some(new_rate) = current else { return (18, 0) };
        match checked_spread_product(hours, old_rate, new_rate) {
            Some(value) => value,
            None => return (19, 0),
        }
    };
    if delta > 0 && delta >= threshold { (0, delta) } else { (1, delta) }
}

#[cfg(test)]
mod tests {
    use super::{classify, checked_spread_product};

    #[test]
    fn subtract_overflow_is_rejected_then_recovery_prices() {
        assert_eq!(checked_spread_product(1, i128::MAX, i128::MIN), None);
        assert_eq!(checked_spread_product(720, 300, 120), Some(129_600));
    }

    #[test]
    fn missing_lookback_precedes_resolved_rates() {
        assert_eq!(classify(1, None, Some(10), false, 1, Some(2), Some(3), Some(4), Some(1), 1), (13, 0));
    }

    #[test]
    fn zero_lookback_precedes_missing_rates_and_recovery_prices() {
        let absent = classify(1, Some(0), Some(0), false, 1, None, None, None, None, 1);
        assert_eq!(absent, (14, 0));
        let recovered = classify(1, Some(720), Some(720), false, 1, None, None, Some(300), Some(120), 100);
        assert_eq!(recovered, (0, 129_600));
    }
}
