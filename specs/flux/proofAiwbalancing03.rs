#![forbid(unsafe_code)]
#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wbalancing03/flux_core.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, now: u64) -> bool{v: v == (end >= start && end <= now && now - end <= decision::LOOKBACK_MS)}))]
pub fn thirty_day_interval_freshness(start: u64, end: u64, now: u64) -> bool {
    decision::interval_fresh(start, end, now)
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, now: u64) -> bool{v: v == (end >= start && end <= now && now - end == decision::LOOKBACK_MS)}))]
pub fn thirty_day_boundary_is_fresh(start: u64, end: u64, now: u64) -> bool {
    end >= start && end <= now && now - end == decision::LOOKBACK_MS
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, now: u64) -> bool{v: v == (end >= start && end <= now && now - end == decision::LOOKBACK_MS + 1)}))]
pub fn evidence_one_millisecond_past_thirty_days_is_stale(start: u64, end: u64, now: u64) -> bool {
    end >= start && end <= now && now - end == decision::LOOKBACK_MS + 1
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, units: i128{0 <= units && units <= 65535}) -> bool{v: v == (quantity >= 0 && quantity <= decision::LOOKBACK_SCALED_HOURS * units)}))]
pub fn reserved_quantity_respects_billed_units(quantity: i128, units: i128) -> bool {
    decision::reserved_quantity_within(quantity, units)
}

#[cfg_attr(flux, flux::sig(fn(units: u16, quantity: i128) -> bool{v: v == (((units == 0) && (quantity == 0)) || ((units != 0) && (quantity != 0)))}))]
pub fn reserved_units_agree_with_hours(units: u16, quantity: i128) -> bool {
    decision::reserved_units_agree(units, quantity)
}

#[cfg_attr(flux, flux::sig(fn(listeners: u64, rules: u64, asgs: u64) -> bool{v: v == (listeners == 0 && rules == 0 && asgs == 0)}))]
pub fn target_group_has_no_references(listeners: u64, rules: u64, asgs: u64) -> bool {
    decision::target_group_unreferenced(listeners, rules, asgs)
}

#[cfg_attr(flux, flux::sig(fn(attachments: u64) -> bool{v: v == (attachments == 0)}))]
pub fn load_balancer_has_no_attachments(attachments: u64) -> bool {
    decision::load_balancer_unattached(attachments)
}

#[cfg_attr(flux, flux::sig(fn(units: u16, availability: u16) -> bool{v: v == (units == availability)}))]
pub fn availability_covers_every_reserved_unit(units: u16, availability: u16) -> bool {
    decision::availability_fully_reserved(units, availability)
}

#[cfg_attr(flux, flux::sig(fn(units: u16, availability: u16) -> bool{v: v == (availability != 0 && availability != units)}))]
pub fn availability_splits_reserved_units(units: u16, availability: u16) -> bool {
    decision::availability_partially_reserved(units, availability)
}
