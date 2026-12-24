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

#[cfg_attr(flux, flux::sig(fn(quantity: i128, available: i128{0 <= available && available <= 65535}) -> bool{v: v == (quantity >= 0 && quantity <= decision::LOOKBACK_SCALED_HOURS * available)}))]
pub fn capacity_quantity_respects_available_hours(quantity: i128, available: i128) -> bool {
    decision::capacity_quantity_within(quantity, available)
}

#[cfg_attr(flux, flux::sig(fn(total: u16, available: u16) -> bool{v: v == (total > 0 && available <= total)}))]
pub fn capacity_counts_are_consistent(total: u16, available: u16) -> bool {
    decision::capacity_reservation_counts_valid(total, available)
}

#[cfg_attr(flux, flux::sig(fn(attachments: u64) -> bool{v: v == (attachments == 0)}))]
pub fn target_group_has_no_attachments(attachments: u64) -> bool {
    decision::target_group_is_unattached(attachments)
}
