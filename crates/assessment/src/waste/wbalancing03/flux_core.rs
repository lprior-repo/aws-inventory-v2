#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg_attr(inventory_verus, verus_verify)]
pub const SCALE: i128 = 10_000_000_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: u64 = 30 * 24 * 60 * 60 * 1000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_SCALED_HOURS: i128 = 720 * SCALE;

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, now: u64) -> bool[end >= start && end <= now && now - end <= LOOKBACK_MS]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (end >= start && end <= now && now - end <= LOOKBACK_MS)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "the Flux precondition proves the subtraction cannot underflow"
)]
pub fn interval_fresh(start: u64, end: u64, now: u64) -> bool {
    end >= start && end <= now && now - end <= LOOKBACK_MS
}

#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, scope: u64, expected: u64) -> bool[complete && scope == expected])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (complete && scope == expected)))]
pub fn scope_matches(complete: bool, scope: u64, expected: u64) -> bool {
    complete && scope == expected
}

#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, start: u64, end: u64, lookback: u64) -> bool[complete && end > start && end - start == lookback])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (complete && start < end && end - start == lookback)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "short-circuiting proves start < end before the subtraction"
)]
pub fn interval_matches(complete: bool, start: u64, end: u64, lookback: u64) -> bool {
    complete && start < end && end - start == lookback
}

#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128, maximum: i128) -> bool[quantity >= 0 && quantity <= maximum])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity >= 0 && quantity <= maximum)))]
pub fn quantity_within(quantity: i128, maximum: i128) -> bool {
    quantity >= 0 && quantity <= maximum
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, units: i128{0 <= units && units <= 65535}) -> bool[quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS * units]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires units >= 0, units <= 65535, ensures result == (quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS * units)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "the Flux and Verus preconditions bound units before multiplication"
)]
pub fn reserved_quantity_within(quantity: i128, units: i128) -> bool {
    quantity_within(quantity, LOOKBACK_SCALED_HOURS * units)
}

#[cfg_attr(
    flux,
    flux::sig(fn(reserved_units: u16, quantity: i128) -> bool[((reserved_units == 0) && (quantity == 0)) || ((reserved_units != 0) && (quantity != 0))])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ((reserved_units == 0) == (quantity == 0))))]
pub fn reserved_units_agree(reserved_units: u16, quantity: i128) -> bool {
    (reserved_units == 0) == (quantity == 0)
}

#[cfg_attr(
    flux,
    flux::sig(fn(listeners: u64, rules: u64, asgs: u64) -> bool[listeners == 0 && rules == 0 && asgs == 0])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (listeners == 0 && rules == 0 && asgs == 0)))]
pub fn target_group_unreferenced(listeners: u64, rules: u64, asgs: u64) -> bool {
    listeners == 0 && rules == 0 && asgs == 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(attachments: u64) -> bool[attachments == 0])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (attachments == 0)))]
pub fn load_balancer_unattached(attachments: u64) -> bool {
    attachments == 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(reserved_units: u16, availability: u16) -> bool[reserved_units == availability])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (reserved_units == availability)))]
pub fn availability_fully_reserved(reserved_units: u16, availability: u16) -> bool {
    reserved_units == availability
}

#[cfg_attr(
    flux,
    flux::sig(fn(reserved_units: u16, availability: u16) -> bool[availability != 0 && availability != reserved_units])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (availability != 0 && availability != reserved_units)))]
pub fn availability_partially_reserved(reserved_units: u16, availability: u16) -> bool {
    availability != 0 && availability != reserved_units
}

#[cfg_attr(
    flux,
    flux::sig(fn(kind_matches: bool, source_matches: bool, unit_matches: bool, signal_matches: bool) -> bool[kind_matches && source_matches && unit_matches && signal_matches])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (kind_matches && source_matches && unit_matches && signal_matches)))]
pub fn inputs_admitted(
    kind_matches: bool,
    source_matches: bool,
    unit_matches: bool,
    signal_matches: bool,
) -> bool {
    kind_matches && source_matches && unit_matches && signal_matches
}
